//! Displacement: where a height or a vector map moves a point, and the normal of the displaced surface finer than the
//! mesh's vertices catch it (autobump).

use glam::{Mat3, Vec2, Vec3, Vec4};

use crate::geom::SurfacePoint;
use crate::scene::Scene;
use crate::shader::{Input, Network, ShadeCtx};
use crate::texture::TextureCache;

/// What the three channels of a vector map are directions of.
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Space {
    World,
    Object,
    /// Red along the tangent, green along the normal, blue along the binormal.
    Tangent,
}

/// A vector displacement map.
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug)]
pub struct Vector {
    pub map: Input,
    /// Stored from 0 to 1, with 0.5 for no movement.
    pub signed: bool,
    pub space: Space,
    /// The surface's tangent, where a map gives it.
    pub tangent: Option<Input>,
}

/// One shading group's displacement: a height input, scale and the height that means no movement, and a vector map. The
/// scene gives one of the two when either is connected; given both, a point moves by their sum.
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug)]
pub struct Disp {
    pub height: Input,
    pub vector: Option<Vector>,
    pub scale: f32,
    pub zero: f32,
    /// Shade with the normal of the displaced surface, whatever the mesh's own setting.
    pub autobump: bool,
}

/// The displacement settings of a shape. They are for heights: a vector map's distances are its own.
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug)]
pub struct ShapeDisp {
    pub height: f32,
    /// The height, scaled, that means no movement.
    pub zero: f32,
    /// A direction of the world in the object's space, for maps in world space.
    pub from_world: Mat3,
}

impl Disp {
    /// How far the point of `ctx` moves, in the object's space, which the context's normal and tangent are in too.
    pub fn offset(&self, ctx: &ShadeCtx, shape: &ShapeDisp, net: &Network, tex: &TextureCache) -> Vec3 {
        let n = ctx.n;
        let mut by = Vec3::ZERO;
        // No height map beside a vector map: nothing to take the zero value from.
        if self.vector.is_none() || self.height != Input::c(0.0) {
            by = n * (((net.eval_f(self.height, ctx, tex) - self.zero) * self.scale - shape.zero) * shape.height);
        }
        let Some(m) = self.vector else { return by };
        let c = net.eval(m.map, ctx, tex);
        let c = if m.signed { c * 2.0 - Vec3::ONE } else { c } * self.scale;
        let moved = match m.space {
            Space::Object => c,
            Space::World => shape.from_world * c,
            Space::Tangent => {
                let given = m.tangent.map(|t| net.eval(t, ctx, tex)).map(|t| (t - n * n.dot(t)).normalize_or_zero()).filter(|t| *t != Vec3::ZERO);
                let t = given.unwrap_or(ctx.tangent.truncate());
                let side = if ctx.tangent.w < 0.0 { -1.0 } else { 1.0 };
                t * c.x + n * c.y + n.cross(t) * side * c.z
            }
        };
        if moved.is_finite() {
            by += moved;
        }
        by
    }

    /// Whether points move by different amounts: the same everywhere has no detail to shade.
    fn varies(&self) -> bool {
        !matches!(self.height, Input::Const(_)) || self.vector.is_some_and(|v| !matches!(v.map, Input::Const(_)))
    }
}

/// The mesh as it was before displacement, for the normals between its vertices.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct AutoBump {
    points: Vec<Vec3>,
    normals: Vec<Vec3>,
    tangents: Vec<Vec4>,
    /// By the index in the instance's shader list; None where there is none to shade.
    disps: Vec<Option<Disp>>,
    shape: ShapeDisp,
}

impl AutoBump {
    /// None when no displacement asks for it. `all`: the shape's own setting, for every one of its displacements.
    pub fn new(points: &[Vec3], normals: &[Vec3], tangents: &[Vec4], disps: &[Option<Disp>], all: bool, shape: ShapeDisp) -> Option<AutoBump> {
        let disps: Vec<Option<Disp>> = disps.iter().map(|d| d.filter(|d| (all || d.autobump) && d.varies())).collect();
        disps.iter().any(Option::is_some).then(|| AutoBump { points: points.to_vec(), normals: normals.to_vec(), tangents: tangents.to_vec(), disps, shape })
    }

    pub fn memory_bytes(&self) -> usize {
        self.points.len() * 12 + self.normals.len() * 12 + self.tangents.len() * 16
    }
}

/// The normal of the displaced surface at a hit, in world space and on the side `sp.n` is. None where the mesh has no
/// autobump, or no uvs to step along.
pub fn bumped(scene: &Scene, sp: &SurfacePoint, wo: Vec3, footprint: f32, time: f32) -> Option<Vec3> {
    let inst = &scene.geo.instances[sp.inst as usize];
    let mesh = &scene.geo.meshes[inst.mesh as usize];
    let ab = mesh.autobump.as_deref()?;
    let d = (*ab.disps.get(mesh.tri_shader[sp.prim as usize] as usize)?)?;
    let t = mesh.tris[sp.prim as usize].map(|i| i as usize);
    let uvs = if mesh.source_uvs.len() == mesh.uvs.len() { &mesh.source_uvs } else { &mesh.uvs };
    if uvs.len() != ab.points.len() {
        return None;
    }
    let (d1, d2) = (uvs[t[1]] - uvs[t[0]], uvs[t[2]] - uvs[t[0]]);
    let det = d1.x * d2.y - d1.y * d2.x;
    if det.abs() < 1e-20 {
        return None;
    }
    // The barycentrics' change along u and along v.
    let (along_u, along_v) = (Vec2::new(d2.y, -d1.y) / det, Vec2::new(-d2.x, d1.x) / det);
    let (e1, e2) = (ab.points[t[1]] - ab.points[t[0]], ab.points[t[2]] - ab.points[t[0]]);
    let (pu, pv) = (e1 * along_u.x + e2 * along_u.y, e1 * along_v.x + e2 * along_v.y);
    let extras = mesh.uv_layers.len().min(4);
    let object_id = inst.id;
    let at = |b: Vec2| {
        let w = 1.0 - b.x - b.y;
        let mix3 = |l: &[Vec3]| l[t[0]] * w + l[t[1]] * b.x + l[t[2]] * b.y;
        let mix2 = |l: &[Vec2]| l[t[0]] * w + l[t[1]] * b.x + l[t[2]] * b.y;
        let n = mix3(&ab.normals).normalize_or_zero();
        let p = mix3(&ab.points);
        let tangent = if ab.tangents.len() == ab.points.len() {
            (ab.tangents[t[0]].truncate() * w + ab.tangents[t[1]].truncate() * b.x + ab.tangents[t[2]].truncate() * b.y).normalize_or_zero().extend(ab.tangents[t[0]].w)
        } else {
            Vec4::ZERO
        };
        let mut uv_extra = [Vec2::ZERO; 4];
        for (k, x) in uv_extra.iter_mut().enumerate().take(extras) {
            if mesh.uv_layers[k].1.len() == ab.points.len() {
                *x = mix2(&mesh.uv_layers[k].1);
            }
        }
        let ctx = ShadeCtx { p, p_obj: p, n, ng: n, uv: mix2(uvs), dpdu: pu, dpdv: pv, tangent, uv_extra, uv_extra_count: extras as u8, footprint, object_id, ..Default::default() };
        (n, d.offset(&ctx, &ab.shape, &scene.network, &scene.textures))
    };
    let step = (footprint * 0.5).clamp(1e-4, 5e-3);
    let (n, here) = at(sp.bary);
    let (_, u) = at(sp.bary + along_u * step);
    let (_, v) = at(sp.bary + along_v * step);
    // The flat triangle's directions laid square to the smooth normal, so a curved mesh isn't faceted.
    let (pu, pv) = (pu - n * n.dot(pu), pv - n * n.dot(pv));
    let out = (pu + (u - here) / step).cross(pv + (v - here) / step) * pu.cross(pv).dot(n).signum();
    let (_, inv) = inst.xform_at(time);
    let mut w = inv.transpose().transform_vector3(out).normalize_or_zero();
    if !sp.front {
        w = -w;
    }
    if !w.is_finite() || w.length_squared() < 0.5 || w.dot(sp.ng) <= 0.0 {
        return None;
    }
    // On the viewer's side, so the surface doesn't go black at grazing angles.
    if w.dot(wo) < 0.0 {
        w = (w - wo * (w.dot(wo) - 1e-3)).normalize();
    }
    Some(w)
}
