//! The reference's render setup, read from and written to files (Mantis, Lighting 6.1d3a).
//!
//! A render setup is a list of `renderSetupLayer` nodes under the `renderSetup` node. Each drives a render layer of
//! its own (its `legacyRenderLayer`, named `rs_` and the layer's name in the reference's files), and holds a list of
//! collections. A collection's `simpleSelector` picks objects; under a collection are overrides (`absOverride`: a
//! value for an attribute on what the collection picked) and collections of its own, which pick among what their
//! parent picked. A `renderSettingsCollection` holds `absUniqueOverride`s, each naming the node it sets.
//! Relative overrides (`relOverride`, `relUniqueOverride`, Lighting 6.1d3c1) set a number or a colour to the value it
//! had before them times their `multiply` plus their `offset`, each part alone for a colour. The value before them is
//! what an override earlier in the layer set, else the value outside any layer. They take numbers and colours only.
//!
//! The light and AOV collections (Lighting 6.1d3c2). A layer's `lightsCollection` picks the scene's lights (a pattern
//! of `*` filtered to lights, as the Python model makes it) and so makes them members of the layer; under it, each
//! `lightsChildCollection` picks one light by name and holds the overrides on it. A named light transform stands for
//! the light shapes under it, as with any selector filtered to shapes or lights. A layer's `aovCollection` holds an
//! `aovChildCollection` for each AOV the layer changes: its selector (`arnoldAOVChildSelector`, the reference
//! renderer's) names the `aiAOV` node in `arnoldAOVNodeName`, and its overrides set that node's attributes, `enabled`
//! above all, so a layer renders its own AOVs. The lights and AOV collections do not narrow what the collections under
//! them pick, and an AOV collection makes nothing a member. Read from the reference's documented interface as
//! remembered; not checked against the reference itself here.
//!
//! Aztek keeps these nodes as the reference's files hold them, so a file round-trips, and works out from them what
//! the driven render layer (render_layers.rs) holds: its members are what the collections pick, its adjustments the
//! overrides' values. That is done when a file has been read and when the layer is made current, so switching to it
//! shows and renders it as the setup says. The driven layer's adjustments are not saved: they are worked out again.
//!
//! How a selector picks (from what the reference's files hold; not checked against the reference itself here):
//! - `staticSelection` is node names or paths, one a line.
//! - `pattern` is names split by commas, with `*` and `?`. A name starting with `-` leaves out what it matches; a
//!   pattern of such names alone leaves them out of everything. `::` in front matches the name in any namespace, `|`
//!   matches against the path, and a name with neither matches in the root namespace.
//! - `typeFilter`: 0 any node, 1 transforms, 2 shapes, 3 shaders, 4 lights (2 and 4 as files use them, 1 and 3 by
//!   their order in the reference's menu). Another value is read as any node, with a warning.
//!
//! Lists are linked as the reference writes them: a parent's `listItems` into each child's `parentList`, a child's
//! `next` into the following one's `previous`. A list item turned off (`selfEnabled` 0), or under one that is off,
//! adds nothing. The other kinds of override and collection are kept in the file but not applied yet.

use std::collections::{HashMap, HashSet};

use crate::graph::Graph;
use crate::plug::{NodeId, PlugRef, PlugType, PlugValue};
use crate::render_layers as rl;

pub const SETUP: &str = "renderSetup";
pub const LAYER: &str = "renderSetupLayer";
pub const COLLECTION: &str = "collection";
pub const SETTINGS_COLLECTION: &str = "renderSettingsCollection";
pub const SELECTOR: &str = "simpleSelector";
pub const ABS_OVERRIDE: &str = "absOverride";
pub const ABS_UNIQUE_OVERRIDE: &str = "absUniqueOverride";
pub const REL_OVERRIDE: &str = "relOverride";
pub const REL_UNIQUE_OVERRIDE: &str = "relUniqueOverride";
pub const LIGHTS_COLLECTION: &str = "lightsCollection";
pub const LIGHTS_CHILD: &str = "lightsChildCollection";
pub const AOV_COLLECTION: &str = "aovCollection";
pub const AOV_CHILD: &str = "aovChildCollection";
/// The reference renderer's selector of one AOV node, under an AOV child collection.
pub const AOV_SELECTOR: &str = "arnoldAOVChildSelector";

/// The node types of the render setup, kept and saved as the reference writes them.
pub const TYPES: &[&str] = &[SETUP, LAYER, COLLECTION, SETTINGS_COLLECTION, SELECTOR, ABS_OVERRIDE, ABS_UNIQUE_OVERRIDE, REL_OVERRIDE, REL_UNIQUE_OVERRIDE, LIGHTS_COLLECTION, LIGHTS_CHILD, AOV_COLLECTION, AOV_CHILD, AOV_SELECTOR];

/// Every kind of collection.
pub const COLLECTIONS: &[&str] = &[COLLECTION, SETTINGS_COLLECTION, LIGHTS_COLLECTION, LIGHTS_CHILD, AOV_COLLECTION, AOV_CHILD];

/// Collections whose picks are no members of the layer: render settings and AOVs.
const NOT_MEMBERS: &[&str] = &[SETTINGS_COLLECTION, AOV_COLLECTION, AOV_CHILD];

/// Collections that do not narrow what the collections under them pick.
const PASS_THROUGH: &[&str] = &[LIGHTS_COLLECTION, AOV_COLLECTION];

/// Whether a node is a collection of any kind.
pub fn is_collection(g: &Graph, id: NodeId) -> bool {
    g.node(id).is_some_and(|n| COLLECTIONS.contains(&n.ty().name.as_str()))
}

/// The kinds of override this module applies.
pub const OVERRIDES: &[&str] = &[ABS_OVERRIDE, ABS_UNIQUE_OVERRIDE, REL_OVERRIDE, REL_UNIQUE_OVERRIDE];

/// The reference's other render setup types: kept from a file as unknown nodes, not applied.
const NOT_APPLIED: &[&str] = &["connectionOverride", "shaderOverride", "materialOverride"];

fn type_name(g: &Graph, id: NodeId) -> String {
    g.node(id).map(|n| n.ty().name.clone()).unwrap_or_default()
}

fn is(g: &Graph, id: NodeId, ty: &str) -> bool {
    g.node(id).is_some_and(|n| n.ty().name == ty)
}

fn plug(g: &Graph, id: NodeId, attr: &str) -> Option<PlugRef> {
    let i = g.node(id)?.ty().attr_index(attr)?;
    Some(PlugRef::new(id, i as i32))
}

/// The node connected into the attribute.
fn source(g: &Graph, id: NodeId, attr: &str) -> Option<NodeId> {
    plug(g, id, attr).and_then(|p| g.source(&p)).map(|s| s.node)
}

fn text(g: &Graph, id: NodeId, attr: &str) -> String {
    match plug(g, id, attr).and_then(|p| g.peek(&p)) {
        Some(PlugValue::String(s)) => s,
        _ => String::new(),
    }
}

fn number(g: &Graph, id: NodeId, attr: &str) -> i64 {
    plug(g, id, attr).and_then(|p| g.peek(&p)).and_then(|v| v.scalar()).map_or(0, |v| v as i64)
}

fn self_enabled(g: &Graph, id: NodeId) -> bool {
    match plug(g, id, "selfEnabled").and_then(|p| g.peek(&p)) {
        Some(PlugValue::Bool(b)) => b,
        Some(v) => v.scalar().is_none_or(|x| x != 0.0),
        None => true,
    }
}

/// The render setup layer that drives a render layer, if one does.
pub fn setup_layer_of(g: &Graph, legacy: NodeId) -> Option<NodeId> {
    let msg = plug(g, legacy, "message")?;
    g.destinations(&msg).into_iter().map(|d| d.node).find(|&n| is(g, n, LAYER) && source(g, n, "legacyRenderLayer") == Some(legacy))
}

/// The render layer a render setup layer drives.
pub fn legacy_layer(g: &Graph, layer: NodeId) -> Option<NodeId> {
    source(g, layer, "legacyRenderLayer").filter(|&l| rl::is_layer(g, l))
}

/// Every render setup layer, in node order.
pub fn layers(g: &Graph) -> Vec<NodeId> {
    g.nodes().into_iter().filter(|&n| is(g, n, LAYER)).collect()
}

/// A list's items in order: those whose `parentList` comes from the parent's `listItems`, from the one with no
/// `previous` along `next`; any not reached that way after them, in node order.
pub fn children(g: &Graph, parent: NodeId) -> Vec<NodeId> {
    let Some(lit) = plug(g, parent, "listItems") else { return Vec::new() };
    let mut items: Vec<NodeId> = g.destinations(&lit).into_iter().filter(|d| g.attr(d).name == "parentList").map(|d| d.node).collect();
    items.sort();
    items.dedup();
    let set: HashSet<NodeId> = items.iter().copied().collect();
    let next_of = |n: NodeId| -> Option<NodeId> {
        let p = plug(g, n, "next")?;
        g.destinations(&p).into_iter().filter(|d| g.attr(d).name == "previous").map(|d| d.node).find(|m| set.contains(m))
    };
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let heads: Vec<NodeId> = items.iter().copied().filter(|&n| source(g, n, "previous").is_none_or(|p| !set.contains(&p))).collect();
    for h in heads {
        let mut n = Some(h);
        while let Some(x) = n {
            if !seen.insert(x) {
                break;
            }
            out.push(x);
            n = next_of(x);
        }
    }
    out.extend(items.into_iter().filter(|n| !seen.contains(n)));
    out
}

/// Whether the item and every list above it are on.
pub fn enabled(g: &Graph, item: NodeId) -> bool {
    let mut seen = HashSet::new();
    let mut n = Some(item);
    while let Some(x) = n {
        if !seen.insert(x) {
            break;
        }
        if !self_enabled(g, x) {
            return false;
        }
        n = source(g, x, "parentList");
    }
    true
}

/// What one pattern word matches against: the path for `|`, the name in any namespace for `::`, else the name.
fn word_matches(g: &Graph, id: NodeId, word: &str) -> bool {
    let Some(n) = g.node(id) else { return false };
    if word.contains('|') {
        let path = g.path(id);
        let full = if path.starts_with('|') { path } else { format!("|{path}") };
        let w = if word.starts_with('|') || word.starts_with('*') { word.to_string() } else { format!("*|{word}") };
        return crate::ref_core::glob(&w, &full);
    }
    let name = n.name();
    if let Some(rest) = word.strip_prefix("::") {
        let short = name.rsplit(':').next().unwrap_or(name);
        return crate::ref_core::glob(rest, short) || crate::ref_core::glob(rest, name);
    }
    crate::ref_core::glob(word, name)
}

fn of_kind(g: &Graph, id: NodeId, filter: i64) -> bool {
    let Some(n) = g.node(id) else { return false };
    let t = n.ty();
    match filter {
        1 => t.dag && t.is_a("transform"),
        2 => t.dag && t.is_a("shape"),
        3 => crate::shading::is_material_type(t),
        4 => crate::lights::is_light_type(&t.name),
        _ => true,
    }
}

/// Nodes a selector may pick: everything but the render setup's own nodes and the render layers.
fn candidates(g: &Graph) -> Vec<NodeId> {
    // Kept by the graph until a node is made or deleted, so the selectors of one walk share it.
    g.nodes_where("renderSetup.candidates", |n| {
        let t = n.ty().name.as_str();
        !TYPES.contains(&t) && !NOT_APPLIED.contains(&t) && t != rl::TYPE && t != rl::MANAGER
    })
}

/// What a selector picks, among `pool` when given.
pub fn select(g: &Graph, selector: NodeId, pool: Option<&HashSet<NodeId>>, warnings: &mut Vec<String>) -> Vec<NodeId> {
    if is(g, selector, AOV_SELECTOR) {
        // One AOV node, by name.
        let name = text(g, selector, "arnoldAOVNodeName");
        let name = name.trim();
        if name.is_empty() {
            return Vec::new();
        }
        return match g.find(name) {
            Ok(Some(id)) if is(g, id, "aiAOV") => vec![id].into_iter().filter(|id| pool.is_none_or(|p| p.contains(id))).collect(),
            Ok(Some(_)) => {
                warnings.push(format!("{}: {name} is no AOV", g.path(selector)));
                Vec::new()
            }
            _ => {
                warnings.push(format!("{}: {name} is not in the scene", g.path(selector)));
                Vec::new()
            }
        };
    }
    let filter = number(g, selector, "typeFilter");
    if !(0..=4).contains(&filter) {
        warnings.push(format!("{}: type filter {filter} is not known here; any node is taken", g.path(selector)));
    }
    let all = candidates(g);
    let mut picked: HashSet<NodeId> = HashSet::new();
    for line in text(g, selector, "staticSelection").lines().map(str::trim).filter(|l| !l.is_empty()) {
        match g.find(line) {
            Ok(Some(id)) => {
                picked.insert(id);
                // A named transform stands for the shapes or lights under it when the filter takes only those.
                if matches!(filter, 2 | 4) {
                    picked.extend(g.descendants(id));
                }
            }
            _ => warnings.push(format!("{}: {line} is not in the scene", g.path(selector))),
        }
    }
    let pattern = text(g, selector, "pattern");
    let words: Vec<(bool, String)> = pattern
        .split(',')
        .map(str::trim)
        .filter(|w| !w.is_empty() && *w != "-")
        .map(|w| match w.strip_prefix('-') {
            Some(rest) => (true, rest.trim().to_string()),
            None => (false, w.to_string()),
        })
        .collect();
    if !words.is_empty() {
        let only_out = words.iter().all(|w| w.0);
        for &id in &all {
            let inside = only_out || words.iter().any(|(out, w)| !out && word_matches(g, id, w));
            if inside && !words.iter().any(|(out, w)| *out && word_matches(g, id, w)) {
                picked.insert(id);
            }
        }
    }
    let mut out: Vec<NodeId> = picked.into_iter().filter(|&id| of_kind(g, id, filter) && pool.is_none_or(|p| p.contains(&id))).collect();
    out.sort();
    out
}

/// What a render setup layer comes to: its members and each plug's value (as render_layers keeps values, as text).
#[derive(Debug, Default, Clone)]
pub struct Resolved {
    pub members: Vec<NodeId>,
    pub overrides: Vec<(PlugRef, String)>,
}

fn override_value(g: &mut Graph, o: NodeId) -> Option<PlugValue> {
    let path = g.path(o);
    let p = g.plug(&format!("{path}.attrValue")).ok()?;
    g.value(&p).ok()
}

/// A relative override's `multiply` or `offset`: a number, or a colour's three parts.
fn factor(g: &mut Graph, o: NodeId, attr: &str) -> Option<PlugValue> {
    let path = g.path(o);
    let p = g.plug(&format!("{path}.{attr}")).ok()?;
    match g.value(&p).ok()? {
        v @ (PlugValue::Float(_) | PlugValue::Vec3(_)) => Some(v),
        PlugValue::Int(i) => Some(PlugValue::Float(i as f64)),
        PlugValue::Bool(b) => Some(PlugValue::Float(b as i64 as f64)),
        _ => None,
    }
}

/// `base * multiply + offset`, part by part for a colour; a single number scales every part of a colour. None when
/// the base is no number or colour, or a colour's factor is given to a single number.
pub fn relative(base: &PlugValue, multiply: &PlugValue, offset: &PlugValue) -> Option<PlugValue> {
    let as3 = |v: &PlugValue| match v {
        PlugValue::Float(f) => Some(glam::DVec3::splat(*f)),
        PlugValue::Vec3(v) => Some(*v),
        _ => None,
    };
    let one = |v: &PlugValue| match v {
        PlugValue::Float(f) => Some(*f),
        _ => None,
    };
    Some(match base {
        PlugValue::Float(f) => PlugValue::Float(f * one(multiply)? + one(offset)?),
        PlugValue::Int(i) => PlugValue::Float(*i as f64 * one(multiply)? + one(offset)?),
        PlugValue::Vec3(v) => PlugValue::Vec3(*v * as3(multiply)? + as3(offset)?),
        _ => return None,
    })
}

/// The default layer's copies of the values outside any layer while another layer is current; empty otherwise.
fn outside_values(g: &Graph) -> HashMap<PlugRef, String> {
    match (rl::default_layer(g), rl::current(g)) {
        (Some(def), Some(cur)) if cur != def => rl::adjustments(g, def).into_iter().map(|a| (a.plug, a.value)).collect(),
        _ => HashMap::new(),
    }
}

fn target_plug(g: &Graph, node: NodeId, attr: &str) -> Option<PlugRef> {
    // A plain attribute of the node's type by its index; a child, an element or an attribute of its own by name.
    let plain = if attr.contains(['.', '[']) { None } else { plug(g, node, attr) };
    let p = match plain {
        Some(p) => p,
        None => g.plug(&format!("{}.{attr}", g.path(node))).ok()?,
    };
    // A plug driven by a connection takes no value.
    let whole = PlugRef { component: -1, ..p };
    (g.source(&p).is_none() && g.source(&whole).is_none()).then_some(p)
}

struct Walk<'a> {
    out: Resolved,
    warnings: &'a mut Vec<String>,
    order: HashMap<PlugRef, usize>,
    skipped: HashSet<String>,
    /// `outside_values`, read once a walk when a relative override first wants it.
    outside: Option<HashMap<PlugRef, String>>,
}

/// What an override does to a plug: sets a value, or scales and shifts the value before it.
enum How {
    Absolute(PlugValue),
    Relative(PlugValue, PlugValue),
}

impl Walk<'_> {
    fn apply(&mut self, g: &mut Graph, o: NodeId, p: PlugRef, how: &How) {
        match how {
            How::Absolute(v) => self.put(g, p, v),
            How::Relative(m, off) => {
                let numeric = p.component >= 0 || matches!(g.attr(&p).ty, PlugType::Float | PlugType::Int | PlugType::Vec3);
                // The value before it: an earlier override's in this layer, else the value outside the layers.
                let before = match self.order.get(&p) {
                    Some(&i) => rl::decode(&self.out.overrides[i].1),
                    None => {
                        let copies = self.outside.get_or_insert_with(|| outside_values(g));
                        match copies.get(&p) {
                            Some(v) => rl::decode(v),
                            None => g.value(&p).ok(),
                        }
                    }
                };
                match before.filter(|_| numeric).and_then(|b| relative(&b, m, off)) {
                    Some(v) => self.put(g, p, &v),
                    None => {
                        let what = g.plug_name(&p);
                        let line = format!("{}: {what} is no number or colour to scale, or its multiply and offset do not fit it", g.path(o));
                        if !self.warnings.contains(&line) {
                            self.warnings.push(line);
                        }
                    }
                }
            }
        }
    }

    fn put(&mut self, g: &Graph, p: PlugRef, v: &PlugValue) {
        let v = rl::fit(g, &p, v.clone());
        let Some(t) = rl::encode(&v) else { return };
        match self.order.get(&p) {
            Some(&i) => self.out.overrides[i].1 = t,
            None => {
                self.order.insert(p, self.out.overrides.len());
                self.out.overrides.push((p, t));
            }
        }
    }

    fn collection(&mut self, g: &mut Graph, c: NodeId, pool: Option<&HashSet<NodeId>>, depth: usize) {
        if depth > 64 || !enabled(g, c) {
            return;
        }
        let kind = type_name(g, c);
        let picked = match selector(g, c) {
            Some(s) => select(g, s, pool, self.warnings),
            None => Vec::new(),
        };
        if !NOT_MEMBERS.contains(&kind.as_str()) {
            self.out.members.extend(picked.iter().copied().filter(|&n| g.node(n).is_some_and(|x| x.ty().dag)));
        }
        let within: Option<HashSet<NodeId>> = if PASS_THROUGH.contains(&kind.as_str()) {
            pool.cloned()
        } else {
            let mut w = HashSet::new();
            for &n in &picked {
                w.insert(n);
                w.extend(g.descendants(n));
            }
            Some(w)
        };
        for child in children(g, c) {
            let ty = type_name(g, child);
            match ty.as_str() {
                t if COLLECTIONS.contains(&t) => self.collection(g, child, within.as_ref(), depth + 1),
                ABS_OVERRIDE | ABS_UNIQUE_OVERRIDE | REL_OVERRIDE | REL_UNIQUE_OVERRIDE => {
                    if !enabled(g, child) {
                        continue;
                    }
                    let attr = text(g, child, "attribute");
                    if attr.is_empty() {
                        continue;
                    }
                    let relative = matches!(ty.as_str(), REL_OVERRIDE | REL_UNIQUE_OVERRIDE);
                    let how = if relative {
                        match (factor(g, child, "multiply"), factor(g, child, "offset")) {
                            (Some(m), Some(o)) => How::Relative(m, o),
                            _ => {
                                self.warnings.push(format!("{}: no multiply and offset to apply", g.path(child)));
                                continue;
                            }
                        }
                    } else {
                        match override_value(g, child) {
                            Some(v) => How::Absolute(v),
                            None => {
                                self.warnings.push(format!("{}: no value to set", g.path(child)));
                                continue;
                            }
                        }
                    };
                    if matches!(ty.as_str(), ABS_UNIQUE_OVERRIDE | REL_UNIQUE_OVERRIDE) {
                        let target = text(g, child, "targetNodeName");
                        match g.find(&target).ok().flatten().and_then(|t| target_plug(g, t, &attr)) {
                            Some(p) => self.apply(g, child, p, &how),
                            None => self.warnings.push(format!("{}: no plug {target}.{attr} to set", g.path(child))),
                        }
                    } else {
                        for &n in &picked {
                            if let Some(p) = target_plug(g, n, &attr) {
                                self.apply(g, child, p, &how);
                            }
                        }
                    }
                }
                other => {
                    if self.skipped.insert(other.to_string()) {
                        self.warnings.push(format!("{}: a {other} is kept but not applied yet", g.path(child)));
                    }
                }
            }
        }
    }
}

/// What a render setup layer holds and sets, worked out from its collections.
pub fn resolve(g: &mut Graph, layer: NodeId, warnings: &mut Vec<String>) -> Resolved {
    let mut w = Walk { out: Resolved::default(), warnings, order: HashMap::new(), skipped: HashSet::new(), outside: None };
    for c in children(g, layer) {
        w.collection(g, c, None, 0);
    }
    let mut out = w.out;
    out.members.sort();
    out.members.dedup();
    out
}

/// Makes a render layer driven by a render setup layer hold what the setup says: its members and its adjustments.
/// When the layer is current, the plugs take the values at once and the default layer keeps the values outside it.
/// Returns what could not be done; a layer no setup drives is left as it is.
pub fn sync(g: &mut Graph, legacy: NodeId) -> Vec<String> {
    sync_as(g, legacy, false)
}

/// `sync`, and with `keep_edits` a plug whose override has not changed keeps the value it has now, so a value set by
/// hand in the current layer is not put back while the layer follows the scene.
fn sync_as(g: &mut Graph, legacy: NodeId, keep_edits: bool) -> Vec<String> {
    let mut warnings = Vec::new();
    let Some(layer) = setup_layer_of(g, legacy) else { return warnings };
    let Some(def) = rl::default_layer(g) else { return warnings };
    if legacy == def {
        return warnings;
    }
    let r = resolve(g, layer, &mut warnings);
    // Members.
    let have: HashSet<NodeId> = rl::members(g, legacy).into_iter().collect();
    let want: HashSet<NodeId> = r.members.iter().copied().collect();
    let mut gone: Vec<NodeId> = have.iter().copied().filter(|m| !want.contains(m)).collect();
    gone.sort();
    if !gone.is_empty() {
        rl::remove_members(g, legacy, &gone);
    }
    let new: Vec<NodeId> = r.members.iter().copied().filter(|m| !have.contains(m)).collect();
    if let Err(e) = rl::add_members(g, legacy, &new) {
        warnings.push(format!("{}: {e}", g.path(legacy)));
    }
    // Adjustments.
    let current = rl::current(g) == Some(legacy);
    let wanted: HashMap<PlugRef, &String> = r.overrides.iter().map(|(p, v)| (*p, v)).collect();
    let mut held: HashMap<PlugRef, rl::Adjustment> = HashMap::new();
    for a in rl::adjustments(g, legacy) {
        if wanted.contains_key(&a.plug) {
            held.insert(a.plug, a);
        } else {
            let _ = rl::unadjust(g, legacy, &a.plug);
        }
    }
    // Read once: looked up for every override, a scan each would grow with the square of the layer's size.
    let outside: HashSet<PlugRef> = if current { rl::adjustments(g, def).into_iter().map(|a| a.plug).collect() } else { HashSet::new() };
    for (p, v) in &r.overrides {
        let had = held.remove(p);
        let same = had.as_ref().is_some_and(|a| &a.value == v);
        let result = match had {
            Some(_) if same => Ok(()),
            Some(a) => rl::set_element_value(g, legacy, a.element, v),
            None => {
                let base = if current && !outside.contains(p) { rl::now(g, p) } else { None };
                match base {
                    Some(b) => rl::add_raw(g, def, p, b),
                    None => Ok(()),
                }
                .and_then(|_| rl::add_raw(g, legacy, p, v.clone()))
            }
        };
        if let Err(e) = result {
            warnings.push(format!("{}: {e}", g.plug_name(p)));
            continue;
        }
        if current && !(keep_edits && same) {
            rl::set_text(g, p, v, &mut warnings);
        }
    }
    warnings
}

/// The render setup's nodes and what they hold, and the scene's names and connections, as one number: when it is the
/// same as last time, the current setup layer has nothing new to follow.
fn fingerprint(g: &Graph, legacy: NodeId) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (legacy, g.names_epoch(), g.wiring()).hash(&mut h);
    const VALUES: &[&str] = &["selfEnabled", "attribute", "attrValue", "multiply", "offset", "targetNodeName", "pattern", "staticSelection", "typeFilter", "arnoldAOVNodeName"];
    for id in g.nodes_where("renderSetup.nodes", |n| TYPES.contains(&n.ty().name.as_str())) {
        id.hash(&mut h);
        for a in VALUES {
            if let Some(v) = plug(g, id, a).and_then(|p| g.peek(&p)) {
                format!("{v:?}").hash(&mut h);
            }
        }
    }
    h.finish()
}

/// While a layer the render setup drives is current, it follows the scene: after each command, an object made,
/// renamed, moved under another parent or deleted joins or leaves it as its collections now pick, and an override,
/// selector or collection changed by any command (`setAttr` on it, a script, the Render Setup window) takes effect at
/// once, without making the layer current again. Runs inside the command's undo step, so undoing the command undoes
/// what followed from it. A plug whose override did not change keeps a value set on it by hand.
pub(crate) fn follow(s: &mut crate::session::Session) {
    let g = &mut s.graph;
    let Some(legacy) = rl::current(g) else { return };
    if rl::default_layer(g) == Some(legacy) || !drives(g, legacy) {
        return;
    }
    let before = fingerprint(g, legacy);
    if before == s.setup_seen {
        return;
    }
    let warnings = sync_as(g, legacy, true);
    // Each warning once while it lasts, not after every command.
    for w in &warnings {
        if !s.setup_warned.contains(w) {
            log::warn!("{w}");
        }
    }
    s.setup_warned = warnings;
    s.setup_seen = fingerprint(&s.graph, legacy);
}

/// After a file is read: every layer the render setup drives holds what it says.
pub fn after_read(g: &mut Graph) -> Vec<String> {
    let mut warnings = Vec::new();
    for layer in layers(g) {
        match legacy_layer(g, layer) {
            Some(l) => warnings.extend(sync(g, l)),
            None => warnings.push(format!("{}: drives no render layer", g.path(layer))),
        }
    }
    warnings
}

/// Whether the render layer's adjustments are the render setup's to work out, and so not saved.
pub fn drives(g: &Graph, legacy: NodeId) -> bool {
    setup_layer_of(g, legacy).is_some()
}

/// Whether a node is one the Lighting context shows of a render setup: its layers, collections and overrides. The
/// setup's root and the selectors are not: a selector is a part of its collection.
pub fn is_shown(g: &Graph, id: NodeId) -> bool {
    g.node(id).is_some_and(|n| {
        let t = n.ty().name.as_str();
        t == LAYER || COLLECTIONS.contains(&t) || OVERRIDES.contains(&t)
    })
}

/// Whether the list item itself is on, whatever the lists above it are.
pub fn on(g: &Graph, item: NodeId) -> bool {
    self_enabled(g, item)
}

/// The list a render setup item is in: its layer or collection.
pub fn parent(g: &Graph, item: NodeId) -> Option<NodeId> {
    source(g, item, "parentList")
}

/// A collection's selector.
pub fn selector(g: &Graph, collection: NodeId) -> Option<NodeId> {
    source(g, collection, "selector").filter(|&s| is(g, s, SELECTOR) || is(g, s, AOV_SELECTOR))
}

/// What a collection picks, among what the collections above it pick, whether or not it is on. Nothing for a node
/// that is no collection.
pub fn picks(g: &Graph, collection: NodeId) -> Vec<NodeId> {
    let mut chain = Vec::new();
    let mut seen = HashSet::new();
    let mut at = Some(collection);
    while let Some(c) = at {
        if !is_collection(g, c) || !seen.insert(c) || chain.len() > 64 {
            break;
        }
        chain.push(c);
        at = parent(g, c);
    }
    if chain.first() != Some(&collection) {
        return Vec::new();
    }
    let mut warnings = Vec::new();
    let mut pool: Option<HashSet<NodeId>> = None;
    let mut picked = Vec::new();
    for &c in chain.iter().rev() {
        picked = match selector(g, c) {
            Some(s) => select(g, s, pool.as_ref(), &mut warnings),
            None => Vec::new(),
        };
        if PASS_THROUGH.contains(&type_name(g, c).as_str()) {
            continue;
        }
        let mut within = HashSet::new();
        for &n in &picked {
            within.insert(n);
            within.extend(g.descendants(n));
        }
        pool = Some(within);
    }
    picked
}

/// What a selector is set to pick by, in a few words: `"ball, box"`, `2 named`, `lights`.
pub fn selector_words(g: &Graph, selector: NodeId) -> Vec<String> {
    let mut out = Vec::new();
    if is(g, selector, AOV_SELECTOR) {
        let name = text(g, selector, "arnoldAOVNodeName");
        out.push(if name.trim().is_empty() { "names no AOV".into() } else { format!("AOV {}", name.trim()) });
        return out;
    }
    let named = text(g, selector, "staticSelection").lines().filter(|l| !l.trim().is_empty()).count();
    if named > 0 {
        out.push(format!("{named} named"));
    }
    let pattern = text(g, selector, "pattern");
    if !pattern.trim().is_empty() {
        out.push(format!("\"{}\"", pattern.trim()));
    }
    match number(g, selector, "typeFilter") {
        1 => out.push("transforms".into()),
        2 => out.push("shapes".into()),
        3 => out.push("shaders".into()),
        4 => out.push("lights".into()),
        _ => {}
    }
    out
}

/// What an override sets: the attribute's name, the node a unique override names, and the value as render layers
/// keep values (`f 0.5`, `b 1`), when it has one. A relative override has no value: see `relative_parts`.
pub fn override_parts(g: &Graph, o: NodeId) -> (String, Option<String>, Option<String>) {
    let attr = text(g, o, "attribute");
    let target = (is(g, o, ABS_UNIQUE_OVERRIDE) || is(g, o, REL_UNIQUE_OVERRIDE)).then(|| text(g, o, "targetNodeName")).filter(|t| !t.is_empty());
    let value = g.plug(&format!("{}.attrValue", g.path(o))).ok().and_then(|p| g.peek(&p)).as_ref().and_then(rl::encode);
    (attr, target, value)
}

/// What a selector holds: its pattern, its named objects (one a line in the file) and its type filter.
pub fn selector_parts(g: &Graph, selector: NodeId) -> (String, Vec<String>, i64) {
    let named = text(g, selector, "staticSelection").lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect();
    (text(g, selector, "pattern"), named, number(g, selector, "typeFilter"))
}

/// Whether a node is one of the reference's render setup types Aztek keeps from a file without applying.
pub fn is_not_applied(g: &Graph, id: NodeId) -> bool {
    g.node(id).is_some_and(|n| NOT_APPLIED.contains(&n.ty().name.as_str()))
}

/// A relative override's multiply and offset as render layers keep values (`f 2`, `v 1 0.5 0.5`); None for another
/// node, and None for a part it does not have.
pub fn relative_parts(g: &Graph, o: NodeId) -> Option<(Option<String>, Option<String>)> {
    if !(is(g, o, REL_OVERRIDE) || is(g, o, REL_UNIQUE_OVERRIDE)) {
        return None;
    }
    let part = |a: &str| g.plug(&format!("{}.{a}", g.path(o))).ok().and_then(|p| g.peek(&p)).as_ref().and_then(rl::encode);
    Some((part("multiply"), part("offset")))
}
