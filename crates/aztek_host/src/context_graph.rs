//! The Context View's networks: the scene's own nodes shown one context at a time, each as a network that flows top
//! down. Nothing here is stored: a network is read off the dependency graph and the DAG, so a scene made the usual way
//! (menus, shelves, scripts) shows the same as one built in the view, and files are unchanged.
//!
//! Contexts: `scene` (objects), `geometry` (what makes one object's geometry), `simulation` (dynamics), `rig`
//! (skeletons, deformers, constraints, animation), `materials` (shading networks: textures, materials, shading groups
//! and the objects they are on), `lighting` (lights, stages, the renderer's settings), `compute`
//! (renders and caches, the jobs that run them and where they run), `ml` (models) and `realtime` (the played graph).

use aztek_scene::dag;
use aztek_scene::graph::Graph;
use aztek_scene::plug::{flags, NodeId, PlugRef, PlugType, PlugValue, NO_NODE};
use aztek_scene::transform::DagNode;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};

use crate::core::Core;

/// Key and label, in the order the view lists them.
pub const CONTEXTS: &[(&str, &str)] = &[
    ("scene", "Scene"),
    ("geometry", "Geometry"),
    ("simulation", "Simulation"),
    ("rig", "Rig & Animation"),
    ("materials", "Materials"),
    ("lighting", "Lighting"),
    ("compute", "Compute"),
    ("compositing", "Compositing"),
    ("ml", "Machine Learning"),
    ("realtime", "Real-Time"),
];

const SIM_TYPES: &[&str] = &["nBase", "dynBase", "nucleus", "rigidBody", "rigidSolver", "dynamicConstraint", "hairSystem", "particle", "pointEmitter", "field", "nComponent", "fluidShape", "spring"];
const RIG_TYPES: &[&str] = &["joint", "ikHandle", "ikEffector", "ikSolver", "geometryFilter", "animLayer", "pairBlend", "character", "motionPath", "expression", "blendWeighted", "dagPose", "HIKCharacterNode", "HIKSolverNode", "HIKRetargeterNode", "HIKState2SK", "HIKSK2State", "HIKEffector2State", "HIKState2Effector", "HIKControlSetNode", "HIKSkeletonGeneratorNode", "timeEditorClip", "timeEditorTracks"];
const RIG_CONSTRAINTS: &[&str] = &["pointConstraint", "orientConstraint", "parentConstraint", "aimConstraint", "scaleConstraint", "poleVectorConstraint", "geometryConstraint", "normalConstraint", "tangentConstraint", "pointOnPolyConstraint"];
const LIGHT_TYPES: &[&str] = &["light", "aiLightBlocker", "aiLightDecay", "aiGobo", "aiBarndoor", "aiAreaLight", "aiSkyDomeLight", "aiPhotometricLight", "aiMeshLight", "aiLightPortal", "mayaUsdProxyShape", "aiOptions"];
/// Bookkeeping nodes that hang off what a network shows and say nothing in it.
const QUIET_TYPES: &[&str] = &[
    "objectSet", "shadingEngine", "groupId", "groupParts", "displayLayer", "lightLinker", "time", "unitConversion", "materialInfo", "partition",
    // The lists every shading node is put on, and the colour management every image reads.
    "defaultShaderList", "defaultTextureList", "defaultRenderUtilityList", "colorManagementGlobals",
];
/// The rendering utilities that are part of a shading network whatever they are wired to. Other utilities (a
/// multiplyDivide, a remap) join a material's network when they are wired into it.
const SHADING_UTILITIES: &[&str] = &["place2dTexture", "place3dTexture", "bump2d", "bump3d", "samplerInfo", "projection", "aiNormalMap", "aiBump2d", "aiBump3d"];
/// The shading nodes every scene starts with that are shown even when nothing uses them, so Materials is never empty:
/// the default material and the shading group every new object is in.
const SHOWN_DEFAULTS: &[&str] = &["lambert1", "initialShadingGroup"];
/// A shading group on this many objects or more shows them as one node.
const FOLD_OBJECTS: usize = 3;
const OUTPUT_TYPES: &[&str] = &["azRenderOut", "azCacheOut", "azScriptOut", "azWaitOut", "azCopyOut", "azUsdOut", "azPlayblastOut", "cacheFile", "AlembicNode", "gpuCache", "aiAOV", "aiAOVDriver", "aiAOVFilter", "renderLayer"];
const COMPUTE_TYPES: &[&str] = &["azJob", "azDispatcher"];
const ML_TYPES: &[&str] = &["azModel", "azInfer", "azMLDeformer"];
/// The cameras every scene starts with: not listed as objects.
const START_CAMERAS: &[&str] = &["persp", "top", "front", "side"];

fn type_name(g: &Graph, id: NodeId) -> String {
    g.node(id).map(|n| n.ty().name.clone()).unwrap_or_default()
}

fn is_any(g: &Graph, id: NodeId, types: &[&str]) -> bool {
    g.node(id).is_some_and(|n| types.iter().any(|t| n.ty().is_a(t)))
}

fn is_anim_curve(g: &Graph, id: NodeId) -> bool {
    let t = type_name(g, id);
    t.starts_with("animCurve") || t.starts_with("animBlendNode")
}

/// What the Hypershade files a node type under: `shader/surface`, `texture/2d`, `utility/general`.
fn shading_class(g: &Graph, id: NodeId) -> Option<&'static str> {
    aztek_scene::utility_nodes::classification(&type_name(g, id))
}

/// A shading group: a set of objects or faces and the material they render with.
fn is_group(g: &Graph, id: NodeId) -> bool {
    type_name(g, id) == "shadingEngine"
}

/// A node of a shading network by what it is: a material, a texture, a shading group or a rendering utility. A
/// default one beyond `SHOWN_DEFAULTS` (the standard surface and particle cloud every scene has) is one only once
/// something uses it.
fn is_shading(g: &Graph, id: NodeId) -> bool {
    let Some(n) = g.node(id) else { return false };
    let t = n.ty().name.as_str();
    let class = shading_class(g, id).unwrap_or("");
    if !(t == "shadingEngine" || SHADING_UTILITIES.contains(&t) || class.starts_with("shader/") || class.starts_with("texture/")) {
        return false;
    }
    if aztek_scene::defaults::is_default_node(n.name()) && !SHOWN_DEFAULTS.contains(&n.name()) {
        return in_use(g, id);
    }
    true
}

/// A default shading node in use: a shading group with objects in it, or a node wired into something that is not
/// a default node nor bookkeeping, or into a shading group in use.
fn in_use(g: &Graph, id: NodeId) -> bool {
    let conns = g.connections();
    let group_used = |sg: NodeId| conns.iter().any(|(d, s)| d.node == sg && g.node(s.node).is_some_and(|n| n.ty().dag));
    if is_group(g, id) {
        return group_used(id);
    }
    conns.iter().any(|(d, s)| {
        s.node == id
            && d.node != id
            && match g.node(d.node) {
                Some(_) if is_group(g, d.node) => group_used(d.node),
                Some(n) => !aztek_scene::defaults::is_default_node(n.name()) && !is_any(g, d.node, QUIET_TYPES),
                None => false,
            }
    })
}

/// Whether a node belongs to a context by what it is. A node can belong to several: a skinCluster is part of its
/// object's geometry and of the rig.
pub fn member(g: &Graph, id: NodeId, context: &str) -> bool {
    match context {
        // The rig's constraints share a base type's name with the dynamics' own: they are told apart by name.
        "simulation" => is_any(g, id, SIM_TYPES) && !RIG_CONSTRAINTS.contains(&type_name(g, id).as_str()),
        "rig" => {
            let t = type_name(g, id);
            RIG_CONSTRAINTS.contains(&t.as_str()) || (!member(g, id, "simulation") && (is_any(g, id, RIG_TYPES) || is_anim_curve(g, id) || t == "skinCluster" || aztek_scene::deform::is_deformer(&t)))
        }
        "lighting" => is_any(g, id, LIGHT_TYPES) || aztek_scene::collections::is_collection(g, id) || shown_layer(g, id) || aztek_scene::render_setup::is_shown(g, id),
        "materials" => is_shading(g, id),
        // What is written (renders, caches) and what runs it (jobs, dispatchers) are one context.
        "compute" => is_any(g, id, OUTPUT_TYPES) || is_any(g, id, COMPUTE_TYPES),
        "compositing" => crate::comp::is_comp(&type_name(g, id)),
        "ml" => is_any(g, id, ML_TYPES),
        "realtime" => crate::rt_graph::is_rt(&type_name(g, id)),
        _ => false,
    }
}

/// A render layer as the Lighting context shows it: every layer but the default one, and the default one too once
/// there is another, so it can be made current again. A layer a render setup layer drives is not: the setup layer
/// stands for it, with its collections and overrides.
fn shown_layer(g: &Graph, id: NodeId) -> bool {
    use aztek_scene::render_layers as rl;
    rl::is_layer(g, id) && (rl::default_layer(g) != Some(id) || !rl::all(g).is_empty()) && !aztek_scene::render_setup::drives(g, id)
}

/// The context a node is most at home in, for a node drawn at the edge of another context's network.
pub fn home(g: &Graph, id: NodeId) -> &'static str {
    // A render layer is written by Compute's renders, and made and switched in Lighting: at home there.
    if aztek_scene::render_layers::is_layer(g, id) || aztek_scene::render_setup::is_shown(g, id) {
        return "lighting";
    }
    // An object is at home where its shape is: a light's transform in lighting, a cloth's in simulation.
    let shape = if dag::is_transform(g, id) { dag::shapes(g, id, false).into_iter().next() } else { None };
    for c in ["realtime", "ml", "compositing", "compute", "simulation", "lighting", "rig", "materials"] {
        if member(g, id, c) || shape.is_some_and(|s| member(g, s, c)) {
            return CONTEXTS.iter().find(|(k, _)| *k == c).map(|(k, _)| *k).unwrap_or("scene");
        }
    }
    if dag::is_shape(g, id) || dag::is_transform(g, id) {
        return "scene";
    }
    "geometry"
}

/// What a network draws as one node: a scene node, or several folded into one (a skeleton, a node's animation).
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
enum Item {
    Node(NodeId),
    /// The animation curves that drive this node.
    Anim(NodeId),
    /// The objects a shading group is on, when there are `FOLD_OBJECTS` or more: one node in Materials.
    Objects(NodeId),
    /// A render layer's override of one plug (its `adjustments` element), in Lighting.
    Override(NodeId, i32),
}

struct Net<'a> {
    g: &'a Graph,
    items: Vec<Item>,
    seen: HashSet<Item>,
    boundary: HashSet<Item>,
    wires: Vec<(Item, Item)>,
    /// Scene nodes folded into an item, by item: what selecting it selects.
    folded: HashMap<Item, Vec<NodeId>>,
    /// Nodes fed by the network that lead nowhere yet: cut out of an object's history by a rewire, say.
    loose: HashSet<Item>,
}

impl<'a> Net<'a> {
    fn new(g: &'a Graph) -> Self {
        Net { g, items: Vec::new(), seen: HashSet::new(), boundary: HashSet::new(), wires: Vec::new(), folded: HashMap::new(), loose: HashSet::new() }
    }

    fn add(&mut self, item: Item) {
        if self.seen.insert(item.clone()) {
            self.items.push(item);
        }
    }

    fn add_boundary(&mut self, item: Item) {
        if !self.seen.contains(&item) {
            self.boundary.insert(item.clone());
            self.add(item);
        }
    }

    fn wire(&mut self, a: Item, b: Item) {
        if a != b && !self.wires.contains(&(a.clone(), b.clone())) {
            self.wires.push((a, b));
        }
    }
}

/// A shape stands as its transform in every network but the object's own.
fn as_object(g: &Graph, id: NodeId) -> NodeId {
    if dag::is_shape(g, id) {
        let t = dag::transform_of(g, id);
        if t != NO_NODE {
            return t;
        }
    }
    id
}

/// The topmost joint above a joint: a skeleton shows as its root.
fn skeleton_root(g: &Graph, mut id: NodeId) -> NodeId {
    loop {
        let p = g.parent(id);
        if p == NO_NODE || !is_any(g, p, &["joint"]) {
            return id;
        }
        id = p;
    }
}

fn top_level_of(g: &Graph, mut id: NodeId, root: NodeId) -> Option<NodeId> {
    loop {
        let p = g.parent(id);
        if p == root {
            return Some(id);
        }
        if p == NO_NODE {
            return None;
        }
        id = p;
    }
}

/// The objects under `root` (the world when it is NO_NODE), wired where one drives another.
fn scene_net(g: &Graph, root: NodeId) -> Net<'_> {
    let mut net = Net::new(g);
    let level: Vec<NodeId> = if root == NO_NODE { g.roots().to_vec() } else { g.children(root).to_vec() };
    for &id in &level {
        if !dag::is_transform(g, id) {
            continue;
        }
        if root == NO_NODE && START_CAMERAS.contains(&g.node(id).map(|n| n.name()).unwrap_or("")) {
            continue;
        }
        net.add(Item::Node(id));
    }
    // What drives what: a connection from one object's hierarchy into another's, straight or through one node between
    // (a constraint under the driven object, a utility node).
    let conns = g.connections();
    let owner = |id: NodeId| -> Option<NodeId> {
        if !(dag::is_transform(g, id) || dag::is_shape(g, id)) {
            return None;
        }
        top_level_of(g, id, root)
    };
    let mut into: HashMap<NodeId, Vec<NodeId>> = HashMap::new();
    for (d, s) in &conns {
        into.entry(d.node).or_default().push(s.node);
    }
    for (d, s) in &conns {
        let Some(to) = owner(d.node) else { continue };
        let mut sources = vec![s.node];
        if owner(s.node).is_none() {
            sources = into.get(&s.node).cloned().unwrap_or_default();
        }
        for src in sources {
            if let Some(from) = owner(src) {
                if net.seen.contains(&Item::Node(from)) && net.seen.contains(&Item::Node(to)) {
                    net.wire(Item::Node(from), Item::Node(to));
                }
            }
        }
    }
    net
}

/// Every connection that carries a mesh, as (from, to).
fn mesh_wires(g: &Graph) -> Vec<(PlugRef, PlugRef)> {
    g.connections().into_iter().filter(|(d, s)| g.attr(s).ty == PlugType::Mesh && g.attr(d).ty == PlugType::Mesh).map(|(d, s)| (s, d)).collect()
}

/// Whether a mesh leaving this node ends up in a shape or an object, through any number of nodes.
fn reaches_a_shape(g: &Graph, meshes: &[(PlugRef, PlugRef)], from: NodeId) -> bool {
    let mut stack = vec![from];
    let mut seen: HashSet<NodeId> = HashSet::new();
    while let Some(id) = stack.pop() {
        if !seen.insert(id) {
            continue;
        }
        if dag::is_shape(g, id) || dag::is_transform(g, id) {
            return true;
        }
        stack.extend(meshes.iter().filter(|(s, _)| s.node == id).map(|(_, d)| d.node));
    }
    false
}

/// Whether a mesh leaving `from` flows into `to`, through any number of nodes.
fn mesh_reaches(meshes: &[(PlugRef, PlugRef)], from: NodeId, to: NodeId) -> bool {
    let mut stack = vec![from];
    let mut seen: HashSet<NodeId> = HashSet::new();
    while let Some(id) = stack.pop() {
        if id == to {
            return true;
        }
        if seen.insert(id) {
            stack.extend(meshes.iter().filter(|(s, _)| s.node == id).map(|(_, d)| d.node));
        }
    }
    false
}

/// The plug a node takes its mesh in by and the one it gives it out by, where it has them: an edit's
/// `inputPolymesh` and `output`, a mesh's `inMesh` and `outMesh`.
fn mesh_ports(g: &Graph, id: NodeId) -> (Option<PlugRef>, Option<PlugRef>) {
    let Some(n) = g.node(id) else { return (None, None) };
    let find = |names: &[&str]| {
        names.iter().find_map(|name| {
            let i = n.ty().attr_index(name)?;
            let a = &n.ty().attrs[i];
            (a.ty == PlugType::Mesh && !a.has(flags::ARRAY)).then(|| PlugRef::new(id, i as i32))
        })
    };
    (find(&["inputPolymesh", "inMesh"]), find(&["output", "outMesh"]))
}

/// The nodes of an object's own geometry network, the ones at its edge left out.
fn geometry_inside(g: &Graph, root: NodeId) -> HashSet<NodeId> {
    let net = geometry_net(g, root);
    net.items.iter().filter(|i| !net.boundary.contains(i)).filter_map(|i| if let Item::Node(n) = i { Some(*n) } else { None }).collect()
}

/// What makes an object's geometry: from its shapes back through every node that feeds them. Objects met on the way
/// (a joint a skinCluster reads, a curve a deformer follows) stand at the edge.
fn geometry_net(g: &Graph, root: NodeId) -> Net<'_> {
    let mut net = Net::new(g);
    let shapes: Vec<NodeId> = if dag::is_shape(g, root) { vec![root] } else { dag::shapes(g, root, false) };
    let own_transform = as_object(g, root);
    let conns = g.connections();
    let mut into: HashMap<NodeId, Vec<NodeId>> = HashMap::new();
    for (d, s) in &conns {
        let e = into.entry(d.node).or_default();
        if !e.contains(&s.node) {
            e.push(s.node);
        }
    }
    let mut stack: Vec<NodeId> = shapes.clone();
    let mut inside: HashSet<NodeId> = HashSet::new();
    let mut edge: HashSet<NodeId> = HashSet::new();
    while let Some(id) = stack.pop() {
        if !inside.insert(id) {
            continue;
        }
        for &src in into.get(&id).map(Vec::as_slice).unwrap_or(&[]) {
            if is_anim_curve(g, src) || type_name(g, src) == "time" {
                continue;
            }
            let dag_node = dag::is_transform(g, src) || dag::is_shape(g, src);
            let own_intermediate = dag::is_shape(g, src) && g.parent(src) == own_transform;
            // Sets and shading stay out: they hang off the geometry and don't make it.
            if is_any(g, src, QUIET_TYPES) || is_any(g, src, &["renderLayer"]) {
                continue;
            }
            if src == own_transform {
                continue;
            }
            if dag_node && !own_intermediate {
                edge.insert(src);
            } else {
                stack.push(src);
            }
        }
    }
    // Loose ends: nodes a mesh of this network flows into that lead to no shape. A rewire leaves them (the old branch
    // when a node is fed from somewhere else), and they stay in sight so they can be wired back or deleted.
    let meshes = mesh_wires(g);
    let mut loose: Vec<NodeId> = Vec::new();
    loop {
        let found: Vec<NodeId> = meshes
            .iter()
            .filter(|(s, d)| inside.contains(&s.node) && !inside.contains(&d.node))
            .map(|(_, d)| d.node)
            .filter(|&n| !dag::is_transform(g, n) && !dag::is_shape(g, n) && !is_any(g, n, QUIET_TYPES) && !reaches_a_shape(g, &meshes, n))
            .collect();
        if found.is_empty() {
            break;
        }
        for n in found {
            if inside.insert(n) {
                loose.push(n);
            }
        }
    }
    // Sources first, as they were made: the node ids rise with creation.
    let mut ordered: Vec<NodeId> = inside.iter().copied().collect();
    ordered.sort();
    for id in ordered {
        net.add(Item::Node(id));
    }
    for n in loose {
        net.loose.insert(Item::Node(n));
    }
    let mut edges: Vec<NodeId> = edge.into_iter().collect();
    edges.sort();
    for id in edges {
        let shown = if is_any(g, id, &["joint"]) { skeleton_root(g, id) } else { as_object(g, id) };
        net.add_boundary(Item::Node(shown));
        // A skeleton at the edge is its joints, as in the rig: any of them selected lights it.
        if is_any(g, shown, &["joint"]) {
            let joints: Vec<NodeId> = g.descendants(shown).into_iter().filter(|&d| is_any(g, d, &["joint", "ikEffector"])).collect();
            let folded = net.folded.entry(Item::Node(shown)).or_default();
            for j in joints {
                if !folded.contains(&j) {
                    folded.push(j);
                }
            }
        }
    }
    let shown_of = |id: NodeId| -> Option<Item> {
        if inside.contains(&id) {
            return Some(Item::Node(id));
        }
        let shown = if is_any(g, id, &["joint"]) { skeleton_root(g, id) } else { as_object(g, id) };
        Some(Item::Node(shown))
    };
    for (d, s) in &conns {
        if !inside.contains(&d.node) {
            continue;
        }
        if let (Some(a), Some(b)) = (shown_of(s.node), shown_of(d.node)) {
            if net.seen.contains(&a) && net.seen.contains(&b) {
                net.wire(a, b);
            }
        }
    }
    net
}

/// A context's own nodes across the scene, with what they connect to at the edge.
fn member_net<'a>(g: &'a Graph, context: &str) -> Net<'a> {
    let mut net = Net::new(g);
    let fold = |id: NodeId| -> Item {
        if context == "rig" && is_any(g, id, &["joint"]) {
            return Item::Node(skeleton_root(g, id));
        }
        // An effector sits in the chain it ends: part of that skeleton.
        if context == "rig" && is_any(g, id, &["ikEffector"]) {
            let p = g.parent(id);
            if p != NO_NODE && is_any(g, p, &["joint"]) {
                return Item::Node(skeleton_root(g, p));
            }
        }
        Item::Node(as_object(g, id))
    };
    let conns = g.connections();
    // The animation on a node shows as one node above it, whatever the number of curves.
    let mut driven_by: HashMap<NodeId, NodeId> = HashMap::new();
    if context == "rig" {
        let mut out: HashMap<NodeId, Vec<NodeId>> = HashMap::new();
        for (d, s) in &conns {
            out.entry(s.node).or_default().push(d.node);
        }
        for &id in &g.nodes() {
            if !is_anim_curve(g, id) {
                continue;
            }
            // Through blend nodes to what is driven in the end.
            let mut at = id;
            let mut hops = 0;
            while hops < 8 {
                let next = out.get(&at).and_then(|v| v.first()).copied();
                match next {
                    Some(n) if is_anim_curve(g, n) || is_any(g, n, &["pairBlend", "blendWeighted", "unitConversion"]) => at = n,
                    Some(n) => {
                        driven_by.insert(id, n);
                        break;
                    }
                    None => break,
                }
                hops += 1;
            }
        }
    }
    let item_of = |id: NodeId| -> Item {
        if context == "rig" && is_anim_curve(g, id) {
            return match driven_by.get(&id) {
                Some(&target) => match fold(target) {
                    Item::Node(n) => Item::Anim(n),
                    other => other,
                },
                None => Item::Node(id),
            };
        }
        fold(id)
    };
    for id in g.nodes() {
        if !member(g, id, context) {
            continue;
        }
        let item = item_of(id);
        net.add(item.clone());
        let folded = net.folded.entry(item.clone()).or_default();
        if item != Item::Node(id) && !folded.contains(&id) {
            folded.push(id);
        }
    }
    let members: HashSet<Item> = net.seen.clone();
    // A unit conversion between two nodes (a number driving an angle) is a node of no network: the wire is drawn from
    // what feeds it to what it feeds.
    let through: HashMap<NodeId, NodeId> = conns.iter().filter(|(d, _)| is_any(g, d.node, &["unitConversion"])).map(|(d, s)| (d.node, s.node)).collect();
    for (d, s) in &conns {
        let from = through.get(&s.node).copied().unwrap_or(s.node);
        let (ms, md) = (member(g, from, context), member(g, d.node, context));
        if !ms && !md {
            continue;
        }
        // What goes into a render layer is what it holds and what it overrides: drawn from the layer by layer_net, and
        // the default layer's own are the values outside the current layer, not a part of the network.
        if context == "lighting" && aztek_scene::render_layers::is_layer(g, d.node) {
            continue;
        }
        // The render setup's own links (lists, selectors, the layers they drive) are drawn by setup_net, as the setup
        // reads: a layer over its collections, a collection over what it holds.
        if context == "lighting" && (is_any(g, from, aztek_scene::render_setup::TYPES) || is_any(g, d.node, aztek_scene::render_setup::TYPES)) {
            continue;
        }
        if (!ms && is_any(g, from, QUIET_TYPES)) || (!md && is_any(g, d.node, QUIET_TYPES)) {
            continue;
        }
        let (a, b) = (item_of(from), item_of(d.node));
        for (item, is_member) in [(&a, ms), (&b, md)] {
            if !is_member && !members.contains(item) {
                net.add_boundary(item.clone());
            }
        }
        net.wire(a, b);
    }
    // A deformer reads an object and gives it back deformed: drawn once, deformer to object.
    let back: Vec<(Item, Item)> = net.wires.iter().filter(|(a, b)| net.boundary.contains(a) && net.wires.contains(&(b.clone(), a.clone()))).cloned().collect();
    net.wires.retain(|w| !back.contains(w));
    if context == "materials" {
        // An object is in the shading groups it renders with: drawn under them, so the network flows from textures
        // to materials to groups to what they are on.
        for w in net.wires.iter_mut() {
            if let (Item::Node(a), Item::Node(b)) = w.clone() {
                if dag::is_transform(g, a) && is_group(g, b) {
                    *w = (Item::Node(b), Item::Node(a));
                }
            }
        }
        // A group on many objects shows them as one node under it, so a scene of many objects stays a network of
        // materials: an object stays a node of its own while a group with fewer holds it too.
        let groups: Vec<NodeId> = net.items.iter().filter_map(|i| match i {
            Item::Node(n) if is_group(g, *n) => Some(*n),
            _ => None,
        }).collect();
        let mut folded_away: Vec<Item> = Vec::new();
        for sg in groups {
            let objects: Vec<NodeId> = net.wires.iter().filter_map(|(a, b)| match (a, b) {
                (Item::Node(a), Item::Node(o)) if *a == sg && net.boundary.contains(b) && dag::is_transform(g, *o) => Some(*o),
                _ => None,
            }).collect();
            if objects.len() < FOLD_OBJECTS {
                continue;
            }
            net.wires.retain(|(a, b)| !(*a == Item::Node(sg) && matches!(b, Item::Node(o) if objects.contains(o))));
            folded_away.extend(objects.iter().map(|&o| Item::Node(o)));
            let item = Item::Objects(sg);
            net.add_boundary(item.clone());
            net.folded.insert(item.clone(), objects);
            net.wire(Item::Node(sg), item);
        }
        for o in folded_away {
            if !net.wires.iter().any(|(a, b)| *a == o || *b == o) {
                net.items.retain(|i| *i != o);
                net.boundary.remove(&o);
                net.seen.remove(&o);
            }
        }
        // A utility wired into a shading network (a multiplyDivide on a texture's colour) is part of it, not at its edge.
        let joined: Vec<Item> = net
            .boundary
            .iter()
            .filter(|i| matches!(i, Item::Node(n) if !dag::is_transform(g, *n) && !dag::is_shape(g, *n) && shading_class(g, *n).is_some_and(|c| c.starts_with("utility/"))))
            .cloned()
            .collect();
        for j in joined {
            net.boundary.remove(&j);
        }
    }
    // An animation node drives the node it is named for, shown or not.
    let anims: Vec<Item> = net.items.iter().filter(|i| matches!(i, Item::Anim(_))).cloned().collect();
    for a in anims {
        if let Item::Anim(target) = a {
            let t = Item::Node(target);
            if !net.seen.contains(&t) {
                net.add_boundary(t.clone());
            }
            net.wire(Item::Anim(target), t);
        }
    }
    // A render or a playblast names its camera instead of taking a connection from it: drawn as a wire all the same,
    // so it shows what it looks through as a cache shows what it writes.
    if context == "compute" {
        let renders: Vec<NodeId> = net.items.iter().filter_map(|i| match i {
            Item::Node(id) if [crate::pipeline::RENDER_OUT, crate::pipeline::PLAYBLAST_OUT].contains(&type_name(g, *id).as_str()) => Some(*id),
            _ => None,
        }).collect();
        for r in renders {
            // A render by a stage's settings shows the stage it renders, as a camera is shown.
            if let Some(settings) = crate::stage_render_out::named(g, r) {
                if let Some(proxy) = aztek_usd::stages::proxy_named(g, crate::stage_render_out::proxy_of(&settings)) {
                    let stage = as_object(g, proxy);
                    net.add_boundary(Item::Node(stage));
                    net.wire(Item::Node(stage), Item::Node(r));
                }
            }
            let name = crate::pipeline::string(g, r, "camera");
            if name.is_empty() {
                continue;
            }
            let Some(cam) = g.find(&name).ok().flatten().map(|c| as_object(g, c)) else { continue };
            if dag::shape_of_type(g, cam, "camera").is_none() {
                continue;
            }
            net.add_boundary(Item::Node(cam));
            net.wire(Item::Node(cam), Item::Node(r));
        }
    }
    // A constraint names what it holds and what it holds them to instead of taking connections from them: drawn as
    // wires all the same, so a pin shows the two bodies it joins.
    if context == "simulation" {
        let constraints: Vec<NodeId> = net.items.iter().filter_map(|i| match i {
            Item::Node(id) if type_name(g, *id) == aztek_scene::dynamics::CONSTRAINT => Some(*id),
            _ => None,
        }).collect();
        for c in constraints {
            for attr in ["members", "targets"] {
                for word in crate::pipeline::string(g, c, attr).split_whitespace() {
                    let object = word.split('.').next().unwrap_or(word);
                    let Some(held) = g.find(object).ok().flatten().map(|n| as_object(g, n)) else { continue };
                    if held == c {
                        continue;
                    }
                    net.add_boundary(Item::Node(held));
                    net.wire(Item::Node(held), Item::Node(c));
                }
            }
        }
    }
    // A rigid body names its object. An active one drives it and is wired to it by that; a passive one only reads
    // where it is, with no connection: drawn as the object feeding the body, as a mesh feeds its collider.
    if context == "simulation" {
        let rigid: Vec<NodeId> = net.items.iter().filter_map(|i| match i {
            Item::Node(id) if type_name(g, *id) == aztek_scene::dynamics::RIGID => Some(*id),
            _ => None,
        }).collect();
        for r in rigid {
            let Some(object) = g.find(&crate::pipeline::string(g, r, "object")).ok().flatten().map(|n| as_object(g, n)) else { continue };
            let (o, body) = (Item::Node(object), Item::Node(r));
            if object == r || net.wires.contains(&(body.clone(), o.clone())) || net.wires.contains(&(o.clone(), body.clone())) {
                continue;
            }
            net.add_boundary(o.clone());
            net.wire(o, body);
        }
    }
    // A mesh the dynamics do nothing with yet has no place in the network, so there would be nothing to drag a field,
    // particles or a solver to. Selected in the scene, it stands at the edge.
    if context == "simulation" {
        for &id in g.selection().iter() {
            let object = as_object(g, id);
            if dag::is_transform(g, object) && dag::shape_of_type(g, object, "mesh").is_some() {
                net.add_boundary(Item::Node(object));
            }
        }
    }
    // Every light feeds the renderer's settings, and every output reads them: drawn so the flow shows.
    if context == "lighting" {
        let settings: Vec<Item> = net.items.iter().filter(|i| matches!(i, Item::Node(id) if is_any(g, *id, &["aiOptions"]))).cloned().collect();
        let lights: Vec<Item> = net.items.iter().filter(|i| matches!(i, Item::Node(id) if !is_any(g, *id, &["aiOptions"]) && !is_filter(g, *id) && !aztek_scene::collections::is_collection(g, *id) && !aztek_scene::render_layers::is_layer(g, *id) && !aztek_scene::render_setup::is_shown(g, *id) && !net.boundary.contains(i))).cloned().collect();
        for s in &settings {
            for l in &lights {
                net.wire(l.clone(), s.clone());
            }
        }
        // Light linking: a light that lights only some of the objects is wired to each of them, which stand at the
        // edge. A light that lights them all has no such wires, or every light would be wired to everything; nor
        // has one that lights more than LINKS_SHOWN, whose line says how many, or the row would run off the view.
        // A collection is wired to what it holds (objects at the edge, lights in the network), up to LINKS_SHOWN,
        // and a light linked to a collection is wired to it instead of to each object it holds.
        let collections = aztek_scene::collections::all(g);
        for &c in &collections {
            let held: Vec<NodeId> = aztek_scene::collections::members(g, c).into_iter().filter(|&m| dag::is_transform(g, m)).collect();
            if held.len() > LINKS_SHOWN {
                continue;
            }
            for m in held {
                let item = Item::Node(m);
                if !net.items.contains(&item) {
                    net.add_boundary(item.clone());
                }
                net.wire(Item::Node(c), item);
            }
        }
        let objects = lit_objects(g);
        let links = aztek_scene::light_cmds::pairs(g, aztek_scene::light_cmds::LinkKind::Link);
        // A collection of lights linked to something is wired to it: a collection, or an object at the edge.
        for &(end, o) in &links {
            if !collections.contains(&end) {
                continue;
            }
            if collections.contains(&o) {
                net.wire(Item::Node(end), Item::Node(o));
            } else if dag::is_transform(g, o) {
                net.add_boundary(Item::Node(o));
                net.wire(Item::Node(end), Item::Node(o));
            }
        }
        let table = aztek_scene::light_cmds::LinkTable::read(g);
        for l in &lights {
            let Item::Node(tr) = l else { continue };
            let Some(shape) = aztek_scene::lights::shape_of(g, *tr) else { continue };
            let mut covered: Vec<NodeId> = Vec::new();
            for &(end, o) in &links {
                if (end == *tr || end == shape) && collections.contains(&o) {
                    net.wire(l.clone(), Item::Node(o));
                    covered.extend(aztek_scene::collections::members(g, o));
                }
            }
            if objects.is_empty() {
                continue;
            }
            let lit = lights_what(g, &table, shape, &objects);
            if lit.len() == objects.len() {
                continue;
            }
            let direct: Vec<NodeId> = lit.into_iter().filter(|o| !covered.contains(o)).collect();
            if direct.len() > LINKS_SHOWN {
                continue;
            }
            for o in direct {
                net.add_boundary(Item::Node(o));
                net.wire(l.clone(), Item::Node(o));
            }
        }
        // An object selected in the scene stands at the edge too, so a light can be dragged to it to light it.
        for &id in g.selection().iter() {
            let object = as_object(g, id);
            if objects.contains(&object) {
                net.add_boundary(Item::Node(object));
            }
        }
        layer_net(g, &mut net);
        setup_net(g, &mut net);
    }
    net
}

/// The render setup in Lighting: each setup layer wired to its collections in their order, a collection to the
/// collections and overrides under it and to what it picks (objects at the edge, up to LINKS_SHOWN), an override of
/// one named node to that node. A collection's selector is a part of it: a click selects both.
fn setup_net(g: &Graph, net: &mut Net) {
    use aztek_scene::render_setup as rs;
    let mut done: HashSet<NodeId> = HashSet::new();
    let mut stack: Vec<(NodeId, usize)> = rs::layers(g).into_iter().filter(|l| net.seen.contains(&Item::Node(*l))).map(|l| (l, 0)).collect();
    while let Some((parent, depth)) = stack.pop() {
        if !done.insert(parent) || depth > 64 {
            continue;
        }
        if let Some(s) = rs::selector(g, parent) {
            let folded = net.folded.entry(Item::Node(parent)).or_default();
            if !folded.contains(&s) {
                folded.push(s);
            }
        }
        if rs::is_collection(g, parent) {
            let mut held: Vec<NodeId> = Vec::new();
            for p in rs::picks(g, parent) {
                let o = as_object(g, p);
                if !held.contains(&o) {
                    held.push(o);
                }
            }
            if held.len() <= LINKS_SHOWN {
                for o in held {
                    let item = Item::Node(o);
                    if !net.seen.contains(&item) {
                        net.add_boundary(item.clone());
                    }
                    net.wire(Item::Node(parent), item);
                }
            }
        }
        if is_any(g, parent, &[rs::ABS_UNIQUE_OVERRIDE, rs::REL_UNIQUE_OVERRIDE]) {
            if let (_, Some(target), _) = rs::override_parts(g, parent) {
                if let Ok(Some(t)) = g.find(&target) {
                    let item = Item::Node(as_object(g, t));
                    if !net.seen.contains(&item) {
                        net.add_boundary(item.clone());
                    }
                    net.wire(Item::Node(parent), item);
                }
            }
        }
        for child in rs::children(g, parent).into_iter().rev() {
            if !rs::is_shown(g, child) {
                continue;
            }
            net.add(Item::Node(child));
            net.wire(Item::Node(parent), Item::Node(child));
            stack.push((child, depth + 1));
        }
    }
}

/// A render setup node's line. A layer: whether it is current, how many collections, what its render layer holds and
/// how many values it overrides. A collection: what it picks by and how many it picks. An override: what it sets to
/// what. Each says `off` first when it or a list above it is off.
fn setup_line(g: &Graph, id: NodeId) -> String {
    use aztek_scene::render_setup as rs;
    let mut parts: Vec<String> = Vec::new();
    if !rs::on(g, id) {
        parts.push("off".into());
    } else if !rs::enabled(g, id) {
        parts.push("off above".into());
    }
    let plural = |n: usize, one: &str| format!("{n} {one}{}", if n == 1 { "" } else { "s" });
    match type_name(g, id).as_str() {
        rs::LAYER => {
            let Some(legacy) = rs::legacy_layer(g, id) else {
                parts.push("drives no render layer".into());
                return parts.join(", ");
            };
            if aztek_scene::render_layers::current(g) == Some(legacy) {
                parts.insert(0, "current".into());
            }
            let collections = rs::children(g, id).into_iter().filter(|&c| rs::is_collection(g, c)).count();
            parts.push(plural(collections, "collection"));
            let n = layer_objects(g, legacy).len();
            parts.push(if n == 0 { "holds nothing".into() } else { format!("holds {n}") });
            let o = aztek_scene::render_layers::adjustments(g, legacy).len();
            if o > 0 {
                parts.push(plural(o, "override"));
            }
        }
        t if rs::COLLECTIONS.contains(&t) => {
            match rs::selector(g, id) {
                Some(s) => parts.extend(rs::selector_words(g, s)),
                None => parts.push("no selector".into()),
            }
            // Counted as objects, as they are wired: a shape picked with its transform is one.
            let mut objects: Vec<NodeId> = rs::picks(g, id).into_iter().map(|p| as_object(g, p)).collect();
            objects.sort();
            objects.dedup();
            let n = objects.len();
            parts.push(if n == 0 { "picks nothing".into() } else { format!("picks {n}") });
        }
        _ => {
            let (attr, target, value) = rs::override_parts(g, id);
            let what = match (&target, attr.is_empty()) {
                (_, true) => "no attribute".to_string(),
                (Some(t), false) => format!("{t}.{attr}"),
                (None, false) => attr,
            };
            match rs::relative_parts(g, id) {
                // A relative override: what it scales by and adds, as `× 2 + 0.5`.
                Some((m, o)) => {
                    let m = m.map(|v| layer_value(&v)).unwrap_or_else(|| "no multiply".into());
                    let o = o.map(|v| layer_value(&v)).unwrap_or_else(|| "no offset".into());
                    parts.push(format!("{what} \u{d7} {m} + {o}"));
                }
                None => {
                    let value = value.map(|v| layer_value(&v)).unwrap_or_else(|| "no value".into());
                    parts.push(format!("{what} = {value}"));
                }
            }
        }
    }
    parts.join(", ")
}

/// What a render setup node offers: a layer is made current from its button and selects what it holds; a collection
/// selects what it picks; an override of one node selects it.
fn setup_actions(g: &Graph, id: NodeId) -> Vec<Value> {
    use aztek_scene::render_setup as rs;
    let one = |label: &str, mel: String| json!([label, mel]);
    let quoted = |ids: Vec<NodeId>| ids.into_iter().map(|n| format!("\"{}\"", g.path(n))).collect::<Vec<_>>().join(" ");
    let mut out = Vec::new();
    match type_name(g, id).as_str() {
        rs::LAYER => {
            let Some(legacy) = rs::legacy_layer(g, id) else { return out };
            let path = g.path(legacy);
            if aztek_scene::render_layers::current(g) != Some(legacy) {
                out.push(one("Make Current", format!("editRenderLayerGlobals -currentRenderLayer {path}")));
            }
            if !aztek_scene::render_layers::members(g, legacy).is_empty() {
                out.push(one("Select Members", format!("select -r `editRenderLayerMembers -q -fn {path}`")));
            }
        }
        t if rs::COLLECTIONS.contains(&t) => {
            let picked = rs::picks(g, id);
            if !picked.is_empty() {
                out.push(one("Select What It Picks", format!("select -r -ne {}", quoted(picked))));
            }
        }
        _ => {
            if let (_, Some(target), _) = rs::override_parts(g, id) {
                if let Ok(Some(t)) = g.find(&target) {
                    out.push(one(&format!("Select {}", g.node(t).map(|n| n.name()).unwrap_or("")), format!("select -r -ne {}", quoted(vec![t]))));
                }
            }
        }
    }
    out
}

/// Render layers in Lighting: a layer is wired to the objects it holds (lights in the network, the rest at the edge),
/// up to LINKS_SHOWN, and to each of its overrides, a node of its own wired on to what it overrides. A layer that holds
/// everything (the default one, a global one) has no wires to members, or it would be wired to everything.
fn layer_net(g: &Graph, net: &mut Net) {
    use aztek_scene::render_layers as rl;
    let layers: Vec<NodeId> = net.items.iter().filter_map(|i| match i {
        Item::Node(id) if rl::is_layer(g, *id) => Some(*id),
        _ => None,
    }).collect();
    for layer in layers {
        if !layer_holds_all(g, layer) {
            let held = layer_objects(g, layer);
            if held.len() <= LINKS_SHOWN {
                for m in held {
                    let item = Item::Node(m);
                    if !net.seen.contains(&item) {
                        net.add_boundary(item.clone());
                    }
                    net.wire(Item::Node(layer), item);
                }
            }
        }
        // The default layer's adjustments are no overrides: they keep the values outside the current layer.
        if rl::default_layer(g) == Some(layer) {
            continue;
        }
        for a in rl::adjustments(g, layer) {
            let o = Item::Override(layer, a.element);
            net.add(o.clone());
            net.wire(Item::Node(layer), o.clone());
            let target = Item::Node(as_object(g, a.plug.node));
            if !net.seen.contains(&target) {
                net.add_boundary(target.clone());
            }
            net.wire(o, target);
        }
    }
}

/// The objects a layer holds: a shape put in it counts as its transform, once.
fn layer_objects(g: &Graph, layer: NodeId) -> Vec<NodeId> {
    let mut out: Vec<NodeId> = Vec::new();
    for m in aztek_scene::render_layers::members(g, layer) {
        let o = as_object(g, m);
        if !out.contains(&o) {
            out.push(o);
        }
    }
    out
}

fn layer_holds_all(g: &Graph, layer: NodeId) -> bool {
    use aztek_scene::render_layers as rl;
    rl::default_layer(g) == Some(layer) || g.node(layer).and_then(|n| n.ty().attr_index("global").map(|i| n.bool(i))).unwrap_or(false)
}

/// A value a layer keeps, as its text (`f 0.5`, `v 1 0 0`, `b 1`), the way the Channel Box shows it.
fn layer_value(text: &str) -> String {
    match aztek_scene::render_layers::decode(text) {
        Some(aztek_scene::plug::PlugValue::Float(f)) => crate::mel::fmt_float(f),
        Some(aztek_scene::plug::PlugValue::Int(i)) => i.to_string(),
        Some(aztek_scene::plug::PlugValue::Bool(b)) => if b { "on".into() } else { "off".into() },
        Some(aztek_scene::plug::PlugValue::Vec3(v)) => format!("{} {} {}", crate::mel::fmt_float(v.x), crate::mel::fmt_float(v.y), crate::mel::fmt_float(v.z)),
        Some(aztek_scene::plug::PlugValue::String(s)) => format!("\"{s}\""),
        _ => text.to_string(),
    }
}

/// An override's value in its layer and outside any layer, as text. The scene's plugs hold the current layer's values,
/// and while a layer other than the default is current, the default layer keeps those outside.
pub fn override_values(g: &Graph, layer: NodeId, element: i32) -> Option<(String, String)> {
    use aztek_scene::render_layers as rl;
    let a = rl::adjustments(g, layer).into_iter().find(|a| a.element == element)?;
    let live = g.peek(&a.plug).as_ref().and_then(rl::encode).unwrap_or_default();
    let current = rl::current(g);
    let def = rl::default_layer(g);
    let here = if current == Some(layer) { live.clone() } else { a.value.clone() };
    let outside = match def {
        Some(d) if current != Some(d) => rl::adjustments(g, d).into_iter().find(|x| x.plug == a.plug).map(|x| x.value).unwrap_or(live),
        _ => live,
    };
    Some((layer_value(&here), layer_value(&outside)))
}

/// A render layer's line: whether it is current, what it holds, how many overrides it has.
fn layer_line(g: &Graph, layer: NodeId) -> String {
    use aztek_scene::render_layers as rl;
    let mut parts = Vec::new();
    if rl::current(g) == Some(layer) {
        parts.push("current".to_string());
    }
    if layer_holds_all(g, layer) {
        parts.push("holds all".to_string());
    } else {
        let n = layer_objects(g, layer).len();
        parts.push(if n == 0 { "holds nothing yet".to_string() } else { format!("holds {n}") });
    }
    let o = if rl::default_layer(g) == Some(layer) { 0 } else { rl::adjustments(g, layer).len() };
    if o > 0 {
        parts.push(format!("{o} override{}", if o == 1 { "" } else { "s" }));
    }
    parts.join(", ")
}

/// What an override's menu offers: take it off, select what it overrides.
fn override_actions(g: &Graph, layer: NodeId, element: i32) -> Vec<Value> {
    let Some(a) = aztek_scene::render_layers::adjustments(g, layer).into_iter().find(|a| a.element == element) else { return Vec::new() };
    let plug = g.plug_name(&a.plug);
    let node = g.path(a.plug.node);
    vec![
        json!(["Remove Override", format!("editRenderLayerAdjustment -remove -layer {} {plug}", g.path(layer))]),
        json!([format!("Select {node}"), format!("select -r {node}")]),
    ]
}

/// Whether a node is a light filter, or the transform over a light blocker.
fn is_filter(g: &Graph, id: NodeId) -> bool {
    let shape = if dag::is_transform(g, id) { dag::shapes(g, id, false).into_iter().next().unwrap_or(id) } else { id };
    is_any(g, shape, FILTER_TYPES)
}

const FILTER_TYPES: &[&str] = &["aiLightBlocker", "aiLightDecay", "aiGobo", "aiBarndoor"];

/// What a light filter does, in a few words: "box, density 1", "fades in 1 to 2, out 8 to 10".
fn filter_line(g: &Graph, shape: NodeId) -> String {
    let f = |a: &str| g.node(shape).and_then(|n| n.ty().attr_index(a).and_then(|i| n.value(i).scalar())).unwrap_or(0.0);
    let n = crate::mel::fmt_float;
    if is_any(g, shape, &["aiLightDecay"]) {
        let mut parts = Vec::new();
        if f("useNearAtten") != 0.0 {
            parts.push(format!("in {} to {}", n(f("nearStart")), n(f("nearEnd"))));
        }
        if f("useFarAtten") != 0.0 {
            parts.push(format!("out {} to {}", n(f("farStart")), n(f("farEnd"))));
        }
        return if parts.is_empty() { "fades nothing".into() } else { format!("fades {}", parts.join(", ")) };
    }
    let lights: Vec<NodeId> = g.destinations(&aztek_scene::plug::PlugRef::new(shape, g.node(shape).and_then(|n| n.ty().attr_index("message")).unwrap_or(0) as i32)).iter().map(|p| p.node).collect();
    let on_spot_only = |mut line: String| {
        if lights.is_empty() {
            line.push_str(", on no light");
        } else if !lights.iter().any(|&l| is_any(g, l, &["spotLight"])) {
            line.push_str(", on no spot light");
        }
        line
    };
    if is_any(g, shape, &["aiGobo"]) {
        // The slide: what feeds it, or its colour.
        let slide = g
            .node(shape)
            .and_then(|nd| nd.ty().attr_index("slidemap"))
            .and_then(|i| g.source(&aztek_scene::plug::PlugRef::new(shape, i as i32)))
            .and_then(|src| g.node(src.node).map(|nd| nd.name().to_string()))
            .unwrap_or_else(|| "a colour".into());
        let mut line = format!("slide {slide}");
        if f("density") != 0.0 {
            line.push_str(&format!(", density {}", n(f("density"))));
        }
        if f("rotate") != 0.0 {
            line.push_str(&format!(", turned {}", n(f("rotate"))));
        }
        return on_spot_only(line);
    }
    if is_any(g, shape, &["aiBarndoor"]) {
        // The flaps that are in: top and left from 0, right and bottom from 1.
        let mut flaps = Vec::new();
        for (side, a, b, open) in [("top", "barndoorTopLeft", "barndoorTopRight", 0.0), ("right", "barndoorRightTop", "barndoorRightBottom", 1.0), ("bottom", "barndoorBottomLeft", "barndoorBottomRight", 1.0), ("left", "barndoorLeftTop", "barndoorLeftBottom", 0.0)] {
            let (x, y) = (f(a), f(b));
            if x != open || y != open {
                flaps.push(if x == y { format!("{side} {}", n(x)) } else { format!("{side} {} to {}", n(x), n(y)) });
            }
        }
        let line = if flaps.is_empty() { "flaps open".to_string() } else { format!("flaps {}", flaps.join(", ")) };
        return on_spot_only(line);
    }
    let kind = ["box", "sphere", "plane", "cylinder"].get(f("geometryType") as usize).copied().unwrap_or("box");
    let mut line = format!("{kind}, density {}", n(f("density")));
    if lights.is_empty() {
        line.push_str(", on no light");
    }
    line
}

/// What a wire from a light filter to a light means: Filter it, or Stop Filtering it where the filter is on it already.
fn filter_options(g: &Graph, filter: NodeId, light: NodeId, out: &mut Vec<(String, String)>) {
    if !is_filter(g, filter) {
        return;
    }
    let shape = if dag::is_transform(g, filter) { dag::shapes(g, filter, false).into_iter().next().unwrap_or(filter) } else { filter };
    let Some(lshape) = aztek_scene::lights::shape_of(g, light).or_else(|| g.node(light).is_some_and(|n| n.ty().is_a("light")).then_some(light)) else { return };
    let (fname, lname, label) = (g.path(shape), g.path(lshape), g.node(light).map(|n| n.name().to_string()).unwrap_or_default());
    let Some(array) = g.node(lshape).and_then(|n| n.ty().attr_index("aiFilters")).map(|i| aztek_scene::plug::PlugRef::new(lshape, i as i32)) else { return };
    let on: Vec<i32> = g.elements(&array).iter().filter(|e| g.source(e).is_some_and(|s| s.node == shape)).map(|e| e.element).collect();
    if on.is_empty() {
        out.push((format!("Filter {label}"), format!("connectAttr -na {fname}.message {lname}.aiFilters")));
    } else {
        let lines: Vec<String> = on.iter().map(|i| format!("disconnectAttr {fname}.message {lname}.aiFilters[{i}]")).collect();
        out.push((format!("Stop Filtering {label}"), lines.join("; ")));
    }
}

/// The light shape a name means for its filters: the node itself when it has `aiFilters`, else the first shape under
/// it that has.
fn filtered_light(g: &Graph, id: NodeId) -> Option<NodeId> {
    let has = |n: NodeId| g.node(n).is_some_and(|nd| nd.ty().attr_index("aiFilters").is_some());
    if has(id) {
        return Some(id);
    }
    if dag::is_transform(g, id) {
        return dag::shapes(g, id, false).into_iter().find(|&s| has(s));
    }
    None
}

/// A light's filters for its Attribute Editor: the filters on it in the order of its `aiFilters`, each with what it
/// does and the MEL that selects it or takes it off this light; the MEL that makes a new filter of each kind already
/// on this light; and the filters elsewhere in the scene that could go on it. The gobo and the barn doors act on spot
/// lights only, so they are offered to spot lights only. Null when the name is no light that takes filters.
pub fn light_filters(core: &Core, arg: &str) -> Value {
    light_filters_of(&core.s.graph, arg)
}

pub fn light_filters_of(g: &Graph, arg: &str) -> Value {
    let Some(id) = g.find(arg.trim()).ok().flatten() else { return Value::Null };
    let Some(light) = filtered_light(g, id) else { return Value::Null };
    let Some(array) = g.node(light).and_then(|n| n.ty().attr_index("aiFilters")).map(|i| PlugRef::new(light, i as i32)) else { return Value::Null };
    let lname = g.path(light);
    let spot = is_any(g, light, &["spotLight"]);
    let kind = |shape: NodeId| match type_name(g, shape).as_str() {
        "aiLightBlocker" => "Blocker",
        "aiLightDecay" => "Decay",
        "aiGobo" => "Gobo",
        "aiBarndoor" => "Barn Doors",
        _ => "Filter",
    };
    // What the user sees and selects: the blocker's transform, the other filters themselves.
    let shown = |shape: NodeId| if is_any(g, shape, &["aiLightBlocker"]) { Some(g.parent(shape)).filter(|&p| p != NO_NODE).unwrap_or(shape) } else { shape };
    let mut on: Vec<(NodeId, Vec<i32>)> = Vec::new();
    for e in g.elements(&array) {
        let Some(src) = g.source(&e) else { continue };
        if !is_any(g, src.node, FILTER_TYPES) {
            continue;
        }
        match on.iter_mut().find(|(n, _)| *n == src.node) {
            Some((_, idx)) => idx.push(e.element),
            None => on.push((src.node, vec![e.element])),
        }
    }
    let filters: Vec<Value> = on
        .iter()
        .map(|(shape, idx)| {
            let (fname, sel) = (g.path(*shape), g.path(shown(*shape)));
            let remove: Vec<String> = idx.iter().map(|i| format!("disconnectAttr {fname}.message {lname}.aiFilters[{i}]")).collect();
            json!({
                "name": g.node(shown(*shape)).map(|n| n.name().to_string()).unwrap_or_default(),
                "node": fname,
                "type": type_name(g, *shape),
                "kind": kind(*shape),
                "line": filter_line(g, *shape),
                "select": format!("select -r {sel}"),
                "remove": remove.join("; "),
            })
        })
        .collect();
    let connect = format!("connectAttr -na ($f + \".message\") {lname}.aiFilters");
    let mut add = vec![
        json!({"label": "New Blocker", "type": "aiLightBlocker", "mel": format!("{{string $f = `createNode -ss aiLightBlocker`; setAttr ($f + \".density\") 1; {connect};}}")}),
        json!({"label": "New Decay", "type": "aiLightDecay", "mel": format!("{{string $f = `createNode -ss aiLightDecay`; setAttr ($f + \".useFarAtten\") 1; setAttr ($f + \".farStart\") 5; setAttr ($f + \".farEnd\") 10; {connect};}}")}),
    ];
    if spot {
        add.push(json!({"label": "New Gobo", "type": "aiGobo", "mel": format!("{{string $f = `createNode -ss aiGobo`; string $c = `shadingNode -asTexture -ss checker`; string $p = `shadingNode -asUtility -ss place2dTexture`; connectAttr ($p + \".outUV\") ($c + \".uvCoord\"); connectAttr ($c + \".outColor\") ($f + \".slidemap\"); {connect};}}")}));
        add.push(json!({"label": "New Barn Doors", "type": "aiBarndoor", "mel": format!("{{string $f = `createNode -ss aiBarndoor`; setAttr ($f + \".barndoorTopLeft\") 0.2; setAttr ($f + \".barndoorTopRight\") 0.2; setAttr ($f + \".barndoorBottomLeft\") 0.8; setAttr ($f + \".barndoorBottomRight\") 0.8; {connect};}}")}));
    }
    let mut others: Vec<Value> = Vec::new();
    for n in g.nodes() {
        if !is_any(g, n, FILTER_TYPES) || on.iter().any(|(s, _)| *s == n) {
            continue;
        }
        if !spot && is_any(g, n, &["aiGobo", "aiBarndoor"]) {
            continue;
        }
        let fname = g.path(n);
        others.push(json!({
            "name": g.node(shown(n)).map(|nd| nd.name().to_string()).unwrap_or_default(),
            "kind": kind(n),
            "line": filter_line(g, n),
            "mel": format!("connectAttr -na {fname}.message {lname}.aiFilters"),
        }));
    }
    json!({"light": lname, "spot": spot, "filters": filters, "add": add, "others": others})
}

/// The most objects a light is wired to in the Lighting network; past it only its line says what it lights.
pub const LINKS_SHOWN: usize = 12;

/// The objects a light can light, as transforms in the order they were made: those with a mesh or a NURBS surface
/// that is not an intermediate object.
fn lit_objects(g: &Graph) -> Vec<NodeId> {
    let mut out: Vec<NodeId> = Vec::new();
    for id in g.nodes() {
        let Some(n) = g.node(id) else { continue };
        if !(n.ty().is_a("mesh") || n.ty().is_a("nurbsSurface")) {
            continue;
        }
        if n.ty().attr_index("intermediateObject").is_some_and(|i| n.bool(i)) {
            continue;
        }
        let tr = dag::transform_of(g, id);
        if tr != NO_NODE && !out.contains(&tr) {
            out.push(tr);
        }
    }
    out
}

/// Which of `objects` a light shape lights, by the scene's light links. With no links at all a light lights all of
/// them or none, as it is in the default light set or not, so the table is not asked object by object.
fn lights_what(g: &Graph, table: &aztek_scene::light_cmds::LinkTable, light: NodeId, objects: &[NodeId]) -> Vec<NodeId> {
    if table.is_empty() {
        return if aztek_scene::lights::illuminates_by_default(g, light) { objects.to_vec() } else { Vec::new() };
    }
    objects
        .iter()
        .copied()
        .filter(|&o| dag::shapes(g, o, false).into_iter().filter(|&s| g.node(s).is_some_and(|n| n.ty().is_a("mesh") || n.ty().is_a("nurbsSurface"))).any(|s| table.lights(g, light, s)))
        .collect()
}

/// What a collection gathers, said in a few words: "gathers 3: lamp* -lampBroken, mesh", "gathers nothing yet".
fn collection_line(g: &Graph, id: NodeId) -> String {
    let n = aztek_scene::collections::members(g, id).len();
    let (pattern, types) = (aztek_scene::collections::pattern(g, id), aztek_scene::collections::type_filter(g, id));
    if n == 0 && pattern.trim().is_empty() {
        return "gathers nothing yet".into();
    }
    let mut line = format!("gathers {n}");
    if !pattern.trim().is_empty() {
        line += &format!(": {}", pattern.trim());
    }
    if !types.trim().is_empty() {
        line += &format!(", {}", types.trim());
    }
    line
}

/// What a light lights, said in a few words: "lights all 5", "lights 2 of 5", "lights none". Empty with no objects.
fn lights_line(g: &Graph, light: NodeId) -> String {
    let objects = lit_objects(g);
    if objects.is_empty() {
        return String::new();
    }
    let table = aztek_scene::light_cmds::LinkTable::read(g);
    let n = lights_what(g, &table, light, &objects).len();
    match n {
        0 => "lights none".to_string(),
        n if n == objects.len() => format!("lights all {n}"),
        n => format!("lights {n} of {}", objects.len()),
    }
}

/// Layers top down by the longest way from a source; nodes with no wire at all go in rows beneath. With `near`, a
/// node nothing feeds sits in the row just above the first node it feeds instead of at the top: a dispatcher beside
/// the outputs of the job it runs, not up among the objects.
///
/// A node with a button takes the room of the button too, so the next node in its row starts past it.
///
/// With `bottom`, rows count up from what is fed last instead (Materials: every shading group in one row, the objects
/// under them, each material over its group however long the network that feeds it).
/// Keeps what a node's network is: what feeds it, however far up, and what it feeds, however far down, with the
/// wires between them. A texture shared with another material stays, the other material does not.
fn keep_around(net: &mut Net, at: &Item) {
    let mut keep: HashSet<Item> = HashSet::new();
    keep.insert(at.clone());
    for up in [true, false] {
        let mut todo = vec![at.clone()];
        let mut seen: HashSet<Item> = HashSet::new();
        while let Some(i) = todo.pop() {
            for (a, b) in &net.wires {
                let (from, to) = if up { (b, a) } else { (a, b) };
                if *from == i && seen.insert(to.clone()) {
                    keep.insert(to.clone());
                    todo.push(to.clone());
                }
            }
        }
    }
    net.items.retain(|i| keep.contains(i));
    net.seen.retain(|i| keep.contains(i));
    net.boundary.retain(|i| keep.contains(i));
    net.loose.retain(|i| keep.contains(i));
    net.folded.retain(|i, _| keep.contains(i));
    net.wires.retain(|(a, b)| keep.contains(a) && keep.contains(b));
}

fn layout(net: &Net, near: bool, bottom: bool) -> HashMap<Item, (f64, f64)> {
    const DX: f64 = 190.0;
    const DY: f64 = 84.0;
    // From one node's left side to the next one's: the usual step, or the node, its button and a gap if that is more.
    let step: HashMap<&Item, f64> = net
        .items
        .iter()
        .map(|i| {
            let reach = match i {
                Item::Node(n) => button(net.g, *n).map_or(0.0, |b| b[0] + b[2] + BUTTON_CLEAR),
                Item::Anim(_) | Item::Objects(_) | Item::Override(..) => 0.0,
            };
            (i, DX.max(reach))
        })
        .collect();
    let mut depth: HashMap<&Item, usize> = net.items.iter().map(|i| (i, 0)).collect();
    for _ in 0..net.items.len().min(64) {
        let mut moved = false;
        for (a, b) in &net.wires {
            let (da, db) = (depth[a], depth[b]);
            if db < da + 1 && da < 63 {
                depth.insert(b, da + 1);
                moved = true;
            }
        }
        if !moved {
            break;
        }
    }
    if bottom {
        let mut height: HashMap<&Item, usize> = net.items.iter().map(|i| (i, 0)).collect();
        for _ in 0..net.items.len().min(64) {
            let mut moved = false;
            for (a, b) in &net.wires {
                let (ha, hb) = (height[a], height[b]);
                if ha < hb + 1 && hb < 63 {
                    height.insert(a, hb + 1);
                    moved = true;
                }
            }
            if !moved {
                break;
            }
        }
        let top = height.values().copied().max().unwrap_or(0);
        for (i, h) in height {
            depth.insert(i, top - h);
        }
    }
    if near {
        let fed: HashSet<&Item> = net.wires.iter().map(|(_, b)| b).collect();
        let mut lowest: HashMap<&Item, usize> = HashMap::new();
        for (a, b) in net.wires.iter().filter(|(a, _)| !fed.contains(a)) {
            let d = depth[b];
            lowest.entry(a).and_modify(|m| *m = (*m).min(d)).or_insert(d);
        }
        for (a, d) in lowest {
            depth.insert(a, d.saturating_sub(1));
        }
    }
    let wired: HashSet<&Item> = net.wires.iter().flat_map(|(a, b)| [a, b]).collect();
    let mut rows: BTreeMap<usize, Vec<&Item>> = BTreeMap::new();
    let mut loose: Vec<&Item> = Vec::new();
    for i in &net.items {
        if wired.contains(i) {
            rows.entry(depth[i]).or_default().push(i);
        } else {
            loose.push(i);
        }
    }
    // Each row top down: a node sits under the middle of what feeds it, then the row is spread so none overlap. The top
    // row is then set over the middle of what it feeds.
    let mut feeds: HashMap<&Item, Vec<&Item>> = HashMap::new();
    let mut fed: HashMap<&Item, Vec<&Item>> = HashMap::new();
    for (a, b) in &net.wires {
        feeds.entry(b).or_default().push(a);
        fed.entry(a).or_default().push(b);
    }
    let spread = |row: &mut Vec<(&Item, f64)>| {
        row.sort_by(|a, b| a.1.total_cmp(&b.1));
        for k in 1..row.len() {
            let least = row[k - 1].1 + step[row[k - 1].0];
            if row[k].1 < least {
                row[k].1 = least;
            }
        }
    };
    let mut xs: HashMap<&Item, f64> = HashMap::new();
    let mut placed_rows: Vec<Vec<(&Item, f64)>> = Vec::new();
    for (_, row) in &rows {
        let mut wanted: Vec<(&Item, f64)> = row
            .iter()
            .enumerate()
            .map(|(k, i)| {
                let above: Vec<f64> = feeds.get(*i).into_iter().flatten().filter_map(|p| xs.get(*p).copied()).collect();
                (*i, if above.is_empty() { row[..k].iter().map(|p| step[*p]).sum() } else { above.iter().sum::<f64>() / above.len() as f64 })
            })
            .collect();
        spread(&mut wanted);
        for (i, x) in &wanted {
            xs.insert(*i, *x);
        }
        placed_rows.push(wanted);
    }
    if bottom {
        // Counted from the bottom, every row above is set over what it feeds, from the row over the last one up.
        for r in (0..placed_rows.len().saturating_sub(1)).rev() {
            let row = &mut placed_rows[r];
            for (i, x) in row.iter_mut() {
                let below: Vec<f64> = fed.get(*i).into_iter().flatten().filter_map(|c| xs.get(*c).copied()).collect();
                if !below.is_empty() {
                    *x = below.iter().sum::<f64>() / below.len() as f64;
                }
            }
            spread(row);
            for (i, x) in row.iter() {
                xs.insert(*i, *x);
            }
        }
    } else if let Some(top) = placed_rows.first_mut() {
        for (i, x) in top.iter_mut() {
            let below: Vec<f64> = fed.get(*i).into_iter().flatten().filter_map(|c| xs.get(*c).copied()).collect();
            if !below.is_empty() {
                *x = below.iter().sum::<f64>() / below.len() as f64;
            }
        }
        spread(top);
    }
    let mut out = HashMap::new();
    let mut y = 0.0;
    for row in placed_rows {
        // A row of nodes with lists inside them (the modelling node's edits) is as tall as its tallest.
        let extra = row.iter().map(|(i, _)| match i {
            Item::Node(n) => rows_height(net.g, *n),
            Item::Anim(_) | Item::Objects(_) | Item::Override(..) => 0.0,
        });
        let extra = extra.fold(0.0, f64::max);
        for (i, x) in row {
            out.insert(i.clone(), (x, y));
        }
        y += DY + extra;
    }
    const PER_ROW: usize = 6;
    for row in loose.chunks(PER_ROW) {
        let mut x = 0.0;
        let mut extra: f64 = 0.0;
        for i in row {
            out.insert((*i).clone(), (x, y));
            x += step[*i];
            if let Item::Node(n) = i {
                extra = extra.max(rows_height(net.g, *n));
            }
        }
        y += DY + extra;
    }
    out
}

fn float_attr(g: &Graph, id: NodeId, name: &str) -> Option<f64> {
    let n = g.node(id)?;
    n.ty().attr_index(name).map(|i| n.float(i))
}

/// One short line under a node's name: what a glance should tell.
fn info(g: &Graph, id: NodeId, context: &str) -> String {
    let shape = dag::shapes(g, id, false).into_iter().next().unwrap_or(id);
    let text = |attr: &str| match g.node(id).and_then(|n| n.ty().attr_index(attr).map(|i| n.value(i).clone())) {
        Some(aztek_scene::plug::PlugValue::String(s)) => s,
        _ => String::new(),
    };
    // Work going on for a node says so first: a download's progress, a run's step.
    if let Some(status) = crate::ml::status_of(g, id).filter(|s| s != "fetched" && s != "done") {
        return status;
    }
    match type_name(g, id).as_str() {
        "azModel" => {
            let (kind, summary, source) = (text("kind"), text("summary"), text("source"));
            // A model a worker keeps loaded says so: the next run of it starts at once.
            // It comes first: the line is cut short where it is longer than its place.
            let loaded = if crate::ml::loaded(g, id) { "loaded, " } else { "" };
            return if !summary.is_empty() { format!("{loaded}{kind}: {summary}") } else if !source.is_empty() { format!("{source}: not fetched") } else { "no model yet".into() };
        }
        "azInfer" => {
            let (status, prompt) = (text("status"), text("prompt"));
            return if !status.is_empty() { status } else if prompt.is_empty() { "no prompt yet".into() } else { "not run yet".into() };
        }
        "azMLDeformer" => return crate::ml_train::line(g, id),
        aztek_scene::collections::TYPE => return collection_line(g, id),
        aztek_scene::render_layers::TYPE => return layer_line(g, id),
        _ if aztek_scene::render_setup::is_shown(g, id) => return setup_line(g, id),
        "azPolyEdits" => {
            let edits = g.node(id).map(|n| aztek_scene::poly_edits::edits_of(n.data())).unwrap_or_default();
            let off = edits.iter().filter(|e| e.get("on").and_then(Value::as_bool) == Some(false)).count();
            let plural = |n: usize| if n == 1 { "" } else { "s" };
            let mut line = format!("{} edit{}", edits.len(), plural(edits.len()));
            if off > 0 {
                line += &format!(", {off} off");
            }
            if aztek_scene::poly_edits::joins(g, id) {
                line += ", joins new";
            }
            return line;
        }
        t if crate::comp::is_comp(t) => return crate::comp::line(g, id),
        "azScriptOut" => return crate::script_out::summary(g, id),
        "azCopyOut" => return crate::copy_out::summary(g, id),
        "azUsdOut" => return crate::usd_out::summary(g, id),
        "azPlayblastOut" => return crate::playblast_out::summary(g, id),
        "azRenderOut" => {
            let by = crate::stage_render_out::summary(g, id);
            return match crate::render_bg::progress(g, id) {
                Some(going) if by.is_empty() => going,
                Some(going) => format!("{by}, {going}"),
                None => by,
            };
        }
        "azWaitOut" => {
            // What it waits for: the outputs wired in, and the files it names.
            let outputs = crate::pipeline::after_of(g, id).len();
            let files = text("files").split([';', '\n']).filter(|f| !f.trim().is_empty()).count();
            let plural = |n: usize, word: &str| format!("{n} {word}{}", if n == 1 { "" } else { "s" });
            return match (outputs, files) {
                (0, 0) => "waits for nothing yet".into(),
                (o, 0) => format!("waits for {}", plural(o, "output")),
                (0, f) => format!("waits for {}", plural(f, "file")),
                (o, f) => format!("waits for {}, {}", plural(o, "output"), plural(f, "file")),
            };
        }
        _ => {}
    }
    match context {
        "lighting" if is_any(g, shape, FILTER_TYPES) => filter_line(g, shape),
        "lighting" if stage_shape(g, id).is_some() => {
            let sh = stage_shape(g, id).unwrap_or(shape);
            let mut t = match aztek_usd::lights::last_read(sh) {
                Some(l) if !l.is_empty() => {
                    let on = l.iter().filter(|x| x.visible).count();
                    let mut t = format!("{} light{}", l.len(), if l.len() == 1 { "" } else { "s" });
                    if on < l.len() {
                        t.push_str(&format!(", {} off", l.len() - on));
                    }
                    let unread: Vec<String> = l.iter().flat_map(|x| x.unread.iter().map(move |u| format!("{} {u}", x.path.rsplit('/').next().unwrap_or("")))).collect();
                    if !unread.is_empty() {
                        t.push_str(&format!(", not honoured: {}", unread.join(", ")));
                    }
                    t
                }
                _ => "no lights".to_string(),
            };
            match aztek_usd::render_settings::last_read(sh).map(|r| r.len()).unwrap_or(0) {
                0 => {}
                n => t.push_str(&format!(", {n} render settings")),
            }
            if let Some(v) = aztek_usd::variants::last_read(sh).filter(|v| !v.is_empty()) {
                t.push_str(&format!(", {} variant set{}", v.len(), if v.len() == 1 { "" } else { "s" }));
            }
            if let Some(sh) = aztek_usd::shots::last_read(sh).filter(|x| !x.shots.is_empty()) {
                let n = sh.shots.len();
                t.push_str(&format!(", {n} shot{}", if n == 1 { "" } else { "s" }));
                match sh.chosen() {
                    Some(c) => t.push_str(&format!(" ({} chosen)", c.name)),
                    None if sh.mixed() => t.push_str(" (several compose)"),
                    None => t.push_str(" (sequence alone)"),
                }
            }
            t
        }
        "lighting" => {
            let mut parts = Vec::new();
            if let Some(i) = float_attr(g, shape, "intensity") {
                parts.push(format!("intensity {}", crate::mel::fmt_float(i)));
            }
            if let Some(e) = float_attr(g, shape, "aiExposure").or_else(|| float_attr(g, shape, "exposure")) {
                if e != 0.0 {
                    parts.push(format!("exposure {}", crate::mel::fmt_float(e)));
                }
            }
            if aztek_scene::lights::shape_of(g, id).is_some() {
                let line = lights_line(g, shape);
                if !line.is_empty() {
                    parts.push(line);
                }
            }
            parts.join(", ")
        }
        "materials" => material_info(g, id),
        "rig" if is_any(g, id, &["joint"]) => {
            let n = g.descendants(id).into_iter().filter(|&d| is_any(g, d, &["joint"])).count() + 1;
            format!("{n} joint{}", if n == 1 { "" } else { "s" })
        }
        "scene" => {
            let kids = g.children(id).iter().filter(|&&c| dag::is_transform(g, c)).count();
            if kids > 0 {
                format!("{kids} inside")
            } else {
                String::new()
            }
        }
        _ => String::new(),
    }
}

/// The colour a material is mostly seen in: the attribute its viewport colour comes from.
fn main_colour(g: &Graph, id: NodeId) -> Option<&'static str> {
    let n = g.node(id)?;
    ["baseColor", "base_color", "color", "outColor"].into_iter().find(|a| n.ty().attr_index(a).is_some())
}

/// What feeds an attribute of a node, or any of its children (`baseColorR`).
fn fed_by(g: &Graph, id: NodeId, attr: &str) -> Option<NodeId> {
    let index = g.node(id)?.ty().attr_index(attr)? as i32;
    g.connections().into_iter().find(|(d, _)| d.node == id && d.attr == index).map(|(_, s)| s.node)
}

/// The objects a shading group is on, each once, whether whole or by some of its faces.
fn objects_in(g: &Graph, sg: NodeId) -> Vec<NodeId> {
    let mut out = Vec::new();
    for (d, s) in g.connections() {
        if d.node == sg && dag::is_shape(g, s.node) {
            let o = as_object(g, s.node);
            if !out.contains(&o) {
                out.push(o);
            }
        }
    }
    out
}

/// The line under a node of the Materials network: what a group is on, where a material's colour comes from, the
/// image a file texture reads.
fn material_info(g: &Graph, id: NodeId) -> String {
    let name = |n: NodeId| g.node(n).map(|x| x.name().to_string()).unwrap_or_default();
    if is_group(g, id) {
        return match objects_in(g, id).len() {
            0 => "on nothing yet".into(),
            1 => "on 1 object".into(),
            n => format!("on {n} objects"),
        };
    }
    let t = type_name(g, id);
    if t == "file" || t == "psdFileTex" {
        let path = crate::pipeline::string(g, id, "fileTextureName");
        let file = path.rsplit(['/', '\\']).next().unwrap_or("").to_string();
        return if file.is_empty() { "no image yet".into() } else { file };
    }
    if g.node(id).is_some_and(|n| aztek_scene::shading::is_material_type(n.ty())) {
        let Some(attr) = main_colour(g, id) else { return String::new() };
        if let Some(src) = fed_by(g, id, attr) {
            return format!("colour from {}", name(src));
        }
        let index = g.node(id).and_then(|n| n.ty().attr_index(attr));
        if let Some(PlugValue::Vec3(c)) = index.and_then(|i| g.node(id).map(|n| n.value(i).clone())) {
            return format!("colour {:.2} {:.2} {:.2}", c.x, c.y, c.z);
        }
    }
    String::new()
}

/// What a node offers at a click: label and MEL, the first being what its button does.
fn actions(g: &Graph, id: NodeId) -> Vec<Value> {
    let path = g.path(id);
    let text = |attr: &str| match g.node(id).and_then(|n| n.ty().attr_index(attr).map(|i| n.value(i).clone())) {
        Some(aztek_scene::plug::PlugValue::String(s)) => s,
        _ => String::new(),
    };
    let one = |label: &str, mel: String| json!([label, mel]);
    match type_name(g, id).as_str() {
        // While its download goes, the button ends it.
        "azModel" if crate::ml::fetching(g, id) => vec![one("Cancel", format!("modelFetch -cancel -node {path}"))],
        "azModel" if text("file").is_empty() && !text("source").is_empty() => vec![one("Download", format!("modelFetch -node {path}"))],
        "azModel" if crate::ml::loaded(g, id) => vec![one("Read", format!("modelLoad {path}")), one("Unload", "mlRun -unload".to_string())],
        "azModel" if !text("file").is_empty() => vec![one("Read", format!("modelLoad {path}"))],
        // While its run goes, the button ends it.
        "azInfer" if crate::ml::running(g, id) => vec![one("Cancel", format!("mlRun -cancel {path}"))],
        "azInfer" => vec![one("Run", format!("mlRun {path}"))],
        // The renderer's settings: its live preview is Harold's picture; these render it in full, or change it.
        "aiOptions" => vec![one("Render", "RenderIntoNewWindow".to_string()), one("Render Settings", "RenderGlobalsWindow".to_string())],
        // While it trains, the button ends the training.
        "azMLDeformer" if crate::ml_train::running(g, id) => vec![one("Cancel", format!("mlDeformerTrain -cancel {path}"))],
        // A render is done in the background, so the window goes on; while it goes, the button ends it.
        "azRenderOut" if crate::render_bg::running(g, id) => vec![one("Cancel", format!("outputRun -cancel {path}"))],
        "azRenderOut" => vec![one("Run", format!("outputRun -background {path}"))],
        "azCacheOut" | "azScriptOut" | "azWaitOut" | "azUsdOut" | "azPlayblastOut" => vec![one("Run", format!("outputRun {path}"))],
        // Run copies what was written; the second runs what it copies first, all of it, then copies.
        "azCopyOut" => {
            let mut run = vec![one("Run", format!("outputRun {path}"))];
            let before: Vec<String> = crate::copy_out::upstream(g, id).into_iter().map(|n| g.path(n)).collect();
            if !before.is_empty() {
                run.push(one("Run With What It Copies", format!("outputRun {} {path}", before.join(" "))));
            }
            run
        }
        // The modelling node gives its edits back as per-edit nodes; its menu turns joining new edits on or off.
        "azPolyEdits" if aztek_scene::poly_edits::joins(g, id) => {
            vec![one("Unfold", format!("polyEdits -unfold {path}")), one("Stop Joining New Edits", format!("polyEdits -e -joinNew 0 {path}"))]
        }
        "azPolyEdits" => vec![one("Unfold", format!("polyEdits -unfold {path}")), one("Join New Edits", format!("polyEdits -e -joinNew 1 {path}"))],
        // A material goes onto what is selected, as the Hypershade's Assign does; Select Objects picks what it is on.
        _ if g.node(id).is_some_and(|n| aztek_scene::shading::is_material_type(n.ty())) => {
            vec![one("Assign", format!("hyperShade -assign {path}")), one("Select Objects", format!("hyperShade -objects {path}")), one("Graph in UberShade", graph_in_hypershade(&path))]
        }
        // A Write node writes its frames; the frame on the time slider alone from its menu.
        crate::comp::WRITE => vec![one("Run", format!("compRun {path}")), one("Write This Frame", format!("compRun -frame `currentTime -q` {path}"))],
        "azJob" => vec![one("Run", format!("computeRun {path}")), one("Show Plan", format!("print(stringArrayToString(`computePlan {path}`, \"\\n\") + \"\\n\")"))],
        // A render layer is made current from its button; one that holds only some objects takes the selected ones in
        // or out.
        aztek_scene::render_layers::TYPE => {
            let mut out = Vec::new();
            if aztek_scene::render_layers::current(g) != Some(id) {
                out.push(one("Make Current", format!("editRenderLayerGlobals -currentRenderLayer {path}")));
            }
            if !layer_holds_all(g, id) {
                out.push(one("Add Selected Objects", format!("editRenderLayerMembers {path}")));
                out.push(one("Remove Selected Objects", format!("editRenderLayerMembers -remove {path}")));
                out.push(one("Select Members", format!("select -r `editRenderLayerMembers -q {path}`")));
            }
            out
        }
        _ if aztek_scene::render_setup::is_shown(g, id) => setup_actions(g, id),
        _ => Vec::new(),
    }
}

/// The MEL that shows a material's network in the Hypershade's work area: its shading groups and the material
/// selected, then the reference's Graph > Input Connections, which graphs them and all that feeds them (the textures,
/// and the objects the groups are on), as the Context View shows the material when it is gone into.
pub fn graph_in_hypershade(material: &str) -> String {
    format!(
        "{{ string $sg[] = `listConnections -s 0 -d 1 -type shadingEngine \"{material}\"`; select -cl; if (size($sg)) select -r -ne $sg; select -add -ne \"{material}\"; HypershadeGraphUpstream; }}"
    )
}

/// A node as the Context View draws it, in the network's units (`kW` and `kH` in `app/src/contextview.cpp`).
pub const NODE_W: f64 = 156.0;
pub const NODE_H: f64 = 40.0;
/// The least room between a button and the node after it in a row.
const BUTTON_CLEAR: f64 = 14.0;

/// Where a node's button sits, from the node's top left corner: `[x, y, width, height]`, to the right of the node and
/// as wide as its label. None for a node with no button. The layout keeps the next node in the row clear of it.
fn button(g: &Graph, id: NodeId) -> Option<[f64; 4]> {
    let first = actions(g, id).into_iter().next()?;
    let label = first[0].as_str().unwrap_or("").chars().count() as f64;
    Some([NODE_W + 7.0, NODE_H / 2.0 - 9.0, 16.0 + 6.2 * label, 18.0])
}

/// The height of one row of a node's list (the modelling node's edits), in the network's units.
pub const ROW_H: f64 = 17.0;
/// The most rows a node shows; past them a last row says how many more there are, and the command reaches them.
pub const MAX_ROWS: usize = 40;

/// The rows a node shows inside it, under its name: the modelling node's edits, source first. Each is
/// `{text, on, index, actions: [[label, MEL]], settings: [[name, kind, text]], set}`: `actions` are the row's menu,
/// `set` the command a settings editor runs with ` -setting "name" "value"` pairs put where `{settings}` stands. A row
/// with no index says how many more there are.
/// A USD stage's proxy shape: the node itself, or the shape under an object.
fn stage_shape(g: &Graph, id: NodeId) -> Option<NodeId> {
    if aztek_usd::stages::is_proxy(g, id) {
        return Some(id);
    }
    if !dag::is_transform(g, id) {
        return None;
    }
    dag::shapes(g, id, false).into_iter().find(|&s| aztek_usd::stages::is_proxy(g, s))
}

/// Reads each stage's lights, render settings and variant sets again where its stage, time or filter changed, so the network shows
/// them as they are.
pub fn refresh_stage_lights(g: &mut Graph) {
    let shapes = aztek_usd::stages::all_proxies(g);
    for &shape in &shapes {
        let _ = aztek_usd::lights::of_proxy(g, shape);
        let _ = aztek_usd::render_settings::of_proxy(g, shape);
        let _ = aztek_usd::variants::of_proxy(g, shape);
        let _ = aztek_usd::shots::of_proxy(g, shape);
    }
    aztek_usd::variants::retain(&shapes);
    aztek_usd::shots::retain(&shapes);
}

/// A stage's variant sets as rows, after its lights: the prim, the set, the variant chosen and the others. The square
/// steps to the next variant; the menu chooses any of them (`usdPrim -setVariant`, one undo step) or selects the prim.
fn stage_variant_rows(g: &Graph, shape: NodeId, room: usize) -> Vec<Value> {
    let Some(sets) = aztek_usd::variants::last_read(shape) else { return Vec::new() };
    let proxy = g.path(shape);
    let q = |t: &str| t.replace('\\', "\\\\").replace('"', "\\\"");
    let mut out: Vec<Value> = sets
        .iter()
        .take(room)
        .enumerate()
        .map(|(i, v)| {
            let prim = format!("{proxy},{}", v.path);
            let leaf = v.path.rsplit('/').next().unwrap_or(&v.path);
            let set_to = |o: &str| format!("usdPrim -setVariant \"{}\" \"{}\" \"{}\"", q(&v.set), q(o), q(&prim));
            let chosen = if v.selection.is_empty() {
                "none chosen".to_string()
            } else if v.chosen_is_known() {
                v.selection.clone()
            } else {
                format!("{} (not one of its variants)", v.selection)
            };
            let others: Vec<&str> = v.options.iter().map(String::as_str).filter(|o| *o != v.selection).collect();
            let mut text = format!("{leaf}  {}: {chosen}", v.set);
            if v.options.is_empty() {
                text.push_str("  no variants");
            } else if !others.is_empty() {
                text.push_str(&format!("  or {}", others.join(", ")));
            }
            let mut actions: Vec<Value> = Vec::new();
            if let Some(n) = v.next().filter(|n| *n != v.selection) {
                actions.push(json!([format!("Next: {n}"), set_to(n)]));
            }
            for o in &v.options {
                if *o == v.selection {
                    continue;
                }
                actions.push(json!([format!("Choose {o}"), set_to(o)]));
            }
            actions.push(json!(["Select", format!("select -r \"{}\"", q(&prim))]));
            json!({"text": text, "on": v.chosen_is_known(), "index": 100_000 + i, "actions": actions, "settings": [], "set": "", "kind": "variant"})
        })
        .collect();
    if sets.len() > room {
        out.push(json!({"text": format!("{} more variant sets", sets.len() - room), "on": true, "index": Value::Null, "actions": [], "settings": [], "set": ""}));
    }
    out
}

/// The frames a shot or sequence layer gives, as text.
fn frames_text(x: &aztek_usd::shots::ShotLayer) -> String {
    match (x.start, x.end) {
        (Some(a), Some(b)) => format!("frames {}-{}", crate::mel::fmt_float(a), crate::mel::fmt_float(b)),
        (Some(a), None) => format!("from frame {}", crate::mel::fmt_float(a)),
        (None, Some(b)) => format!("to frame {}", crate::mel::fmt_float(b)),
        (None, None) => String::new(),
    }
}

/// A stage's shots as rows, after its variant sets: the sequence layer the shots share, then each shot's layer over
/// it with its frames and how many values it overrides. The square chooses a shot (the chosen one's square goes back
/// to the sequence alone); the menu chooses any, steps to the next, sets the frame range to the shot's, or makes a new
/// shot over the sequence. Each choice is `usdShot`, one undo step.
fn stage_shot_rows(g: &Graph, shape: NodeId, room: usize) -> Vec<Value> {
    let Some(sh) = aztek_usd::shots::last_read(shape) else { return Vec::new() };
    if sh.is_empty() {
        return Vec::new();
    }
    let proxy = g.path(shape);
    let q = |t: &str| t.replace('\\', "\\\\").replace('"', "\\\"");
    let shot_cmd = |rest: &str| format!("usdShot {rest} \"{}\"", q(&proxy));
    let chosen = sh.chosen().map(|c| c.layer.clone());
    let mut out = Vec::new();
    if let Some(seq) = &sh.sequence {
        let mut text = format!("sequence {}", seq.name);
        let frames = frames_text(seq);
        if !frames.is_empty() {
            text.push_str(&format!("  {frames}"));
        }
        text.push_str(&format!("  shared by {} shot{}", sh.shots.len(), if sh.shots.len() == 1 { "" } else { "s" }));
        if seq.layer == sh.edit_target {
            text.push_str("  edits go here");
        }
        let mut actions = vec![json!(["Sequence Alone", shot_cmd("-choose \"\"")])];
        if let (Some(a), Some(b)) = (seq.start, seq.end) {
            actions.push(json!(["Set Frame Range", format!("playbackOptions -min {} -max {}", crate::mel::fmt_float(a), crate::mel::fmt_float(b))]));
        }
        actions.push(json!(["New Shot over the Sequence", shot_cmd("-add \"\"")]));
        out.push(json!({"text": text, "on": !seq.missing, "index": Value::Null, "actions": actions, "settings": [], "set": "", "kind": "shot"}));
    }
    for (i, x) in sh.shots.iter().take(room).enumerate() {
        let is_chosen = chosen.as_deref() == Some(x.layer.as_str());
        let mut text = format!("    shot {}", x.name);
        if x.missing {
            text.push_str(&format!("  layer missing: {}", if x.file.is_empty() { &x.layer } else { &x.file }));
            out.push(json!({"text": text, "on": false, "index": Value::Null, "actions": [], "settings": [], "set": "", "kind": "shot"}));
            continue;
        }
        let frames = frames_text(x);
        if !frames.is_empty() {
            text.push_str(&format!("  {frames}"));
        }
        text.push_str(&format!("  {} override{}", x.overrides, if x.overrides == 1 { "" } else { "s" }));
        if x.layer == sh.edit_target {
            text.push_str("  edits go here");
        }
        let choose = shot_cmd(&format!("-choose \"{}\"", q(&x.name)));
        let mut actions = if is_chosen {
            vec![json!(["Sequence Alone", shot_cmd("-choose \"\"")])]
        } else {
            vec![json!([format!("Choose {}", x.name), choose])]
        };
        if let Some(n) = sh.next().filter(|n| n.layer != x.layer && is_chosen) {
            actions.push(json!([format!("Next: {}", n.name), shot_cmd("-next")]));
        }
        if let (Some(a), Some(b)) = (x.start, x.end) {
            actions.push(json!(["Set Frame Range", format!("playbackOptions -min {} -max {}", crate::mel::fmt_float(a), crate::mel::fmt_float(b))]));
        }
        out.push(json!({"text": text, "on": !x.muted, "index": 200_000 + i, "actions": actions, "settings": [], "set": "", "kind": "shot"}));
    }
    if sh.shots.len() > room {
        out.push(json!({"text": format!("{} more shots", sh.shots.len() - room), "on": true, "index": Value::Null, "actions": [], "settings": [], "set": ""}));
    }
    out
}

/// A stage's render settings and their products as rows under its lights: each settings prim's size, camera and
/// products, then each product's file and vars. Right click renders by the settings (Harold, through their camera, each
/// product to its file), selects the prim, opens its settings to edit in place (double click too), adds a product of the
/// scene's AOVs, makes the settings the stage's default, or takes a product out of the settings.
fn stage_render_rows(g: &Graph, shape: NodeId) -> Vec<Value> {
    let Some(all) = aztek_usd::render_settings::last_read(shape) else { return Vec::new() };
    let proxy = g.path(shape);
    let mut out = Vec::new();
    for st in all.iter() {
        let prim = format!("{proxy},{}", st.path);
        let render = format!("usdRenderSettings -render \"{prim}\"");
        let leaf = st.path.rsplit('/').next().unwrap_or(&st.path);
        let mark = if st.default { " (default)" } else { "" };
        let mut actions = vec![json!(["Render", render.clone()]), json!(["Select", format!("select -r \"{prim}\"")]), json!(["Settings...", ""]),
            json!(["Add Product of the Scene's AOVs", format!("usdRenderSettings -addProduct \"{prim}\"")])];
        if !st.default {
            actions.push(json!(["Make Default", format!("usdRenderSettings -edit -setting \"default\" \"1\" \"{prim}\"")]));
        }
        out.push(json!({"text": format!("{leaf}{mark}  {}", aztek_usd::render_settings::settings_text(st)), "on": true, "index": Value::Null,
            "actions": actions, "settings": aztek_usd::render_settings_edit::settings_fields(st),
            "set": format!("usdRenderSettings -edit {{settings}} \"{prim}\"")}));
        for p in &st.products {
            let product = format!("{proxy},{}", p.path);
            out.push(json!({"text": format!("    {}", aztek_usd::render_settings::product_text(st, p)), "on": true, "index": Value::Null,
                "actions": [["Render", render.clone()], ["Select", format!("select -r \"{product}\"")], ["Settings...", ""],
                    ["Take Out", format!("usdRenderSettings -removeProduct \"{}\" \"{prim}\"", p.path)]],
                "settings": aztek_usd::render_settings_edit::product_fields(p),
                "set": format!("usdRenderSettings -edit -product \"{}\" {{settings}} \"{product}\"", st.path)}));
        }
    }
    out
}

/// A stage's lights as rows: each light, its kind and intensity and what it lights; the square turns it off and on
/// (its visibility), and Select selects the prim.
fn stage_light_rows(g: &Graph, shape: NodeId) -> Vec<Value> {
    let Some(lights) = aztek_usd::lights::last_read(shape) else { return Vec::new() };
    let proxy = g.path(shape);
    let picked = picked_prims(g, shape, &lights);
    let mut out: Vec<Value> = lights
        .iter()
        .take(MAX_ROWS)
        .enumerate()
        .map(|(i, l)| {
            let prim = format!("{proxy},{}", l.path);
            let leaf = l.path.rsplit('/').next().unwrap_or(&l.path);
            let mut text = format!("{leaf}  {}  {}", aztek_usd::lights::kind_text(l), crate::mel::fmt_float(l.light.intensity as f64));
            if l.light.exposure != 0.0 {
                text.push_str(&format!(" exp {}", crate::mel::fmt_float(l.light.exposure as f64)));
            }
            text.push_str(&format!("  {}", aztek_usd::lights::links_text(&l.light.links)));
            let toggle = if l.visible {
                json!(["Turn Off", format!("setAttr \"{prim}.visibility\" 0")])
            } else {
                json!(["Turn On", format!("setAttr \"{prim}.visibility\" 1")])
            };
            let mut actions = vec![toggle, json!(["Select", format!("select -r \"{prim}\"")])];
            actions.extend(stage_link_actions(&prim, &l.light.links, &picked));
            json!({"text": text, "on": l.visible, "index": i, "actions": actions, "settings": [], "set": ""})
        })
        .collect();
    if lights.len() > MAX_ROWS {
        out.push(json!({"text": format!("{} more lights", lights.len() - MAX_ROWS), "on": true, "index": Value::Null, "actions": [], "settings": [], "set": ""}));
    }
    out
}

/// The most prims a light's menu offers to light or stop lighting one by one.
const MAX_LINK_ENTRIES: usize = 12;

/// The prims selected on this proxy's stage that are not its lights, by path.
fn picked_prims(g: &Graph, shape: NodeId, lights: &[aztek_usd::lights::StageLight]) -> Vec<String> {
    let names = [g.path(shape), g.full_path(shape)];
    aztek_usd::prims::selected()
        .into_iter()
        .filter_map(|n| aztek_usd::prims::split_name(&n).filter(|(sh, _)| names.iter().any(|x| x == sh)).map(|(_, p)| p.to_string()))
        .filter(|p| !lights.iter().any(|l| &l.path == p))
        .collect()
}

/// A stage light's menu entries for its links: each selected prim lit or no longer lit, all of them at once when there
/// are several, and everything or nothing.
fn stage_link_actions(light: &str, links: &aztek_scene::harold::external::Links, picked: &[String]) -> Vec<Value> {
    let leaf = |p: &str| p.rsplit('/').find(|x| !x.is_empty()).unwrap_or("/").to_string();
    let mut out = Vec::new();
    for p in picked.iter().take(MAX_LINK_ENTRIES) {
        if links.lights(p) {
            out.push(json!([format!("Stop Lighting {}", leaf(p)), format!("usdPrim -breakLightLink \"{p}\" \"{light}\"")]));
        } else {
            out.push(json!([format!("Light {}", leaf(p)), format!("usdPrim -lightLink \"{p}\" \"{light}\"")]));
        }
    }
    if picked.len() > 1 {
        if picked.iter().any(|p| !links.lights(p)) {
            out.push(json!([format!("Light the {} Selected", picked.len()), format!("usdPrim -linkSelection \"{light}\"")]));
        }
        if picked.iter().any(|p| links.lights(p)) {
            out.push(json!([format!("Stop Lighting the {} Selected", picked.len()), format!("usdPrim -breakSelection \"{light}\"")]));
        }
    }
    if !links.all() {
        out.push(json!(["Light Everything", format!("usdPrim -lightLink \"/\" \"{light}\"")]));
    }
    if links.include_root || !links.includes.is_empty() {
        out.push(json!(["Light Nothing", format!("usdPrim -breakLightLink \"/\" \"{light}\"")]));
    }
    out
}

fn rows(g: &Graph, id: NodeId) -> Vec<Value> {
    if let Some(sh) = stage_shape(g, id) {
        let mut out = stage_light_rows(g, sh);
        out.extend(stage_render_rows(g, sh));
        let room = MAX_ROWS.saturating_sub(out.len()).max(1);
        out.extend(stage_variant_rows(g, sh, room));
        let room = MAX_ROWS.saturating_sub(out.len()).max(1);
        out.extend(stage_shot_rows(g, sh, room));
        return out;
    }
    if type_name(g, id) != aztek_scene::poly_edits::TYPE {
        return Vec::new();
    }
    let path = g.path(id);
    let edits = g.node(id).map(|n| aztek_scene::poly_edits::edits_of(n.data())).unwrap_or_default();
    let last = edits.len().saturating_sub(1);
    let mut out: Vec<Value> = edits
        .iter()
        .take(MAX_ROWS)
        .enumerate()
        .map(|(i, e)| {
            let on = e.get("on").and_then(Value::as_bool).unwrap_or(true);
            let edit = |rest: &str| format!("polyEdits -e -index {i} {rest} {path}");
            let mut actions = vec![json!([if on { "Turn Off" } else { "Turn On" }, edit(&format!("-on {}", u8::from(!on)))])];
            let mut settings: Vec<Value> = e
                .get("settings")
                .and_then(Value::as_object)
                .map(|m| m.iter().map(|(k, v)| json!([k, aztek_scene::poly_edits::setting_kind(v), aztek_scene::poly_edits::setting_text(v)])).collect())
                .unwrap_or_default();
            settings.sort_by(|a, b| a[0].as_str().cmp(&b[0].as_str()));
            if !settings.is_empty() {
                actions.push(json!(["Settings...", ""]));
            }
            if i > 0 {
                actions.push(json!(["Move Up", edit(&format!("-moveTo {}", i - 1))]));
            }
            if i < last {
                actions.push(json!(["Move Down", edit(&format!("-moveTo {}", i + 1))]));
            }
            actions.push(json!(["Take Out", edit("-remove")]));
            json!({"text": format!("{}. {}", i + 1, aztek_scene::poly_edits::edit_label(e)), "on": on, "index": i, "actions": actions,
                "settings": settings, "set": format!("polyEdits -e -index {i} {{settings}} {path}")})
        })
        .collect();
    if edits.len() > MAX_ROWS {
        let more = edits.len() - MAX_ROWS;
        out.push(json!({"text": format!("{more} more: polyEdits -q {}", g.node(id).map(|n| n.name()).unwrap_or("")), "on": true, "index": Value::Null,
            "actions": [], "settings": [], "set": ""}));
    }
    out
}

/// The height a swatch adds to its node: the picture's side and the room under it, in the network's units.
pub const SWATCH_H: f64 = 72.0;

/// The height the live preview adds to the render settings' node: the picture and the room under it.
pub const PREVIEW_H: f64 = 96.0;

/// The picture a node shows under its name, as Harold draws it (`haroldSwatch`): `ball` for a material, seen on a
/// ball, `flat` for a texture, seen over the UV square; `render` for the renderer's settings, Harold's live picture
/// of the scene through the render camera (`haroldPreview`). None for anything else (shading groups, utilities,
/// objects).
fn swatch(g: &Graph, id: NodeId) -> Option<&'static str> {
    let n = g.node(id)?;
    if is_any(g, id, &["aiOptions"]) {
        return Some("render");
    }
    if aztek_scene::shading::is_material_type(n.ty()) {
        return Some("ball");
    }
    shading_class(g, id).filter(|c| c.starts_with("texture/")).map(|_| "flat")
}

/// How much taller than a plain node a node is for what it holds under its name: its rows, then its swatch.
fn rows_height(g: &Graph, id: NodeId) -> f64 {
    let n = rows(g, id).len();
    let rows = if n == 0 { 0.0 } else { n as f64 * ROW_H + 6.0 };
    rows + match swatch(g, id) {
        Some("render") => PREVIEW_H,
        Some(_) => SWATCH_H,
        None => 0.0,
    }
}

/// What a node shows as: its shape's type for an object (mesh, camera, a light), `group` for an empty transform.
fn shown_type(g: &Graph, id: NodeId) -> String {
    if dag::is_transform(g, id) && !is_any(g, id, &["joint", "ikHandle"]) && !RIG_CONSTRAINTS.contains(&type_name(g, id).as_str()) {
        if let Some(s) = dag::shapes(g, id, false).into_iter().next() {
            return type_name(g, s);
        }
        if type_name(g, id) == "transform" {
            return "group".into();
        }
    }
    type_name(g, id)
}

/// Where a double click on a node leads: the context and the root to open, if anywhere.
fn dive(g: &Graph, id: NodeId, context: &str, root: NodeId) -> Option<(&'static str, String)> {
    let path = g.path(id);
    // A material leads into its own network, from Materials and from the edge of any other context.
    if is_material(g, id) {
        return (id != root).then_some(("materials", path));
    }
    if dag::is_transform(g, id) {
        let shape = dag::shapes(g, id, false).into_iter().next();
        if is_any(g, id, &["joint"]) {
            return (context != "rig").then_some(("rig", String::new()));
        }
        return match shape {
            Some(s) if is_any(g, s, LIGHT_TYPES) => (context != "lighting").then_some(("lighting", String::new())),
            Some(s) if is_any(g, s, SIM_TYPES) => (context != "simulation").then_some(("simulation", String::new())),
            Some(s) if is_any(g, s, &["camera"]) => None,
            Some(_) => Some(("geometry", path)),
            None if g.children(id).iter().any(|&c| dag::is_transform(g, c)) => Some(("scene", path)),
            None => None,
        };
    }
    let h = home(g, id);
    (h != context && h != "geometry" && h != "scene").then_some((h, String::new()))
}

/// What the view's Tab menu makes in a context: group, label, MEL. `{root}` stands for the object the network is of.
/// Each is a command a menu or a script would run, so the history reads the same whichever way it was made.
pub const TOOLS: &[(&str, &str, &str, &str)] = &[
    ("scene", "Polygons", "Cube", "polyCube"),
    ("scene", "Polygons", "Sphere", "polySphere"),
    ("scene", "Polygons", "Cylinder", "polyCylinder"),
    ("scene", "Polygons", "Cone", "polyCone"),
    ("scene", "Polygons", "Torus", "polyTorus"),
    ("scene", "Polygons", "Plane", "polyPlane"),
    ("scene", "Curves", "Circle", "circle"),
    ("scene", "Curves", "Square", "nurbsSquare"),
    ("scene", "Objects", "Camera", "camera"),
    ("scene", "Objects", "Locator", "spaceLocator"),
    ("scene", "Objects", "Empty Group", "group -em"),
    ("scene", "Objects", "Group Selected", "group"),
    ("geometry", "Polygons", "Smooth", "polySmooth {root}"),
    ("geometry", "Polygons", "Bevel", "polyBevel3 {root}"),
    ("geometry", "Polygons", "Extrude Faces", "polyExtrudeFacet -ltz 0.25 {root}.f[*]"),
    ("geometry", "Polygons", "Triangulate", "polyTriangulate {root}"),
    ("geometry", "Polygons", "Quadrangulate", "polyQuad {root}"),
    ("geometry", "Polygons", "Reduce", "polyReduce -p 50 {root}"),
    ("geometry", "Polygons", "Subdivide", "polySubdivideFacet {root}"),
    ("geometry", "Polygons", "Mirror", "polyMirrorFace {root}"),
    ("geometry", "Polygons", "Soften Edges", "polySoftEdge -a 180 {root}"),
    ("geometry", "Polygons", "Reverse Normals", "polyNormal -nm 0 {root}"),
    ("geometry", "Deform", "Bend", "nonLinear -type bend {root}"),
    ("geometry", "Deform", "Twist", "nonLinear -type twist {root}"),
    ("geometry", "Deform", "Flare", "nonLinear -type flare {root}"),
    ("geometry", "Deform", "Sine", "nonLinear -type sine {root}"),
    ("geometry", "Deform", "Squash", "nonLinear -type squash {root}"),
    ("geometry", "Deform", "Wave", "nonLinear -type wave {root}"),
    ("geometry", "Deform", "Lattice", "lattice -dv 2 5 2 -oc true {root}"),
    ("geometry", "Deform", "Cluster", "cluster {root}"),
    ("geometry", "Deform", "Delta Mush", "deltaMush {root}"),
    ("geometry", "History", "Delete History", "delete -ch {root}"),
    ("geometry", "History", "Fold Edits Into One Node", "polyEdits -fold {root}"),
    ("geometry", "History", "Fold Edits and Join New Ones", "polyEdits -fold -joinNew 1 {root}"),
    ("simulation", "Cloth", "Cloth from Selected", "createNCloth"),
    ("simulation", "Cloth", "Collider from Selected", "makeCollideNCloth"),
    ("simulation", "Particles", "Emitter", "emitter"),
    ("simulation", "Particles", "Particles", "particle -p 0 0 0"),
    ("simulation", "Rigid Bodies", "Active from Selected", "rigidBody -active"),
    ("simulation", "Rigid Bodies", "Passive from Selected", "rigidBody -passive"),
    ("simulation", "Fields", "Gravity", "gravity"),
    ("simulation", "Fields", "Air", "air"),
    ("simulation", "Fields", "Turbulence", "turbulence"),
    ("simulation", "Fields", "Vortex", "vortex"),
    ("simulation", "Fields", "Drag", "drag"),
    ("simulation", "Fields", "Radial", "radial"),
    ("simulation", "Fields", "Newton", "newton"),
    ("simulation", "Fields", "Uniform", "uniform"),
    ("rig", "Skeleton", "Joint", "select -cl; joint"),
    ("rig", "Skeleton", "IK Handle on Selected Joints", "ikHandle"),
    ("rig", "Skin", "Bind Skin", "skinCluster"),
    ("rig", "Constrain", "Parent", "parentConstraint -mo"),
    ("rig", "Constrain", "Point", "pointConstraint -mo"),
    ("rig", "Constrain", "Orient", "orientConstraint -mo"),
    ("rig", "Constrain", "Aim", "aimConstraint -mo"),
    ("rig", "Constrain", "Scale", "scaleConstraint -mo"),
    ("rig", "Animation", "Key Selected", "setKeyframe"),
    ("rig", "Animation", "Layer", "animLayer"),
    ("rig", "Animation", "Bake Selected", "bakeResults -simulation true -t (`playbackOptions -q -min` + \":\" + `playbackOptions -q -max`)"),
    ("rig", "Animation", "Euler Filter", "filterCurve"),
    ("rig", "Motion Capture", "T-Pose Selected Skeleton", "mocapTPose"),
    ("rig", "Motion Capture", "Ragdoll Collision Pass", "mocapCollide"),
    ("rig", "Motion Capture", "Smooth (Butterworth)", "filterCurve -f butterworth"),
    ("rig", "Motion Capture", "Remove Spikes", "filterCurve -f peakRemover"),
    ("rig", "Motion Capture", "Reduce Keys", "filterCurve -f keyReducer"),
    ("rig", "Retarget", "Humanoid Skeleton", "hikCreateSkeleton"),
    ("rig", "Retarget", "Definition from Selected Skeleton", "hikNameMatch -c `hikCreateDefinition`"),
    ("materials", "Materials", "Standard Surface", "{ string $m = `shadingNode -asShader standardSurface`; string $sg = `sets -renderable true -noSurfaceShader true -empty -name ($m + \"SG\")`; connectAttr -f ($m + \".outColor\") ($sg + \".surfaceShader\"); select -r $m; }"),
    ("materials", "Materials", "OpenPBR Surface", "{ string $m = `shadingNode -asShader openPBRSurface`; string $sg = `sets -renderable true -noSurfaceShader true -empty -name ($m + \"SG\")`; connectAttr -f ($m + \".outColor\") ($sg + \".surfaceShader\"); select -r $m; }"),
    ("materials", "Materials", "Lambert", "{ string $m = `shadingNode -asShader lambert`; string $sg = `sets -renderable true -noSurfaceShader true -empty -name ($m + \"SG\")`; connectAttr -f ($m + \".outColor\") ($sg + \".surfaceShader\"); select -r $m; }"),
    ("materials", "Materials", "Blinn", "{ string $m = `shadingNode -asShader blinn`; string $sg = `sets -renderable true -noSurfaceShader true -empty -name ($m + \"SG\")`; connectAttr -f ($m + \".outColor\") ($sg + \".surfaceShader\"); select -r $m; }"),
    ("materials", "Materials", "Phong", "{ string $m = `shadingNode -asShader phong`; string $sg = `sets -renderable true -noSurfaceShader true -empty -name ($m + \"SG\")`; connectAttr -f ($m + \".outColor\") ($sg + \".surfaceShader\"); select -r $m; }"),
    ("materials", "Materials", "Surface Shader", "{ string $m = `shadingNode -asShader surfaceShader`; string $sg = `sets -renderable true -noSurfaceShader true -empty -name ($m + \"SG\")`; connectAttr -f ($m + \".outColor\") ($sg + \".surfaceShader\"); select -r $m; }"),
    ("materials", "Harold", "Standard Surface", "{ string $m = `shadingNode -asShader aiStandardSurface`; string $sg = `sets -renderable true -noSurfaceShader true -empty -name ($m + \"SG\")`; connectAttr -f ($m + \".outColor\") ($sg + \".surfaceShader\"); select -r $m; }"),
    ("materials", "Harold", "Flat", "{ string $m = `shadingNode -asShader aiFlat`; string $sg = `sets -renderable true -noSurfaceShader true -empty -name ($m + \"SG\")`; connectAttr -f ($m + \".outColor\") ($sg + \".surfaceShader\"); select -r $m; }"),
    ("materials", "2D Textures", "File", "{ string $t = `shadingNode -asTexture -isColorManaged file`; string $p = `shadingNode -asUtility place2dTexture`; defaultNavigation -connectToExisting -source $p -destination $t; select -r $t; }"),
    ("materials", "2D Textures", "Checker", "{ string $t = `shadingNode -asTexture checker`; string $p = `shadingNode -asUtility place2dTexture`; connectAttr -f ($p + \".outUV\") ($t + \".uvCoord\"); select -r $t; }"),
    ("materials", "2D Textures", "Grid", "{ string $t = `shadingNode -asTexture grid`; string $p = `shadingNode -asUtility place2dTexture`; connectAttr -f ($p + \".outUV\") ($t + \".uvCoord\"); select -r $t; }"),
    ("materials", "2D Textures", "Noise", "{ string $t = `shadingNode -asTexture noise`; string $p = `shadingNode -asUtility place2dTexture`; connectAttr -f ($p + \".outUV\") ($t + \".uvCoord\"); select -r $t; }"),
    ("materials", "2D Textures", "Fractal", "{ string $t = `shadingNode -asTexture fractal`; string $p = `shadingNode -asUtility place2dTexture`; connectAttr -f ($p + \".outUV\") ($t + \".uvCoord\"); select -r $t; }"),
    ("materials", "2D Textures", "Ramp", "{ string $t = `shadingNode -asTexture ramp`; string $p = `shadingNode -asUtility place2dTexture`; connectAttr -f ($p + \".outUV\") ($t + \".uvCoord\"); select -r $t; }"),
    ("materials", "2D Textures", "Bulge", "{ string $t = `shadingNode -asTexture bulge`; string $p = `shadingNode -asUtility place2dTexture`; connectAttr -f ($p + \".outUV\") ($t + \".uvCoord\"); select -r $t; }"),
    ("materials", "3D Textures", "Brownian", "{ string $t = `shadingNode -asTexture brownian`; string $p = `shadingNode -asUtility place3dTexture`; connectAttr -f ($p + \".worldInverseMatrix[0]\") ($t + \".placementMatrix\"); select -r $t; }"),
    ("materials", "3D Textures", "Rock", "{ string $t = `shadingNode -asTexture rock`; string $p = `shadingNode -asUtility place3dTexture`; connectAttr -f ($p + \".worldInverseMatrix[0]\") ($t + \".placementMatrix\"); select -r $t; }"),
    ("materials", "Utilities", "Bump 2D", "shadingNode -asUtility bump2d"),
    ("materials", "Utilities", "Normal Map", "shadingNode -asUtility aiNormalMap"),
    ("materials", "Utilities", "Place 2D Texture", "shadingNode -asUtility place2dTexture"),
    ("materials", "Utilities", "Place 3D Texture", "shadingNode -asUtility place3dTexture"),
    ("lighting", "Lights", "Directional", "directionalLight"),
    ("lighting", "Lights", "Point", "pointLight"),
    ("lighting", "Lights", "Spot", "spotLight"),
    ("lighting", "Lights", "Area", "shadingNode -asLight areaLight"),
    ("lighting", "Lights", "Ambient", "ambientLight"),
    ("lighting", "Harold", "Area", "shadingNode -asLight aiAreaLight"),
    ("lighting", "Harold", "Sky Dome", "shadingNode -asLight aiSkyDomeLight"),
    ("lighting", "Harold", "Photometric", "shadingNode -asLight aiPhotometricLight"),
    ("lighting", "Light Filters", "Blocker (on selected lights)", "{string $ls[] = `ls -sl -dag -type light`; string $b = `createNode aiLightBlocker`; setAttr ($b + \".density\") 1; for ($l in $ls) connectAttr -na ($b + \".message\") ($l + \".aiFilters\"); string $p[] = `listRelatives -p $b`; select -r $p[0];}"),
    ("lighting", "Light Filters", "Gobo (on selected spot lights)", "{string $ls[] = `ls -sl -dag -type spotLight`; string $g = `createNode aiGobo`; string $c = `shadingNode -asTexture checker`; string $p = `shadingNode -asUtility place2dTexture`; connectAttr ($p + \".outUV\") ($c + \".uvCoord\"); connectAttr ($c + \".outColor\") ($g + \".slidemap\"); for ($l in $ls) connectAttr -na ($g + \".message\") ($l + \".aiFilters\"); select -r $g;}"),
    ("lighting", "Light Filters", "Barn Doors (on selected spot lights)", "{string $ls[] = `ls -sl -dag -type spotLight`; string $d = `createNode aiBarndoor`; setAttr ($d + \".barndoorTopLeft\") 0.2; setAttr ($d + \".barndoorTopRight\") 0.2; setAttr ($d + \".barndoorBottomLeft\") 0.8; setAttr ($d + \".barndoorBottomRight\") 0.8; for ($l in $ls) connectAttr -na ($d + \".message\") ($l + \".aiFilters\"); select -r $d;}"),
    ("lighting", "Light Filters", "Decay (on selected lights)", "{string $ls[] = `ls -sl -dag -type light`; string $d = `createNode aiLightDecay`; setAttr ($d + \".useFarAtten\") 1; setAttr ($d + \".farStart\") 5; setAttr ($d + \".farEnd\") 10; for ($l in $ls) connectAttr -na ($d + \".message\") ($l + \".aiFilters\"); select -r $d;}"),
    ("lighting", "Light Linking", "Make Light Links (selected lights and objects)", "lightlink -make -useActiveLights -useActiveObjects"),
    ("lighting", "Light Linking", "Break Light Links (selected lights and objects)", "lightlink -b -useActiveLights -useActiveObjects"),
    ("lighting", "Light Linking", "Make Stage Light Links (selected stage lights and prims)", "{if (!`pluginInfo -q -loaded aztekUsd`) error \"Select a stage's lights and the prims they are to light\"; usdPrim -linkSelection;}"),
    ("lighting", "Light Linking", "Break Stage Light Links (selected stage lights and prims)", "{if (!`pluginInfo -q -loaded aztekUsd`) error \"Select a stage's lights and the prims they are to light\"; usdPrim -breakSelection;}"),
    ("lighting", "Collections", "Collection of the Selected", "collection -fromSelection"),
    ("lighting", "Collections", "All Meshes", "collection -pattern \"*\" -types mesh"),
    ("lighting", "Collections", "All Lights", "collection -pattern \"*\" -types light"),
    ("lighting", "Collections", "Empty Collection", "collection"),
    ("lighting", "USD Render Settings", "Render Settings from the Scene (selected stage)", "loadPlugin -quiet mayaUsdPlugin; usdRenderSettings -create"),
    ("lighting", "USD Shots", "New Shot over the Sequence (selected stage)", "loadPlugin -quiet mayaUsdPlugin; usdShot -add \"\""),
    ("lighting", "USD Shots", "Next Shot (selected stage)", "loadPlugin -quiet mayaUsdPlugin; usdShot -next"),
    ("lighting", "USD Shots", "Sequence Alone (selected stage)", "loadPlugin -quiet mayaUsdPlugin; usdShot -choose \"\""),
    ("lighting", "USD Render Settings", "Render Settings through the Selected Camera (selected stage)", "{loadPlugin -quiet mayaUsdPlugin; string $c[] = `ls -sl -dag -type camera`; if (!size($c)) error \"Select a camera and the stage\"; usdRenderSettings -create -sceneCamera $c[0];}"),
    ("lighting", "Render Layers", "Layer of the Selected", "createRenderLayer"),
    ("lighting", "Render Layers", "Empty Layer", "createRenderLayer -empty"),
    ("lighting", "Render Layers", "Global Layer", "createRenderLayer -empty -global"),
    ("lighting", "Render Layers", "Back to the Default Layer", "editRenderLayerGlobals -currentRenderLayer defaultRenderLayer"),
    ("lighting", "Render Layers", "Override Intensity (selected lights, current layer)", "{string $ls[] = `ls -sl -dag -type light`; if (!size($ls)) error \"Select the lights to override\"; for ($l in $ls) editRenderLayerAdjustment ($l + \".intensity\");}"),
    ("lighting", "Render Layers", "Override Colour (selected lights, current layer)", "{string $ls[] = `ls -sl -dag -type light`; if (!size($ls)) error \"Select the lights to override\"; for ($l in $ls) editRenderLayerAdjustment ($l + \".color\");}"),
    ("ml", "Models", "Model", "createNode azModel"),
    ("ml", "Run", "Run a Model", "createNode azInfer"),
    ("ml", "Deform", "Train Learned Deformer (fast mesh, slow mesh, root joint selected)", "mlDeformerTrain -background"),
    ("compute", "Outputs", "Render", "createNode azRenderOut"),
    ("compute", "Outputs", "Cache", "createNode azCacheOut"),
    ("compute", "Outputs", "Script", "createNode azScriptOut"),
    ("compute", "Outputs", "Wait", "createNode azWaitOut"),
    ("compute", "Outputs", "Copy", "createNode azCopyOut"),
    ("compute", "Outputs", "USD Export", "createNode azUsdOut"),
    ("compute", "Outputs", "Playblast", "createNode azPlayblastOut"),
    ("compute", "Jobs", "Job", "createNode azJob"),
    ("compute", "Jobs", "Dispatcher", "createNode azDispatcher"),
    // A new compositing node takes the image of the one selected, when one is, as the next step after it.
    ("compositing", "Images", "Read", "{ string $n = `createNode azCompRead`; select -r $n; }"),
    ("compositing", "Images", "Write", "{ string $s[] = `ls -sl`; string $n = `createNode azCompWrite`; if (size($s) && gmatch(`nodeType $s[0]`, \"azComp*\") && `nodeType $s[0]` != \"azCompWrite\") connectAttr -f ($s[0] + \".message\") ($n + \".input[0]\"); select -r $n; }"),
    ("compositing", "Combine", "Merge", "{ string $s[] = `ls -sl`; string $n = `createNode azCompMerge`; if (size($s) && gmatch(`nodeType $s[0]`, \"azComp*\") && `nodeType $s[0]` != \"azCompWrite\") connectAttr -f ($s[0] + \".message\") ($n + \".background[0]\"); if (size($s) > 1 && gmatch(`nodeType $s[1]`, \"azComp*\") && `nodeType $s[1]` != \"azCompWrite\") connectAttr -f ($s[1] + \".message\") ($n + \".foreground[0]\"); select -r $n; }"),
    ("compositing", "Colour", "Grade", "{ string $s[] = `ls -sl`; string $n = `createNode azCompGrade`; if (size($s) && gmatch(`nodeType $s[0]`, \"azComp*\") && `nodeType $s[0]` != \"azCompWrite\") connectAttr -f ($s[0] + \".message\") ($n + \".input[0]\"); select -r $n; }"),
    ("compositing", "Colour", "Keyer", "{ string $s[] = `ls -sl`; string $n = `createNode azCompKeyer`; if (size($s) && gmatch(`nodeType $s[0]`, \"azComp*\") && `nodeType $s[0]` != \"azCompWrite\") connectAttr -f ($s[0] + \".message\") ($n + \".input[0]\"); select -r $n; }"),
    ("compositing", "Channels", "Shuffle", "{ string $s[] = `ls -sl`; string $n = `createNode azCompShuffle`; if (size($s) && gmatch(`nodeType $s[0]`, \"azComp*\") && `nodeType $s[0]` != \"azCompWrite\") connectAttr -f ($s[0] + \".message\") ($n + \".input[0]\"); select -r $n; }"),
    ("compositing", "Filter", "Blur", "{ string $s[] = `ls -sl`; string $n = `createNode azCompBlur`; if (size($s) && gmatch(`nodeType $s[0]`, \"azComp*\") && `nodeType $s[0]` != \"azCompWrite\") connectAttr -f ($s[0] + \".message\") ($n + \".input[0]\"); select -r $n; }"),
    ("compositing", "Transform", "Transform", "{ string $s[] = `ls -sl`; string $n = `createNode azCompTransform`; if (size($s) && gmatch(`nodeType $s[0]`, \"azComp*\") && `nodeType $s[0]` != \"azCompWrite\") connectAttr -f ($s[0] + \".message\") ($n + \".input[0]\"); select -r $n; }"),
];

/// The scene's selection as a network shows it. Worked out on the nodes themselves, never on names: two objects of one
/// name under different groups are two nodes.
struct Marks<'a> {
    g: &'a Graph,
    selected: HashSet<NodeId>,
    /// Every node with something selected beneath it in the hierarchy.
    above: HashSet<NodeId>,
    /// The object a geometry network is of: selected, it lights the shape its network ends in.
    own: NodeId,
}

impl<'a> Marks<'a> {
    fn new(g: &'a Graph, context: &str, root: NodeId) -> Self {
        let selected: HashSet<NodeId> = g.selection().iter().copied().collect();
        let mut above = HashSet::new();
        for &id in &selected {
            let mut at = g.parent(id);
            while at != NO_NODE && above.insert(at) {
                at = g.parent(at);
            }
        }
        let own = if context == "geometry" && root != NO_NODE { as_object(g, root) } else { NO_NODE };
        Marks { g, selected, above, own }
    }

    /// A node is lit when it is selected, when anything folded into it is (a skeleton's joints), when it stands for an
    /// object and one of the object's shapes is, or when it is the shape an object's own network ends in and the object is.
    fn is_selected(&self, id: NodeId, folded: &[NodeId]) -> bool {
        let g = self.g;
        if self.selected.contains(&id) || folded.iter().any(|f| self.selected.contains(f)) {
            return true;
        }
        if dag::is_transform(g, id) && id != self.own && g.children(id).iter().any(|&c| dag::is_shape(g, c) && self.selected.contains(&c)) {
            return true;
        }
        self.own != NO_NODE && self.selected.contains(&self.own) && dag::shapes(g, self.own, false).contains(&id)
    }
}

/// The network of one context, as the view draws it. arg is JSON: {"context": key, "root": node or ""}.
/// Gives {context, root, crumbs: [[label, context, root]], contexts: [[key, label, count]], nodes: [{id, name, label,
/// type, edge, loose, home, info, display, bypass, selected, holds, dive: [context, root], select: [names], x, y}],
/// wires: [[from id, to id]]}. `loose` says the node is fed by the network and leads nowhere yet. `selected` says the scene's selection is this node or is folded into it; `holds` says
/// the selection is somewhere beneath it (a group with a selected object inside).
pub fn network(core: &Core, arg: &str) -> Value {
    network_of(&core.s.graph, arg)
}

/// `network` on a graph.
pub fn network_of(g: &Graph, arg: &str) -> Value {
    let parsed: Value = serde_json::from_str(arg).unwrap_or(json!({}));
    let context = parsed.get("context").and_then(Value::as_str).unwrap_or("scene");
    let context = CONTEXTS.iter().map(|(k, _)| *k).find(|k| *k == context).unwrap_or("scene");
    let root_name = parsed.get("root").and_then(Value::as_str).unwrap_or("");
    let mut root = if root_name.is_empty() { NO_NODE } else { g.find(root_name).ok().flatten().unwrap_or(NO_NODE) };
    // The geometry context needs an object: the first selected one, else the first there is.
    if context == "geometry" && root == NO_NODE {
        let has_geometry = |id: NodeId| dag::is_transform(g, id) && dag::shapes(g, id, false).into_iter().any(|s| !is_any(g, s, &["camera"]) && !is_any(g, s, LIGHT_TYPES));
        root = g.selection().iter().map(|&s| as_object(g, s)).find(|&s| has_geometry(s)).or_else(|| g.nodes().into_iter().find(|&id| has_geometry(id))).unwrap_or(NO_NODE);
    }
    // Materials goes into a material: its own network alone. A root that is not a material there (a deleted one, a
    // texture) shows the whole context.
    if context == "materials" && root != NO_NODE && !is_material(g, root) {
        root = NO_NODE;
    }
    let mut net = match context {
        "scene" => scene_net(g, root),
        "geometry" if root != NO_NODE => geometry_net(g, root),
        "geometry" => Net::new(g),
        c => member_net(g, c),
    };
    if context == "materials" && root != NO_NODE {
        keep_around(&mut net, &Item::Node(root));
    }
    let places = layout(&net, context == "compute", context == "materials");
    let marks = Marks::new(g, context, root);
    let id_of = |i: &Item| match i {
        Item::Node(n) => g.path(*n),
        Item::Anim(n) => format!("{}:animation", g.path(*n)),
        Item::Objects(n) => format!("{}:objects", g.path(*n)),
        Item::Override(l, k) => format!("{}:override{k}", g.path(*l)),
    };
    let nodes: Vec<Value> = net
        .items
        .iter()
        .map(|item| {
            let (x, y) = places.get(item).copied().unwrap_or((0.0, 0.0));
            let folded = net.folded.get(item).cloned().unwrap_or_default();
            match item {
                // Named by its group: a material dropped on it renders the group, and a click selects the objects.
                Item::Objects(n) => {
                    let objects: Vec<String> = folded.iter().map(|&o| g.path(o)).collect();
                    json!({"id": id_of(item), "name": g.path(*n), "label": format!("{} objects", objects.len()), "type": "objects",
                        "edge": true, "loose": false, "home": "scene", "info": format!("in {}", g.node(*n).map(|x| x.name()).unwrap_or("")),
                        "actions": [], "button": Value::Null, "rows": [],
                        "selected": folded.iter().any(|o| marks.is_selected(*o, &[])), "holds": false,
                        "display": Value::Null, "bypass": Value::Null, "dive": Value::Null, "select": objects, "x": x, "y": y})
                }
                // Named by its id, which no node has, so a wire dragged to it offers nothing; a click selects what it
                // overrides.
                Item::Override(l, k) => {
                    let adjusted = aztek_scene::render_layers::adjustments(g, *l).into_iter().find(|a| a.element == *k);
                    let (label, select) = adjusted.map(|a| (g.plug_name(&a.plug), vec![g.path(a.plug.node)])).unwrap_or_default();
                    let info = override_values(g, *l, *k).map(|(here, outside)| format!("{here}, outside {outside}")).unwrap_or_default();
                    json!({"id": id_of(item), "name": id_of(item), "label": label, "type": "override",
                        "edge": false, "loose": false, "home": "lighting", "info": info, "actions": override_actions(g, *l, *k), "button": Value::Null,
                        "rows": [], "selected": false, "holds": false,
                        "display": Value::Null, "bypass": Value::Null, "dive": Value::Null, "select": select, "x": x, "y": y})
                }
                Item::Anim(n) => {
                    let curves: Vec<String> = folded.iter().map(|&c| g.path(c)).collect();
                    json!({"id": id_of(item), "name": g.path(*n), "label": format!("{} animation", g.node(*n).map(|x| x.name()).unwrap_or("")), "type": "animation",
                        "edge": false, "home": "rig", "info": format!("{} curve{}", curves.len(), if curves.len() == 1 { "" } else { "s" }),
                        "selected": folded.iter().any(|c| marks.selected.contains(c)), "holds": false,
                        "display": Value::Null, "bypass": Value::Null, "dive": Value::Null, "select": curves, "x": x, "y": y})
                }
                Item::Node(n) => {
                    let node = g.node(*n);
                    let transform = dag::is_transform(g, *n);
                    let display = if transform { node.map(|x| json!(x.bool(DagNode::VISIBILITY))).unwrap_or(Value::Null) } else { Value::Null };
                    let bypass = if transform || dag::is_shape(g, *n) {
                        Value::Null
                    } else {
                        node.and_then(|x| x.ty().attr_index("nodeState").map(|i| json!(x.int(i) == 1))).unwrap_or(Value::Null)
                    };
                    let edge = net.boundary.contains(item);
                    let mut select = vec![g.path(*n)];
                    select.extend(folded.iter().map(|&c| g.path(c)));
                    select.dedup();
                    let selected = marks.is_selected(*n, &folded);
                    let loose = net.loose.contains(item);
                    let info = if loose { "leads nowhere yet".to_string() } else { info(g, *n, if edge { home(g, *n) } else { context }) };
                    json!({"id": id_of(item), "name": g.path(*n), "label": node.map(|x| x.name()).unwrap_or(""), "type": shown_type(g, *n),
                        "edge": edge, "loose": loose, "home": home(g, *n), "info": info, "actions": actions(g, *n), "button": button(g, *n), "rows": rows(g, *n),
                        "swatch": swatch(g, *n), "display": display, "bypass": bypass, "selected": selected, "holds": !selected && marks.above.contains(n),
                        "dive": dive(g, *n, context, root).map(|(c, r)| json!([c, r])).unwrap_or(Value::Null), "select": select, "x": x, "y": y})
                }
            }
        })
        .collect();
    let wires: Vec<Value> = net.wires.iter().map(|(a, b)| json!([id_of(a), id_of(b)])).collect();
    // The way here: the context, then each group down to the root.
    let label = CONTEXTS.iter().find(|(k, _)| *k == context).map(|(_, l)| *l).unwrap_or("Scene");
    let mut crumbs = vec![json!([label, context, ""])];
    if root != NO_NODE {
        let mut chain = vec![root];
        let mut at = g.parent(root);
        while at != NO_NODE {
            chain.push(at);
            at = g.parent(at);
        }
        let last = chain.len();
        for (k, id) in chain.into_iter().rev().enumerate() {
            let inner = if k + 1 == last { context } else { "scene" };
            crumbs.push(json!([g.node(id).map(|n| n.name()).unwrap_or(""), inner, g.path(id)]));
        }
        if context == "geometry" {
            crumbs[0] = json!(["Scene", "scene", ""]);
        }
    }
    let counts: Vec<Value> = CONTEXTS
        .iter()
        .map(|(k, l)| {
            let n = match *k {
                "scene" => scene_net(g, NO_NODE).items.len(),
                "geometry" => usize::from(root != NO_NODE && context == "geometry"),
                c => g.nodes().into_iter().filter(|&id| member(g, id, c)).count(),
            };
            json!([k, l, n])
        })
        .collect();
    let root_path = if root == NO_NODE { String::new() } else { g.path(root) };
    let tools: Vec<Value> = TOOLS
        .iter()
        .filter(|(c, ..)| *c == context)
        .filter(|(.., mel)| !(mel.contains("{root}") && root_path.is_empty()))
        .map(|(_, group, label, mel)| {
            let mut mel = mel.replace("{root}", &root_path);
            // Made inside a group, an object goes into it.
            if context == "scene" && !root_path.is_empty() && *label != "Group Selected" {
                mel = format!("{{ {mel}; string $made[] = `ls -sl -type transform`; if (size($made)) parent $made \"{root_path}\"; }}");
            }
            json!([group, label, mel])
        })
        .collect();
    let mut tools = tools;
    // What a context keeps at the top left of the view whatever the network shows: label and MEL. The menu has the
    // same entries.
    let mut bar: Vec<Value> = Vec::new();
    if context == "realtime" {
        let (label, mel) = if crate::rt_graph::playing() { ("Stop", "rtStop") } else { ("Play", "rtPlay") };
        bar.push(json!([label, mel]));
        bar.push(json!(["Build...", "{ string $d[] = `fileDialog2 -fileMode 3 -caption \"Build into\" -okCaption \"Build\"`; if (size($d)) print (`rtBuild -output $d[0]`); }"]));
        for b in &bar {
            tools.push(json!(["Play", b[0], b[1]]));
        }
        let group = |t: &str| match t {
            "azRtTime" | "azRtKey" | "azRtAxis" | "azRtMouse" => "Inputs",
            "azRtWave" | "azRtPulse" | "azRtRandom" | "azRtClone" => "Generators",
            "azRtCompare" | "azRtSwitch" | "azRtCounter" | "azRtLatch" | "azRtTimer" | "azRtDistance" => "Logic",
            _ => "Numbers",
        };
        for (t, _) in crate::rt_graph::TYPES {
            let label: String = t.trim_start_matches("azRt").to_string();
            tools.push(json!([group(t), label, format!("createNode {t}")]));
        }
    }
    if context == "materials" && root != NO_NODE {
        // Inside a material: its network in the Hypershade too.
        bar.push(json!(["Graph in UberShade", graph_in_hypershade(&root_path)]));
        tools.push(json!(["Material", "Graph in UberShade", graph_in_hypershade(&root_path)]));
    }
    if context == "ml" {
        // Every model of the catalog: one click makes its node and starts the download.
        for e in aztek_ml::catalog::CATALOG {
            let mel = format!("{{ string $m = `createNode azModel`; setAttr -type \"string\" ($m + \".source\") \"{}\"; modelFetch -node $m; }}", e.id);
            tools.push(json!(["Download a Model", format!("{} ({}, {} MB)", e.label, e.licence, e.megabytes), mel]));
        }
    }
    json!({"context": context, "root": root_path, "crumbs": crumbs, "contexts": counts, "nodes": nodes, "wires": wires, "tools": tools, "bar": bar, "busy": crate::ml::busy(), "scene": g.scene_serial()})
}

/// What a node of the Simulation network is to the dynamics: the node itself, the shape under it, or what acts on
/// its mesh. An object can be several (a mesh that is cloth and emits).
struct SimRole {
    field: Option<NodeId>,
    emitter: Option<NodeId>,
    particles: Option<NodeId>,
    cloth: Option<NodeId>,
    rigid: Option<NodeId>,
    collider: Option<NodeId>,
    solver: Option<NodeId>,
    mesh: bool,
}

impl SimRole {
    fn of(g: &Graph, id: NodeId) -> Self {
        use aztek_scene::dynamics as dy;
        let path = g.path(id);
        let find = |t: &str| aztek_scene::dyn_cmds::resolve(g, &path, &[t]);
        let mesh = if dag::is_transform(g, id) { dag::shape_of_type(g, id, "mesh").is_some() } else { type_name(g, id) == "mesh" };
        SimRole { field: find(dy::FIELD), emitter: find(dy::EMITTER), particles: find(dy::PARTICLES), cloth: find(dy::CLOTH), rigid: find(dy::RIGID), collider: find(dy::COLLIDER), solver: find(dy::SOLVER), mesh }
    }

    /// What fields act on and colliders are hit by.
    fn body(&self) -> Option<NodeId> {
        self.cloth.or(self.particles).or(self.rigid)
    }

    /// A mesh the dynamics do nothing with yet.
    fn plain_mesh(&self) -> bool {
        self.mesh && self.body().is_none() && self.collider.is_none()
    }
}

/// Whether any attribute of `from` is wired into `to`.
fn feeds(g: &Graph, from: NodeId, to: NodeId) -> bool {
    g.connections().iter().any(|(d, s)| s.node == from && d.node == to)
}

/// What a drag means between two nodes of the Simulation network: a field acting on a body, an emitter feeding
/// particles, a mesh the bodies hit or the particles leave, a mesh joining a solver, a constraint between two rigid
/// bodies. Each is the command the Dynamics menus run. A field, an emitter, a collider and a solver mean the same
/// whichever end the drag starts from; a constraint holds the first to the second.
fn simulation_options(g: &Graph, a: NodeId, b: NodeId, from: &str, to: &str, out: &mut Vec<(String, String)>) {
    let label = |id: NodeId| g.node(id).map(|n| n.name().to_string()).unwrap_or_default();
    let (ra, rb) = (SimRole::of(g, a), SimRole::of(g, b));
    let ends = [(a, from, &ra, b, to, &rb), (b, to, &rb, a, from, &ra)];
    // A field and what it moves.
    for (x, _, rx, y, yn, ry) in ends {
        let Some(field) = rx.field else { continue };
        let field_name = g.path(dag::transform_of(g, field));
        if let Some(body) = ry.body() {
            if feeds(g, field, body) {
                out.push((format!("Stop {} acting on {}", label(x), label(y)), format!("connectDynamic -d -f {field_name} {yn}")));
            } else {
                out.push((format!("{} acts on {}", label(x), label(y)), format!("connectDynamic -f {field_name} {yn}")));
            }
        } else if ry.plain_mesh() {
            out.push((format!("Make {} cloth, {} acting on it", label(y), label(x)), format!("{{ createCloth {yn}; connectDynamic -f {field_name} {yn}; }}")));
            out.push((format!("Make {} a rigid body, {} acting on it", label(y), label(x)), format!("{{ rigidBody -active {yn}; connectDynamic -f {field_name} {yn}; }}")));
        }
    }
    // An emitter and the particles it feeds.
    for (x, _, rx, y, yn, ry) in ends {
        let (Some(emitter), Some(particles)) = (rx.emitter, ry.particles) else { continue };
        if rx.particles == Some(particles) {
            continue;
        }
        let emitter_name = g.path(dag::transform_of(g, emitter));
        if feeds(g, emitter, particles) {
            out.push((format!("Stop {} emitting into {}", label(x), label(y)), format!("connectDynamic -d -em {emitter_name} {yn}")));
        } else {
            out.push((format!("{} emits into {}", label(x), label(y)), format!("connectDynamic -em {emitter_name} {yn}")));
        }
    }
    // A mesh the bodies hit. Everything in one solver meets already, so nothing is offered for a collider that is in
    // the body's solver.
    for (x, xn, rx, y, yn, ry) in ends {
        let Some(body) = ry.body() else { continue };
        if !rx.mesh || rx.body().is_some() {
            continue;
        }
        let solver = aztek_scene::dyn_cmds::solver_of(g, body);
        if rx.collider.is_some_and(|c| solver.is_some() && aztek_scene::dyn_cmds::solver_of(g, c) == solver) {
            continue;
        }
        out.push((format!("{} collides with {}", label(y), label(x)), format!("connectDynamic -c {xn} {yn}")));
    }
    // A mesh the particles leave from.
    for (x, xn, rx, y, yn, ry) in ends {
        if ry.particles.is_some() && rx.mesh && rx.particles.is_none() && rx.emitter.is_none() {
            out.push((format!("Emit {} from the surface of {}", label(y), label(x)), format!("emitter -type surface -particles {yn} {xn}")));
        }
    }
    // A mesh and a solver: what the mesh is to be in it.
    for (x, xn, rx, y, _, ry) in ends {
        let Some(solver) = ry.solver else { continue };
        if !rx.plain_mesh() {
            continue;
        }
        let solver_name = g.path(dag::transform_of(g, solver));
        for (what, cmd) in [("cloth", "createCloth"), ("a collider", "collider"), ("an active rigid body", "rigidBody -active"), ("a passive rigid body", "rigidBody -passive")] {
            out.push((format!("Make {} {what} in {}", label(x), label(y)), format!("{cmd} -solver {solver_name} {xn}")));
        }
    }
    // Two rigid bodies: the first held to the second.
    if ra.rigid.is_some() && rb.rigid.is_some() && ra.rigid != rb.rigid {
        for (what, kind) in [("Pin", "pin"), ("Hinge", "hinge"), ("Spring", "spring")] {
            out.push((format!("{what} {} to {}", label(a), label(b)), format!("dynamicConstraint -type {kind} {from} {to}")));
        }
    }
}

/// The most of one kind of thing (meshes, fields, bodies) a menu lists; the Search box narrows what is there.
const OFFER_MOST: usize = 40;

/// What dragging from a node of the Simulation network and letting go over nothing offers ([group, label, MEL]): what
/// can be added to that node, and what in the scene it can be wired to, the plain meshes included that the network
/// does not show. The same from either dot.
///
/// - cloth, particles or a rigid body: a new field of each kind acting on it, the scene's fields that do not yet,
///   and the meshes it can collide with; particles also a new emitter, the scene's emitters and the meshes to emit
///   from; a rigid body a nail.
/// - a field: the bodies it does not act on yet. An emitter: new particles, and the particles it does not feed yet.
/// - a solver: new particles in it.
/// - a mesh the dynamics do nothing with (it shows while selected): cloth, a collider, a rigid body, or particles off
///   its surface.
fn simulation_offers(g: &Graph, from: &str) -> Value {
    use aztek_scene::dynamics as dy;
    let Some(a) = g.find(from).ok().flatten() else { return json!([]) };
    let role = SimRole::of(g, a);
    let label = |id: NodeId| g.node(id).map(|n| n.name().to_string()).unwrap_or_default();
    let of_type = |t: &str| -> Vec<NodeId> { g.nodes().into_iter().filter(|&id| type_name(g, id) == t).collect() };
    // What a dynamics node is named by in a command and in a menu: its object when it is a shape.
    let object_name = |id: NodeId| g.path(as_object(g, id));
    // Meshes that are no body: what can be hit or emitted from. One entry per object, by name.
    let meshes = || -> Vec<NodeId> {
        let mut all: Vec<NodeId> = g.nodes().into_iter().filter(|&id| dag::is_transform(g, id) && dag::shape_of_type(g, id, "mesh").is_some() && id != as_object(g, a)).filter(|&id| SimRole::of(g, id).body().is_none()).collect();
        all.sort_by_key(|&id| g.path(id));
        all.truncate(OFFER_MOST);
        all
    };
    let mut out: Vec<Value> = Vec::new();
    if let Some(body) = role.body() {
        for (command, name) in FIELD_OFFERS {
            out.push(json!(["New Field", name, format!("{command} {from}")]));
        }
        for field in of_type(dy::FIELD).into_iter().filter(|&f| !feeds(g, f, body)).take(OFFER_MOST) {
            out.push(json!(["Fields in the Scene", format!("{} acts on {}", label(as_object(g, field)), label(a)), format!("connectDynamic -f {} {from}", object_name(field))]));
        }
        if role.particles.is_some() {
            // With a mesh selected the emitter command would emit from it: a new emitter here is a point.
            out.push(json!(["Emitters", "New Emitter", format!("{{ select -cl; emitter -type omni -particles {from}; }}")]));
            for emitter in of_type(dy::EMITTER).into_iter().filter(|&e| !feeds(g, e, body)).take(OFFER_MOST) {
                out.push(json!(["Emitters", format!("{} emits into {}", label(as_object(g, emitter)), label(a)), format!("connectDynamic -em {} {from}", object_name(emitter))]));
            }
        }
        if role.rigid.is_some() {
            out.push(json!(["Constraints", "Nail where it is", format!("dynamicConstraint -type nail {from}")]));
        }
        let solver = aztek_scene::dyn_cmds::solver_of(g, body);
        for mesh in meshes() {
            let collider = SimRole::of(g, mesh).collider;
            if collider.is_some_and(|c| solver.is_some() && aztek_scene::dyn_cmds::solver_of(g, c) == solver) {
                continue;
            }
            out.push(json!(["Colliders", format!("Collide with {}", label(mesh)), format!("connectDynamic -c {} {from}", g.path(mesh))]));
        }
        if role.particles.is_some() {
            for mesh in meshes().into_iter().filter(|&m| SimRole::of(g, m).emitter.is_none_or(|e| !feeds(g, e, body))) {
                out.push(json!(["Emit from a Surface", format!("Emit from the surface of {}", label(mesh)), format!("emitter -type surface -particles {from} {}", g.path(mesh))]));
            }
        }
    } else if let Some(field) = role.field {
        let mut bodies: Vec<NodeId> = [dy::CLOTH, dy::PARTICLES, dy::RIGID].iter().flat_map(|t| of_type(t)).filter(|&b| !feeds(g, field, b)).collect();
        bodies.truncate(OFFER_MOST);
        for body in bodies {
            // A body goes by the object it moves: the mesh a cloth feeds, the object a rigid body is of.
            let moved = match type_name(g, body).as_str() {
                dy::CLOTH => aztek_scene::deform::mesh_fed_by(g, body),
                dy::RIGID => g.find(&crate::pipeline::string(g, body, "object")).ok().flatten(),
                _ => None,
            };
            let object = as_object(g, moved.unwrap_or(body));
            out.push(json!(["Bodies", format!("{} acts on {}", label(a), label(object)), format!("connectDynamic -f {from} {}", g.path(object))]));
        }
    } else if let Some(emitter) = role.emitter {
        let emitter_name = object_name(emitter);
        out.push(json!(["Particles", "New Particles", format!("{{ string $made[] = `nParticle`; connectDynamic -em {emitter_name} $made[0]; }}")]));
        for particles in of_type(dy::PARTICLES).into_iter().filter(|&p| !feeds(g, emitter, p)).take(OFFER_MOST) {
            out.push(json!(["Particles", format!("{} emits into {}", label(a), label(as_object(g, particles))), format!("connectDynamic -em {emitter_name} {}", object_name(particles))]));
        }
    } else if let Some(solver) = role.solver {
        out.push(json!(["Particles", "New Particles", format!("nParticle -solver {}", object_name(solver))]));
    } else if role.plain_mesh() {
        for (what, command) in [("Cloth", "createCloth"), ("Collider", "collider"), ("Active Rigid Body", "rigidBody -active"), ("Passive Rigid Body", "rigidBody -passive")] {
            out.push(json!(["Make it", what, format!("{command} {from}")]));
        }
        out.push(json!(["Particles", "Emit Particles from its Surface", format!("{{ string $made[] = `nParticle`; emitter -type surface -particles $made[0] {from}; }}")]));
    }
    json!(out)
}

/// The field commands a body's port offers, and what the menu calls them.
const FIELD_OFFERS: &[(&str, &str)] = &[("gravity", "Gravity"), ("air", "Air"), ("drag", "Drag"), ("newton", "Newton"), ("radial", "Radial"), ("turbulence", "Turbulence"), ("uniform", "Uniform"), ("vortex", "Vortex"), ("volumeAxis", "Volume Axis")];

/// The plug a node's mesh leaves by: the one already wired into the network, else the one its type gives.
fn out_plug(g: &Graph, wires: &[(PlugRef, PlugRef)], inside: &HashSet<NodeId>, id: NodeId) -> Option<PlugRef> {
    wires.iter().find(|(s, d)| s.node == id && inside.contains(&d.node)).map(|(s, _)| *s).or(mesh_ports(g, id).1)
}

/// The edits from these nodes on down that work on every component of the mesh they have now, each with the `setAttr`
/// that says so (`f[*]`). An edit made on a whole object keeps the list of what the object had then; when the mesh
/// above it is about to change (a node put in before it, another feed), that list would leave the new faces out, so
/// it is first turned into the one that means all of them. An edit made on some components keeps them.
fn keep_whole(g: &Graph, wires: &[(PlugRef, PlugRef)], from: &[NodeId]) -> Vec<String> {
    use aztek_scene::history;
    let mut out = Vec::new();
    let mut stack = from.to_vec();
    let mut seen: HashSet<NodeId> = HashSet::new();
    while let Some(id) = stack.pop() {
        if !seen.insert(id) {
            continue;
        }
        stack.extend(wires.iter().filter(|(s, _)| s.node == id).map(|(_, d)| d.node));
        let Some(n) = g.node(id) else { continue };
        let Some(op) = history::op(&n.ty().name) else { continue };
        let Some(whole) = history::whole_components(op.kind) else { continue };
        let stored = n.data().string(history::INPUT_COMPONENTS);
        if history::is_whole(stored) {
            continue;
        }
        let Some(PlugValue::Mesh(Some(mesh))) = g.peek(&PlugRef::new(id, history::INPUT_POLYMESH as i32)) else { continue };
        let mut ids = history::parse_components(stored);
        ids.sort_unstable();
        ids.dedup();
        if !ids.is_empty() && ids == aztek_scene::components::all_ids(&mesh, op.kind) {
            out.push(format!("setAttr {}.inputComponents -type \"componentList\" 1 \"{whole}\"", g.path(id)));
        }
    }
    out.sort();
    out
}

/// The geometry tools that make an edit node: the ones that can be put anywhere in an object's history.
const EDIT_GROUP: &str = "Polygons";

/// A tool run so that its new node lands between `src` and what `dsts` are. An edit's command puts its node at the
/// end of the history (`base`, fed by `was`) and works out its components on the mesh it finds there, so the place
/// asked for is made the end while the command runs: the edit sees the mesh it will sit on, then the wires go back.
/// The edits after it that worked on their whole mesh are first told to go on doing so (`keep_whole`).
fn insert_mel(g: &Graph, wires: &[(PlugRef, PlugRef)], tool: &str, src: PlugRef, dsts: &[PlugRef], base: PlugRef, was: PlugRef) -> String {
    let mut lines = keep_whole(g, wires, &dsts.iter().map(|d| d.node).collect::<Vec<_>>());
    if was != src {
        lines.push(format!("connectAttr -f {} {}", g.plug_name(&src), g.plug_name(&base)));
    }
    lines.push(format!("string $made[] = `{tool}`"));
    for d in dsts.iter().filter(|d| **d != base) {
        lines.push(format!("connectAttr -f ($made[0] + \".output\") {}", g.plug_name(d)));
    }
    if !dsts.contains(&base) {
        lines.push(format!("connectAttr -f {} {}", g.plug_name(&was), g.plug_name(&base)));
    }
    format!("{{ {}; }}", lines.join("; "))
}

/// What dragging from a node's port and letting go over nothing offers: the nodes that can be added there, as the
/// Tab menu lists them ([group, label, MEL]). In Geometry, from the dot under a node it is the edits that can follow
/// it, from the dot above it the ones that can come before it, each landing in that place in the history and not at
/// its end; at the shape's own input it is everything the Tab menu has. Empty where nothing can be added.
/// arg is JSON: {"context": key, "root": object, "from": node, "side": "out" or "in"}.
pub fn offers(core: &Core, arg: &str) -> Value {
    let g = &core.s.graph;
    let parsed: Value = serde_json::from_str(arg).unwrap_or(json!({}));
    let text = |k: &str| parsed.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    if text("context") == "simulation" {
        return simulation_offers(g, &text("from"));
    }
    if text("context") == "materials" {
        return materials_offers(g, &text("from"));
    }
    if text("context") != "geometry" {
        return json!([]);
    }
    let (Some(root), Some(a)) = (g.find(&text("root")).ok().flatten(), g.find(&text("from")).ok().flatten()) else { return json!([]) };
    let object = as_object(g, root);
    let Some(shape) = dag::shapes(g, object, false).into_iter().next() else { return json!([]) };
    let inside = geometry_inside(g, root);
    if !inside.contains(&a) {
        return json!([]);
    }
    let wires = mesh_wires(g);
    let root_path = g.path(object);
    let plain = |mel: &str| mel.replace("{root}", &root_path);
    let tools = || TOOLS.iter().filter(|(c, group, ..)| *c == "geometry" && *group != "History");
    // The place asked for: what feeds it and what it feeds.
    let (src, dsts): (PlugRef, Vec<PlugRef>) = if text("side") == "in" {
        let Some(a_in) = mesh_ports(g, a).0 else { return json!([]) };
        match wires.iter().find(|(_, d)| *d == a_in) {
            Some((s, _)) => (*s, vec![a_in]),
            // A shape with no history yet: its first node is made the usual way.
            None if a == shape => return json!(tools().map(|(_, group, label, mel)| json!([group, label, plain(mel)])).collect::<Vec<_>>()),
            None => return json!([]),
        }
    } else {
        // Nothing follows the shape inside its own network.
        if a == shape {
            return json!([]);
        }
        let Some(out) = out_plug(g, &wires, &inside, a) else { return json!([]) };
        (out, wires.iter().filter(|(s, d)| *s == out && inside.contains(&d.node)).map(|(_, d)| *d).collect())
    };
    let at_end = mesh_ports(g, shape).0.is_some_and(|p| dsts == [p]);
    // Where an edit's command puts its node by itself: there the command alone is enough.
    let (base, was) = aztek_scene::modifiers::chain_base(g, shape);
    let lands_here = dsts == [base] && was == Some(src);
    // A place the shape's own output feeds cannot be made the end of its history: that would be a loop.
    let among_edits = !mesh_reaches(&wires, base.node, src.node);
    let out: Vec<Value> = tools()
        .filter_map(|(_, group, label, mel)| {
            let mel = plain(mel);
            if *group == EDIT_GROUP {
                match was {
                    _ if lands_here => Some(json!([group, label, mel])),
                    Some(was) if among_edits => Some(json!([group, label, insert_mel(g, &wires, &mel, src, &dsts, base, was)])),
                    _ => None,
                }
            } else if at_end {
                Some(json!([group, label, mel]))
            } else {
                None
            }
        })
        .collect();
    json!(out)
}

/// What dragging a wire from one node to another can mean in a context: label and MEL, the likeliest first. Empty when
/// it means nothing there. arg is JSON: {"context": key, "root": object (geometry), "from": node, "to": node}.
pub fn connect_options(core: &Core, arg: &str) -> Value {
    let g = &core.s.graph;
    let parsed: Value = serde_json::from_str(arg).unwrap_or(json!({}));
    let text = |k: &str| parsed.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let (context, from, to) = (text("context"), text("from"), text("to"));
    let (Some(a), Some(b)) = (g.find(&from).ok().flatten(), g.find(&to).ok().flatten()) else { return json!([]) };
    if a == b {
        return json!([]);
    }
    let ty = |id: NodeId| type_name(g, id);
    let mut out: Vec<(String, String)> = Vec::new();
    let both_objects = dag::is_transform(g, a) && dag::is_transform(g, b);
    if context == "lighting" {
        collection_options(g, a, b, &from, &to, &mut out);
    }
    if context == "simulation" {
        simulation_options(g, a, b, &from, &to, &mut out);
    }
    // A light filter onto a light, either way round: filter it, or stop.
    if context == "lighting" {
        layer_options(g, a, b, &from, &to, &mut out);
        filter_options(g, a, b, &mut out);
        filter_options(g, b, a, &mut out);
        if !out.is_empty() {
            return json!(out.into_iter().map(|(l, m)| json!([l, m])).collect::<Vec<_>>());
        }
    }
    match context.as_str() {
        "compute" | "ml" => {
            let is_output = |id: NodeId| crate::pipeline::OUTPUTS.contains(&ty(id).as_str());
            if is_output(a) && ty(b) == crate::pipeline::JOB {
                out.push(("Run in this job".into(), format!("connectAttr -na {from}.message {to}.outputs")));
            }
            // One output onto another: the second starts when the first is done. Not offered where it is so already,
            // or where the first already waits for the second, straight or through others.
            if is_output(a) && is_output(b) {
                let mut reached = vec![a];
                let mut at = 0;
                while at < reached.len() {
                    for n in crate::pipeline::after_of(g, reached[at]) {
                        if !reached.contains(&n) {
                            reached.push(n);
                        }
                    }
                    at += 1;
                }
                if !reached.contains(&b) && !crate::pipeline::after_of(g, b).contains(&a) {
                    out.push((format!("Start {to} after {from}"), format!("connectAttr -na {from}.message {to}.{}", crate::pipeline::AFTER)));
                }
            }
            if ty(a) == crate::ml::MODEL && ty(b) == crate::ml::INFER {
                out.push(("Run this model".into(), format!("connectAttr -f {from}.message {to}.model[0]")));
            }
            if ty(a) == crate::pipeline::DISPATCHER && ty(b) == crate::pipeline::JOB {
                out.push(("Dispatch this job".into(), format!("connectAttr -f {from}.message {to}.dispatcher[0]")));
            }
            if dag::is_transform(g, a) && ty(b) == crate::pipeline::CACHE_OUT {
                out.push(("Cache this object".into(), format!("connectAttr -na {from}.message {to}.objects")));
            }
            if dag::is_transform(g, a) && ty(b) == crate::pipeline::USD_OUT && !crate::pipeline::wired(g, b, "objects").contains(&a) {
                out.push(("Export this object".into(), format!("connectAttr -na {from}.message {to}.objects")));
            }
            if dag::is_transform(g, a) && ty(b) == crate::pipeline::RENDER_OUT && dag::shape_of_type(g, a, "camera").is_some() {
                out.push(("Render through this camera".into(), format!("setAttr -type \"string\" {to}.camera \"{from}\"")));
            }
            if dag::is_transform(g, a) && ty(b) == crate::pipeline::RENDER_OUT && aztek_usd::stages::proxy_named(g, &g.path(a)).is_some() {
                out.push(("Render by this stage's settings".into(), format!("setAttr -type \"string\" {to}.{} \"{from}\"", crate::stage_render_out::ATTR)));
            }
            if dag::is_transform(g, a) && ty(b) == crate::pipeline::PLAYBLAST_OUT && dag::shape_of_type(g, a, "camera").is_some() {
                out.push(("Playblast through this camera".into(), format!("setAttr -type \"string\" {to}.camera \"{from}\"")));
            }
        }
        "compositing" => {
            // An image goes down a wire into the next node's input; a Merge asks which of its two. Never round into
            // itself, and never out of a Write, which ends a network.
            let (ta, tb) = (ty(a), ty(b));
            if crate::comp::is_comp(&ta) && crate::comp::is_comp(&tb) && ta != crate::comp::WRITE && !crate::comp::upstream(g, a).contains(&b) {
                for attr in crate::comp::inputs_of(&tb) {
                    if crate::pipeline::wired(g, b, attr).first() == Some(&a) {
                        continue;
                    }
                    let label = match *attr {
                        "background" => format!("Into {to}'s background"),
                        "foreground" => format!("Onto {to}'s background, as its foreground"),
                        _ => format!("Feed {to} from {from}"),
                    };
                    out.push((label, format!("connectAttr -f {from}.message {to}.{attr}[0]")));
                }
            }
        }
        "realtime" => {
            let rt = |id: NodeId| crate::rt_graph::is_rt(&ty(id));
            if rt(a) && rt(b) {
                // Into each input of the other node that is a number and has nothing wired in yet.
                if let Some(n) = g.node(b) {
                    for attr in n.ty().attrs.iter().filter(|x| x.name != "out" && matches!(x.ty, aztek_scene::plug::PlugType::Float) && !x.has(aztek_scene::plug::flags::ARRAY)) {
                        out.push((format!("Into {}", attr.name), format!("connectAttr -f {from}.out {to}.{}", attr.name)));
                    }
                }
            } else if rt(a) && dag::is_transform(g, b) {
                for (label, attr) in [("Translate X", "tx"), ("Translate Y", "ty"), ("Translate Z", "tz"), ("Rotate X", "rx"), ("Rotate Y", "ry"), ("Rotate Z", "rz"), ("Scale X", "sx"), ("Scale Y", "sy"), ("Scale Z", "sz"), ("Visibility", "v")] {
                    out.push((format!("Drive {label}"), format!("connectAttr -f {from}.out {to}.{attr}")));
                }
            } else if dag::is_transform(g, a) && ty(b) == "azRtClone" {
                out.push(("Copy this object".into(), format!("connectAttr -f {from}.message {to}.source[0]")));
            } else if dag::is_transform(g, a) && ty(b) == "azRtDistance" {
                out.push(("Measure from this object".into(), format!("connectAttr -f {from}.message {to}.from[0]")));
                out.push(("Measure to this object".into(), format!("connectAttr -f {from}.message {to}.to[0]")));
            }
        }
        "geometry" => {
            // Inside one object, a wire is the mesh itself: the node dropped on takes its mesh from the node dragged from.
            let Some(root) = g.find(&text("root")).ok().flatten() else { return json!([]) };
            let inside = geometry_inside(g, root);
            if !inside.contains(&a) || !inside.contains(&b) {
                return json!([]);
            }
            let wires = mesh_wires(g);
            let (Some(a_out), Some(b_in)) = (out_plug(g, &wires, &inside, a), mesh_ports(g, b).0) else { return json!([]) };
            let name = |id: NodeId| g.node(id).map(|n| n.name().to_string()).unwrap_or_default();
            let fed_already = wires.contains(&(a_out, b_in));
            if !fed_already && !mesh_reaches(&wires, b, a) {
                let mut lines = keep_whole(g, &wires, &[b]);
                lines.push(format!("connectAttr -f {} {}", g.plug_name(&a_out), g.plug_name(&b_in)));
                out.push((format!("Feed {} from {}", name(b), name(a)), lines.join("; ")));
            }
        }
        "materials" => materials_options(g, a, b, &from, &to, &mut out),
        "scene" | "rig" | "lighting" | "simulation" if both_objects => {
            // A light and an object, either way round: light it, or stop lighting it.
            if context == "lighting" {
                let light_first = aztek_scene::lights::shape_of(g, a).is_some();
                let (light, object, lname, oname) = if light_first { (a, b, &from, &to) } else { (b, a, &to, &from) };
                if let Some(shape) = aztek_scene::lights::shape_of(g, light).filter(|_| lit_objects(g).contains(&object)) {
                    let table = aztek_scene::light_cmds::LinkTable::read(g);
                    if lights_what(g, &table, shape, &[object]).is_empty() {
                        out.push((format!("Light {oname}"), format!("lightlink -make -light {lname} -object {oname}")));
                    } else {
                        out.push((format!("Stop Lighting {oname}"), format!("lightlink -b -light {lname} -object {oname}")));
                    }
                }
            }
            if context == "scene" {
                out.push((format!("Parent under {from}"), format!("parent {to} {from}")));
            }
            for (label, cmd) in [("Parent Constrain", "parentConstraint -mo"), ("Point Constrain", "pointConstraint -mo"), ("Orient Constrain", "orientConstraint -mo"), ("Aim Constrain", "aimConstraint -mo"), ("Scale Constrain", "scaleConstraint -mo")] {
                out.push((label.into(), format!("{cmd} {from} {to}")));
            }
            if is_any(g, a, &["joint"]) && dag::shape_of_type(g, b, "mesh").is_some() {
                out.insert(0, ("Bind Skin".into(), format!("skinCluster {from} {to}")));
            }
        }
        _ => {}
    }
    json!(out.into_iter().map(|(l, m)| json!([l, m])).collect::<Vec<_>>())
}

/// A wire between an object (a light too) and a render layer, either way round, puts it in the layer or takes it out.
/// A layer that holds everything takes no edits, and two layers offer nothing.
fn layer_options(g: &Graph, a: NodeId, b: NodeId, from: &str, to: &str, out: &mut Vec<(String, String)>) {
    use aztek_scene::render_layers as rl;
    let (layer, other, lname, oname) = if rl::is_layer(g, b) {
        (b, a, to, from)
    } else if rl::is_layer(g, a) {
        (a, b, from, to)
    } else {
        return;
    };
    if rl::is_layer(g, other) || layer_holds_all(g, layer) || !dag::is_transform(g, other) {
        return;
    }
    if rl::members(g, layer).contains(&other) {
        out.push((format!("Take {oname} out of {lname}"), format!("editRenderLayerMembers -remove {lname} {oname}")));
    } else {
        out.push((format!("Add {oname} to {lname}"), format!("editRenderLayerMembers {lname} {oname}")));
    }
}

/// A wire between a light and a collection lights what it gathers or stops; one from an object to a collection adds
/// it, takes it out, or leaves it out of the pattern.
fn collection_options(g: &Graph, a: NodeId, b: NodeId, from: &str, to: &str, out: &mut Vec<(String, String)>) {
    use aztek_scene::collections as col;
    let (coll, other, cname, oname) = if col::is_collection(g, b) {
        (b, a, to, from)
    } else if col::is_collection(g, a) {
        (a, b, from, to)
    } else {
        return;
    };
    if col::is_collection(g, other) {
        return;
    }
    if let Some(shape) = aztek_scene::lights::shape_of(g, other) {
        let tr = dag::transform_of(g, shape);
        let linked = aztek_scene::light_cmds::pairs(g, aztek_scene::light_cmds::LinkKind::Link).iter().any(|&(l, o)| (l == tr || l == shape) && o == coll);
        if linked {
            out.push((format!("Stop Lighting {cname}"), format!("lightlink -b -light {oname} -object {cname}")));
        } else {
            out.push((format!("Light {cname}"), format!("lightlink -make -light {oname} -object {cname}")));
        }
    }
    // Only an object dragged onto the collection is put in or taken out; from the collection it is a light's wire.
    if coll != b || !dag::is_transform(g, other) {
        return;
    }
    let held = aztek_scene::object_sets::stored_members(g, coll).iter().any(|m| m.node == other);
    let gathered = col::gathered(g, coll).contains(&other);
    let short = g.node(other).map(|n| n.name().to_string()).unwrap_or_default();
    if held {
        out.push((format!("Take {oname} out of {cname}"), format!("sets -rm {cname} {oname}")));
    } else if gathered {
        let pattern = format!("{} -{short}", col::pattern(g, coll).trim());
        out.push((format!("Leave {oname} out of {cname}"), format!("collection -e -pattern \"{pattern}\" {cname}")));
    } else {
        out.push((format!("Add {oname} to {cname}"), format!("sets -add {cname} {oname}")));
    }
}

/// `baseColor` as a menu says it: Base Color.
fn words(attr: &str) -> String {
    let mut out = String::new();
    for (i, c) in attr.chars().enumerate() {
        if i == 0 {
            out.extend(c.to_uppercase());
        } else {
            if c.is_uppercase() {
                out.push(' ');
            }
            out.push(c);
        }
    }
    out
}

/// The numbers of a material a texture's alpha is most often wired into, where the material has them.
const FLOAT_INPUTS: &[&str] = &["base", "diffuse", "specular", "specularRoughness", "specular_roughness", "coat_roughness", "metalness", "transmission", "coat", "coatRoughness", "emission", "sheen", "roughness", "eccentricity", "reflectivity", "translucence"];
/// The nodes that make a bump or a normal from a texture.
const BUMPS: &[&str] = &["bump2d", "bump3d", "aiNormalMap", "aiBump2d", "aiBump3d"];

/// What a node of the Materials network is to a drag.
fn is_material(g: &Graph, id: NodeId) -> bool {
    g.node(id).is_some_and(|n| aztek_scene::shading::is_material_type(n.ty()))
}

/// An object that can be given a material: one with a mesh, a NURBS surface or another shape that renders.
fn takes_material(g: &Graph, id: NodeId) -> bool {
    dag::is_transform(g, id) && dag::shapes(g, id, false).into_iter().any(|s| is_any(g, s, &["mesh", "nurbsSurface", "subdiv"]))
}

fn has_attr(g: &Graph, id: NodeId, attr: &str) -> bool {
    g.node(id).is_some_and(|n| n.ty().attr_index(attr).is_some())
}

/// The inputs of a node a texture's colour can go into, its main colour first: colours that are inputs, shown and
/// not lists.
fn colour_inputs(g: &Graph, id: NodeId) -> Vec<String> {
    use aztek_scene::plug::flags;
    let Some(n) = g.node(id) else { return Vec::new() };
    let mut out: Vec<String> = n
        .ty()
        .attrs
        .iter()
        .filter(|x| matches!(x.ty, PlugType::Vec3) && x.has(flags::COLOR) && x.has(flags::INPUT) && !x.has(flags::OUTPUT) && !x.has(flags::HIDDEN) && !x.has(flags::ARRAY))
        .map(|x| x.name.clone())
        .collect();
    if let Some(main) = main_colour(g, id) {
        if let Some(at) = out.iter().position(|x| x == main) {
            let m = out.remove(at);
            out.insert(0, m);
        }
    }
    out
}

/// What a drag between two nodes of the Materials network means: a material onto an object (or an object dragged
/// onto a material or a group), a material into a shading group, a placement onto a texture, a bump into a material,
/// and a texture or utility into one of the colours or numbers of what it is dropped on. Each is the command the
/// Hypershade or the Attribute Editor runs for it.
fn materials_options(g: &Graph, a: NodeId, b: NodeId, from: &str, to: &str, out: &mut Vec<(String, String)>) {
    let label = |id: NodeId| g.node(id).map(|n| n.name().to_string()).unwrap_or_default();
    // A material or a group and an object, whichever end the drag starts from.
    for (x, xn, y, yn) in [(a, from, b, to), (b, to, a, from)] {
        if !takes_material(g, y) {
            continue;
        }
        if is_material(g, x) {
            out.push((format!("Assign {} to {}", label(x), label(y)), format!("hyperShade -assign {xn} {yn}")));
        } else if is_group(g, x) {
            out.push((format!("Put {} in {}", label(y), label(x)), format!("sets -e -forceElement {xn} {yn}")));
        }
    }
    if !out.is_empty() {
        return;
    }
    let ta = type_name(g, a);
    if is_material(g, a) && is_group(g, b) {
        out.push((format!("Render {} with {}", label(b), label(a)), format!("connectAttr -f {from}.outColor {to}.surfaceShader")));
        return;
    }
    if ta == "place2dTexture" && has_attr(g, b, "uvCoord") {
        // An image takes the placement's many wires, as the Hypershade makes them; a pattern its UV and filter size.
        let tb = type_name(g, b);
        let mel = if tb == "file" || tb == "psdFileTex" {
            format!("defaultNavigation -connectToExisting -source {from} -destination {to}")
        } else if has_attr(g, b, "uvFilterSize") {
            format!("connectAttr -f {from}.outUV {to}.uvCoord; connectAttr -f {from}.outUvFilterSize {to}.uvFilterSize")
        } else {
            format!("connectAttr -f {from}.outUV {to}.uvCoord")
        };
        out.push((format!("Place {}", label(b)), mel));
        return;
    }
    if ta == "place3dTexture" && has_attr(g, b, "placementMatrix") {
        out.push((format!("Place {}", label(b)), format!("connectAttr -f {from}.worldInverseMatrix[0] {to}.placementMatrix")));
        return;
    }
    if BUMPS.contains(&ta.as_str()) && has_attr(g, a, "outNormal") && has_attr(g, b, "normalCamera") {
        out.push((format!("Bump {}", label(b)), format!("connectAttr -f {from}.outNormal {to}.normalCamera")));
        return;
    }
    if is_material(g, a) || is_group(g, a) {
        return;
    }
    let tb = type_name(g, b);
    if ["bump2d", "bump3d", "aiBump2d", "aiBump3d"].contains(&tb.as_str()) && has_attr(g, a, "outAlpha") {
        let attr = if has_attr(g, b, "bumpMap") { "bumpMap" } else { "bumpValue" };
        out.push((format!("Bump from {}", label(a)), format!("connectAttr -f {from}.outAlpha {to}.{attr}")));
        return;
    }
    if tb == "aiNormalMap" && has_attr(g, a, "outColor") {
        out.push((format!("Normals from {}", label(a)), format!("connectAttr -f {from}.outColor {to}.input")));
        return;
    }
    let colour_out = ["outColor", "outValue"].into_iter().find(|x| has_attr(g, a, x));
    if let Some(src) = colour_out {
        for attr in colour_inputs(g, b) {
            out.push((format!("Into {}", words(&attr)), format!("connectAttr -f {from}.{src} {to}.{attr}")));
        }
    }
    if has_attr(g, a, "outAlpha") {
        for attr in FLOAT_INPUTS.iter().filter(|x| g.node(b).and_then(|n| n.ty().attr_index(x).map(|i| matches!(n.ty().attrs[i].ty, PlugType::Float))).unwrap_or(false)) {
            out.push((format!("Alpha into {}", words(attr)), format!("connectAttr -f {from}.outAlpha {to}.{attr}")));
        }
    }
}

/// The textures a drag from a material's dot to nothing offers to make: each made with its placement and wired into
/// the material's main colour.
fn materials_offers(g: &Graph, from: &str) -> Value {
    let Some(a) = g.find(from).ok().flatten() else { return json!([]) };
    let mut out: Vec<Value> = Vec::new();
    if is_material(g, a) {
        let Some(attr) = main_colour(g, a) else { return json!([]) };
        for (_, group, label, mel) in TOOLS.iter().filter(|(c, group, ..)| *c == "materials" && group.ends_with("Textures")) {
            // The tool's MEL ends by selecting the new texture: wired in before that.
            let made = mel.replacen("select -r $t; }", &format!("connectAttr -f ($t + \".outColor\") {from}.{attr}; select -r $t; }}"), 1);
            out.push(json!([format!("{group} into {}", words(attr)), label, made]));
        }
    } else if shading_class(g, a).is_some_and(|c| c.starts_with("texture/")) && has_attr(g, a, "outColor") {
        for (_, _, label, mel) in TOOLS.iter().filter(|(c, group, ..)| *c == "materials" && (*group == "Materials" || *group == "Harold")) {
            // The material's main colour, by its type: the word after -asShader in the tool.
            let ty = mel.split("-asShader ").nth(1).and_then(|r| r.split('`').next()).unwrap_or("").trim();
            let Some(attr) = aztek_scene::types::find(ty).and_then(|t| ["baseColor", "base_color", "color", "outColor"].into_iter().find(|x| t.attr_index(x).is_some())) else { continue };
            let made = mel.replacen("select -r $m; }", &format!("connectAttr -f {from}.outColor ($m + \".{attr}\"); select -r $m; }}"), 1);
            out.push(json!(["New Material from It", label, made]));
        }
    }
    json!(out)
}

/// The `contextView` command: shows a context in the window's Context View, or with -query lists a network's nodes
/// (or wires, as "from>to") for scripts.
pub fn register(s: &mut aztek_scene::session::Session) {
    use aztek_ops::{ArgType, CommandDef, CommandError, FlagDef};
    s.register(
        CommandDef::<aztek_scene::session::Session>::new(
            "contextView",
            "Shows a context in the Context View: scene, geometry, simulation, rig, materials, lighting, compute, ml or realtime, with -root the group (scene), object (geometry) or material (materials) it is of. With -nodes or -wires it lists that network instead (wires as \"from>to\") and shows nothing. Aztek's own.",
            |s, a| {
                let context = a.get("context").and_then(Value::as_str).unwrap_or("scene").to_string();
                if !CONTEXTS.iter().any(|(k, _)| *k == context) {
                    return Err(CommandError::new(format!("contextView: {context} is not a context: {}", CONTEXTS.iter().map(|(k, _)| *k).collect::<Vec<_>>().join(", "))));
                }
                let root = a.get("root").and_then(Value::as_str).unwrap_or("").to_string();
                if a.bool("nodes") || a.bool("wires") {
                    refresh_stage_lights(&mut s.graph);
                    let net = network_of(&s.graph, &json!({"context": context, "root": root}).to_string());
                    if a.bool("wires") {
                        return Ok(json!(net["wires"].as_array().into_iter().flatten().map(|w| format!("{}>{}", w[0].as_str().unwrap_or(""), w[1].as_str().unwrap_or(""))).collect::<Vec<_>>()));
                    }
                    return Ok(json!(net["nodes"].as_array().into_iter().flatten().map(|n| n["id"].as_str().unwrap_or("").to_string()).collect::<Vec<_>>()));
                }
                crate::core::push_ui_request(format!("contextView|{context}|{root}"));
                Ok(Value::Null)
            },
        )
        .undoable(false)
        .flag(FlagDef::new("context", "c", ArgType::String, Value::Null, "The context's key."))
        .flag(FlagDef::new("root", "r", ArgType::String, Value::Null, "The group (scene), object (geometry) or material (materials) the network is of."))
        .flag(FlagDef::new("nodes", "n", ArgType::Bool, Value::Null, "List the network's nodes."))
        .flag(FlagDef::new("wires", "w", ArgType::Bool, Value::Null, "List the network's wires.")),
    );
}
