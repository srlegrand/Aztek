//! A stage's shots: a sequence layer the shots share and each shot's overrides as a layer over it, the way lighting is
//! set up across a sequence. A layer is the sequence's when its `customLayerData` has `sequence`, and a shot's when it
//! has `shot` (a name each; working names, see docs/MANTIS_PLAN.md). Choosing a shot mutes every other shot's layer,
//! unmutes its own and makes it the edit target, as one undo step, so the stage composes the sequence with that shot's
//! overrides and edits go to the shot. Choosing none leaves the sequence alone, with edits going to its layer. The
//! choice is the stage's muted layers and edit target, which the proxy keeps with the scene.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use aztek_ops::{ArgType, Args, CmdResult, CommandDef, Commands, FlagDef};
use aztek_scene::graph::Graph;
use aztek_scene::plug::NodeId;
use aztek_scene::session::Session;
use aztek_undo::FnAction;
use openusd::sdf::{self, LayerOffset};
use openusd::usd::EditTarget;
use openusd::vt::Value;
use serde_json::{json, Value as J};

use crate::prims::err;
use crate::stages::{self, Entry};

/// The `customLayerData` key naming a shot's layer.
pub const SHOT_KEY: &str = "shot";
/// The `customLayerData` key naming the sequence's layer.
pub const SEQUENCE_KEY: &str = "sequence";

/// One layer of the shots' setup: the sequence's or a shot's.
#[derive(Clone, Debug, PartialEq)]
pub struct ShotLayer {
    /// The shot's or sequence's name.
    pub name: String,
    /// The identifier the stage mutes and targets it by.
    pub layer: String,
    /// Its file, empty for an anonymous layer.
    pub file: String,
    /// The layer it is a sublayer of, and where among that layer's sublayers.
    pub parent: String,
    pub position: usize,
    /// Its `startTimeCode` and `endTimeCode`, where authored.
    pub start: Option<f64>,
    pub end: Option<f64>,
    /// How many attributes and relationships it authors.
    pub overrides: usize,
    pub muted: bool,
    /// The file can't be read: it is not there, or it is not a layer.
    pub missing: bool,
}

/// A stage's sequence and shots, as its layers say.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StageShots {
    pub sequence: Option<ShotLayer>,
    pub shots: Vec<ShotLayer>,
    /// The layer edits go to.
    pub edit_target: String,
}

impl StageShots {
    /// The shot chosen: the one shot whose layer is not muted. None when no shot is, or several are.
    pub fn chosen(&self) -> Option<&ShotLayer> {
        let mut on = self.shots.iter().filter(|s| !s.muted && !s.missing);
        let first = on.next()?;
        on.next().is_none().then_some(first)
    }

    /// Whether more than one shot's layer composes.
    pub fn mixed(&self) -> bool {
        self.shots.iter().filter(|s| !s.muted && !s.missing).count() > 1
    }

    pub fn shot(&self, name: &str) -> Option<&ShotLayer> {
        self.shots.iter().find(|s| s.name == name)
    }

    /// The shot after the chosen one, round to the first; the first when none is chosen.
    pub fn next(&self) -> Option<&ShotLayer> {
        let usable: Vec<&ShotLayer> = self.shots.iter().filter(|s| !s.missing).collect();
        if usable.is_empty() {
            return None;
        }
        let i = self.chosen().and_then(|c| usable.iter().position(|s| s.layer == c.layer)).map_or(0, |i| (i + 1) % usable.len());
        Some(usable[i])
    }

    pub fn is_empty(&self) -> bool {
        self.sequence.is_none() && self.shots.is_empty()
    }
}

/// What a layer says about itself: its sequence or shot name, time codes and how much it authors.
struct LayerInfo {
    shot: Option<String>,
    sequence: Option<String>,
    start: Option<f64>,
    end: Option<f64>,
    overrides: usize,
}

fn info_of(layer: &sdf::Layer) -> LayerInfo {
    let root = layer.pseudo_root();
    let dict = root.as_ref().and_then(|r| r.get::<Value>(sdf::FieldKey::CustomLayerData.as_str()));
    let text = |k: &str| -> Option<String> {
        let Some(Value::Dictionary(d)) = dict.as_ref() else { return None };
        match d.get(k)? {
            Value::String(s) => Some(s.clone()),
            Value::Token(t) => Some(t.as_str().to_string()),
            _ => None,
        }
        .filter(|s| !s.is_empty())
    };
    let overrides = layer.data().spec_paths().iter().filter(|p| p.is_property()).count();
    LayerInfo {
        shot: text(SHOT_KEY),
        sequence: text(SEQUENCE_KEY),
        start: layer.has_start_time_code().then(|| layer.start_time_code()),
        end: layer.has_end_time_code().then(|| layer.end_time_code()),
        overrides,
    }
}

/// A layer of the stage as plain data: from the stage where it composes, from its file where it is muted.
fn read_layer(entry: &Entry, id: &str, file: Option<&Path>) -> Option<sdf::Layer> {
    if let Some(h) = crate::util::layer_of(&entry.stage, id) {
        let text = h.export_to_string().ok()?;
        return sdf::Layer::from_bytes("shot.usda", text.into_bytes()).ok();
    }
    let f = file?;
    if !f.is_file() {
        return None;
    }
    sdf::Layer::open(f.to_string_lossy()).ok()
}

/// The file a sublayer path names, anchored at its parent's file.
fn file_of(entry: &Entry, parent: &str, authored: &str) -> Option<PathBuf> {
    let p = Path::new(authored);
    if p.is_absolute() {
        return Some(p.to_path_buf());
    }
    let anchor = crate::util::layer_of(&entry.stage, parent).and_then(|l| l.resolved_path().map(|r| PathBuf::from(r)))?;
    let joined = anchor.parent()?.join(p);
    Some(std::fs::canonicalize(&joined).unwrap_or(joined))
}

/// The identifier the stage mutes a sublayer by: one of the muted identifiers when it is muted, else the one the
/// stage knows it by.
fn mute_id(entry: &Entry, authored: &str, file: Option<&Path>) -> String {
    let muted = entry.stage.muted_layers();
    let mut candidates = vec![authored.to_string()];
    if let Some(f) = file {
        candidates.push(f.to_string_lossy().into_owned());
    }
    for c in &candidates {
        if muted.iter().any(|m| m == c) {
            return c.clone();
        }
    }
    let known = entry.stage.layer_identifiers();
    for c in &candidates {
        if known.iter().any(|k| k == c) {
            return c.clone();
        }
    }
    candidates.pop().unwrap_or_default()
}

/// Reads a stage's sequence and shots from its layers.
pub fn read_stage(entry: &Entry) -> StageShots {
    let mut out = StageShots { edit_target: entry.stage.edit_target().layer_identifier().to_string(), ..Default::default() };
    let root = entry.stage.root_layer().identifier().to_string();
    let mut seen: Vec<String> = Vec::new();
    let mut todo: Vec<String> = vec![root];
    // Depth first through the sublayers, strongest first, as the stage stacks them.
    while let Some(parent) = todo.pop() {
        if seen.contains(&parent) || seen.len() > 512 {
            continue;
        }
        seen.push(parent.clone());
        let mut kids = Vec::new();
        for (position, authored) in crate::layers::direct_sublayers(entry, &parent).into_iter().enumerate() {
            let file = file_of(entry, &parent, &authored);
            let id = mute_id(entry, &authored, file.as_deref());
            let muted = entry.stage.is_layer_muted(&id);
            let layer = read_layer(entry, &id, file.as_deref());
            let missing = layer.is_none();
            let info = layer.as_ref().map(info_of);
            let file_text = file.as_ref().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
            let make = |name: String, i: &Option<LayerInfo>| ShotLayer {
                name,
                layer: id.clone(),
                file: file_text.clone(),
                parent: parent.clone(),
                position,
                start: i.as_ref().and_then(|x| x.start),
                end: i.as_ref().and_then(|x| x.end),
                overrides: i.as_ref().map_or(0, |x| x.overrides),
                muted,
                missing,
            };
            match &info {
                Some(i) if i.shot.is_some() => out.shots.push(make(i.shot.clone().unwrap_or_default(), &info)),
                Some(i) if i.sequence.is_some() && out.sequence.is_none() => out.sequence = Some(make(i.sequence.clone().unwrap_or_default(), &info)),
                None if muted || looks_like_shot(&authored) => {
                    // A shot whose file has gone still shows, by its file's name, so it can be seen to be missing.
                    let stem = Path::new(&authored).file_stem().and_then(|x| x.to_str()).unwrap_or(&authored).to_string();
                    out.shots.push(make(stem, &None));
                }
                _ => {}
            }
            if !muted && !missing {
                kids.push(id);
            }
        }
        // Pushed weakest first so the strongest is read first.
        todo.extend(kids.into_iter().rev());
    }
    out
}

/// A sublayer path that names a shot by its file name alone, for a shot whose file can't be read.
fn looks_like_shot(authored: &str) -> bool {
    let stem = Path::new(authored).file_stem().and_then(|x| x.to_str()).unwrap_or("").to_ascii_lowercase();
    stem.starts_with("sh") && stem[2..].chars().next().is_some_and(|c| c.is_ascii_digit()) || stem.contains("shot")
}

type Key = (i64, u64, String, String);

thread_local! {
    static READS: RefCell<HashMap<NodeId, (Key, Rc<StageShots>)>> = RefCell::new(HashMap::new());
}

/// A proxy's shots, read again only when its stage, mutes or edit target changed.
pub fn of_proxy(g: &mut Graph, shape: NodeId) -> Rc<StageShots> {
    let Ok(entry) = stages::entry_of(g, shape) else {
        READS.with(|r| r.borrow_mut().remove(&shape));
        return Rc::new(StageShots::default());
    };
    let key: Key = (entry.id, entry.version.get(), entry.stage.edit_target().layer_identifier().to_string(), entry.stage.muted_layers().join(","));
    if let Some(v) = READS.with(|r| r.borrow().get(&shape).filter(|(k, _)| *k == key).map(|(_, v)| v.clone())) {
        return v;
    }
    let shots = Rc::new(read_stage(&entry));
    READS.with(|r| r.borrow_mut().insert(shape, (key, shots.clone())));
    shots
}

/// The last read of a proxy's shots, for those that only look (the Context View).
pub fn last_read(shape: NodeId) -> Option<Rc<StageShots>> {
    READS.with(|r| r.borrow().get(&shape).map(|(_, v)| v.clone()))
}

/// Forgets the reads of proxies no longer in the scene.
pub fn retain(shapes: &[NodeId]) {
    READS.with(|r| r.borrow_mut().retain(|k, _| shapes.contains(k)));
}

/// What a choice sets: the shot layers muted and the edit target.
#[derive(Clone)]
struct Choice {
    muted: Vec<String>,
    target: String,
}

fn current(e: &Entry, shots: &StageShots) -> Choice {
    Choice {
        muted: shots.shots.iter().filter(|s| e.stage.is_layer_muted(&s.layer)).map(|s| s.layer.clone()).collect(),
        target: e.stage.edit_target().layer_identifier().to_string(),
    }
}

fn apply(e: &Entry, shots: &[String], c: &Choice) {
    // Unmute first, so a layer that is chosen composes before the target moves onto it.
    for l in shots {
        if !c.muted.contains(l) && e.stage.is_layer_muted(l) {
            e.stage.unmute_layer(l);
        }
    }
    for l in &c.muted {
        if !e.stage.is_layer_muted(l) {
            e.stage.mute_layer(l.clone());
        }
    }
    if crate::util::layer_of(&e.stage, &c.target).is_some() {
        let _ = e.stage.set_edit_target(EditTarget::for_layer(c.target.clone()));
    } else {
        let _ = e.stage.set_edit_target(e.stage.edit_target_root());
    }
}

/// The stage a name gives, or for no name the selected stage, else the scene's only one.
fn stage_of(g: &mut Graph, name: Option<&str>) -> Result<NodeId, String> {
    if let Some(n) = name.filter(|n| !n.is_empty()) {
        let proxy = crate::prims::split_name(n).map_or(n, |(p, _)| p);
        return stages::proxy_named(g, proxy).ok_or_else(|| format!("no proxy shape named '{proxy}'"));
    }
    let picked: Vec<NodeId> = g.selection().iter().filter_map(|&id| stages::proxy_named(g, &g.path(id))).collect();
    if let [one] = picked.as_slice() {
        return Ok(*one);
    }
    if picked.len() > 1 {
        return Err("several stages are selected: select one, or name it".into());
    }
    let all = stages::all_proxies(g);
    match all.as_slice() {
        [one] => Ok(*one),
        [] => Err("the scene has no USD stage".into()),
        _ => Err("the scene has several USD stages: select one, or name it".into()),
    }
}

/// Chooses a shot by name, or the sequence alone for an empty name: one undo step.
pub fn choose(s: &mut Session, shape: NodeId, name: &str) -> Result<(), String> {
    let e = stages::entry_of(&mut s.graph, shape)?;
    let shots = read_stage(&e);
    let all: Vec<String> = shots.shots.iter().map(|x| x.layer.clone()).collect();
    let after = if name.is_empty() {
        let target = match &shots.sequence {
            Some(q) if !q.missing && !e.locked.borrow().iter().any(|x| *x == q.layer) => q.layer.clone(),
            _ => e.stage.root_layer().identifier().to_string(),
        };
        Choice { muted: all.clone(), target }
    } else {
        let Some(shot) = shots.shot(name) else {
            let names: Vec<&str> = shots.shots.iter().map(|x| x.name.as_str()).collect();
            return Err(if names.is_empty() { "the stage has no shot layers".to_string() } else { format!("no shot '{name}': the stage's shots are {}", names.join(", ")) });
        };
        if shot.missing {
            return Err(format!("shot {name}'s layer can't be read: {}", if shot.file.is_empty() { &shot.layer } else { &shot.file }));
        }
        let locked = e.locked.borrow().iter().any(|x| *x == shot.layer);
        let target = if locked { e.stage.edit_target().layer_identifier().to_string() } else { shot.layer.clone() };
        Choice { muted: all.iter().filter(|l| **l != shot.layer).cloned().collect(), target }
    };
    let before = current(&e, &shots);
    apply(&e, &all, &after);
    crate::layers::remember_state(&mut s.graph, shape, &e);
    let (a, b, la, lb) = (e.clone(), e.clone(), all.clone(), all);
    s.graph.undo_stack_mut().record(FnAction::new(
        move |g: &mut Graph| {
            apply(&a, &la, &before);
            if let Some(sh) = node_of(g, &a) {
                crate::layers::remember_state(g, sh, &a);
            }
        },
        move |g: &mut Graph| {
            apply(&b, &lb, &after);
            if let Some(sh) = node_of(g, &b) {
                crate::layers::remember_state(g, sh, &b);
            }
        },
    ));
    Ok(())
}

/// The proxy shape showing a stage.
fn node_of(g: &mut Graph, e: &Rc<Entry>) -> Option<NodeId> {
    stages::all_proxies(g).into_iter().find(|&n| stages::entry_of(g, n).is_ok_and(|x| Rc::ptr_eq(&x, e)))
}

fn layer_text(name: &str, start: Option<f64>, end: Option<f64>) -> String {
    let mut t = format!("#usda 1.0\n(\n    customLayerData = {{\n        string {SHOT_KEY} = \"{}\"\n    }}\n", name.replace('\\', "\\\\").replace('"', "\\\""));
    if let Some(v) = start {
        t.push_str(&format!("    startTimeCode = {v}\n"));
    }
    if let Some(v) = end {
        t.push_str(&format!("    endTimeCode = {v}\n"));
    }
    t.push_str(")\n");
    t
}

/// A name for a new shot: sh010, sh020 and on, past those the stage has.
fn free_name(shots: &StageShots) -> String {
    (1..10_000).map(|i| format!("sh{:03}", i * 10)).find(|n| shots.shot(n).is_none()).unwrap_or_else(|| "shot".to_string())
}

fn valid_name(n: &str) -> bool {
    !n.is_empty() && n.len() <= 64 && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// Makes a shot's layer over the sequence's, as a file beside it, and chooses the shot. Returns its name.
pub fn add(s: &mut Session, shape: NodeId, name: &str, file: &str, start: Option<f64>, end: Option<f64>) -> Result<String, String> {
    let e = stages::entry_of(&mut s.graph, shape)?;
    let shots = read_stage(&e);
    let Some(seq) = shots.sequence.clone() else {
        return Err("the stage has no sequence layer: a sublayer whose customLayerData has sequence".to_string());
    };
    let name = if name.is_empty() { free_name(&shots) } else { name.to_string() };
    if !valid_name(&name) {
        return Err(format!("'{name}' can't name a shot: use letters, digits, _ and -"));
    }
    if shots.shot(&name).is_some() {
        return Err(format!("the stage has a shot {name} already"));
    }
    let path = if file.is_empty() {
        let dir = Path::new(&seq.file).parent().filter(|_| !seq.file.is_empty()).map(Path::to_path_buf);
        let Some(dir) = dir else { return Err("the sequence layer has no file to put the shot beside: give -file".to_string()) };
        dir.join(format!("{name}.usda"))
    } else {
        PathBuf::from(file)
    };
    let start = start.or(seq.start);
    let end = end.or(seq.end);
    if path.exists() {
        // A file left by an undone add, or made by hand, is taken when it is this shot's.
        let layer = sdf::Layer::open(path.to_string_lossy()).map_err(|x| format!("{}: {x}", path.display()))?;
        match info_of(&layer).shot {
            Some(n) if n == name => {}
            _ => return Err(format!("{} is there already and is not shot {name}'s layer", path.display())),
        }
    } else {
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d).map_err(|x| format!("{}: {x}", d.display()))?;
        }
        std::fs::write(&path, layer_text(&name, start, end)).map_err(|x| format!("{}: {x}", path.display()))?;
    }
    // Named in the parent's subLayers relative to it where it can be, so the stage moves with its files.
    let parent_dir = crate::util::layer_of(&e.stage, &seq.parent)
        .and_then(|l| l.resolved_path().map(PathBuf::from))
        .and_then(|p| p.parent().and_then(|d| std::fs::canonicalize(d).ok()));
    let canonical = std::fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
    let authored = match parent_dir.as_ref().and_then(|d| canonical.strip_prefix(d).ok()) {
        Some(rel) => format!("./{}", rel.to_string_lossy().replace('\\', "/")),
        None => canonical.to_string_lossy().replace('\\', "/"),
    };
    author_sublayer(s, &e, &seq.parent, seq.position, &authored)?;
    if read_stage(&e).shot(&name).is_none() {
        return Err(format!("{} was put over the sequence but the stage does not read it as shot {name}", path.display()));
    }
    choose(s, shape, &name)?;
    Ok(name)
}

/// Puts a sublayer path in a layer's `subLayers` (and an identity offset where it has offsets), as one edit the stage's
/// undo takes back. The stage reads the layer from its file, or takes the one it still holds from an earlier add.
fn author_sublayer(s: &mut Session, e: &Rc<Entry>, parent: &str, pos: usize, path: &str) -> Result<(), String> {
    let parent_id = parent.to_string();
    let path = path.to_string();
    e.clone().edit(s, "sublayer", |st| {
        st.batch_edit(&[parent_id.as_str()], |edits| {
            let d = edits[0].data_mut();
            let root = sdf::Path::abs_root();
            let mut paths = match d.field(&root, sdf::FieldKey::SubLayers.as_str()).map(|v| v.into_owned()) {
                Ok(Value::StringVec(v)) => v,
                _ => Vec::new(),
            };
            let offsets = match d.field(&root, sdf::FieldKey::SubLayerOffsets.as_str()).map(|v| v.into_owned()) {
                Ok(Value::LayerOffsetVec(v)) => Some(v),
                _ => None,
            };
            let pos = pos.min(paths.len());
            paths.insert(pos, path.clone());
            d.set_field(&root, sdf::FieldKey::SubLayers.as_str(), Value::StringVec(paths));
            if let Some(mut o) = offsets {
                o.insert(pos.min(o.len()), LayerOffset::default());
                d.set_field(&root, sdf::FieldKey::SubLayerOffsets.as_str(), Value::LayerOffsetVec(o));
            }
            Ok(())
        })
        .map(|_| ())
        .map_err(|x| x.to_string())
    })
}

fn shot_json(x: &ShotLayer, target: &str) -> J {
    json!({
        "name": x.name, "layer": x.layer, "file": x.file, "start": x.start, "end": x.end, "overrides": x.overrides,
        "muted": x.muted, "missing": x.missing, "editTarget": x.layer == target,
    })
}

/// The shots as JSON: the sequence, each shot, the one chosen.
pub fn to_json(shots: &StageShots) -> J {
    json!({
        "sequence": shots.sequence.as_ref().map(|q| shot_json(q, &shots.edit_target)),
        "shots": shots.shots.iter().map(|x| shot_json(x, &shots.edit_target)).collect::<Vec<_>>(),
        "chosen": shots.chosen().map(|c| c.name.clone()).unwrap_or_default(),
        "mixed": shots.mixed(),
        "editTarget": shots.edit_target,
    })
}

fn run(s: &mut Session, a: &Args) -> CmdResult {
    let name = a.pos_str(0).map(str::to_string);
    let shape = stage_of(&mut s.graph, name.as_deref()).map_err(err)?;
    if a.has("add") {
        let start = a.has("start").then(|| a.float("start", 0.0));
        let end = a.has("end").then(|| a.float("end", 0.0));
        return add(s, shape, &a.string("add", ""), &a.string("file", ""), start, end).map(|n| json!(n)).map_err(err);
    }
    if a.has("choose") {
        let n = a.string("choose", "");
        choose(s, shape, &n).map_err(err)?;
        return Ok(json!(n));
    }
    if a.bool("next") {
        let e = stages::entry_of(&mut s.graph, shape).map_err(err)?;
        let shots = read_stage(&e);
        let Some(n) = shots.next().map(|x| x.name.clone()) else { return Err(err("the stage has no shot layers")) };
        choose(s, shape, &n).map_err(err)?;
        return Ok(json!(n));
    }
    let e = stages::entry_of(&mut s.graph, shape).map_err(err)?;
    let shots = read_stage(&e);
    if a.bool("list") {
        return Ok(json!(shots.shots.iter().map(|x| x.name.clone()).collect::<Vec<_>>()));
    }
    Ok(to_json(&shots))
}

pub fn register(c: &mut Commands<Session>) {
    let f = |n: &str, sn: &str, ty: ArgType, d: &str| FlagDef::new(n, sn, ty, J::Null, d);
    c.register(
        CommandDef::new(
            "usdShot",
            "A stage's shots: a sequence layer the shots share (a sublayer whose customLayerData has sequence) and each shot's overrides as a layer over it (customLayerData shot). Name the proxy, or select the stage. -query (the default) gives the sequence, the shots and the one chosen as JSON; -list the shots' names. -choose a shot mutes the other shots' layers, unmutes its own and makes it the edit target; -choose \"\" leaves the sequence alone with edits going to its layer; -next chooses the shot after the chosen one. -add makes a shot's layer as a file beside the sequence's, over it, and chooses it. Each is one undo step; the choice is kept with the scene.",
            run,
        )
        .positional("proxy")
        .flag(f("query", "q", ArgType::Bool, "The sequence and shots as JSON."))
        .flag(f("list", "ls", ArgType::Bool, "The shots' names, strongest layer first."))
        .flag(f("choose", "ch", ArgType::String, "The shot to choose, or empty for the sequence alone."))
        .flag(f("next", "nx", ArgType::Bool, "Choose the shot after the chosen one."))
        .flag(f("add", "a", ArgType::String, "Make a shot's layer by this name (empty: sh010, sh020 and on) and choose it. Returns its name."))
        .flag(f("file", "f", ArgType::String, "With -add: the layer's file (default: NAME.usda beside the sequence's layer)."))
        .flag(f("start", "s", ArgType::Float, "With -add: the shot's startTimeCode (default: the sequence's)."))
        .flag(f("end", "e", ArgType::Float, "With -add: the shot's endTimeCode (default: the sequence's)."))
        .undoable(true),
    );
}
