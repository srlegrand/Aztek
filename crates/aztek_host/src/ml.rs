//! The Machine Learning context's nodes and commands. Aztek's own: the reference has none of this.
//!
//! One node loads any model (`azModel`): a name from the catalog, a publisher/name on huggingface.co, or a file or
//! folder on disk. What the model is, it says itself: `modelLoad` reads its header and fills the node in. One node runs
//! a model (`azInfer`): wired to a text model it writes text, wired to an image model it writes a picture. Models are
//! never packaged with Aztek; `modelFetch` downloads them into the models folder (`AZTEK_MODELS`, else `models` in the
//! user folder).
//!
//! Fetching and running take seconds to minutes, so both go on in the background and `mlPoll` brings back what has
//! finished; `-wait` makes a command stay until its work is done, for scripts and batch runs. The host's idle step
//! does what `mlPoll` does, and says in the script history how far each download asked for here is and how each run
//! ended.
//!
//! A run is done by a worker process, never in Aztek's own (`ml_worker.rs`): a run that needs more memory than is
//! free is refused before it starts, and one that fails, dies or is cancelled is a status on its node and a line in
//! the script history, with the scene as it was. The worker of the last run that ended well is kept with its model
//! loaded, so the next run of that model starts at once; `mlRun -loaded` names it and `mlRun -unload` lets it go.
//! The learned deformer's training goes to a worker too (`ml_train.rs`).

use crate::core::{Core, LineKind};
use crate::pipeline::{find, float, full_path, int, number, project_rule_dir, stored, string, text, whole, wired, wires_in};
use crate::ml_worker;
pub use crate::ml_worker::{free_memory, keep_while_free, kept, pretend_free_memory, unload, worker_env, Kept};
use aztek_ml::worker::Job;
use aztek_ml::{catalog, estimate, fetch, image_gen, inspect};
use aztek_ops::{fail, ArgType, CmdResult, CommandDef, CommandError, FlagDef};
use aztek_scene::graph::Graph;
use aztek_scene::node::{types, NodeType, Plain};
use aztek_scene::plug::{flags, AttrDef, NodeId, PlugType, PlugValue};
use aztek_scene::session::Session;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

pub const MODEL: &str = "azModel";
pub const INFER: &str = "azInfer";

/// Where models are kept.
pub fn models_dir() -> PathBuf {
    match std::env::var_os("AZTEK_MODELS").filter(|d| !d.is_empty()) {
        Some(d) => PathBuf::from(d),
        None => crate::user_folder::own_folder().join("models"),
    }
}

pub fn register_types() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let make = |name: &str, icon: &str, doc: &str, attrs: Vec<AttrDef>| {
            let _ = types::register_type(NodeType { name: name.into(), icon: icon.into(), doc: doc.into(), own_attrs: attrs, create: Some(Arc::new(|| Box::new(Plain))), ..Default::default() });
        };
        make(
            MODEL,
            "cube-spark",
            "A model, whatever it is for: text, pictures, a learned deformer. Name it in source (a catalog name, or publisher/name on huggingface.co) and fetch it, or point file at a safetensors or GGUF file or a model's folder.",
            vec![
                text("source", "src", "", "A name from modelCatalog, or publisher/name on huggingface.co. modelFetch downloads it and sets file."),
                AttrDef { flags: flags::INPUT | flags::STORABLE | flags::FILE, ..text("file", "f", "", "The model on disk: a safetensors or GGUF file, or a folder holding a model.") },
                text("kind", "k", "", "What the model is for, read from it by modelLoad: text, image, deformer or unknown."),
                text("architecture", "arc", "", "The family of network, read from it by modelLoad."),
                text("summary", "sum", "", "Its size and parameters in a line, read from it by modelLoad."),
            ],
        );
        make(
            INFER,
            "sparkles",
            "Runs the model wired into it: a text model writes into text and the answer is printed in the Script Editor, an image model writes a picture to outputFile. mlRun runs it.",
            vec![
                wires_in("model", "mdl", "The azModel run: wire its message to model[0]."),
                text("prompt", "p", "", "What is asked of the model."),
                text("negativePrompt", "np", "", "For pictures: what to steer away from."),
                text("system", "sys", "", "For text models that chat: what the model is told it is."),
                whole("maxTokens", "mt", 128, 1.0, "For text: the most pieces of text written."),
                number("temperature", "tmp", 0.0, "For text: 0 gives the likeliest answer every time; higher gives more varied ones."),
                whole("seed", "sd", 1, 0.0, "The same seed gives the same result."),
                whole("width", "w", 512, 64.0, "For pictures: width in pixels."),
                whole("height", "h", 512, 64.0, "For pictures: height in pixels."),
                whole("steps", "st", 20, 1.0, "For pictures: passes of the sampler. More is slower and finer."),
                number("guidance", "g", 7.5, "For pictures: how hard the prompt is followed. 1 not at all."),
                AttrDef { flags: flags::INPUT | flags::STORABLE | flags::FILE | flags::FILE_WRITTEN, ..text("outputFile", "of", "", "For pictures: the file written. A full path is used as written; a name or a relative path goes under the project's images folder; empty is ml/<node>.png there. mlRun -outputPath gives the full path. A text model reads nothing here and writes no file.") },
                text("text", "t", "", "The text the model wrote, or the picture's file."),
                stored("status", "sts", PlugType::String, PlugValue::String(String::new()), "How the last run went: running, done, cancelled, or failed and why."),
            ],
        );
    });
}

/// Work going on in the background, by what it is for: a model's name being fetched, a node being run.
#[derive(Clone, Debug, PartialEq)]
pub enum Work {
    Going(String),
    Done(String),
    Failed(String),
    /// Ended because it was asked to end.
    Cancelled,
}

fn works() -> &'static Mutex<BTreeMap<String, Work>> {
    static W: OnceLock<Mutex<BTreeMap<String, Work>>> = OnceLock::new();
    W.get_or_init(Default::default)
}

pub(crate) fn set_work(key: &str, w: Work) {
    works().lock().unwrap().insert(key.to_string(), w);
}

pub fn work_of(key: &str) -> Option<Work> {
    works().lock().unwrap().get(key).cloned()
}

/// What a name asks for: the repository and the files fetched. A catalog name gives its own files; a publisher/name is
/// looked at on the hub and fetched as what it turns out to be.
fn plan_fetch(name: &str) -> Result<(String, Vec<String>), String> {
    if let Some(e) = catalog::find(name) {
        return Ok((e.repo.to_string(), e.files.iter().map(|f| f.to_string()).collect()));
    }
    if name.split('/').count() != 2 {
        return Err(format!("{name}: not in modelCatalog, and not a publisher/name"));
    }
    let listed = fetch::list(name)?;
    let has = |f: &str| listed.iter().any(|(n, _)| n == f);
    if image_gen::FILES.iter().all(|f| has(f)) {
        return Ok((name.to_string(), image_gen::FILES.iter().map(|f| f.to_string()).collect()));
    }
    if has("model.safetensors") && has("config.json") && has("tokenizer.json") {
        return Ok((name.to_string(), vec!["config.json".into(), "tokenizer.json".into(), "model.safetensors".into()]));
    }
    // Anything else: its one model file, with the small files that describe it.
    let weights: Vec<&String> = listed.iter().map(|(n, _)| n).filter(|n| !n.contains('/') && (n.ends_with(".safetensors") || n.ends_with(".gguf"))).collect();
    match weights.as_slice() {
        [one] => {
            let mut files = vec![(*one).clone()];
            files.extend(["config.json", "tokenizer.json"].iter().filter(|f| has(f)).map(|f| f.to_string()));
            Ok((name.to_string(), files))
        }
        [] => Err(format!("{name}: has no safetensors or GGUF file")),
        many => Err(format!("{name}: has {} model files ({}); download the one wanted and point an azModel's file at it", many.len(), many.iter().take(4).map(|s| s.as_str()).collect::<Vec<_>>().join(", "))),
    }
}

/// How far a download is, over all the files of its model.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Amount {
    /// Bytes here so far, counting files that were already on disk.
    pub done: u64,
    /// Bytes of the whole model, 0 when the server did not say for every file.
    pub total: u64,
    /// Bytes that came over the wire in this download: 0 when everything was already here.
    pub arrived: u64,
}

fn amounts() -> &'static Mutex<BTreeMap<String, Amount>> {
    static A: OnceLock<Mutex<BTreeMap<String, Amount>>> = OnceLock::new();
    A.get_or_init(Default::default)
}

/// What a download goes by: one for a model, whether it is asked for by its catalog name or by its repository, so
/// two askers never write the same files at once.
fn fetch_key(name: &str) -> String {
    format!("fetch:{}", catalog::find(name).map_or(name, |e| e.id))
}

/// How far the download of a model's name is, if one was asked for.
pub fn amount_of(name: &str) -> Option<Amount> {
    amounts().lock().unwrap().get(&fetch_key(name)).copied()
}

/// An amount as it is said: `12 MB of 269 MB, 4%`, or the bytes alone when the total is not known.
fn said(a: Amount) -> String {
    if a.total > 0 {
        format!("{} of {}, {}%", inspect::short_size(a.done), inspect::short_size(a.total), (a.done.min(a.total) as u128 * 100 / a.total as u128))
    } else {
        format!("{}, the server did not say out of how much", inspect::short_size(a.done))
    }
}

/// Fetches a model's files. `tick` is called as bytes arrive, on the thread that fetches.
fn fetch_now(name: &str, tick: &mut dyn FnMut()) -> Result<PathBuf, String> {
    let key = fetch_key(name);
    let (repo, files) = plan_fetch(name)?;
    let models = models_dir();
    let folder = fetch::folder_of(&models, &repo);
    // What each file weighs: read off the disk when it is here, else asked of the server. One the server gives no size
    // for leaves the total unknown.
    let mut amount = Amount::default();
    let mut known = true;
    let mut here = Vec::new();
    for file in &files {
        let on_disk = std::fs::metadata(folder.join(file)).ok().filter(|m| m.is_file()).map(|m| m.len());
        here.push(on_disk.is_some());
        match on_disk {
            Some(size) => {
                amount.total += size;
                amount.done += size;
            }
            None => match fetch::size_of(&repo, file) {
                0 => known = false,
                size => amount.total += size,
            },
        }
    }
    if !known {
        amount.total = 0;
    }
    amounts().lock().unwrap().insert(key.clone(), amount);
    let mut last = Instant::now();
    for (file, here) in files.iter().zip(here) {
        if here {
            continue;
        }
        let (before, came) = (amount.done, amount.arrived);
        // The first call says what a download that stopped had left: here, but not arrived this time.
        let mut start: Option<u64> = None;
        let dest = fetch::fetch_file(&models, &repo, file, &mut |done, total| {
            let start = *start.get_or_insert(done);
            amount.done = before + done;
            amount.arrived = came + done.saturating_sub(start);
            if last.elapsed().as_millis() > 100 || done == total {
                last = Instant::now();
                amounts().lock().unwrap().insert(key.clone(), amount);
                let leaf = file.rsplit('/').next().unwrap_or(file);
                let text = if amount.total > 0 { said(amount) } else if total > 0 { format!("{leaf} {}%", done * 100 / total) } else { format!("{leaf} {}", inspect::short_size(done)) };
                set_work(&key, Work::Going(text));
                tick();
            }
        })?;
        amount.done = before + std::fs::metadata(&dest).map(|m| m.len()).unwrap_or(0);
        amounts().lock().unwrap().insert(key.clone(), amount);
    }
    Ok(folder)
}

/// The time between two lines about one download, in milliseconds.
static EVERY: AtomicU64 = AtomicU64::new(2000);

/// How often a download says how far it is. Two seconds unless changed; tests ask for less.
pub fn progress_every(time: Duration) {
    EVERY.store(time.as_millis() as u64, Ordering::Relaxed);
}

/// A download this thread's session asked for, and what was last said of it.
struct Watch {
    key: String,
    name: String,
    last: Option<(Instant, u64)>,
}

thread_local! {
    // Per thread, as the host is: the session that asked hears of its downloads and runs, and no other.
    static WATCHES: RefCell<Vec<Watch>> = const { RefCell::new(Vec::new()) };
    static LINES: RefCell<Vec<(String, LineKind)>> = const { RefCell::new(Vec::new()) };
    static PENDING: RefCell<Vec<Pending>> = const { RefCell::new(Vec::new()) };
}

fn watch(key: &str, name: &str) {
    WATCHES.with(|w| {
        let mut w = w.borrow_mut();
        if !w.iter().any(|x| x.key == key) {
            w.push(Watch { key: key.to_string(), name: name.to_string(), last: None });
        }
    });
}

/// The name a model goes by in a line: the catalog's label with the name asked for, or the name alone.
fn shown(name: &str) -> String {
    match catalog::find(name) {
        Some(e) => format!("{} ({})", e.label, e.id),
        _ => name.to_string(),
    }
}

/// Writes the lines that are due for the downloads this thread watches: how far each is, and its end.
fn say_progress() {
    let every = Duration::from_millis(EVERY.load(Ordering::Relaxed));
    let mut lines = Vec::new();
    let mut ended = Vec::new();
    WATCHES.with(|w| {
        w.borrow_mut().retain_mut(|x| {
            let amount = amounts().lock().unwrap().get(&x.key).copied().unwrap_or_default();
            match work_of(&x.key) {
                Some(Work::Going(_)) => {
                    let due = x.last.is_none_or(|(at, done)| done != amount.done && at.elapsed() >= every);
                    if due && (amount.done > 0 || amount.total > 0) {
                        x.last = Some((Instant::now(), amount.done));
                        lines.push((format!("// modelFetch: {}: {} //", shown(&x.name), said(amount)), LineKind::Info));
                    }
                    true
                }
                Some(Work::Done(path)) => {
                    if amount.arrived > 0 {
                        lines.push((format!("// modelFetch: {}: downloaded, {} in {path} //", shown(&x.name), inspect::short_size(amount.done)), LineKind::Info));
                        ended.push(shown(&x.name));
                    } else {
                        lines.push((format!("// modelFetch: {}: already here, in {path} //", shown(&x.name)), LineKind::Info));
                    }
                    false
                }
                Some(Work::Failed(e)) => {
                    lines.push((format!("// Error: modelFetch: {}: the download failed: {e} //", shown(&x.name)), LineKind::Error));
                    false
                }
                Some(Work::Cancelled) | None => false,
            }
        })
    });
    LINES.with(|l| l.borrow_mut().extend(lines));
    for name in ended {
        // The shell says it in a small window.
        crate::core::push_ui_request(format!("modelFetched|{name}"));
    }
}

/// The lines about downloads not yet in the script history.
pub(crate) fn take_lines() -> Vec<(String, LineKind)> {
    LINES.with(|l| std::mem::take(&mut *l.borrow_mut()))
}

/// The host's idle step: what finished in the background goes into its nodes with no call to mlPoll, and downloads
/// say how far they are.
pub(crate) fn idle(core: &mut Core) {
    say_progress();
    // A model kept loaded that was let go with nobody asking says so, and what shows the kept model looks again.
    let events = ml_worker::take_events();
    if !events.is_empty() {
        LINES.with(|l| l.borrow_mut().extend(events.into_iter().map(|t| (t, LineKind::Info))));
    }
    let changes = ml_worker::changes();
    if KEPT_SEEN.with(|k| k.replace(changes)) != changes {
        core.version += 1;
    }
    let count = || PENDING.with(|p| p.borrow().len()) + crate::ml_train::pending();
    let waiting = count();
    if waiting == 0 {
        return;
    }
    match poll(&mut core.s) {
        Ok(_) => {
            if count() != waiting {
                core.version += 1;
            }
        }
        Err(e) => core.push(format!("// Error: {e} //"), LineKind::Error),
    }
}

/// Fills a model node in from what its file is.
fn load_into(s: &mut Session, id: NodeId) -> CmdResult<inspect::ModelInfo> {
    let name = s.graph.path(id);
    let file = string(&s.graph, id, "file");
    if file.is_empty() {
        fail!("{name}: its file is empty: fetch it with modelFetch, or set file");
    }
    let info = inspect::inspect(Path::new(&file)).map_err(CommandError::new)?;
    let summary = format!("{} parameters, {}, {}{}", inspect::short_count(info.parameters), inspect::short_size(info.bytes), info.format, if info.runnable { "" } else { ", no runner in this build" });
    for (attr, v) in [("kind", info.kind.clone()), ("architecture", info.architecture.clone()), ("summary", summary)] {
        s.run("setAttr", json!({"args": [format!("{name}.{attr}"), v], "type": "string"}))?;
    }
    Ok(info)
}

fn model_node(s: &Session, a: &aztek_ops::Args, command: &str) -> CmdResult<Option<NodeId>> {
    match a.get("node").and_then(Value::as_str) {
        Some(n) => Ok(Some(find(&s.graph, n, &[MODEL], "a model node")?)),
        None => {
            let _ = command;
            Ok(None)
        }
    }
}

fn model_catalog(_s: &mut Session, a: &aztek_ops::Args) -> CmdResult {
    let models = models_dir();
    if a.bool("folder") {
        return Ok(json!(models.to_string_lossy()));
    }
    Ok(json!(catalog::CATALOG
        .iter()
        .map(|e| if a.bool("names") { e.id.to_string() } else { format!("{}|{}|{}|{}|{} MB|{}|{}", e.id, e.label, e.kind, e.licence, e.megabytes, if fetch::have(&models, e.repo, e.files) { "here" } else { "not fetched" }, e.note) })
        .collect::<Vec<_>>()))
}

fn model_fetch(s: &mut Session, a: &aztek_ops::Args) -> CmdResult {
    let node = model_node(s, a, "modelFetch")?;
    let name = match (a.positional.first().and_then(Value::as_str), node) {
        (Some(n), _) => n.to_string(),
        (None, Some(id)) => string(&s.graph, id, "source"),
        (None, None) => fail!("modelFetch: name a model (see modelCatalog), or give -node"),
    };
    if name.is_empty() {
        fail!("modelFetch: the node's source is empty");
    }
    let key = fetch_key(&name);
    if a.bool("status") {
        return Ok(json!(match work_of(&key) {
            Some(Work::Going(t)) => format!("fetching {t}"),
            Some(Work::Done(p)) => format!("here {p}"),
            Some(Work::Failed(e)) => format!("failed {e}"),
            Some(Work::Cancelled) => "cancelled".into(),
            None => "not asked for".into(),
        }));
    }
    let going = matches!(work_of(&key), Some(Work::Going(_)));
    if going && a.bool("wait") {
        fail!("modelFetch: {name} is already being downloaded in the background; mlPoll says how far it is");
    }
    if !going {
        // A new download starts from nothing said: what an earlier one of this model left is forgotten.
        set_work(&key, Work::Going("starting".into()));
        amounts().lock().unwrap().insert(key.clone(), Amount::default());
    }
    if let Some(id) = node {
        // The node waits for the files: the idle step (or mlPoll) sets its file when they are here.
        let path = s.graph.path(id);
        PENDING.with(|p| {
            let mut p = p.borrow_mut();
            if !p.iter().any(|x| matches!(x, Pending::Fetch { key: k, node: n } if *k == key && *n == path)) {
                p.push(Pending::Fetch { key: key.clone(), node: path });
            }
        });
    }
    // The session that asks is told how far it is, in the script history.
    watch(&key, &name);
    if a.bool("wait") {
        let r = fetch_now(&name, &mut say_progress);
        set_work(&key, match &r {
            Ok(p) => Work::Done(p.to_string_lossy().into_owned()),
            Err(e) => Work::Failed(e.clone()),
        });
        if r.is_err() {
            // The command's own error says it: no second line.
            WATCHES.with(|w| w.borrow_mut().retain(|x| x.key != key));
        }
        say_progress();
        poll(s)?;
        return r.map(|p| json!(p.to_string_lossy())).map_err(CommandError::new);
    }
    if !going {
        let (k, n) = (key.clone(), name.clone());
        std::thread::Builder::new()
            .name("model-fetch".into())
            .spawn(move || {
                // Whatever goes wrong in the download ends as a failed download, never as work left going for good.
                let r = std::panic::catch_unwind(|| fetch_now(&n, &mut || {})).unwrap_or_else(|_| Err("the download stopped on an error inside Aztek".into()));
                set_work(&k, match r {
                    Ok(p) => Work::Done(p.to_string_lossy().into_owned()),
                    Err(e) => Work::Failed(e),
                });
            })
            .map_err(|e| CommandError::new(format!("modelFetch: {e}")))?;
    }
    Ok(json!("fetching"))
}

fn model_load(s: &mut Session, a: &aztek_ops::Args) -> CmdResult {
    let Some(name) = a.positional.first().and_then(Value::as_str) else { fail!("modelLoad: name a model node, or a file with -file") };
    if a.bool("file") {
        let info = inspect::inspect(Path::new(name)).map_err(CommandError::new)?;
        return Ok(info_lines(&info));
    }
    let id = find(&s.graph, name, &[MODEL], "a model node")?;
    let info = load_into(s, id)?;
    Ok(info_lines(&info))
}

fn info_lines(info: &inspect::ModelInfo) -> Value {
    let mut out = vec![
        format!("kind={}", info.kind),
        format!("architecture={}", info.architecture),
        format!("format={}", info.format),
        format!("tensors={}", info.tensors),
        format!("parameters={}", info.parameters),
        format!("bytes={}", info.bytes),
        format!("runnable={}", info.runnable),
    ];
    out.extend(info.metadata.iter().map(|(k, v)| format!("{k}={v}")));
    json!(out)
}

thread_local! {
    // One for each thread that runs a host, as the things above are: two sessions in one program (the tests) never
    // take each other's runs for their own, whatever their nodes are called.
    static HOST: u64 = {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        NEXT.fetch_add(1, Ordering::Relaxed)
    };
}

thread_local! {
    // The count of changes to the kept workers this host last saw.
    static KEPT_SEEN: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// What a run of a node goes by: this host, this scene, this node.
/// This thread's host, as the keys of its work name it.
pub(crate) fn host() -> u64 {
    HOST.with(|h| *h)
}

fn run_key(g: &Graph, id: NodeId) -> String {
    format!("run:{}:{}:{}", HOST.with(|h| *h), g.scene_serial(), g.path(id))
}

/// The process ids of the workers at work for this thread's host: the tests end one from outside, as the system
/// would, and check that none is left behind.
pub fn worker_ids() -> Vec<u32> {
    ml_worker::ids(&format!("run:{}:", HOST.with(|h| *h)))
}

/// What a run needs, read off the nodes before the work leaves for a worker: the job, and the memory it needs.
struct Run {
    node: String,
    job: Job,
    needs: u64,
}

/// Where a node's picture is written. A full path in `outputFile` is used as written; a name or a relative path goes
/// under the project's `images` folder, as the reference places a picture given a bare name; with nothing written it
/// is `ml/<node>.png` there. So a picture never lands in the folder the program was started from. With no project
/// opened the project is the default one.
pub fn picture_file(s: &mut Session, id: NodeId) -> PathBuf {
    let written = string(&s.graph, id, "outputFile").trim().replace('\\', "/");
    if full_path(&written) {
        return PathBuf::from(written);
    }
    let images = project_rule_dir(s, "images", "images");
    if written.is_empty() {
        let leaf = s.graph.node(id).map(|n| n.name().to_string()).unwrap_or_default();
        return images.join("ml").join(format!("{leaf}.png"));
    }
    images.join(written)
}

fn read_run(s: &mut Session, id: NodeId) -> CmdResult<Run> {
    let node = s.graph.path(id);
    let Some(model) = wired(&s.graph, id, "model").into_iter().find(|&m| s.graph.node(m).is_some_and(|n| n.ty().name == MODEL)) else { fail!("{node}: no model is wired into it") };
    let info = load_into(s, model)?;
    let g = &s.graph;
    let file = PathBuf::from(string(g, model, "file"));
    if !info.runnable || !matches!(info.kind.as_str(), "text" | "image") {
        fail!("{node}: {} is a {} model ({}), which this build cannot run. It runs {} text models and Stable Diffusion 1.x picture models", g.path(model), info.kind, if info.architecture.is_empty() { "family unknown" } else { &info.architecture }, inspect::TEXT_ARCHITECTURES.join(" and "));
    }
    let prompt = string(g, id, "prompt");
    if prompt.trim().is_empty() {
        fail!("{node}: its prompt is empty");
    }
    let (width, height) = (int(g, id, "width").max(64) as usize, int(g, id, "height").max(64) as usize);
    let guidance = float(g, id, "guidance");
    let needs = if info.kind == "text" { estimate::text(&file) } else { estimate::image(&file, width, height, guidance > 1.0) };
    // Only a picture has a file: a text run reads no outputFile and asks the project for no folder.
    let output = if info.kind == "image" { picture_file(s, id) } else { PathBuf::new() };
    let g = &s.graph;
    let job = Job {
        id: node.clone(),
        kind: info.kind,
        model: file,
        prompt,
        seed: int(g, id, "seed").max(0) as u64,
        max_tokens: int(g, id, "maxTokens").clamp(1, 8192) as usize,
        temperature: float(g, id, "temperature").max(0.0),
        system: string(g, id, "system"),
        width,
        height,
        steps: int(g, id, "steps").max(1) as usize,
        guidance,
        negative: string(g, id, "negativePrompt"),
        output,
        ..Default::default()
    };
    Ok(Run { node, job, needs })
}

/// What waits on background work to be written into the scene.
enum Pending {
    Fetch { key: String, node: String },
    /// `scene` is the scene the run was started in; `quiet` a run whose command says its end itself (`-wait`).
    /// `text`: the run gives text, which is printed in the script history when it is done.
    Run { key: String, node: String, scene: u64, quiet: bool, text: bool },
}

/// A text answer as it is printed in the script history: a comment line for each of its lines, each with the node's
/// name, so several answers that come one after another can be told apart.
fn answer_lines(node: &str, answer: &str) -> Vec<String> {
    if answer.trim().is_empty() {
        return vec![format!("// {node}: the model wrote nothing //")];
    }
    answer.trim().lines().map(|line| if line.trim().is_empty() { format!("// {node}: //") } else { format!("// {node}: {} //", line.trim_end()) }).collect()
}

/// A run's time and memory as its last line says them: `in 41 s, 3.2 GB of memory at most`, and after that whether
/// the model was loaded already.
pub(crate) fn took(key: &str) -> String {
    match ml_worker::take_note(key) {
        Some(ml_worker::Note { seconds, peak, reused }) => {
            let time = if seconds < 10.0 { format!("{seconds:.1} s") } else { format!("{seconds:.0} s") };
            let memory = if peak > 0 { format!(", {} of memory at most", estimate::said(peak)) } else { String::new() };
            let loaded = if reused { ", the model was loaded already" } else { "" };
            format!(" in {time}{memory}{loaded}")
        }
        None => String::new(),
    }
}

/// Writes what has finished into the nodes that wait for it. Returns one line for each piece of work still going.
fn poll(s: &mut Session) -> CmdResult<Vec<String>> {
    let waiting: Vec<Pending> = PENDING.with(|p| std::mem::take(&mut *p.borrow_mut()));
    let mut still = Vec::new();
    let mut going = Vec::new();
    let mut lines = Vec::new();
    // Every piece of work is looked at, whatever one of them trips on: none is forgotten half way.
    let mut wrong: Option<CommandError> = None;
    for p in waiting {
        let (key, node) = match &p {
            Pending::Fetch { key, node } | Pending::Run { key, node, .. } => (key.clone(), node.clone()),
        };
        let exists = s.graph.find(&node).ok().flatten().is_some();
        if let Pending::Run { scene, .. } = &p {
            // A run belongs to the scene and node it was started for. Another scene opened, or the node deleted, and
            // nobody waits for it: its worker is ended and what it had is dropped.
            if *scene != s.graph.scene_serial() || !exists {
                let going = matches!(work_of(&key), Some(Work::Going(_)));
                ml_worker::cancel(&key);
                ml_worker::take_note(&key);
                if *scene == s.graph.scene_serial() && going {
                    lines.push((format!("// mlRun: {node}: cancelled, the node is gone //"), LineKind::Info));
                }
                continue;
            }
        }
        let mut set = |s: &mut Session, attr: &str, value: &str| {
            if let Err(e) = s.run("setAttr", json!({"args": [format!("{node}.{attr}"), value], "type": "string"})) {
                wrong.get_or_insert(e);
            }
        };
        match work_of(&key) {
            Some(Work::Going(t)) => {
                going.push(format!("{node}: {t}"));
                still.push(p);
            }
            None => still.push(p),
            _ if !exists => {}
            Some(Work::Done(result)) => match p {
                Pending::Fetch { .. } => {
                    set(s, "file", &result);
                    if let Ok(Some(id)) = s.graph.find(&node) {
                        let _ = load_into(s, id);
                    }
                }
                Pending::Run { quiet, text, .. } => {
                    if text {
                        // Said whoever asked, a script that waited included, and before the node is written to: the
                        // answer is in the history whatever comes of that.
                        lines.extend(answer_lines(&node, &result).into_iter().map(|t| (t, LineKind::Info)));
                    }
                    if !text {
                        // A picture: a file node that reads it finds it at the next look, not two seconds on.
                        aztek_scene::shading::forget_textures();
                    }
                    set(s, "text", &result);
                    set(s, "status", "done");
                    let took = took(&key);
                    if !quiet {
                        lines.push((format!("// mlRun: {node}: done{took} //"), LineKind::Info));
                    }
                }
            },
            Some(Work::Failed(e)) => match p {
                Pending::Run { quiet, .. } => {
                    set(s, "status", &format!("failed: {e}"));
                    if !quiet {
                        lines.push((format!("// Error: mlRun: {node}: the run failed: {e} //"), LineKind::Error));
                    }
                }
                Pending::Fetch { .. } => set(s, "summary", &format!("fetch failed: {e}")),
            },
            Some(Work::Cancelled) => {
                if let Pending::Run { quiet, .. } = p {
                    set(s, "status", "cancelled");
                    if !quiet {
                        lines.push((format!("// mlRun: {node}: cancelled //"), LineKind::Info));
                    }
                }
            }
        }
    }
    PENDING.with(|p| p.borrow_mut().extend(still));
    // The trainings that have ended go into their deformers the same way.
    let (more, training, tripped) = crate::ml_train::poll(s);
    lines.extend(more);
    going.extend(training);
    if let Some(e) = tripped {
        wrong.get_or_insert(e);
    }
    LINES.with(|l| l.borrow_mut().extend(lines));
    match wrong {
        Some(e) => Err(e),
        None => Ok(going),
    }
}

/// The models kept loaded, as `mlRun -loaded` gives them: `folder|kind|megabytes held|the worker's process id`.
fn loaded_lines() -> Vec<String> {
    kept().into_iter().map(|k| format!("{}|{}|{}|{}", k.model.to_string_lossy().replace('\\', "/"), k.kind, k.held.div_ceil(1024 * 1024), k.pid)).collect()
}

/// Whether a model node's file is the model a worker keeps loaded.
pub fn loaded(g: &Graph, id: NodeId) -> bool {
    if g.node(id).is_none_or(|n| n.ty().name != MODEL) {
        return false;
    }
    let file = string(g, id, "file");
    !file.is_empty() && kept().iter().any(|k| k.model == Path::new(&file))
}

fn ml_run(s: &mut Session, a: &aztek_ops::Args) -> CmdResult {
    if a.bool("loaded") {
        return Ok(json!(loaded_lines()));
    }
    if a.bool("unload") {
        return Ok(json!(unload()));
    }
    let name = match a.positional.first().and_then(Value::as_str) {
        Some(n) => n.to_string(),
        None => match s.graph.selection().first() {
            Some(&n) => s.graph.path(n),
            None => fail!("mlRun: name an azInfer node, or select one"),
        },
    };
    let id = find(&s.graph, &name, &[INFER], "an azInfer node")?;
    if a.bool("outputPath") {
        return Ok(json!(picture_file(s, id).to_string_lossy().replace('\\', "/")));
    }
    let key = run_key(&s.graph, id);
    if a.bool("cancel") {
        let node = s.graph.path(id);
        if !matches!(work_of(&key), Some(Work::Going(_))) || !ml_worker::cancel(&key) {
            fail!("{node}: it is not running");
        }
        // The worker is ended; the node hears of it as of any other end, at the next idle step or mlPoll.
        return Ok(json!("cancelled"));
    }
    if matches!(work_of(&key), Some(Work::Going(_))) {
        fail!("{}: it is already running", s.graph.path(id));
    }
    // A run just ended may have its worker on the way out still: it is let go first.
    if !ml_worker::wait_gone(&key) {
        fail!("{}: its last run is still being ended; ask again in a moment", s.graph.path(id));
    }
    let run = read_run(s, id)?;
    // A run that would need more memory than there is stops here, before anything is started.
    if !a.bool("force") {
        // What a kept worker holds counts as free: it is this run's own model, loaded already, or another's, which
        // is let go as this run starts.
        let kept = ml_worker::would_free();
        if let Some(free) = free_memory().filter(|&free| run.needs > free.saturating_add(kept)) {
            let smaller = if run.job.kind == "image" {
                let (w, h) = (run.job.width / 2, run.job.height / 2);
                format!(" A smaller picture needs less: {w} by {h} about {}.", estimate::said(estimate::image(&run.job.model, w, h, run.job.guidance > 1.0)))
            } else {
                String::new()
            };
            let with = if kept > 0 { format!(", {} more with what the model kept loaded holds", estimate::said(kept)) } else { String::new() };
            let why = format!("it needs about {} of memory and {} is free{with}.{smaller} Nothing was started; mlRun -force runs it all the same", estimate::said(run.needs), estimate::said(free));
            set_work(&key, Work::Failed(why.clone()));
            let _ = s.run("setAttr", json!({"args": [format!("{}.status", run.node), format!("failed: {why}")], "type": "string"}));
            fail!("{}: {why}", run.node);
        }
    }
    if let Err(e) = ml_worker::start(&key, &run.job) {
        set_work(&key, Work::Failed(e.clone()));
        let _ = s.run("setAttr", json!({"args": [format!("{}.status", run.node), format!("failed: {e}")], "type": "string"}));
        fail!("{}: {e}", run.node);
    }
    let wait = a.bool("wait");
    PENDING.with(|p| p.borrow_mut().push(Pending::Run { key: key.clone(), node: run.node.clone(), scene: s.graph.scene_serial(), quiet: wait, text: run.job.kind == "text" }));
    s.run("setAttr", json!({"args": [format!("{}.status", run.node), "running"], "type": "string"}))?;
    if !wait {
        return Ok(json!("running"));
    }
    // The same worker does it; the command only stays until the worker is through.
    while matches!(work_of(&key), Some(Work::Going(_))) {
        std::thread::sleep(Duration::from_millis(15));
    }
    let end = work_of(&key);
    poll(s)?;
    match end {
        Some(Work::Done(result)) => Ok(json!(result)),
        Some(Work::Failed(e)) => fail!("{}: the run failed: {e}", run.node),
        _ => fail!("{}: the run was cancelled", run.node),
    }
}

/// Whether a node's run is going: its button then offers to cancel it.
pub fn running(g: &Graph, id: NodeId) -> bool {
    g.node(id).is_some_and(|n| n.ty().name == INFER) && matches!(work_of(&run_key(g, id)), Some(Work::Going(_))) && ml_worker::is_running(&run_key(g, id))
}

/// What the Context View shows under a node of this context while work for it goes on.
pub fn status_of(g: &Graph, id: NodeId) -> Option<String> {
    let n = g.node(id)?;
    let (key, done) = match n.ty().name.as_str() {
        MODEL => (fetch_key(&string(g, id, "source")), "fetched"),
        INFER => (run_key(g, id), "done"),
        _ => return None,
    };
    match work_of(&key)? {
        Work::Going(t) => Some(t),
        Work::Done(_) => Some(done.to_string()),
        Work::Failed(e) => Some(format!("failed: {e}")),
        Work::Cancelled => Some("cancelled".into()),
    }
}

/// Whether anything is going on in the background: the view keeps asking while it is.
pub fn busy() -> bool {
    works().lock().unwrap().values().any(|w| matches!(w, Work::Going(_))) || PENDING.with(|p| !p.borrow().is_empty()) || crate::ml_train::pending() > 0
}

pub fn register(s: &mut Session) {
    register_types();
    crate::ml_train::register(s);
    let f = |l: &str, sh: &str, t: ArgType, d: &str| FlagDef::new(l, sh, t, Value::Null, d);
    s.register(
        CommandDef::<Session>::new(
            "modelCatalog",
            "The models offered for download, one a line: name|label|kind|licence|size|here or not fetched|note. None comes with Aztek; modelFetch downloads one. Aztek's own.",
            model_catalog,
        )
        .undoable(false)
        .flag(f("names", "n", ArgType::Bool, "Only the names."))
        .flag(f("folder", "f", ArgType::Bool, "Where models are kept instead.")),
    );
    s.register(
        CommandDef::<Session>::new(
            "modelFetch",
            "Downloads a model into the models folder: a name from modelCatalog, or publisher/name on huggingface.co. It goes on in the background and says in the script history how far it is and when it is done or has failed (-status gives that as an answer); -wait stays until it is here and returns its folder. -node fetches an azModel's source and sets its file once the model is here. Aztek's own.",
            model_fetch,
        )
        .positional("model name")
        .undoable(false)
        .flag(f("node", "n", ArgType::String, "The azModel whose source is fetched and whose file is set."))
        .flag(f("wait", "w", ArgType::Bool, "Stay until the download is done."))
        .flag(f("status", "s", ArgType::Bool, "How the download of this name is going, and nothing else.")),
    );
    s.register(
        CommandDef::<Session>::new(
            "modelLoad",
            "Reads what an azModel's file is and fills in its kind, architecture and summary. With -file, reads the file or folder named instead. Returns key=value lines. Nothing is loaded into memory. Aztek's own.",
            model_load,
        )
        .positional("model node, or a path with -file")
        .undoable(false)
        .flag(f("file", "f", ArgType::Bool, "The name is a file or folder, not a node.")),
    );
    s.register(
        CommandDef::<Session>::new(
            "mlRun",
            "Runs an azInfer node: its model writes text into text, or a picture to outputFile (under the project's images folder unless a full path is written). A worker process does the run, so Aztek stays free and no run can end it: the node's status and the script history say how it ended (done, cancelled, or failed and why). A run that needs more memory than is free is not started and says both amounts. -wait stays until it is done and returns the result; mlPoll brings a background run's result back. A text answer is also printed in the script history, a comment line for each of its lines with the node's name. The worker of the last run that ended well stays with its model loaded, so the next run of that model does not load it again; it is ended when another model is run, when the machine runs short of memory, by -unload, and when Aztek closes. Aztek's own.",
            ml_run,
        )
        .positional("azInfer node")
        .undoable(false)
        .flag(f("wait", "w", ArgType::Bool, "Stay until the run is done."))
        .flag(f("cancel", "c", ArgType::Bool, "End the node's run that is going. Its status becomes cancelled."))
        .flag(f("force", "f", ArgType::Bool, "Run even when the memory free looks too small for it."))
        .flag(f("outputPath", "op", ArgType::Bool, "Runs nothing: returns the full path a picture of this node is written to."))
        .flag(f("loaded", "l", ArgType::Bool, "Names no node: the model kept loaded for the next run, as folder|kind|megabytes held|process id of its worker. Nothing when none is."))
        .flag(f("unload", "u", ArgType::Bool, "Names no node: ends the worker that keeps a model loaded and gives its memory back. Returns how many were ended. A run that is going is left alone.")),
    );
    s.register(
        CommandDef::<Session>::new("mlPoll", "Writes into their nodes the downloads and runs that have finished in the background. Returns a line for each still going. Aztek's own.", |s, _| Ok(json!(poll(s)?))).undoable(false),
    );
}
