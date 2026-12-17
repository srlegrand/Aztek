//! The modelling node (Mantis): one node, `azPolyEdits`, that holds a whole run of a mesh's edits (extrudes, bevels,
//! cuts, point moves, deletes) and runs them in order, beside the reference's one node per edit, which stays the
//! default. `polyEdits -fold` turns the run of per-edit nodes feeding a mesh into one such node; `polyEdits -unfold`
//! gives the per-edit nodes back, named afresh, so the reference's history can be had again at any time.
//!
//! The edits are kept in `edits` as JSON, source first. An edit is `{"type": "polyExtrudeFace", "on": true,
//! "components": "f[1]", "symmetryAxis": -1, "symmetryOffset": 0, "settings": {...}}`, its settings named as its
//! command's flags; point moves are `{"type": "polyTweak", "on": true, "points": [[id, x, y, z], ...]}`. Each runs as
//! its own node would: an edit that fails passes its input on, with a warning.
//!
//! With `joinNewEdits` on (`polyEdits -fold -joinNew 1`, or `-edit -joinNew 1` later), new edits on the mesh join the
//! node: the newest edit stays its own node while it is worked on (its manipulator and the Channel Box drive it, and
//! the command returns it, as the reference's do), and it joins the node when the next edit or point move is made.

use std::any::Any;
use std::sync::Arc;

use aztek_geo::Mesh;
use aztek_ops::{ArgType, Args, CmdResult, CommandError, Commands};
use serde_json::{json, Map, Value};

use crate::attr_defs::mesh_attr;
use crate::graph::Graph;
use crate::history::{self, Tweaks, BASE_TYPE, INPUT_COMPONENTS, INPUT_POLYMESH, OUTPUT, SYMMETRY_AXIS, SYMMETRY_OFFSET, TWEAK_TYPE};
use crate::node::{types, EvalContext, NodeBehavior, NodeData, NodeType};
use crate::plug::{flags, AttrDef, NodeId, PlugRef, PlugType, PlugValue, NO_NODE};
use crate::session::Session;

pub const TYPE: &str = "azPolyEdits";
/// The mesh before the first edit.
pub const IN: usize = 0;
/// The mesh after the last.
pub const OUT: usize = 1;
/// The edits as JSON, source first.
pub const EDITS: usize = 2;
/// Whether new edits on the mesh join the node.
pub const JOIN: usize = 3;

/// Attributes every node has: never an edit's setting.
const NODE_ATTRS: [&str; 6] = ["caching", "frozen", "isHistoricallyInteresting", "nodeState", "binMembership", "message"];

pub fn is_poly_edits(g: &Graph, id: NodeId) -> bool {
    g.node(id).is_some_and(|n| n.ty().name == TYPE)
}

/// The edits a node holds, source first. Anything that is not a list reads as none.
pub fn edits_of(d: &NodeData) -> Vec<Value> {
    match serde_json::from_str::<Value>(d.string(EDITS)) {
        Ok(Value::Array(v)) => v,
        _ => Vec::new(),
    }
}

fn plug(node: NodeId, attr: usize) -> PlugRef {
    PlugRef::new(node, attr as i32)
}

// ---------------------------------------------------------------------------------------------------------------------
// Running the edits

/// Runs one edit on m. Err says why it did nothing; m is then as it was.
fn run_edit(e: &Value, m: &mut Mesh) -> Result<(), String> {
    let ty = e.get("type").and_then(Value::as_str).unwrap_or_default();
    if ty == TWEAK_TYPE {
        let t = Tweaks::from_json(e);
        for (&p, &v) in &t.points {
            if p < m.point_capacity() && m.point_valid(p) {
                let at = m.position(p);
                m.set_position(p, at + v);
            }
        }
        return Ok(());
    }
    let op = history::op(ty).ok_or_else(|| format!("no edit {ty}"))?;
    let settings = e.get("settings").and_then(Value::as_object).cloned().unwrap_or_default();
    let args = Args { positional: Vec::new(), flags: settings };
    let comps = e.get("components").and_then(Value::as_str).unwrap_or_default();
    let ids = history::components_on(comps, op.kind, m);
    let axis = e.get("symmetryAxis").and_then(Value::as_i64).unwrap_or(-1);
    let spec = (0..=2).contains(&axis).then(|| aztek_geo::symmetry::SymmetrySpec {
        axis: axis as i32,
        offset: e.get("symmetryOffset").and_then(Value::as_f64).unwrap_or(0.0),
        radial: None,
        plane: None,
        free_seam: false,
    });
    crate::mesh_budget::check(op.node_type, op.command, &args, m, op.kind, &ids).map_err(|e| e.to_string())?;
    let mut out = m.clone();
    let run = op.run;
    // A panic in an edit is an edit that failed, not the end of the program.
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        history::apply_edit(&mut out, spec.as_ref(), &ids, op.kind, &mut |m, s, sym| run(&args, m, s, sym))
    }));
    match r {
        Ok(Ok(_)) => {
            *m = out;
            Ok(())
        }
        Ok(Err(e)) => Err(e.to_string()),
        Err(_) => Err("the edit failed".into()),
    }
}

pub struct PolyEditsNode;

impl NodeBehavior for PolyEditsNode {
    fn compute(&mut self, _ctx: &EvalContext, d: &mut NodeData) {
        let Some(input) = d.mesh(IN).cloned() else {
            d.set_output(OUT, PlugValue::Mesh(None));
            return;
        };
        // HasNoEffect: the mesh passes through.
        if crate::history_qe::node_state(d) == 1 {
            d.set_output(OUT, PlugValue::Mesh(Some(input)));
            return;
        }
        let edits = edits_of(d);
        if !edits.iter().any(|e| e.get("on").and_then(Value::as_bool).unwrap_or(true)) {
            d.set_output(OUT, PlugValue::Mesh(Some(input)));
            return;
        }
        let mut m = (*input).clone();
        for (k, e) in edits.iter().enumerate() {
            if !e.get("on").and_then(Value::as_bool).unwrap_or(true) {
                continue;
            }
            if let Err(why) = run_edit(e, &mut m) {
                log::warn!("{TYPE}: edit {k} ({}): {why}", e.get("type").and_then(Value::as_str).unwrap_or("?"));
            }
        }
        d.set_output(OUT, PlugValue::Mesh(Some(Arc::new(m))));
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

pub fn register_type() {
    if types::find(TYPE).is_some() {
        return;
    }
    let t = NodeType {
        name: TYPE.into(),
        icon: "history".into(),
        doc: "A whole run of a mesh's edits in one node, run in order: polyEdits -fold makes it from the per-edit nodes, polyEdits -unfold gives them back.".into(),
        own_attrs: vec![
            mesh_attr("inputPolymesh", "ip", flags::INPUT | flags::HIDDEN, "The mesh before the first edit."),
            mesh_attr("output", "out", flags::OUTPUT | flags::HIDDEN, "The mesh after the last edit."),
            AttrDef {
                name: "edits".into(),
                short_name: "eds".into(),
                ty: PlugType::String,
                default_value: PlugValue::String("[]".into()),
                flags: flags::INPUT | flags::STORABLE | flags::HIDDEN,
                doc: "The edits, source first, as JSON: each with its type, whether it is on, its components and its settings.".into(),
                ..Default::default()
            },
            AttrDef {
                name: "joinNewEdits".into(),
                short_name: "jne".into(),
                ty: PlugType::Bool,
                default_value: PlugValue::Bool(false),
                flags: flags::INPUT | flags::STORABLE,
                doc: "New edits on the mesh join this node: the newest stays its own node until the next edit or point move is made.".into(),
                ..Default::default()
            },
        ],
        create: Some(Arc::new(|| Box::new(PolyEditsNode))),
        ..Default::default()
    };
    // Two sessions made at once on two threads may both get here: the one that registers second finds it there.
    if let Err(e) = types::register_type(t) {
        assert!(types::find(TYPE).is_some(), "{TYPE}: {e}");
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Folding and unfolding

/// The node feeding plug p when it can go into a fold: a per-edit node (or polyTweak, or another of these) whose
/// output feeds p alone, with nothing driving its settings, normal or has-no-effect. Err says why a node that is
/// an edit cannot go; Ok(None) when what feeds p is no edit at all (a creator, a stored mesh, a deformer).
fn foldable_source(g: &Graph, p: &PlugRef) -> Result<Option<NodeId>, String> {
    let Some(src) = g.source(p) else { return Ok(None) };
    let id = src.node;
    let Some(n) = g.node(id) else { return Ok(None) };
    let t = n.ty();
    let edit = t.name == TWEAK_TYPE || t.name == TYPE || (t.is_a(BASE_TYPE) && history::op(&t.name).is_some());
    let name = g.path(id);
    if !edit || src.attr != OUTPUT as i32 {
        // Another kind of history (a UV edit, a deformer) stops the run with a reason; a creator or a stored mesh is
        // where history starts.
        let other = !t.dag && (crate::uv_ops::is_uv_node(&t.name) || t.is_a(BASE_TYPE) || crate::deform::is_deformer(&t.name) || t.name == "transformGeometry");
        return if other { Err(format!("{name} ({}) cannot go into an {TYPE} node", t.name)) } else { Ok(None) };
    }
    if g.destinations(&src).len() != 1 {
        return Err(format!("{name} feeds more than one mesh"));
    }
    let state = crate::history_qe::node_state(n.data());
    if state > 1 {
        return Err(format!("{name} is blocking"));
    }
    // Any setting driven by a connection, a vector's part or an array's element included.
    for (dst, _) in g.connections() {
        if dst.node != id || dst.attr < 0 {
            continue;
        }
        let a = &t.attrs[dst.attr as usize];
        if dst.attr as usize == INPUT_POLYMESH || a.ty == PlugType::Mesh {
            continue;
        }
        return Err(format!("{}.{} is driven by a connection", name, a.name));
    }
    Ok(Some(id))
}

/// One per-edit node as an entry of the list.
fn entry_of(g: &Graph, id: NodeId) -> Vec<Value> {
    let n = g.node(id).unwrap();
    let t = n.ty();
    let on = crate::history_qe::node_state(n.data()) == 0;
    if t.name == TYPE {
        // A fold folded into another: its edits, off with it when it was off.
        return edits_of(n.data())
            .into_iter()
            .map(|mut e| {
                if !on {
                    e["on"] = json!(false);
                }
                e
            })
            .collect();
    }
    if t.name == TWEAK_TYPE {
        let mut e = history::tweaks_json(g, id);
        if !e.is_object() {
            e = json!({"points": []});
        }
        e["type"] = json!(TWEAK_TYPE);
        e["on"] = json!(on);
        if let Some(o) = e.as_object_mut() {
            o.remove("kind");
        }
        return vec![e];
    }
    let d = n.data();
    let mut settings: Map<String, Value> = history::args_of(d).flags;
    settings.retain(|k, _| !NODE_ATTRS.contains(&k.as_str()));
    vec![json!({
        "type": t.name,
        "on": on,
        "components": d.string(INPUT_COMPONENTS),
        "symmetryAxis": d.int(SYMMETRY_AXIS),
        "symmetryOffset": d.float(SYMMETRY_OFFSET),
        "settings": Value::Object(settings),
    })]
}

/// The mesh shape a name gives: a mesh, or a transform's first mesh shape.
fn mesh_of(g: &Graph, name: &str) -> CmdResult<NodeId> {
    let id = g.find(name)?.ok_or_else(|| CommandError::new(format!("No object matches name: {name}")))?;
    let n = g.node(id).unwrap();
    if n.ty().is_a("mesh") {
        return Ok(id);
    }
    if n.ty().is_a("transform") {
        if let Some(&sh) = crate::dag::shapes(g, id, false).iter().find(|&&s| g.node(s).is_some_and(|x| x.ty().is_a("mesh"))) {
            return Ok(sh);
        }
    }
    Err(CommandError::new(format!("{name} is not a mesh")))
}

/// Folds the run of edits nearest mesh (the per-edit nodes, point moves and folds feeding it, up to the first node
/// that is not one) into one node, which takes the place of the run. Returns it.
pub fn fold(g: &mut Graph, mesh: NodeId, name: &str) -> CmdResult<NodeId> {
    g.evaluate();
    let (base, _) = crate::modifiers::chain_base(g, mesh);
    // Nearest the mesh first.
    let mut run: Vec<NodeId> = Vec::new();
    let mut p = base;
    loop {
        match foldable_source(g, &p) {
            Ok(Some(id)) => {
                if run.contains(&id) {
                    return Err(CommandError::new(format!("{}: its history loops", g.path(mesh))));
                }
                run.push(id);
                p = plug(id, INPUT_POLYMESH);
            }
            Ok(None) => break,
            // A node that cannot go stops the run there; with nothing before it, that is the error.
            Err(why) if run.is_empty() => return Err(CommandError::new(format!("{}: {why}", g.path(mesh)))),
            Err(_) => break,
        }
    }
    if run.is_empty() {
        return Err(CommandError::new(format!("{}: no edits to fold", g.path(mesh))));
    }
    let top_input = plug(*run.last().unwrap(), INPUT_POLYMESH);
    let feed = g.source(&top_input).ok_or_else(|| CommandError::new(format!("{}: the first edit has nothing feeding it", g.path(mesh))))?;
    let entries: Vec<Value> = run.iter().rev().flat_map(|&id| entry_of(g, id)).collect();
    let t = types::find(TYPE).ok_or_else(|| CommandError::new("no azPolyEdits node type"))?;
    let node = g.create_node(&t, name, NO_NODE, true)?;
    g.set_value(plug(node, EDITS), PlugValue::String(Value::Array(entries).to_string()))?;
    g.disconnect(&top_input);
    g.disconnect(&base);
    for &id in &run {
        g.delete_node(id)?;
    }
    g.connect(&feed, &plug(node, IN), false)?;
    g.connect(&plug(node, OUT), &base, false)?;
    Ok(node)
}

/// Whether new edits on the mesh this node feeds join it.
pub fn joins(g: &Graph, id: NodeId) -> bool {
    g.node(id).is_some_and(|n| n.ty().name == TYPE && matches!(n.value(JOIN), PlugValue::Bool(true)))
}

/// When the edits nearest mesh (per-edit nodes and point moves) sit right after an azPolyEdits node whose
/// `joinNewEdits` is on, puts them into that node, in order, in their place, and returns it. Nothing changes, and
/// None comes back, when there is no such node, when it is off or blocking, or when one of the edits cannot go into it
/// (a setting driven by a connection, an output feeding more than one mesh, a blocking edit).
pub fn join_trailing(g: &mut Graph, mesh: NodeId) -> CmdResult<Option<NodeId>> {
    let (base, _) = crate::modifiers::chain_base(g, mesh);
    // Nearest the mesh first.
    let mut run: Vec<NodeId> = Vec::new();
    let mut p = base;
    let target = loop {
        match foldable_source(g, &p) {
            Ok(Some(id)) if is_poly_edits(g, id) => break id,
            Ok(Some(id)) if !run.contains(&id) => {
                run.push(id);
                p = plug(id, INPUT_POLYMESH);
            }
            _ => return Ok(None),
        }
    };
    if run.is_empty() || !joins(g, target) || crate::history_qe::node_state(g.node(target).unwrap().data()) != 0 {
        return Ok(None);
    }
    g.evaluate();
    let mut edits = edits_of(g.node(target).unwrap().data());
    edits.extend(run.iter().rev().flat_map(|&id| entry_of(g, id)));
    g.set_value(plug(target, EDITS), PlugValue::String(Value::Array(edits).to_string()))?;
    g.disconnect(&plug(*run.last().unwrap(), INPUT_POLYMESH));
    g.disconnect(&base);
    for &id in &run {
        g.delete_node(id)?;
    }
    g.connect(&plug(target, OUT), &base, false)?;
    Ok(Some(target))
}

/// Gives a fold's edits back as per-edit nodes, in its place. Returns them, source first.
pub fn unfold(g: &mut Graph, node: NodeId) -> CmdResult<Vec<NodeId>> {
    let Some(n) = g.node(node) else { return Err(CommandError::new("no such node")) };
    if n.ty().name != TYPE {
        return Err(CommandError::new(format!("{} is not an {TYPE} node", g.path(node))));
    }
    let edits = edits_of(n.data());
    let off = crate::history_qe::node_state(n.data()) == 1;
    // Every edit's type must be known before anything changes.
    for e in &edits {
        let ty = e.get("type").and_then(Value::as_str).unwrap_or_default();
        if ty != TWEAK_TYPE && history::op(ty).is_none() {
            return Err(CommandError::new(format!("{}: no edit {ty}", g.path(node))));
        }
    }
    let input = plug(node, IN);
    let output = plug(node, OUT);
    let feed = g.source(&input);
    let dests = g.destinations(&output);
    let mut made: Vec<NodeId> = Vec::new();
    for e in &edits {
        let ty = e.get("type").and_then(Value::as_str).unwrap_or_default();
        let t = types::find(ty).ok_or_else(|| CommandError::new(format!("no node type {ty}")))?;
        let preferred = if ty == "polyBevel3" { "polyBevel1" } else { "" };
        let h = g.create_node(&t, preferred, NO_NODE, true)?;
        if ty == TWEAK_TYPE {
            history::set_tweaks_json(g, h, Some(e))?;
        } else {
            let settings = e.get("settings").and_then(Value::as_object).cloned().unwrap_or_default();
            history::set_settings(g, h, &t, &Args { positional: Vec::new(), flags: settings })?;
            let comps = e.get("components").and_then(Value::as_str).unwrap_or_default().to_string();
            g.set_value(plug(h, INPUT_COMPONENTS), PlugValue::String(comps))?;
            g.set_value(plug(h, SYMMETRY_AXIS), PlugValue::Int(e.get("symmetryAxis").and_then(Value::as_i64).unwrap_or(-1)))?;
            g.set_value(plug(h, SYMMETRY_OFFSET), PlugValue::Float(e.get("symmetryOffset").and_then(Value::as_f64).unwrap_or(0.0)))?;
        }
        if off || !e.get("on").and_then(Value::as_bool).unwrap_or(true) {
            if let Some(i) = t.attr_index("nodeState") {
                g.set_value(plug(h, i), PlugValue::Int(1))?;
            }
        }
        made.push(h);
    }
    g.disconnect(&input);
    for d in &dests {
        g.disconnect(d);
    }
    g.delete_node(node)?;
    let mut prev = feed;
    for &h in &made {
        if let Some(p) = prev {
            g.connect(&p, &plug(h, INPUT_POLYMESH), false)?;
        }
        prev = Some(plug(h, OUTPUT));
    }
    if let Some(p) = prev {
        for d in &dests {
            g.connect(&p, d, false)?;
        }
    }
    Ok(made)
}

// ---------------------------------------------------------------------------------------------------------------------
// One edit of the list: turned on or off, taken out, moved, its settings changed

/// What kind of value a setting holds, as an editor shows it: `bool`, `int`, `float`, `vector`, `text` or `json`.
pub fn setting_kind(v: &Value) -> &'static str {
    match v {
        Value::Bool(_) => "bool",
        Value::Number(n) if n.is_i64() || n.is_u64() => "int",
        Value::Number(_) => "float",
        Value::Array(a) if !a.is_empty() && a.iter().all(Value::is_number) => "vector",
        Value::String(_) => "text",
        _ => "json",
    }
}

/// A setting's value as text an editor shows and `-setting` takes back: numbers as they are, a vector's parts with
/// spaces between, a switch as 1 or 0.
pub fn setting_text(v: &Value) -> String {
    match v {
        Value::Bool(b) => if *b { "1" } else { "0" }.into(),
        Value::String(s) => s.clone(),
        Value::Array(a) if setting_kind(v) == "vector" => a.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(" "),
        other => other.to_string(),
    }
}

/// A finite number from a value or its text.
fn number_of(v: &Value) -> Option<f64> {
    let x = match v {
        Value::Number(n) => n.as_f64()?,
        Value::String(s) => s.trim().parse::<f64>().ok()?,
        Value::Bool(b) => f64::from(u8::from(*b)),
        _ => return None,
    };
    x.is_finite().then_some(x)
}

/// The new value of a setting that held `old`, from what was given, of the same kind. Err says why it cannot be.
fn setting_value(name: &str, old: &Value, given: &Value) -> Result<Value, String> {
    match setting_kind(old) {
        "bool" => {
            let b = match given {
                Value::Bool(b) => Some(*b),
                Value::Number(n) => n.as_f64().map(|x| x != 0.0),
                Value::String(s) => match s.trim().to_ascii_lowercase().as_str() {
                    "1" | "true" | "on" | "yes" => Some(true),
                    "0" | "false" | "off" | "no" => Some(false),
                    _ => None,
                },
                _ => None,
            };
            b.map(Value::Bool).ok_or_else(|| format!("{name} is on or off (1 or 0), not {}", setting_text(given)))
        }
        "int" => {
            let x = number_of(given).ok_or_else(|| format!("{name} takes a whole number, not {}", setting_text(given)))?;
            if x.fract() != 0.0 || x.abs() > 9.0e15 {
                return Err(format!("{name} takes a whole number, not {}", setting_text(given)));
            }
            Ok(json!(x as i64))
        }
        "float" => number_of(given).map(|x| json!(x)).ok_or_else(|| format!("{name} takes a number, not {}", setting_text(given))),
        "vector" => {
            let want = old.as_array().map_or(0, Vec::len);
            let parts: Option<Vec<f64>> = match given {
                Value::Array(a) => a.iter().map(number_of).collect(),
                Value::String(s) => s.split(|c: char| c.is_whitespace() || c == ',').filter(|t| !t.is_empty()).map(|t| number_of(&json!(t))).collect(),
                _ => None,
            };
            match parts {
                Some(p) if p.len() == want => Ok(json!(p)),
                _ => Err(format!("{name} takes {want} numbers, not {}", setting_text(given))),
            }
        }
        "text" => Ok(json!(setting_text(given))),
        // A list or anything else kept as JSON: the text read as JSON.
        _ => match given {
            Value::String(s) => serde_json::from_str(s).map_err(|_| format!("{name} takes JSON, not {s}")),
            other => Ok(other.clone()),
        },
    }
}

/// A short name for an edit, as a list shows it: `Extrude Face f[1]`, `Point Move (3 points)`.
pub fn edit_label(e: &Value) -> String {
    let ty = e.get("type").and_then(Value::as_str).unwrap_or("?");
    if ty == TWEAK_TYPE {
        let n = e.get("points").and_then(Value::as_array).map_or(0, Vec::len);
        return format!("Point Move ({n} point{})", if n == 1 { "" } else { "s" });
    }
    let bare = ty.strip_prefix("poly").unwrap_or(ty).trim_end_matches(|c: char| c.is_ascii_digit());
    let mut words = String::new();
    for (k, c) in bare.chars().enumerate() {
        if k > 0 && c.is_ascii_uppercase() {
            words.push(' ');
        }
        words.push(if k == 0 { c.to_ascii_uppercase() } else { c });
    }
    let comps = e.get("components").and_then(Value::as_str).unwrap_or_default();
    if comps.is_empty() {
        words
    } else {
        format!("{words} {comps}")
    }
}

/// Changes edit `index` of node: on or off, its settings (`[name, value, name, value, ...]`), and where it stands in
/// the list, or takes it out. One value of the node is set, so it is one step of undo. Nothing changes on an error.
pub fn change_edit(g: &mut Graph, node: NodeId, index: i64, on: Option<bool>, settings: &[Value], move_to: Option<i64>, remove: bool) -> CmdResult<()> {
    let path = g.path(node);
    let mut edits = edits_of(g.node(node).ok_or_else(|| CommandError::new("no such node"))?.data());
    let count = edits.len();
    let at = usize::try_from(index).ok().filter(|&i| i < count).ok_or_else(|| {
        CommandError::new(if count == 0 { format!("{path} holds no edits") } else { format!("{path}: no edit {index}; it holds edits 0 to {}", count - 1) })
    })?;
    if remove && (on.is_some() || !settings.is_empty() || move_to.is_some()) {
        return Err(CommandError::new("polyEdits: -remove does not go with -on, -setting or -moveTo"));
    }
    if remove {
        edits.remove(at);
    } else {
        if !settings.is_empty() {
            if settings.len() % 2 != 0 {
                return Err(CommandError::new("polyEdits: -setting takes a name and a value"));
            }
            let e = &mut edits[at];
            if e.get("type").and_then(Value::as_str) == Some(TWEAK_TYPE) {
                return Err(CommandError::new(format!("{path}: edit {at} is a point move, which has no settings")));
            }
            let Some(map) = e.get_mut("settings").and_then(Value::as_object_mut) else {
                return Err(CommandError::new(format!("{path}: edit {at} has no settings")));
            };
            for pair in settings.chunks(2) {
                let name = pair[0].as_str().map(str::to_string).unwrap_or_else(|| setting_text(&pair[0]));
                let Some(old) = map.get(&name) else {
                    let mut names: Vec<&String> = map.keys().collect();
                    names.sort();
                    let names: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
                    return Err(CommandError::new(format!("{path}: edit {at} has no setting {name}; it has {}", names.join(", "))));
                };
                let v = setting_value(&name, old, &pair[1]).map_err(|why| CommandError::new(format!("{path}: edit {at}: {why}")))?;
                map.insert(name, v);
            }
        }
        if let Some(b) = on {
            edits[at]["on"] = json!(b);
        }
        if let Some(to) = move_to {
            let to = usize::try_from(to).ok().filter(|&i| i < count).ok_or_else(|| CommandError::new(format!("{path}: cannot move edit {at} to {to}; the list runs from 0 to {}", count - 1)))?;
            let e = edits.remove(at);
            edits.insert(to, e);
        }
    }
    g.set_value(plug(node, EDITS), PlugValue::String(Value::Array(edits).to_string())).map_err(|e| CommandError::new(e.to_string()))?;
    Ok(())
}

// ---------------------------------------------------------------------------------------------------------------------
// The command

fn poly_edits(s: &mut Session, a: &Args) -> CmdResult {
    let names = a.named();
    let g = &mut s.graph;
    let targets: Vec<String> = if names.is_empty() { g.selection().iter().map(|&id| g.path(id)).collect() } else { names };
    if targets.is_empty() {
        return Err(CommandError::new("polyEdits: name a mesh, or an azPolyEdits node, or select one"));
    }
    let node_of = |g: &Graph, name: &str| -> CmdResult<NodeId> {
        let id = g.find(name)?.ok_or_else(|| CommandError::new(format!("No object matches name: {name}")))?;
        if is_poly_edits(g, id) {
            return Ok(id);
        }
        // A mesh: the fold nearest it, past the edits made after it.
        let sh = mesh_of(g, name)?;
        let (mut p, _) = crate::modifiers::chain_base(g, sh);
        let mut seen = Vec::new();
        while let Some(src) = g.source(&p) {
            let id = src.node;
            if is_poly_edits(g, id) {
                return Ok(id);
            }
            let edit = g.node(id).is_some_and(|n| n.ty().name == TWEAK_TYPE || (n.ty().is_a(BASE_TYPE) && history::op(&n.ty().name).is_some()));
            if !edit || src.attr != OUTPUT as i32 || seen.contains(&id) {
                break;
            }
            seen.push(id);
            p = plug(id, INPUT_POLYMESH);
        }
        Err(CommandError::new(format!("{name}: no azPolyEdits node feeds it")))
    };
    let switch = |name: &str| a.flags.get(name).and_then(|v| v.as_bool().or_else(|| v.as_i64().map(|i| i != 0)).or_else(|| v.as_f64().map(|x| x != 0.0)));
    let join_new = switch("joinNew");
    let index = match a.flags.get("index") {
        None | Some(Value::Null) => None,
        Some(v) => Some(v.as_i64().ok_or_else(|| CommandError::new(format!("polyEdits: -index takes a whole number, not {v}")))?),
    };
    if a.bool("query") {
        let id = node_of(g, &targets[0])?;
        let asked = |f: &str, short: &str| a.get("queried").and_then(Value::as_array).is_some_and(|q| q.iter().any(|x| x == f || x == short)) || a.flags.contains_key(f);
        if let Some(i) = index {
            let edits = edits_of(g.node(id).unwrap().data());
            let e = usize::try_from(i).ok().and_then(|k| edits.get(k)).ok_or_else(|| {
                CommandError::new(if edits.is_empty() { format!("{} holds no edits", g.path(id)) } else { format!("{}: no edit {i}; it holds edits 0 to {}", g.path(id), edits.len() - 1) })
            })?;
            if asked("on", "on") {
                return Ok(json!(e.get("on").and_then(Value::as_bool).unwrap_or(true)));
            }
            if asked("settings", "sts") {
                // Name and value as text, in pairs, by name.
                let mut pairs: Vec<(&String, &Value)> = e.get("settings").and_then(Value::as_object).map(|m| m.iter().collect()).unwrap_or_default();
                pairs.sort_by(|x, y| x.0.cmp(y.0));
                return Ok(json!(pairs.into_iter().flat_map(|(k, v)| [k.clone(), setting_text(v)]).collect::<Vec<_>>()));
            }
            if asked("components", "cmp") {
                return Ok(json!(e.get("components").and_then(Value::as_str).unwrap_or_default()));
            }
            return Ok(e.get("type").cloned().unwrap_or(Value::Null));
        }
        if asked("joinNew", "jn") {
            return Ok(json!(joins(g, id)));
        }
        let edits = edits_of(g.node(id).unwrap().data());
        if a.bool("count") {
            return Ok(json!(edits.len()));
        }
        // -q -editList, the default: each edit's type.
        let list: Vec<Value> = edits.iter().map(|e| e.get("type").cloned().unwrap_or(Value::Null)).collect();
        return Ok(Value::Array(list));
    }
    let fold_it = a.bool("fold");
    let unfold_it = a.bool("unfold");
    if a.bool("edit") {
        if fold_it || unfold_it {
            return Err(CommandError::new("polyEdits: -edit does not go with -fold or -unfold"));
        }
        let on = switch("on");
        let settings: Vec<Value> = match a.flags.get("setting") {
            None | Some(Value::Null) => Vec::new(),
            // Python gives pairs as lists of their own: [("offset", 0.3), ("segments", 2)].
            Some(Value::Array(v)) if !v.is_empty() && v.iter().all(|x| x.as_array().is_some_and(|p| p.len() == 2 && p[0].is_string())) => {
                v.iter().flat_map(|x| x.as_array().unwrap().clone()).collect()
            }
            Some(Value::Array(v)) => v.clone(),
            Some(v) => vec![v.clone()],
        };
        let move_to = match a.flags.get("moveTo") {
            None | Some(Value::Null) => None,
            Some(v) => Some(v.as_i64().ok_or_else(|| CommandError::new(format!("polyEdits: -moveTo takes a whole number, not {v}")))?),
        };
        let remove = a.bool("remove");
        let one_edit = on.is_some() || !settings.is_empty() || move_to.is_some() || remove;
        if one_edit || index.is_some() {
            let Some(i) = index else { return Err(CommandError::new("polyEdits: -on, -setting, -moveTo and -remove need -index")) };
            if !one_edit {
                return Err(CommandError::new("polyEdits: -edit -index needs -on, -setting, -moveTo or -remove"));
            }
            if targets.len() != 1 {
                return Err(CommandError::new("polyEdits: -index names an edit of one node; name one"));
            }
            let id = node_of(g, &targets[0])?;
            g.open_chunk(if remove { "Take Out Edit" } else if move_to.is_some() { "Move Edit" } else { "Change Edit" });
            let r = change_edit(g, id, i, on, &settings, move_to, remove).and_then(|_| match join_new {
                Some(j) => g.set_value(plug(id, JOIN), PlugValue::Bool(j)).map_err(|e| CommandError::new(e.to_string())),
                None => Ok(()),
            });
            g.close_chunk();
            r?;
            return Ok(json!([g.path(id)]));
        }
        let Some(on) = join_new else { return Err(CommandError::new("polyEdits: -edit needs -joinNew, or -index with -on, -setting, -moveTo or -remove")) };
        let nodes: Vec<NodeId> = targets.iter().map(|t| node_of(g, t)).collect::<CmdResult<_>>()?;
        g.open_chunk("Join New Edits");
        let mut r = Ok(());
        for &id in &nodes {
            if let Err(e) = g.set_value(plug(id, JOIN), PlugValue::Bool(on)) {
                r = Err(CommandError::new(e.to_string()));
                break;
            }
        }
        g.close_chunk();
        r?;
        return Ok(json!(nodes.iter().map(|&id| g.path(id)).collect::<Vec<_>>()));
    }
    if fold_it == unfold_it {
        return Err(CommandError::new("polyEdits: give -fold or -unfold"));
    }
    if unfold_it && join_new.is_some() {
        return Err(CommandError::new("polyEdits: -joinNew goes with -fold or -edit"));
    }
    if fold_it {
        let meshes: Vec<NodeId> = targets.iter().map(|t| mesh_of(g, t)).collect::<CmdResult<_>>()?;
        let name = a.string("name", "");
        g.open_chunk("Fold Edits");
        let mut out = Vec::new();
        let mut r = Ok(());
        for m in meshes {
            match fold(g, m, if out.is_empty() { &name } else { "" }) {
                Ok(id) => {
                    if let Some(on) = join_new {
                        if let Err(e) = g.set_value(plug(id, JOIN), PlugValue::Bool(on)) {
                            r = Err(CommandError::new(e.to_string()));
                            break;
                        }
                    }
                    out.push(g.path(id))
                }
                Err(e) => {
                    r = Err(e);
                    break;
                }
            }
        }
        g.close_chunk();
        r?;
        return Ok(json!(out));
    }
    let nodes: Vec<NodeId> = targets.iter().map(|t| node_of(g, t)).collect::<CmdResult<_>>()?;
    g.open_chunk("Unfold Edits");
    let mut out = Vec::new();
    let mut r = Ok(());
    for id in nodes {
        match unfold(g, id) {
            Ok(made) => out.extend(made.into_iter().map(|h| g.path(h))),
            Err(e) => {
                r = Err(e);
                break;
            }
        }
    }
    g.close_chunk();
    r?;
    Ok(json!(out))
}

pub fn register(c: &mut Commands<Session>) {
    use aztek_ops::{CommandDef, FlagDef};
    register_type();
    c.register(
        CommandDef::<Session>::new(
            "polyEdits",
            "The modelling node: -fold puts the run of edits feeding a mesh (its per-edit history nodes and point moves) into one azPolyEdits node and returns it; -unfold gives a node's edits back as per-edit nodes and returns them. -q lists the edits a node (or the node feeding a mesh) holds. -joinNew with -fold or -edit sets whether new edits on the mesh join the node (the newest stays its own node until the next is made); -q -joinNew says. -e -index with -on, -setting, -moveTo or -remove turns one edit on or off, changes its settings, moves it or takes it out, as one step of undo; -q -index says what an edit holds.",
            poly_edits,
        )
        .positional("objects")
        .flag(FlagDef::new("fold", "fd", ArgType::Bool, Value::Null, "Fold the run of edits feeding each mesh named into one node."))
        .flag(FlagDef::new("unfold", "ufd", ArgType::Bool, Value::Null, "Give each node's edits back as per-edit nodes."))
        .flag(FlagDef::new("name", "n", ArgType::String, Value::Null, "With -fold: the new node's name."))
        .flag(FlagDef::new("editList", "el", ArgType::Bool, Value::Null, "With -q: each edit's type, source first (the default)."))
        .flag(FlagDef::new("count", "c", ArgType::Bool, Value::Null, "With -q: how many edits the node holds."))
        .flag(FlagDef::new("joinNew", "jn", ArgType::Bool, Value::Null, "With -fold or -edit: whether new edits on the mesh join the node. With -q: whether they do."))
        .flag(FlagDef::new("index", "ix", ArgType::Int, Value::Null, "Which edit of the node, 0 being the first (nearest the source). With -e: the edit -on, -setting, -moveTo or -remove change. With -q: that edit's type, or with -on, -settings or -components what it holds."))
        .flag(FlagDef::new("on", "on", ArgType::Bool, Value::Null, "With -e -index: turn the edit on or off (off, it passes the mesh through). With -q -index: whether it is on."))
        .flag(FlagDef::new("setting", "st", ArgType::Any, Value::Null, "With -e -index: a setting's name and its new value, named as its command's flag (offset, divisions); give the flag again for more. The value is read as the kind the setting holds.").multi(2))
        .flag(FlagDef::new("settings", "sts", ArgType::Bool, Value::Null, "With -q -index: the edit's settings as names and values in pairs, by name."))
        .flag(FlagDef::new("components", "cmp", ArgType::Bool, Value::Null, "With -q -index: the components the edit works on."))
        .flag(FlagDef::new("moveTo", "mt", ArgType::Int, Value::Null, "With -e -index: move the edit to this place in the list."))
        .flag(FlagDef::new("remove", "rm", ArgType::Bool, Value::Null, "With -e -index: take the edit out of the node."))
        .flag(FlagDef::new("edit", "e", ArgType::Bool, Value::Null, "Edit mode: change -joinNew on the nodes named (or the nodes feeding the meshes named), or with -index one edit of a node."))
        .flag(FlagDef::new("query", "q", ArgType::Bool, Value::Null, "Query mode."))
        .flag(FlagDef::new("queried", "", ArgType::List, Value::Null, "Flags asked about in query mode.")),
    );
}
