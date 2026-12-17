//! The reference's render layers (Mantis, Lighting 6.1d1): a `renderLayer` node holds a layer's members and its
//! adjustments, and the render layer manager's `currentRenderLayer` says which layer is current.
//!
//! - Members: an object is in a layer when its `message` is connected to the layer's `dagSetMembers`. A layer's
//!   descendants are in it with it. `defaultRenderLayer`, and any layer whose `global` is on, holds every object.
//! - Adjustments: element `k` of a layer's `adjustments` has the adjusted plug connected into `adjustments[k].plug` and
//!   the layer's value for it in `adjustments[k].value`, a text that keeps the value's type (`f 0.5`, `v 1 0 0`,
//!   `b 1`, `i 3`, `s text`). Files hold the value as the reference writes it (`setAttr ".adjs[0].val" 0.5`).
//! - The scene's plugs always hold the current layer's values. While a layer other than the default is current,
//!   `defaultRenderLayer`'s adjustments hold the values each plug that layer adjusts has outside it, and switching
//!   back puts them back. Changing an adjusted plug while its layer is current changes the layer's value.
//! - What renders, and what the viewport draws, is the current layer's members (`in_current`); lights too.

use std::cell::RefCell;
use std::collections::HashSet;

use aztek_ops::{fail, objects, ArgType as T, Args, CmdResult, CommandDef, CommandError, Commands, FlagDef};
use serde_json::{json, Value};

use crate::graph::Graph;
use crate::plug::{flags, AttrDef, NodeId, PlugRef, PlugType, PlugValue, NO_NODE};
use crate::session::Session;

pub const TYPE: &str = "renderLayer";
pub const DEFAULT: &str = "defaultRenderLayer";
pub const MANAGER: &str = "renderLayerManager";
pub const MEMBERS: &str = "dagSetMembers";
pub const ADJ_PLUG: &str = "adjustments.plug";
pub const ADJ_VALUE: &str = "adjustments.value";

/// The attributes the scene's own table of the type leaves out: members and adjustments.
pub fn extra_attrs() -> Vec<AttrDef> {
    vec![
        AttrDef {
            name: MEMBERS.into(),
            short_name: "dsm".into(),
            ty: PlugType::Int,
            default_value: PlugValue::Int(0),
            flags: flags::INPUT | flags::ARRAY | flags::MESSAGE | flags::HIDDEN,
            doc: "The layer's members, each object's message connected here.".into(),
            ..Default::default()
        },
        AttrDef {
            name: ADJ_PLUG.into(),
            short_name: "adjs.plg".into(),
            ty: PlugType::Int,
            default_value: PlugValue::Int(0),
            flags: flags::INPUT | flags::ARRAY | flags::MESSAGE | flags::ANY_VALUE | flags::HIDDEN,
            doc: "An adjusted plug, connected here.".into(),
            ..Default::default()
        },
        AttrDef {
            name: ADJ_VALUE.into(),
            short_name: "adjs.val".into(),
            ty: PlugType::String,
            default_value: PlugValue::String(String::new()),
            flags: flags::INPUT | flags::ARRAY | flags::STORABLE | flags::HIDDEN,
            doc: "The layer's value for the plug beside it, as text with its type first: f 0.5, v 1 0 0, b 1, i 3, s text."
                .into(),
            ..Default::default()
        },
    ]
}

fn attr(g: &Graph, id: NodeId, name: &str) -> Option<i32> {
    g.node(id).and_then(|n| n.ty().attr_index(name)).map(|i| i as i32)
}

fn int(g: &Graph, id: NodeId, name: &str) -> i64 {
    match attr(g, id, name).map(|a| g.stored_value(&PlugRef::new(id, a))) {
        Some(PlugValue::Int(v)) => *v,
        Some(PlugValue::Bool(b)) => *b as i64,
        _ => 0,
    }
}

fn truth(g: &Graph, id: NodeId, name: &str) -> bool {
    int(g, id, name) != 0
}

pub fn is_layer(g: &Graph, id: NodeId) -> bool {
    g.node(id).is_some_and(|n| n.ty().is_a(TYPE))
}

pub fn manager(g: &Graph) -> Option<NodeId> {
    g.find(MANAGER).ok().flatten().filter(|&m| g.node(m).is_some_and(|n| n.ty().name == MANAGER))
}

pub fn default_layer(g: &Graph) -> Option<NodeId> {
    g.find(DEFAULT).ok().flatten().filter(|&l| is_layer(g, l))
}

/// The layers other than the default one, by number then name.
pub fn all(g: &Graph) -> Vec<NodeId> {
    let def = default_layer(g);
    // The graph keeps the list of layers until a node is made or deleted: `current` asks for it after every command.
    let mut out: Vec<NodeId> = g.nodes_where("renderLayers.all", |n| n.ty().is_a(TYPE)).into_iter().filter(|&id| Some(id) != def).collect();
    out.sort_by(|&a, &b| identification(g, a).cmp(&identification(g, b)).then_with(|| g.path(a).cmp(&g.path(b))));
    out
}

pub fn identification(g: &Graph, layer: NodeId) -> i64 {
    int(g, layer, "identification")
}

fn current_number(g: &Graph) -> i64 {
    manager(g).map_or(0, |m| int(g, m, "currentRenderLayer"))
}

/// The current layer: the default one when the manager names none, or one that is gone.
pub fn current(g: &Graph) -> Option<NodeId> {
    let n = current_number(g);
    if n != 0 {
        if let Some(l) = all(g).into_iter().find(|&l| identification(g, l) == n) {
            return Some(l);
        }
    }
    default_layer(g)
}

/// Objects connected to the layer, in node order.
pub fn members(g: &Graph, layer: NodeId) -> Vec<NodeId> {
    let Some(a) = attr(g, layer, MEMBERS) else { return Vec::new() };
    let mut out: Vec<NodeId> = g.elements(&PlugRef::new(layer, a)).iter().filter_map(|e| g.source(e)).map(|s| s.node).collect();
    out.sort();
    out.dedup();
    out
}

fn holds_everything(g: &Graph, layer: NodeId) -> bool {
    Some(layer) == default_layer(g) || truth(g, layer, "global")
}

/// Whether the object, or an object above it, is a member.
pub fn contains(g: &Graph, layer: NodeId, id: NodeId) -> bool {
    if holds_everything(g, layer) {
        return true;
    }
    let m = members(g, layer);
    let mut n = id;
    while n != NO_NODE {
        if m.contains(&n) {
            return true;
        }
        n = g.parent(n);
    }
    false
}

thread_local! {
    /// (graph structure, graph version, what the current layer holds or None for everything).
    static SHOWN: RefCell<Option<(u64, u64, Option<HashSet<NodeId>>)>> = const { RefCell::new(None) };
}

/// Whether the current render layer holds the object: true in the default layer. What renders and what the viewport
/// draws. Worked out once for each change of the scene.
pub fn in_current(g: &Graph, id: NodeId) -> bool {
    let key = (g.structure(), g.version());
    SHOWN.with(|c| {
        let mut c = c.borrow_mut();
        if !c.as_ref().is_some_and(|x| x.0 == key.0 && x.1 == key.1) {
            let held = if current_number(g) == 0 {
                None
            } else {
                current(g).filter(|&l| !holds_everything(g, l)).map(|l| {
                    let mut set = HashSet::new();
                    for m in members(g, l) {
                        set.insert(m);
                        set.extend(g.descendants(m));
                    }
                    set
                })
            };
            *c = Some((key.0, key.1, held));
        }
        c.as_ref().unwrap().2.as_ref().is_none_or(|s| s.contains(&id))
    })
}

// ---------------------------------------------------------------------------------------------------------------------
// Values as text

pub fn encode(v: &PlugValue) -> Option<String> {
    Some(match v {
        PlugValue::Bool(b) => format!("b {}", *b as i32),
        PlugValue::Int(i) => format!("i {i}"),
        PlugValue::Float(f) => format!("f {f}"),
        PlugValue::Vec3(v) => format!("v {} {} {}", v.x, v.y, v.z),
        PlugValue::String(s) => format!("s {s}"),
        _ => return None,
    })
}

pub fn decode(s: &str) -> Option<PlugValue> {
    let (kind, rest) = s.split_at(s.find(' ').unwrap_or(s.len()));
    let rest = rest.strip_prefix(' ').unwrap_or(rest);
    let num = |t: &str| t.trim().parse::<f64>().ok();
    Some(match kind {
        "b" => PlugValue::Bool(num(rest)? != 0.0),
        "i" => PlugValue::Int(num(rest)? as i64),
        "f" => PlugValue::Float(num(rest)?),
        "v" => {
            let n: Vec<f64> = rest.split_whitespace().filter_map(num).collect();
            if n.len() != 3 {
                return None;
            }
            PlugValue::Vec3(glam::DVec3::new(n[0], n[1], n[2]))
        }
        "s" => PlugValue::String(rest.to_string()),
        _ => return None,
    })
}

/// A value of the type the plug holds: a stored bool into an enum, a number into a bool.
pub fn fit(g: &Graph, p: &PlugRef, v: PlugValue) -> PlugValue {
    let ty = if p.component >= 0 { PlugType::Float } else { g.attr(p).ty };
    let n = match &v {
        PlugValue::Bool(b) => Some(*b as i64 as f64),
        PlugValue::Int(i) => Some(*i as f64),
        PlugValue::Float(f) => Some(*f),
        _ => None,
    };
    match (ty, n) {
        (PlugType::Bool, Some(x)) => PlugValue::Bool(x != 0.0),
        (PlugType::Int | PlugType::Enum, Some(x)) => PlugValue::Int(x.round() as i64),
        (PlugType::Float, Some(x)) => PlugValue::Float(x),
        _ => v,
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Adjustments

#[derive(Clone, Debug)]
pub struct Adjustment {
    pub element: i32,
    pub plug: PlugRef,
    pub value: String,
}

/// A layer's adjustments, by element. An element whose plug is gone (its node deleted) is left out.
pub fn adjustments(g: &Graph, layer: NodeId) -> Vec<Adjustment> {
    let (Some(ap), Some(av)) = (attr(g, layer, ADJ_PLUG), attr(g, layer, ADJ_VALUE)) else { return Vec::new() };
    g.elements(&PlugRef::new(layer, ap))
        .iter()
        .filter_map(|e| {
            let plug = g.source(e)?;
            let value = match g.node(layer).and_then(|n| n.element(av as usize, e.element)) {
                Some(PlugValue::String(s)) => s.clone(),
                _ => String::new(),
            };
            Some(Adjustment { element: e.element, plug, value })
        })
        .collect()
}

pub(crate) fn adjustment_of(g: &Graph, layer: NodeId, p: &PlugRef) -> Option<Adjustment> {
    adjustments(g, layer).into_iter().find(|a| a.plug == *p)
}

pub fn add_raw(g: &mut Graph, layer: NodeId, p: &PlugRef, value: String) -> CmdResult<()> {
    add_at(g, layer, p, value, None)
}

/// An adjustment at the element given (as a file numbers it) when it is free, else at the next one.
pub fn add_at(g: &mut Graph, layer: NodeId, p: &PlugRef, value: String, element: Option<i32>) -> CmdResult<()> {
    let (Some(ap), Some(av)) = (attr(g, layer, ADJ_PLUG), attr(g, layer, ADJ_VALUE)) else { fail!("{} holds no adjustments", g.path(layer)) };
    // An element is taken when a plug is connected to it; a value alone (a file's, read before its plug) is not.
    // The same plug already connected there (a file's connection, read before) is taken again.
    let used: Vec<i32> = g.elements(&PlugRef::new(layer, ap)).iter().filter(|e| g.source(e).is_some_and(|s| s != *p)).map(|e| e.element).collect();
    let last = g.elements(&PlugRef::new(layer, ap)).iter().chain(g.elements(&PlugRef::new(layer, av)).iter()).map(|e| e.element).max();
    let e = match element {
        Some(k) if k >= 0 && !used.contains(&k) => k,
        _ => last.map_or(0, |u| u + 1),
    };
    if g.source(&PlugRef::element(layer, ap, e)) != Some(*p) {
        g.connect(p, &PlugRef::element(layer, ap, e), true)?;
    }
    g.set_value(PlugRef::element(layer, av, e), PlugValue::String(value))?;
    Ok(())
}

/// Changes the layer's value at an element.
pub(crate) fn set_element_value(g: &mut Graph, layer: NodeId, element: i32, value: &str) -> CmdResult<()> {
    let Some(av) = attr(g, layer, ADJ_VALUE) else { fail!("{} holds no adjustments", g.path(layer)) };
    g.set_value(PlugRef::element(layer, av, element), PlugValue::String(value.to_string()))?;
    Ok(())
}

pub fn drop_element(g: &mut Graph, layer: NodeId, element: i32) {
    for name in [ADJ_PLUG, ADJ_VALUE] {
        if let Some(a) = attr(g, layer, name) {
            let e = PlugRef::element(layer, a, element);
            if g.source(&e).is_some() {
                g.disconnect(&e);
            }
            let _ = g.remove_element(&e);
        }
    }
}

pub(crate) fn set_text(g: &mut Graph, p: &PlugRef, text: &str, warnings: &mut Vec<String>) {
    let Some(v) = decode(text) else {
        warnings.push(format!("{}: the value {text:?} could not be read", g.plug_name(p)));
        return;
    };
    let v = fit(g, p, v);
    if let Err(e) = g.set_value(*p, v) {
        warnings.push(format!("{}: {e}", g.plug_name(p)));
    }
}

pub(crate) fn now(g: &mut Graph, p: &PlugRef) -> Option<String> {
    g.value(p).ok().as_ref().and_then(encode)
}

/// Makes the layer current: the leaving layer keeps the values its plugs have now, the values outside it come back,
/// and the new layer's values go on. Returns what could not be set.
pub fn set_current(g: &mut Graph, target: NodeId) -> CmdResult<Vec<String>> {
    let Some(def) = default_layer(g) else { fail!("there is no {DEFAULT}") };
    let Some(m) = manager(g) else { fail!("there is no {MANAGER}") };
    let mut warnings = Vec::new();
    let cur = current(g).unwrap_or(def);
    if cur == target && current_number(g) == identification(g, target) {
        // Made current again: a layer the render setup drives takes what the setup says now (its scripts edit the
        // setup and then do this), any other is left as it is.
        if target != def {
            warnings.extend(crate::render_setup::sync(g, target));
        }
        return Ok(warnings);
    }
    // A layer the render setup drives holds what the setup says now.
    if target != def {
        warnings.extend(crate::render_setup::sync(g, target));
    }
    if cur != def {
        if let Some(av) = attr(g, cur, ADJ_VALUE) {
            for a in adjustments(g, cur) {
                if let Some(v) = now(g, &a.plug) {
                    g.set_value(PlugRef::element(cur, av, a.element), PlugValue::String(v))?;
                }
            }
        }
    }
    // The values outside any layer; also those of a current layer that was deleted.
    for a in adjustments(g, def) {
        set_text(g, &a.plug, &a.value, &mut warnings);
        drop_element(g, def, a.element);
    }
    if target != def {
        for a in adjustments(g, target) {
            if let Some(base) = now(g, &a.plug) {
                add_raw(g, def, &a.plug, base)?;
            }
            set_text(g, &a.plug, &a.value, &mut warnings);
        }
    }
    let number = if target == def { 0 } else { identification(g, target) };
    let crl = attr(g, m, "currentRenderLayer").unwrap();
    g.set_value(PlugRef::new(m, crl), PlugValue::Int(number))?;
    Ok(warnings)
}

/// Adds an adjustment of the plug to the layer, with the value the plug has outside any layer.
pub fn adjust(g: &mut Graph, layer: NodeId, p: &PlugRef) -> CmdResult<bool> {
    let def = default_layer(g).unwrap_or(NO_NODE);
    if layer == def {
        fail!("{DEFAULT} takes no adjustments");
    }
    if adjustment_of(g, layer, p).is_some() {
        return Ok(false);
    }
    let name = g.plug_name(p);
    let whole = PlugRef { component: -1, ..*p };
    if g.source(p).is_some() || g.source(&whole).is_some() {
        fail!("{name} is driven by a connection; only values can be adjusted");
    }
    let ty = if p.component >= 0 { PlugType::Float } else { g.attr(p).ty };
    if !matches!(ty, PlugType::Bool | PlugType::Int | PlugType::Enum | PlugType::Float | PlugType::Vec3 | PlugType::String) {
        fail!("{name} holds no value a layer can adjust");
    }
    let cur = current(g).unwrap_or(def);
    let Some(now_v) = now(g, p) else { fail!("{name} has no value") };
    if layer == cur {
        add_raw(g, def, p, now_v.clone())?;
        add_raw(g, layer, p, now_v)?;
    } else {
        let base = if cur != def { adjustment_of(g, def, p).map(|a| a.value) } else { None };
        add_raw(g, layer, p, base.unwrap_or(now_v))?;
    }
    Ok(true)
}

/// Takes the plug's adjustment off the layer; when the layer is current the plug goes back to its value outside it.
pub fn unadjust(g: &mut Graph, layer: NodeId, p: &PlugRef) -> CmdResult<bool> {
    let Some(a) = adjustment_of(g, layer, p) else { return Ok(false) };
    let def = default_layer(g).unwrap_or(NO_NODE);
    if current(g) == Some(layer) {
        if let Some(base) = adjustment_of(g, def, p) {
            let mut w = Vec::new();
            set_text(g, p, &base.value, &mut w);
            drop_element(g, def, base.element);
        }
    }
    drop_element(g, layer, a.element);
    Ok(true)
}

pub fn add_members(g: &mut Graph, layer: NodeId, nodes: &[NodeId]) -> CmdResult<usize> {
    let a = attr(g, layer, MEMBERS).unwrap();
    let have = members(g, layer);
    let mut added = 0;
    for &id in nodes {
        if have.contains(&id) || !g.node(id).is_some_and(|n| n.ty().dag) {
            continue;
        }
        let msg = attr(g, id, "message").unwrap();
        g.connect(&PlugRef::new(id, msg), &PlugRef::new(layer, a), false)?;
        added += 1;
    }
    Ok(added)
}

pub fn remove_members(g: &mut Graph, layer: NodeId, nodes: &[NodeId]) -> usize {
    let Some(a) = attr(g, layer, MEMBERS) else { return 0 };
    let mut n = 0;
    for e in g.elements(&PlugRef::new(layer, a)) {
        if g.source(&e).is_some_and(|s| nodes.contains(&s.node)) {
            g.disconnect(&e);
            let _ = g.remove_element(&e);
            n += 1;
        }
    }
    n
}

/// Makes a layer: the lowest free number from 1 unless given.
pub fn create(g: &mut Graph, name: &str, number: Option<i64>, nodes: &[NodeId]) -> CmdResult<NodeId> {
    // The current number is taken too: a current layer deleted leaves it, and a new layer must not become current.
    let mut taken: Vec<i64> = all(g).iter().map(|&l| identification(g, l)).collect();
    taken.push(current_number(g));
    let number = number.unwrap_or_else(|| (1..).find(|n| !taken.contains(n)).unwrap_or(1));
    let ty = crate::node::types::find(TYPE).expect("renderLayer registered");
    let layer = g.create_node(&ty, if name.is_empty() { "layer1" } else { name }, NO_NODE, true)?;
    let id = attr(g, layer, "identification").unwrap();
    g.set_value(PlugRef::new(layer, id), PlugValue::Int(number))?;
    add_members(g, layer, nodes)?;
    Ok(layer)
}

/// At the end of a command: DAG objects it made at the top go in the current layer when it is not the default one, so
/// what is made while in a layer is seen there.
pub(crate) fn adopt_new_nodes(s: &mut Session) {
    let Some(from) = s.new_nodes_from else { return };
    if current_number(&s.graph) == 0 {
        return;
    }
    let g = &mut s.graph;
    let Some(layer) = current(g).filter(|&l| !holds_everything(g, l)) else { return };
    // A layer the render setup drives holds what its collections pick: render_setup::follow takes the new nodes in.
    if crate::render_setup::drives(g, layer) {
        return;
    }
    let to = g.next_node_id();
    let fresh: Vec<NodeId> = (from..to).filter(|&id| g.node(id).is_some_and(|n| n.ty().dag && n.ty().is_a("transform")) && !(from..to).contains(&g.parent(id)) && !is_layer(g, id)).collect();
    if let Err(e) = add_members(g, layer, &fresh) {
        log::warn!("current render layer: {e}");
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Commands

fn layer_arg(g: &Graph, name: &str, cmd: &str) -> CmdResult<NodeId> {
    match g.find(name) {
        Ok(Some(id)) if is_layer(g, id) => Ok(id),
        _ => fail!("{cmd}: {name} is not a render layer"),
    }
}

fn dag_ids(s: &Session, names: &[String], cmd: &str, recurse: bool) -> CmdResult<Vec<NodeId>> {
    let g = &s.graph;
    let mut out = Vec::new();
    for name in names {
        let Some(id) = g.find(name)? else { fail!("{cmd}: no object named {name}") };
        if !g.node(id).is_some_and(|n| n.ty().dag) {
            log::warn!("Only DAG objects can be in a render layer. Ignoring '{name}'.");
            continue;
        }
        out.push(id);
        if recurse {
            out.extend(g.descendants(id).into_iter().filter(|&d| g.node(d).is_some_and(|n| n.ty().is_a("transform"))));
        }
    }
    Ok(out)
}

fn names(g: &Graph, ids: &[NodeId], full: bool) -> Value {
    json!(ids.iter().map(|&id| if full { g.full_path(id) } else { g.path(id) }).collect::<Vec<_>>())
}

fn flag(name: &str, short: &str, ty: T, default: Value, doc: &str) -> FlagDef {
    FlagDef::new(name, short, ty, default, doc)
}

fn say(warnings: Vec<String>) {
    for w in warnings {
        log::warn!("{w}");
    }
}

fn plugs_of(s: &Session, a: &Args, cmd: &str) -> CmdResult<Vec<PlugRef>> {
    let mut out = Vec::new();
    for v in &a.positional {
        let Some(name) = v.as_str() else { continue };
        let p = s.graph.plug(name).map_err(|e| CommandError::new(format!("{cmd}: {e}")))?;
        out.push(p);
    }
    Ok(out)
}

pub fn register(c: &mut Commands<Session>) {
    c.register(
        CommandDef::<Session>::new(
            "createRenderLayer",
            "Create a render layer holding the objects (the selection by default) and the transforms below them. Returns its \
             name.",
            |s, a| {
                let ids = if a.bool("empty") { Vec::new() } else { dag_ids(s, &objects(s, a), "createRenderLayer", !a.bool("noRecurse"))? };
                let number = a.get("number").and_then(Value::as_i64);
                let layer = create(&mut s.graph, &a.string("name", ""), number, &ids).map_err(|e| CommandError::new(format!("createRenderLayer: {e}")))?;
                if a.bool("global") {
                    let gl = attr(&s.graph, layer, "global").unwrap();
                    s.graph.set_value(PlugRef::new(layer, gl), PlugValue::Bool(true))?;
                }
                if a.bool("makeCurrent") {
                    say(set_current(&mut s.graph, layer)?);
                }
                Ok(Value::String(s.graph.path(layer)))
            },
        )
        .positional("objects")
        .flag(flag("name", "n", T::String, json!(""), "Name; layer1 when empty, made unique."))
        .flag(flag("number", "num", T::Int, Value::Null, "The layer's number (its identification); the lowest free one from 1 when not given."))
        .flag(flag("empty", "e", T::Bool, json!(false), "Make it with no members, whatever is selected."))
        .flag(flag("global", "g", T::Bool, json!(false), "The layer holds every object, as the default one does."))
        .flag(flag("noRecurse", "nr", T::Bool, json!(false), "Only the objects themselves go in, not the transforms below them."))
        .flag(flag("makeCurrent", "mc", T::Bool, json!(false), "Make it the current render layer.")),
    );

    c.register(
        CommandDef::<Session>::new(
            "editRenderLayerMembers",
            "Put objects (the selection by default) and the transforms below them (not with -nr) in a render layer, or take \
             them out with -remove. Returns how many were added or taken out; -q lists the members.",
            |s, a| {
                let Some(layer_name) = a.positional.first().and_then(Value::as_str).map(str::to_string) else {
                    fail!("editRenderLayerMembers: name the layer first")
                };
                let layer = layer_arg(&s.graph, &layer_name, "editRenderLayerMembers")?;
                if a.bool("query") {
                    let ids = if holds_everything(&s.graph, layer) {
                        s.graph.nodes().into_iter().filter(|&id| s.graph.node(id).is_some_and(|n| n.ty().is_a("transform")) && s.graph.parent(id) == NO_NODE && !crate::cameras::is_default_camera(&s.graph, id)).collect()
                    } else {
                        members(&s.graph, layer)
                    };
                    return Ok(names(&s.graph, &ids, a.bool("fullNames")));
                }
                if holds_everything(&s.graph, layer) {
                    fail!("editRenderLayerMembers: {layer_name} holds every object");
                }
                let mut rest = a.clone();
                rest.positional.remove(0);
                let ids = dag_ids(s, &objects(s, &rest), "editRenderLayerMembers", !a.bool("noRecurse"))?;
                if a.bool("remove") {
                    return Ok(json!(remove_members(&mut s.graph, layer, &ids)));
                }
                Ok(json!(add_members(&mut s.graph, layer, &ids)?))
            },
        )
        .positional("layer, objects")
        .flag(flag("query", "q", T::Bool, json!(false), "List the layer's members."))
        .flag(flag("queried", "", T::List, Value::Null, "Flags asked about in query mode."))
        .flag(flag("fullNames", "fn", T::Bool, json!(false), "Query: full DAG paths."))
        .flag(flag("remove", "r", T::Bool, json!(false), "Take the objects out of the layer."))
        .flag(flag("noRecurse", "nr", T::Bool, json!(false), "Only the objects named, not the transforms below them.")),
    );

    c.register(
        CommandDef::<Session>::new(
            "editRenderLayerGlobals",
            "The current render layer: -currentRenderLayer makes a layer current, setting the values it adjusts and putting \
             back those of the layer it leaves; -q -currentRenderLayer names it.",
            |s, a| {
                if a.bool("query") {
                    if crate::anim::queried(a, &["currentRenderLayer"]) {
                        return Ok(json!(current(&s.graph).map_or(DEFAULT.to_string(), |l| s.graph.path(l))));
                    }
                    fail!("editRenderLayerGlobals: name a flag to query");
                }
                if let Some(name) = a.get("currentRenderLayer").and_then(Value::as_str) {
                    let layer = layer_arg(&s.graph, name, "editRenderLayerGlobals")?;
                    say(set_current(&mut s.graph, layer)?);
                }
                Ok(Value::Null)
            },
        )
        .flag(flag("query", "q", T::Bool, json!(false), "Query the flag named."))
        .flag(flag("queried", "", T::List, Value::Null, "Flags asked about in query mode."))
        .flag(flag("currentRenderLayer", "crl", T::String, Value::Null, "The layer to make current.")),
    );

    c.register(
        CommandDef::<Session>::new(
            "editRenderLayerAdjustment",
            "Adjust plugs in a render layer (the current one unless -layer): the layer keeps a value of its own for each, set \
             while it is current. -remove takes adjustments off. -q lists the plugs the layer adjusts; -q with plugs lists \
             the layers that adjust them.",
            |s, a| {
                let layer = match a.get("layer").and_then(Value::as_str) {
                    Some(n) if !n.is_empty() => layer_arg(&s.graph, n, "editRenderLayerAdjustment")?,
                    _ => current(&s.graph).ok_or_else(|| CommandError::new("editRenderLayerAdjustment: there is no render layer"))?,
                };
                let plugs = plugs_of(s, a, "editRenderLayerAdjustment")?;
                if a.bool("query") {
                    let g = &s.graph;
                    if !plugs.is_empty() && a.string("layer", "").is_empty() {
                        let layers: Vec<NodeId> = all(g).into_iter().filter(|&l| plugs.iter().any(|p| adjustment_of(g, l, p).is_some())).collect();
                        return Ok(names(g, &layers, false));
                    }
                    if a.bool("nodeLog") {
                        let mut nodes: Vec<NodeId> = adjustments(g, layer).iter().map(|x| x.plug.node).collect();
                        nodes.dedup();
                        return Ok(names(g, &nodes, false));
                    }
                    return Ok(json!(adjustments(g, layer).iter().map(|x| g.plug_name(&x.plug)).collect::<Vec<_>>()));
                }
                if plugs.is_empty() {
                    fail!("editRenderLayerAdjustment: name the plugs to adjust");
                }
                for p in &plugs {
                    let done = if a.bool("remove") { unadjust(&mut s.graph, layer, p) } else { adjust(&mut s.graph, layer, p) };
                    done.map_err(|e| CommandError::new(format!("editRenderLayerAdjustment: {e}")))?;
                }
                Ok(Value::Null)
            },
        )
        .positional("plugs")
        .flag(flag("query", "q", T::Bool, json!(false), "List the plugs the layer adjusts."))
        .flag(flag("queried", "", T::List, Value::Null, "Flags asked about in query mode."))
        .flag(flag("layer", "lyr", T::String, json!(""), "The layer; the current one when not given."))
        .flag(flag("remove", "r", T::Bool, json!(false), "Take the adjustments off."))
        .flag(flag("attributeLog", "alg", T::Bool, json!(false), "Query: the adjusted plugs (as -q alone)."))
        .flag(flag("nodeLog", "nlg", T::Bool, json!(false), "Query: the nodes whose plugs are adjusted.")),
    );
}
