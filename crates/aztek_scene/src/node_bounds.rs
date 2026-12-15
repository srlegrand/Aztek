
use aztek_geo::mesh::Bounds;
use glam::DVec3;

use crate::components;
use crate::graph::Graph;
use crate::mesh_nodes::MeshNode;
use crate::plug::NodeId;
use crate::transform::Transform;

/// Object-space bounds a crate outside the scene works out for its own shape type, such as a USD stage's proxy.
/// None when it has nothing to bound.
pub type ShapeBoundsFn = fn(&mut Graph, NodeId) -> Option<(DVec3, DVec3)>;

static SHAPE_BOUNDS: std::sync::RwLock<Vec<(String, ShapeBoundsFn)>> = std::sync::RwLock::new(Vec::new());

/// Lets a shape type (and the types made from it) say its own bounds. Registering a type again replaces its function.
pub fn register_shape_bounds(type_name: &str, f: ShapeBoundsFn) {
    let mut v = SHAPE_BOUNDS.write().unwrap_or_else(|e| e.into_inner());
    v.retain(|(t, _)| t != type_name);
    v.push((type_name.to_string(), f));
}

fn shape_bounds_fn(g: &Graph, id: NodeId) -> Option<ShapeBoundsFn> {
    let n = g.node(id)?;
    let v = SHAPE_BOUNDS.read().unwrap_or_else(|e| e.into_inner());
    v.iter().find(|(t, _)| n.ty().is_a(t)).map(|(_, f)| *f)
}

/// Object-space bounds of a node's own geometry: a mesh's points, or a point provider's components (a curve's points
/// and handles). A transform has its shapes' bounds. Invalid for nodes with none, such as groups and locators. Reads
/// evaluated values.
pub fn object_bounds(g: &mut Graph, id: NodeId) -> Bounds {
    let mut b = Bounds::default();
    if crate::dag::is_transform(g, id) {
        for sh in crate::dag::shapes(g, id, false) {
            let s = object_bounds(g, sh);
            if s.valid() {
                b.extend(s.min);
                b.extend(s.max);
            }
        }
        return b;
    }
    if let Some(f) = shape_bounds_fn(g, id) {
        if let Some((lo, hi)) = f(g, id) {
            if lo.is_finite() && hi.is_finite() && lo.cmple(hi).all() {
                b.extend(lo);
                b.extend(hi);
            }
        }
        return b;
    }
    let Some(n) = g.node(id) else { return b };
    // A plug-in's shape says its own bounds.
    if crate::scripted::is_plugin_shape(&n.ty().name) {
        use crate::transform::DagNode;
        let at = |a: usize| crate::plug::PlugRef::new(id, a as i32);
        let (lo, hi) = (g.value(&at(DagNode::BOUNDING_BOX_MIN)).map(|v| v.as_vec3()), g.value(&at(DagNode::BOUNDING_BOX_MAX)).map(|v| v.as_vec3()));
        if let (Ok(lo), Ok(hi)) = (lo, hi) {
            if lo.cmple(hi).all() && lo != hi {
                b.extend(lo);
                b.extend(hi);
            }
        }
        return b;
    }
    if let Some(points) = components::point_provider(n).and_then(|pp| pp.points) {
        for (_, p) in points(g, id) {
            b.extend(p);
        }
        return b;
    }
    // A hair description: its splines' points.
    if n.ty().is_a(crate::xjen::DESCRIPTION) {
        g.evaluate();
        if let Some(d) = crate::xjen::render_splines(g, id) {
            for p in d.splines.iter().flat_map(|s| s.points.iter()) {
                b.extend(*p);
            }
        }
        return b;
    }
    if n.ty().is_a("mesh") {
        if let Some(m) = n.data().mesh(MeshNode::OUT_MESH) {
            if m.num_points() > 0 {
                b = m.bounds();
            }
        }
    }
    b
}

/// The eight corners of `local` through `m`.
pub fn transformed(local: &Bounds, m: &glam::DMat4) -> Bounds {
    let mut out = Bounds::default();
    if !local.valid() {
        return out;
    }
    for c in 0..8 {
        let corner = DVec3::new(
            if c & 1 != 0 { local.max.x } else { local.min.x },
            if c & 2 != 0 { local.max.y } else { local.min.y },
            if c & 4 != 0 { local.max.z } else { local.min.z },
        );
        out.extend(m.transform_point3(corner));
    }
    out
}

/// object_bounds' eight corners through the node's world matrix.
pub fn world_bounds(g: &mut Graph, id: NodeId) -> Bounds {
    let local = object_bounds(g, id);
    if !local.valid() {
        return Bounds::default();
    }
    let w = g.node(id).unwrap().matrix(Transform::WORLD_MATRIX);
    transformed(&local, &w)
}
