//! Collections: a set that gathers objects by name and type pattern (Mantis, Lighting 6.1c).
//!
//! An `azCollection` is an object set whose members are worked out when asked: every object (a transform, not one of
//! the default cameras) whose name or one of whose shapes' names matches `pattern`, and whose shape is of a type
//! `types` allows. Members added with `sets -add` stay as in any set, beside what the pattern gathers. Because it is
//! a set, whatever takes a set takes it: light links (`lightlink -light key -object rimObjects`), so Harold renders by
//! what it gathers now; `select`, `sets -q`; the scene's own set lists.
//!
//! `pattern` is names split by spaces or commas, with `*` and `?`; a name starting with `-` leaves out what it matches.
//! A name with `|` is matched against the full path, one with `:` against the name with its namespace, any other
//! against the name without its namespace. An empty pattern gathers nothing.
//! `types` is type names split the same way (`mesh`, `nurbsSurface`, `light`, `camera`, `joint`...), with `-` to leave
//! a type out; empty allows any. An object is of a type when its transform or a shape under it is of it.
//!
//! The working names (`azCollection`, the `collection` command) are kept here; the product name is srlegrand's to give.

use aztek_ops::{fail, ArgType, Args, CmdResult, CommandDef, Commands, FlagDef};
use serde_json::{json, Value};

use crate::graph::{Graph, SelectMode};
use crate::node::{types, NodeType};
use crate::plug::{flags, AttrDef, NodeId, PlugRef, PlugType, PlugValue, NO_NODE};
use crate::session::Session;

/// The node type (working name).
pub const TYPE: &str = "azCollection";
/// The command (working name).
pub const COMMAND: &str = "collection";
pub const PATTERN: &str = "pattern";
pub const TYPES: &str = "types";

pub fn is_collection(g: &Graph, id: NodeId) -> bool {
    g.node(id).is_some_and(|n| n.ty().is_a(TYPE))
}

fn text(g: &Graph, id: NodeId, attr: &str) -> String {
    let Some(n) = g.node(id) else { return String::new() };
    match n.ty().attr_index(attr).map(|i| n.value(i)) {
        Some(PlugValue::String(s)) => s.clone(),
        _ => String::new(),
    }
}

pub fn pattern(g: &Graph, id: NodeId) -> String {
    text(g, id, PATTERN)
}

pub fn type_filter(g: &Graph, id: NodeId) -> String {
    text(g, id, TYPES)
}

/// Words of a pattern: (left out, word).
fn words(s: &str) -> Vec<(bool, String)> {
    s.split(|c: char| c.is_whitespace() || c == ',')
        .filter(|w| !w.is_empty() && *w != "-")
        .map(|w| match w.strip_prefix('-') {
            Some(rest) => (true, rest.to_string()),
            None => (false, w.to_string()),
        })
        .collect()
}

fn name_matches(g: &Graph, id: NodeId, word: &str) -> bool {
    let Some(n) = g.node(id) else { return false };
    if word.contains('|') {
        let path = g.path(id);
        let full = if path.starts_with('|') { path } else { format!("|{path}") };
        let w = if word.starts_with('|') || word.starts_with('*') { word.to_string() } else { format!("*|{word}") };
        return crate::ref_core::glob(&w, &full);
    }
    let name = n.name();
    if word.contains(':') {
        return crate::ref_core::glob(word, name);
    }
    let short = name.rsplit(':').next().unwrap_or(name);
    crate::ref_core::glob(word, short)
}

/// Whether the object or a shape under it matches a name word.
fn object_matches(g: &Graph, object: NodeId, shapes: &[NodeId], word: &str) -> bool {
    name_matches(g, object, word) || shapes.iter().any(|&s| name_matches(g, s, word))
}

fn of_type(g: &Graph, object: NodeId, shapes: &[NodeId], ty: &str) -> bool {
    let is = |id: NodeId| g.node(id).is_some_and(|n| n.ty().is_a(ty));
    is(object) || shapes.iter().any(|&s| is(s))
}

/// What a pattern and a type filter gather, in the order the objects were made.
pub fn gather(g: &Graph, pattern: &str, types: &str) -> Vec<NodeId> {
    let names = words(pattern);
    if !names.iter().any(|(out, _)| !out) {
        return Vec::new();
    }
    let kinds = words(types);
    let any_kind = !kinds.iter().any(|(out, _)| !out);
    let mut found = Vec::new();
    for id in g.nodes() {
        if !crate::dag::is_transform(g, id) || crate::cameras::is_default_camera(g, id) {
            continue;
        }
        let shapes = crate::dag::shapes(g, id, false);
        let named = names.iter().any(|(out, w)| !out && object_matches(g, id, &shapes, w)) && !names.iter().any(|(out, w)| *out && object_matches(g, id, &shapes, w));
        if !named {
            continue;
        }
        let typed = (any_kind || kinds.iter().any(|(out, t)| !out && of_type(g, id, &shapes, t))) && !kinds.iter().any(|(out, t)| *out && of_type(g, id, &shapes, t));
        if typed {
            found.push(id);
        }
    }
    found
}

/// What a collection gathers by its pattern now (not the members added by hand).
pub fn gathered(g: &Graph, id: NodeId) -> Vec<NodeId> {
    if !is_collection(g, id) {
        return Vec::new();
    }
    gather(g, &pattern(g, id), &type_filter(g, id))
}

/// Every collection in the scene, in the order they were made.
pub fn all(g: &Graph) -> Vec<NodeId> {
    g.nodes().into_iter().filter(|&id| is_collection(g, id)).collect()
}

/// A pattern naming each of these objects: their names without namespaces, as a pattern takes them.
pub fn pattern_of(g: &Graph, objects: &[NodeId]) -> String {
    let mut out: Vec<String> = Vec::new();
    for &o in objects {
        let Some(n) = g.node(o) else { continue };
        let w = n.name().to_string();
        if !out.contains(&w) {
            out.push(w);
        }
    }
    out.join(" ")
}

fn string_attr(name: &str, short: &str, doc: &str) -> AttrDef {
    AttrDef { name: name.into(), short_name: short.into(), ty: PlugType::String, default_value: PlugValue::String(String::new()), flags: flags::INPUT | flags::STORABLE, doc: doc.into(), ..Default::default() }
}

pub fn register_type() {
    if types::find(TYPE).is_some() {
        return;
    }
    crate::object_sets::register_types();
    let set = types::find(crate::object_sets::TYPE_NAME).expect("objectSet");
    // Two sessions made at once on two threads may both get here: the one that registers second finds it there.
    let made = types::register_type(NodeType {
        name: TYPE.into(),
        base: Some(set.clone()),
        icon: "list-search".into(),
        doc: "A collection: a set that gathers objects by name and type pattern when asked, beside any members added by hand. Lights, links and overrides take it as they take a set.".into(),
        own_attrs: vec![
            string_attr(PATTERN, "pat", "Names to gather, split by spaces or commas, with * and ?; a name starting with - leaves out what it matches."),
            string_attr(TYPES, "typ", "Types the gathered objects are of (mesh, light, camera...), split the same way, - to leave one out; empty allows any."),
        ],
        create: set.create.clone(),
        ..Default::default()
    });
    if let Err(e) = made {
        assert!(types::find(TYPE).is_some(), "{TYPE}: {e}");
    }
}

/// Makes a collection with this pattern and type filter; an empty name is `collection1` (or the next free).
pub fn create(g: &mut Graph, name: &str, pattern: &str, types: &str) -> CmdResult<NodeId> {
    register_type();
    let t = types::find(TYPE).expect(TYPE);
    let id = g.create_node(&t, if name.is_empty() { "collection1" } else { name }, NO_NODE, true)?;
    if !pattern.is_empty() {
        set_text(g, id, PATTERN, pattern)?;
    }
    if !types.is_empty() {
        set_text(g, id, TYPES, types)?;
    }
    Ok(id)
}

fn set_text(g: &mut Graph, id: NodeId, attr: &str, v: &str) -> CmdResult<()> {
    let Some(i) = g.node(id).and_then(|n| n.ty().attr_index(attr)) else { fail!("{COMMAND}: {} has no {attr}", g.path(id)) };
    g.set_value(PlugRef::new(id, i as i32), PlugValue::String(v.to_string()))?;
    Ok(())
}

fn asked(a: &Args, name: &str) -> bool {
    a.bool(name) || a.get("queried").and_then(Value::as_array).is_some_and(|q| q.iter().any(|x| x == name))
}

fn find(g: &Graph, name: &str) -> CmdResult<NodeId> {
    match g.find(name) {
        Ok(Some(id)) if is_collection(g, id) => Ok(id),
        Ok(Some(_)) => fail!("{COMMAND}: {name} is not a collection"),
        _ => fail!("{COMMAND}: No object matches name: {name}"),
    }
}

/// Every member: those added by hand, then what the pattern gathers, each once.
pub fn members(g: &Graph, id: NodeId) -> Vec<NodeId> {
    crate::object_sets::nodes_of(g, id)
}

fn collection(s: &mut Session, a: &Args) -> CmdResult {
    let g = &mut s.graph;
    if a.bool("query") || a.bool("edit") {
        let Some(name) = a.named().first().cloned().or_else(|| g.selection().iter().rev().find(|&&i| is_collection(g, i)).map(|&i| g.path(i))) else {
            fail!("{COMMAND}: name a collection")
        };
        let id = find(g, &name)?;
        if a.bool("query") {
            if asked(a, "pattern") {
                return Ok(json!(pattern(g, id)));
            }
            if asked(a, "types") {
                return Ok(json!(type_filter(g, id)));
            }
            if asked(a, "count") {
                return Ok(json!(members(g, id).len()));
            }
            if asked(a, "gathered") {
                return Ok(json!(gathered(g, id).iter().map(|&m| g.path(m)).collect::<Vec<_>>()));
            }
            return Ok(json!(members(g, id).iter().map(|&m| g.path(m)).collect::<Vec<_>>()));
        }
        let mut pat = a.get("pattern").and_then(Value::as_str).map(str::to_string);
        if a.bool("fromSelection") {
            let picked = selected_objects(g);
            if picked.is_empty() {
                fail!("{COMMAND}: select the objects to gather");
            }
            pat = Some(pattern_of(g, &picked));
        }
        if let Some(p) = pat {
            set_text(g, id, PATTERN, &p)?;
        }
        if let Some(t) = a.get("types").and_then(Value::as_str) {
            set_text(g, id, TYPES, t)?;
        }
        return Ok(json!(g.path(id)));
    }
    if a.named().len() > 1 {
        fail!("{COMMAND}: name one collection to edit or query, with -e or -q");
    }
    let mut pat = a.get("pattern").and_then(Value::as_str).map(str::to_string);
    if a.bool("fromSelection") {
        let picked = selected_objects(g);
        if picked.is_empty() {
            fail!("{COMMAND}: select the objects to gather");
        }
        pat = Some(pattern_of(g, &picked));
    }
    let wanted = a.string("name", "");
    let wanted = if wanted.is_empty() { a.named().first().cloned().unwrap_or_default() } else { wanted };
    let id = create(g, &wanted, pat.as_deref().unwrap_or(""), a.get("types").and_then(Value::as_str).unwrap_or(""))?;
    g.select(&[id], SelectMode::Replace);
    Ok(json!(g.path(id)))
}

/// The selected objects (transforms), sets and collections left out.
fn selected_objects(g: &Graph) -> Vec<NodeId> {
    let mut out = Vec::new();
    for &id in g.selection() {
        let o = if crate::dag::is_shape(g, id) { crate::dag::transform_of(g, id) } else { id };
        if crate::dag::is_transform(g, o) && !out.contains(&o) {
            out.push(o);
        }
    }
    out
}

pub fn register(c: &mut Commands<Session>) {
    use ArgType as T;
    register_type();
    let f = |name: &str, short: &str, ty: T, doc: &str| FlagDef::new(name, short, ty, Value::Null, doc);
    c.register(
        crate::system_cmds::q_flags(CommandDef::<Session>::new(
            COMMAND,
            "Make a collection (an azCollection set that gathers objects by name and type pattern), or edit or query one. Returns its name; -q returns its members (by hand and gathered), or with -pattern, -types, -gathered or -count that alone. Aztek's own.",
            collection,
        ))
        .positional("the collection: its name to make it with, or the one to edit or query")
        .flag(f("name", "n", T::String, "The new collection's name."))
        .flag(f("pattern", "pat", T::String, "Names to gather, split by spaces or commas, with * and ?; -name leaves out what it matches."))
        .flag(f("types", "typ", T::String, "Types to gather (mesh, light, camera...), - to leave one out; empty allows any."))
        .flag(f("fromSelection", "fs", T::Bool, "Gather the selected objects by their names."))
        .flag(f("gathered", "ga", T::Bool, "With -q: only what the pattern gathers."))
        .flag(f("count", "c", T::Bool, "With -q: how many members it has.")),
    );
}
