//! The commands scripts call on a render setup (Mantis, Lighting 6.1d3b2): `renderSetup -query -renderLayers`,
//! `renderSetupLegacyLayer`, `renderSetupFind` and `renderSetupSelect`. The reference's render setup plug-in registers
//! them; Aztek's `aztekRenderSetup` built-in plug-in does (aztek_host/src/builtin_plugins.rs).
//!
//! They read the setup's nodes as render_setup.rs does. Written from the reference's documented interface and from how
//! its own scripts call them (the Outliner's Find in Render Layers, the Outliner's render layer filters); not checked
//! against the reference itself here.
//!
//! - `renderSetup -query -renderLayers`: the setup's layers by name, in the order of its list. A layer taken out of the
//!   list (detached) is not one of them.
//! - `renderSetupLegacyLayer layer`: the render layer a setup layer drives (`rs_` and its name in files).
//! - `renderSetupFind objects -inRenderLayers layer ... -includeLayers`: the collections, in those layers (every layer
//!   when none is named), that pick an object or a node above it; with `-includeLayers`, each layer that has one is
//!   listed before its collections.
//! - `renderSetupSelect items -additive -deselect`: makes the setup's layers, collections and overrides the selection
//!   (adds them, takes them out). The selection is the scene's, which the Lighting context and the Render Setup window
//!   show. `-query -renderLayers` (and `-collections`, `-overrides`) lists the selected ones.
//! - `renderLayerMembers objects -renderLayers layer ... -notIn`: the objects that are in any of the layers (with
//!   `-notIn`, in none of them), as given. A setup layer holds what its collections that are on pick, and what is
//!   under that; a render layer (the default one, one made with `createRenderLayer`) holds its members as
//!   render_layers.rs says. The Outliner's render layer filters call it.
//!
//! `window_state` is the Render Setup window's snapshot (Lighting 6.1d3b3): the setup as a tree, read the same way.
//! `renderSetupHighlight objects` has the window mark the collections that pick those objects (or a node above them),
//! as the Outliner's Find in Render Layers asks; with no objects it marks none.

use std::collections::HashSet;

use aztek_ops::{fail, ArgType as T, Args, CmdResult, CommandDef, CommandError, Commands, FlagDef};
use serde_json::{json, Value};

use crate::graph::{Graph, SelectMode};
use crate::plug::NodeId;
use crate::render_layers as rl;
use crate::render_setup as rs;
use crate::session::Session;

/// The command names, for the built-in plug-in that registers them.
pub const COMMANDS: &[&str] = &["renderSetup", "renderSetupLegacyLayer", "renderSetupFind", "renderSetupSelect", "renderLayerMembers", "renderSetupHighlight"];

thread_local! {
    /// The objects `renderSetupHighlight` named last, by path: the Render Setup window marks the collections that pick
    /// them. Window state only: not undone, not saved.
    static HIGHLIGHT: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The suffix the reference's Outliner menu leaves on the last layer it names (`"... " + layers + "-includeLayers"`,
/// with no space before the flag), read here as that flag.
const GLUED_INCLUDE: &str = "-includeLayers";

fn ty(g: &Graph, id: NodeId) -> String {
    g.node(id).map(|n| n.ty().name.clone()).unwrap_or_default()
}

fn is_collection(g: &Graph, id: NodeId) -> bool {
    rs::is_collection(g, id)
}

fn is_override(g: &Graph, id: NodeId) -> bool {
    rs::OVERRIDES.contains(&ty(g, id).as_str())
}

fn is_layer(g: &Graph, id: NodeId) -> bool {
    ty(g, id) == rs::LAYER
}

/// The scene's render setup layers, in the order of the setup's list (every `renderSetup` node's, in node order).
pub fn listed_layers(g: &Graph) -> Vec<NodeId> {
    let mut out = Vec::new();
    for setup in g.nodes().into_iter().filter(|&n| ty(g, n) == rs::SETUP) {
        out.extend(rs::children(g, setup).into_iter().filter(|&n| is_layer(g, n)));
    }
    out
}

/// A layer's collections, depth first in list order, each before the collections under it.
pub fn collections_of(g: &Graph, layer: NodeId) -> Vec<NodeId> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    fn walk(g: &Graph, list: NodeId, out: &mut Vec<NodeId>, seen: &mut HashSet<NodeId>) {
        for c in rs::children(g, list) {
            if is_collection(g, c) && seen.insert(c) {
                out.push(c);
                walk(g, c, out, seen);
            }
        }
    }
    walk(g, layer, &mut out, &mut seen);
    out
}

fn node_arg(g: &Graph, name: &str, cmd: &str) -> CmdResult<NodeId> {
    match g.find(name) {
        Ok(Some(id)) => Ok(id),
        Ok(None) => fail!("{cmd}: no object matches name: {name}"),
        Err(e) => fail!("{cmd}: {name}: {e}"),
    }
}

fn layer_arg(g: &Graph, name: &str, cmd: &str) -> CmdResult<NodeId> {
    let id = node_arg(g, name, cmd)?;
    if !is_layer(g, id) {
        fail!("{cmd}: {name} is not a render setup layer");
    }
    Ok(id)
}

fn names(g: &Graph, ids: &[NodeId]) -> Value {
    json!(ids.iter().map(|&i| g.path(i)).collect::<Vec<_>>())
}

fn strings(a: &Args, flag: &str) -> Vec<String> {
    match a.get(flag) {
        Some(Value::String(s)) => vec![s.clone()],
        Some(Value::Array(v)) => v.iter().filter_map(|x| x.as_str().map(str::to_string)).collect(),
        _ => Vec::new(),
    }
}

fn find(s: &mut Session, a: &Args) -> CmdResult {
    let g = &s.graph;
    let mut include = a.bool("includeLayers");
    let mut layer_names = Vec::new();
    // With one layer, the reference's Outliner menu glues -includeLayers to the flag's own value.
    for name in strings(a, "inRenderLayers") {
        match name.strip_suffix(GLUED_INCLUDE) {
            Some(stem) => {
                include = true;
                if !stem.is_empty() {
                    layer_names.push(stem.to_string());
                }
            }
            None => layer_names.push(name),
        }
    }
    let mut objects = Vec::new();
    for word in a.named() {
        if let Some(stem) = word.strip_suffix(GLUED_INCLUDE) {
            include = true;
            if !stem.is_empty() {
                layer_names.push(stem.to_string());
            }
            continue;
        }
        // A word naming a setup layer goes with -inRenderLayers: a selector never picks the setup's own nodes, so it
        // cannot be an object asked about. MEL gives the flag only the first of several names.
        if a.has("inRenderLayers") {
            if let Ok(Some(id)) = g.find(&word) {
                if is_layer(g, id) {
                    layer_names.push(word);
                    continue;
                }
            }
        }
        objects.push(node_arg(g, &word, "renderSetupFind")?);
    }
    if objects.is_empty() {
        fail!("renderSetupFind: name the objects to find");
    }
    let layers: Vec<NodeId> = if layer_names.is_empty() {
        listed_layers(g)
    } else {
        let mut v = Vec::new();
        for n in &layer_names {
            let id = layer_arg(g, n, "renderSetupFind")?;
            if !v.contains(&id) {
                v.push(id);
            }
        }
        v
    };
    let mut out = Vec::new();
    for layer in layers {
        let mut found = Vec::new();
        for c in collections_of(g, layer) {
            let mut within: HashSet<NodeId> = HashSet::new();
            for p in rs::picks(g, c) {
                within.insert(p);
                within.extend(g.descendants(p));
            }
            if objects.iter().any(|o| within.contains(o)) {
                found.push(c);
            }
        }
        if !found.is_empty() {
            if include {
                out.push(layer);
            }
            out.extend(found);
        }
    }
    Ok(names(g, &out))
}

fn select(s: &mut Session, a: &Args) -> CmdResult {
    if a.bool("query") {
        let g = &s.graph;
        let pick: fn(&Graph, NodeId) -> bool = if crate::anim::queried(a, &["renderLayers"]) {
            is_layer
        } else if crate::anim::queried(a, &["collections"]) {
            is_collection
        } else if crate::anim::queried(a, &["overrides"]) {
            is_override
        } else {
            fail!("renderSetupSelect: name a flag to query: -renderLayers, -collections or -overrides")
        };
        let ids: Vec<NodeId> = g.selection().iter().copied().filter(|&i| pick(g, i)).collect();
        return Ok(names(g, &ids));
    }
    if a.bool("additive") && a.bool("deselect") {
        fail!("renderSetupSelect: -additive and -deselect cannot be used together");
    }
    let mut ids = Vec::new();
    for word in a.named() {
        let id = node_arg(&s.graph, &word, "renderSetupSelect")?;
        if !(is_layer(&s.graph, id) || is_collection(&s.graph, id) || is_override(&s.graph, id)) {
            fail!("renderSetupSelect: {word} is not a render setup layer, collection or override");
        }
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    let mode = if a.bool("deselect") {
        SelectMode::Remove
    } else if a.bool("additive") {
        SelectMode::Add
    } else {
        SelectMode::Replace
    };
    s.graph.select(&ids, mode);
    Ok(Value::Null)
}

/// What a layer holds, for asking about objects: a setup layer's members by what its collections pick now (None for a
/// render layer, which render_layers.rs answers for).
fn setup_members(g: &mut Graph, layer: NodeId) -> Option<HashSet<NodeId>> {
    if !is_layer(g, layer) {
        return None;
    }
    let mut warnings = Vec::new();
    Some(rs::resolve(g, layer, &mut warnings).members.into_iter().collect())
}

/// Whether the layer holds the object or a node above it.
fn holds(g: &Graph, layer: NodeId, members: &Option<HashSet<NodeId>>, id: NodeId) -> bool {
    let Some(members) = members else { return crate::render_layers::contains(g, layer, id) };
    let mut n = id;
    let mut steps = 0;
    while n != crate::plug::NO_NODE && steps < 4096 {
        if members.contains(&n) {
            return true;
        }
        n = g.parent(n);
        steps += 1;
    }
    false
}

fn layer_members(s: &mut Session, a: &Args) -> CmdResult {
    let mut layer_names = strings(a, "renderLayers");
    let mut words = Vec::new();
    for word in a.named() {
        // As with renderSetupFind: a further layer after the flag's first one is a layer, not an object.
        if a.has("renderLayers") {
            if let Ok(Some(id)) = s.graph.find(&word) {
                if is_layer(&s.graph, id) || crate::render_layers::is_layer(&s.graph, id) {
                    layer_names.push(word);
                    continue;
                }
            }
        }
        words.push(word);
    }
    if layer_names.is_empty() {
        fail!("renderLayerMembers: name the layers with -renderLayers");
    }
    let mut layers = Vec::new();
    for n in &layer_names {
        let id = node_arg(&s.graph, n, "renderLayerMembers")?;
        if !(is_layer(&s.graph, id) || crate::render_layers::is_layer(&s.graph, id)) {
            fail!("renderLayerMembers: {n} is not a render layer");
        }
        if !layers.contains(&id) {
            layers.push(id);
        }
    }
    let not_in = a.bool("notIn");
    let held: Vec<(NodeId, Option<HashSet<NodeId>>)> = layers.iter().map(|&l| (l, setup_members(&mut s.graph, l))).collect();
    let mut out = Vec::new();
    for word in words {
        let id = node_arg(&s.graph, &word, "renderLayerMembers")?;
        let inside = held.iter().any(|(l, m)| holds(&s.graph, *l, m, id));
        if inside != not_in {
            out.push(word);
        }
    }
    Ok(json!(out))
}

fn flag(name: &str, short: &str, ty: T, default: Value, doc: &str) -> FlagDef {
    FlagDef::new(name, short, ty, default, doc)
}

pub fn register(c: &mut Commands<Session>) {
    c.register(
        CommandDef::<Session>::new(
            "renderSetup",
            "The render setup: -query -renderLayers names its layers, in the order of its list.",
            |s, a| {
                if !a.bool("query") {
                    fail!("renderSetup: use -query with -renderLayers");
                }
                if !crate::anim::queried(a, &["renderLayers"]) {
                    fail!("renderSetup: name a flag to query: -renderLayers");
                }
                let ids = listed_layers(&s.graph);
                Ok(names(&s.graph, &ids))
            },
        )
        .undoable(false)
        .flag(flag("query", "q", T::Bool, json!(false), "Query the flag named."))
        .flag(flag("queried", "", T::List, Value::Null, "Flags asked about in query mode."))
        .flag(flag("renderLayers", "rl", T::Bool, json!(false), "With -query: the render setup's layers.")),
    );

    c.register(
        CommandDef::<Session>::new(
            "renderSetupLegacyLayer",
            "The render layer a render setup layer drives, by name.",
            |s, a| {
                let Some(name) = a.named().into_iter().next() else { fail!("renderSetupLegacyLayer: name a render setup layer") };
                let layer = layer_arg(&s.graph, &name, "renderSetupLegacyLayer")?;
                match rs::legacy_layer(&s.graph, layer) {
                    Some(l) => Ok(json!(s.graph.path(l))),
                    None => Err(CommandError::new(format!("renderSetupLegacyLayer: {name} drives no render layer"))),
                }
            },
        )
        .undoable(false)
        .positional("render setup layer"),
    );

    c.register(
        CommandDef::<Session>::new(
            "renderSetupFind",
            "The collections that pick the objects or a node above them, in the layers named with -inRenderLayers (every \
             layer when none is). With -includeLayers each layer that has one comes before its collections.",
            find,
        )
        .undoable(false)
        .positional("objects")
        .flag(flag("inRenderLayers", "irl", T::List, Value::Null, "A render setup layer to look in. Repeat it.").multi(1))
        .flag(flag("includeLayers", "il", T::Bool, json!(false), "List each layer before its collections.")),
    );

    c.register(
        CommandDef::<Session>::new(
            "renderSetupSelect",
            "Select render setup layers, collections and overrides (replacing the selection, adding with -additive, taking \
             out with -deselect). -query -renderLayers, -collections or -overrides lists the selected ones.",
            select,
        )
        .positional("layers, collections or overrides")
        .flag(flag("query", "q", T::Bool, json!(false), "Query the flag named."))
        .flag(flag("queried", "", T::List, Value::Null, "Flags asked about in query mode."))
        .flag(flag("additive", "a", T::Bool, json!(false), "Add to the selection."))
        .flag(flag("deselect", "d", T::Bool, json!(false), "Take them out of the selection."))
        .flag(flag("renderLayers", "rl", T::Bool, json!(false), "With -query: the selected render setup layers."))
        .flag(flag("collections", "c", T::Bool, json!(false), "With -query: the selected collections."))
        .flag(flag("overrides", "o", T::Bool, json!(false), "With -query: the selected overrides.")),
    );

    c.register(
        CommandDef::<Session>::new(
            "renderSetupHighlight",
            "Has the Render Setup window mark the collections that pick the objects or a node above them. With no objects, \
             it marks none.",
            |s, a| {
                let mut paths = Vec::new();
                for word in a.named() {
                    let id = node_arg(&s.graph, &word, "renderSetupHighlight")?;
                    let p = s.graph.full_path(id);
                    if !paths.contains(&p) {
                        paths.push(p);
                    }
                }
                HIGHLIGHT.with(|h| *h.borrow_mut() = paths);
                Ok(Value::Null)
            },
        )
        .undoable(false)
        .positional("objects"),
    );

    c.register(
        CommandDef::<Session>::new(
            "renderLayerMembers",
            "The objects that are in any of the render layers named with -renderLayers (with -notIn, in none of them), as \
             given. A render setup layer holds what its collections pick and what is under that.",
            layer_members,
        )
        .undoable(false)
        .positional("objects")
        .flag(flag("renderLayers", "rl", T::List, Value::Null, "A render setup layer or render layer. Repeat it.").multi(1))
        .flag(flag("notIn", "n", T::Bool, json!(false), "The objects in none of the layers instead.")),
    );
}

/// Most objects a collection's entry in the window's snapshot names; the count says how many it picks in all.
const PICKED_SHOWN: usize = 200;

fn plug_json(g: &Graph, id: NodeId, attr: &str) -> Value {
    g.plug(&format!("{}.{attr}", g.path(id))).ok().and_then(|p| g.peek(&p)).map(|v| crate::plug::to_json(&v)).unwrap_or(Value::Null)
}

fn window_item(g: &Graph, id: NodeId, current: Option<NodeId>, lit: &HashSet<NodeId>, seen: &mut HashSet<NodeId>) -> Value {
    let t = ty(g, id);
    let kind = match t.as_str() {
        rs::LAYER => "layer",
        rs::COLLECTION => "collection",
        rs::SETTINGS_COLLECTION => "renderSettingsCollection",
        rs::LIGHTS_COLLECTION => "lightsCollection",
        rs::LIGHTS_CHILD => "lightsChildCollection",
        rs::AOV_COLLECTION => "aovCollection",
        rs::AOV_CHILD => "aovChildCollection",
        rs::ABS_OVERRIDE => "absOverride",
        rs::ABS_UNIQUE_OVERRIDE => "absUniqueOverride",
        rs::REL_OVERRIDE => "relOverride",
        rs::REL_UNIQUE_OVERRIDE => "relUniqueOverride",
        _ => "notApplied",
    };
    let mut o = json!({"name": g.path(id), "type": t, "kind": kind, "on": rs::on(g, id), "enabled": rs::enabled(g, id)});
    match kind {
        "layer" => {
            let legacy = rs::legacy_layer(g, id);
            o["legacy"] = legacy.map_or(Value::Null, |l| json!(g.path(l)));
            o["visible"] = json!(legacy.is_some() && legacy == current);
            o["renderable"] = legacy.map_or(json!(false), |l| json!(plug_json(g, l, "renderable").as_bool().unwrap_or(true)));
        }
        k if rs::COLLECTIONS.contains(&k) => {
            match rs::selector(g, id) {
                // An AOV child collection's selector names one AOV node.
                Some(sel) if g.node(sel).is_some_and(|n| n.ty().name == rs::AOV_SELECTOR) => {
                    o["selector"] = json!({"name": g.path(sel), "aov": plug_json(g, sel, "arnoldAOVNodeName").as_str().unwrap_or("")});
                }
                Some(sel) => {
                    let (pattern, named, filter) = rs::selector_parts(g, sel);
                    o["selector"] = json!({"name": g.path(sel), "pattern": pattern, "staticSelection": named, "typeFilter": filter});
                }
                None => o["selector"] = Value::Null,
            }
            let picked = rs::picks(g, id);
            o["picks"] = json!(picked.len());
            o["highlighted"] = json!(!lit.is_empty() && picked.iter().any(|&p| lit.contains(&p) || g.descendants(p).iter().any(|d| lit.contains(d))));
            o["picked"] = names(g, &picked.into_iter().take(PICKED_SHOWN).collect::<Vec<_>>());
        }
        "absOverride" | "absUniqueOverride" | "relOverride" | "relUniqueOverride" => {
            let (attr, target, _) = rs::override_parts(g, id);
            o["attribute"] = json!(attr);
            o["target"] = target.map_or(Value::Null, Value::String);
            // A value and its kind (a whole number and a number with nothing after the point read the same in JSON):
            // an absolute override's `attrValue`, a relative one's `multiply` and `offset`.
            let parts: &[&str] = if kind.starts_with("rel") { &["multiply", "offset"] } else { &["attrValue"] };
            for &part in parts {
                let key = if part == "attrValue" { "value" } else { part };
                o[key] = plug_json(g, id, part);
                o[format!("{key}Type")] = json!(match g.plug(&format!("{}.{part}", g.path(id))).ok().and_then(|p| g.peek(&p)) {
                    Some(crate::plug::PlugValue::Bool(_)) => "bool",
                    Some(crate::plug::PlugValue::Int(_)) => "int",
                    Some(crate::plug::PlugValue::Float(_)) => "float",
                    Some(crate::plug::PlugValue::Vec3(_)) => "float3",
                    Some(crate::plug::PlugValue::String(_)) => "string",
                    Some(_) => "other",
                    None => "none",
                });
            }
        }
        _ => {}
    }
    if kind == "layer" || rs::COLLECTIONS.contains(&kind) {
        let mut children = Vec::new();
        for c in rs::children(g, id) {
            let shown = rs::is_shown(g, c) && !is_layer(g, c) || rs::is_not_applied(g, c);
            if shown && seen.insert(c) {
                children.push(window_item(g, c, current, lit, seen));
            }
        }
        o["children"] = Value::Array(children);
    }
    o
}

/// The Render Setup window's snapshot: the setup's layers in the order of its list, each with its collections and
/// overrides in theirs (a node met twice, as in lists that loop, is shown once), which layer is visible, and which of
/// the setup's nodes are selected. A collection names what it picks now, the first 200 of them.
pub fn window_state(g: &Graph) -> Value {
    let current = rl::current(g);
    let lit: HashSet<NodeId> = HIGHLIGHT.with(|h| h.borrow().iter().filter_map(|p| g.find(p).ok().flatten()).collect());
    let mut seen = HashSet::new();
    let mut layers = Vec::new();
    for l in listed_layers(g) {
        if seen.insert(l) {
            layers.push(window_item(g, l, current, &lit, &mut seen));
        }
    }
    let visible_setup = current.and_then(|c| rs::setup_layer_of(g, c));
    let selected: Vec<NodeId> = g.selection().iter().copied().filter(|&i| is_layer(g, i) || is_collection(g, i) || is_override(g, i)).collect();
    json!({
        "hasSetup": g.nodes().into_iter().any(|n| ty(g, n) == rs::SETUP),
        "layers": layers,
        "sceneVisible": visible_setup.is_none(),
        "currentRenderLayer": current.map_or(Value::Null, |c| json!(g.path(c))),
        "selected": names(g, &selected),
        "highlighted": names(g, &lit.into_iter().collect::<Vec<_>>()),
    })
}
