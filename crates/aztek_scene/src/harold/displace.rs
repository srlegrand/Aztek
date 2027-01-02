//! Displacement at render: each vertex of the render mesh, after subdivision, moved along its normal by the height its
//! shading group's displacement gives at its UV, and by its vector displacement, then normals made again from the moved
//! surface. What the vertices are too far apart to catch is in the shading normal (`aztek_render::displace`).

use std::sync::Arc;

use aztek_render::displace::{AutoBump, Disp, ShapeDisp, Space, Vector};
use aztek_render::geom::MeshData;
use aztek_render::shader::{Input, Network, ShadeCtx};
use aztek_render::texture::TextureCache;
use glam::{Mat3, Mat4, Vec2, Vec3};

use super::network::{attr, get_b, get_f, NetBuilder};
use crate::plug::NodeId;

/// What a shading group's displacementShader plug is fed by, as a height.
pub fn of_group(nb: &mut NetBuilder, sg: NodeId) -> Option<Disp> {
    let p = attr(nb.g, sg, "displacementShader")?;
    let src = nb.g.source(&p)?;
    let ty = nb.g.node(src.node)?.ty().name.clone();
    if ty == "displacementShader" {
        let d = src.node;
        // The one that is connected is used, and the other's value is not.
        let unused = |nb: &NetBuilder, name: &str| crate::shading::displacement_unused(nb.g, d, name);
        let height = if unused(nb, "displacement") { Input::c(0.0) } else { nb.input(d, "displacement") };
        let map = if unused(nb, "vectorDisplacement") { Input::Const(Vec3::ZERO) } else { nb.input(d, "vectorDisplacement") };
        let vector = (map != Input::Const(Vec3::ZERO)).then(|| {
            let space = match get_f(nb.g, d, "vectorSpace", 1.0) as i64 {
                0 => Space::World,
                2 => Space::Tangent,
                _ => Space::Object,
            };
            let tangent = Some(nb.input(d, "tangent")).filter(|t| matches!(t, Input::Link(..)));
            Vector { map, signed: get_f(nb.g, d, "vectorEncoding", 0.0) as i64 == 1, space, tangent }
        });
        let zero = get_f(nb.g, d, "aiDisplacementZeroValue", 0.0) as f32;
        return Some(Disp { height, vector, scale: get_f(nb.g, d, "scale", 1.0) as f32, zero, autobump: get_b(nb.g, d, "aiDisplacementAutoBump", true) });
    }
    // A texture straight into the group.
    let n = nb.node(src.node)?;
    let out = if nb.g.attr(&src).name.contains("Alpha") { aztek_render::shader::Out::A } else { aztek_render::shader::Out::Mean };
    Some(Disp { height: Input::Link(n, out), vector: None, scale: 1.0, zero: 0.0, autobump: false })
}

/// What a shape's own displacement settings are, its matrix being `world`.
pub fn of_shape(height: f64, zero: f64, world: &Mat4) -> ShapeDisp {
    let world = Mat3::from_mat4(*world);
    // A shape scaled flat has no direction of the world in its space.
    let from_world = if world.determinant().abs() > 1e-20 { world.inverse() } else { Mat3::ZERO };
    ShapeDisp { height: height as f32, zero: zero as f32, from_world }
}

/// Moves the mesh's points; per triangle the shader index picks which displacement. `autobump` is the shape's setting.
pub fn displace(mesh: &mut MeshData, disp: &[Option<Disp>], shape: ShapeDisp, autobump: bool, net: &Network, tex: &TextureCache) {
    if mesh.uvs.is_empty() || mesh.normals.is_empty() {
        return;
    }
    let n = mesh.keys[0].len();
    // Each vertex's displacement: that of the first triangle that uses it.
    let mut which: Vec<Option<Disp>> = vec![None; n];
    for (t, tri) in mesh.tris.iter().enumerate() {
        let d = disp.get(mesh.tri_shader[t] as usize).copied().flatten();
        for &v in tri {
            if which[v as usize].is_none() {
                which[v as usize] = d;
            }
        }
    }
    let normals = mesh.normals[0].clone();
    // A remapped bake's displacement follows the source UV layout, with any explicitly linked UV layers.
    let uvs = if mesh.source_uvs.len() == mesh.uvs.len() { &mesh.source_uvs } else { &mesh.uvs };
    let tangents = if mesh.source_tangents.len() == n { &mesh.source_tangents } else { &mesh.tangents };
    let bump = AutoBump::new(&mesh.keys[0], &normals, tangents, disp, autobump, shape);
    let extra_count = mesh.uv_layers.len().min(4) as u8;
    let points = if mesh.points.len() == n { &mesh.points[..] } else { &[] };
    let point_count = points.iter().max().map_or(0, |&p| p as usize + 1);
    for key in &mut mesh.keys {
        let mut by = vec![Vec3::ZERO; n];
        for v in 0..n {
            let Some(d) = which[v] else { continue };
            let mut uv_extra = [Vec2::ZERO; 4];
            for k in 0..extra_count as usize {
                if let Some(&uv) = mesh.uv_layers[k].1.get(v) {
                    uv_extra[k] = uv;
                }
            }
            let ctx = ShadeCtx {
                p: key[v],
                p_obj: key[v],
                n: normals[v],
                ng: normals[v],
                uv: uvs[v],
                tangent: tangents.get(v).copied().unwrap_or_default(),
                uv_extra,
                uv_extra_count: extra_count,
                footprint: 0.0,
                ..Default::default()
            };
            by[v] = d.offset(&ctx, &shape, net, tex);
        }
        // The vertices of one point, split at a UV seam or a hard edge, move together: each by its own height would tear
        // the surface open there.
        let mut moved = vec![(Vec3::ZERO, 0.0f32); point_count];
        for (&p, b) in points.iter().zip(&by) {
            let m = &mut moved[p as usize];
            *m = (m.0 + *b, m.1 + 1.0);
        }
        for v in 0..n {
            key[v] += points.get(v).map_or(by[v], |&p| moved[p as usize].0 / moved[p as usize].1);
        }
    }
    // Normals of the moved surface, area weighted; vertices split at seams are joined by position.
    let pts = &mesh.keys[0];
    let mut acc = vec![Vec3::ZERO; n];
    for tri in &mesh.tris {
        let (a, b, c) = (pts[tri[0] as usize], pts[tri[1] as usize], pts[tri[2] as usize]);
        let nn = (b - a).cross(c - a);
        for &v in tri {
            acc[v as usize] += nn;
        }
    }
    let mut by_pos: std::collections::HashMap<[u32; 3], Vec3> = std::collections::HashMap::new();
    for v in 0..n {
        *by_pos.entry(pts[v].to_array().map(f32::to_bits)).or_default() += acc[v];
    }
    let fresh: Vec<Vec3> = (0..n)
        .map(|v| {
            let s = by_pos[&pts[v].to_array().map(f32::to_bits)];
            // Keep hard edges hard: only join where the old normals agreed.
            let joined = s.normalize_or_zero();
            let own = acc[v].normalize_or_zero();
            if joined.dot(normals[v]) > 0.7 { joined } else if own.length_squared() > 0.5 { own } else { normals[v] }
        })
        .collect();
    mesh.normals = vec![fresh];
    mesh.autobump = bump.map(Arc::new);
    mesh.build();
}
