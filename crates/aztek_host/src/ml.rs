//! The Machine Learning context's nodes and commands. Aztek's own: the reference has none of this.
//!
//! One node loads any model (`azModel`): a name from the catalog, a publisher/name on huggingface.co, or a file or
//! folder on disk. What the model is, it says itself: `modelLoad` reads its header and fills the node in. One node runs
//! a model (`azInfer`): wired to a text model it writes text, wired to an image model it writes a picture. Models are
//! never packaged with Aztek; `modelFetch` downloads them into the models folder (`AZTEK_MODELS`, else `models` in the
//! user folder).
//!
//! Fetching and running take seconds to minutes, so both go on in the background and `mlPoll` brings back what has
//! finished; `-wait` makes a command stay until its work is done, for scripts and batch runs.

use crate::pipeline::{find, float, int, number, project_dir, stored, string, text, whole, wired, wires_in};
use aztek_ml::{catalog, fetch, image_gen, inspect, text as text_gen};
use aztek_ops::{fail, ArgType, CmdResult, CommandDef, CommandError, FlagDef};
use aztek_scene::graph::Graph;
use aztek_scene::node::{types, NodeType, Plain};
use aztek_scene::plug::{flags, AttrDef, NodeId, PlugType, PlugValue};
use aztek_scene::session::Session;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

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
            "Runs the model wired into it: a text model writes into text, an image model writes a picture to outputFile. mlRun runs it.",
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
                AttrDef { flags: flags::INPUT | flags::STORABLE | flags::FILE, ..text("outputFile", "of", "", "For pictures: the file written. Empty: images/ml/<node>.png in the project.") },
                text("text", "t", "", "The text the model wrote, or the picture's file."),
                stored("status", "sts", PlugType::String, PlugValue::String(String::new()), "How the last run went."),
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
}

fn works() -> &'static Mutex<BTreeMap<String, Work>> {
    static W: OnceLock<Mutex<BTreeMap<String, Work>>> = OnceLock::new();
    W.get_or_init(Default::default)
}

fn set_work(key: &str, w: Work) {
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

fn fetch_now(name: &str) -> Result<PathBuf, String> {
    let (repo, files) = plan_fetch(name)?;
    let refs: Vec<&str> = files.iter().map(String::as_str).collect();
    let key = format!("fetch:{name}");
    let mut last = std::time::Instant::now();
    fetch::fetch(&models_dir(), &repo, &refs, &mut |file, done, total| {
        if last.elapsed().as_millis() > 200 || done == total {
            last = std::time::Instant::now();
            let share = if total > 0 { format!("{}%", done * 100 / total) } else { inspect::short_size(done) };
            set_work(&key, Work::Going(format!("{} {share}", file.rsplit('/').next().unwrap_or(file))));
        }
    })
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
    let key = format!("fetch:{name}");
    if a.bool("status") {
        return Ok(json!(match work_of(&key) {
            Some(Work::Going(t)) => format!("fetching {t}"),
            Some(Work::Done(p)) => format!("here {p}"),
            Some(Work::Failed(e)) => format!("failed {e}"),
            None => "not asked for".into(),
        }));
    }
    if let Some(id) = node {
        // The node waits for the files: mlPoll sets its file when they are here.
        pending().lock().unwrap().push(Pending::Fetch { key: key.clone(), node: s.graph.path(id) });
    }
    if a.bool("wait") {
        set_work(&key, Work::Going("starting".into()));
        let r = fetch_now(&name);
        set_work(&key, match &r {
            Ok(p) => Work::Done(p.to_string_lossy().into_owned()),
            Err(e) => Work::Failed(e.clone()),
        });
        poll(s)?;
        return r.map(|p| json!(p.to_string_lossy())).map_err(CommandError::new);
    }
    if !matches!(work_of(&key), Some(Work::Going(_))) {
        set_work(&key, Work::Going("starting".into()));
        let (k, n) = (key.clone(), name.clone());
        std::thread::Builder::new()
            .name("model-fetch".into())
            .spawn(move || {
                let r = fetch_now(&n);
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

/// What a run needs, read off the nodes before the work leaves for the background.
struct Run {
    node: String,
    model: PathBuf,
    kind: String,
    prompt: String,
    text: text_gen::TextSettings,
    image: image_gen::ImageSettings,
    output: PathBuf,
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
    let seed = int(g, id, "seed").max(0) as u64;
    let text = text_gen::TextSettings { max_tokens: int(g, id, "maxTokens").clamp(1, 8192) as usize, temperature: float(g, id, "temperature").max(0.0), seed, system: string(g, id, "system"), ..Default::default() };
    let image = image_gen::ImageSettings { width: int(g, id, "width").max(64) as usize, height: int(g, id, "height").max(64) as usize, steps: int(g, id, "steps").max(1) as usize, guidance: float(g, id, "guidance"), seed, negative: string(g, id, "negativePrompt") };
    let mut output = string(g, id, "outputFile");
    if output.is_empty() {
        let leaf = g.node(id).map(|n| n.name().to_string()).unwrap_or_default();
        output = project_dir(s, "images").join("ml").join(format!("{leaf}.png")).to_string_lossy().into_owned();
    }
    Ok(Run { node, model: file, kind: info.kind, prompt, text, image, output: PathBuf::from(output) })
}

fn run_now(run: &Run) -> Result<String, String> {
    let key = format!("run:{}", run.node);
    if run.kind == "text" {
        let mut so_far = 0usize;
        return text_gen::generate(&run.model, &run.prompt, &run.text, &mut |piece| {
            so_far += piece.len();
            set_work(&key, Work::Going(format!("writing, {so_far} characters")));
            true
        });
    }
    let (rgb, w, h) = image_gen::generate(&run.model, &run.prompt, &run.image, &mut |i, n| {
        set_work(&key, Work::Going(format!("step {i} of {n}")));
        true
    })?;
    image_gen::save(&run.output, &rgb, w, h)?;
    Ok(run.output.to_string_lossy().into_owned())
}

/// What waits on background work to be written into the scene.
enum Pending {
    Fetch { key: String, node: String },
    Run { key: String, node: String },
}

fn pending() -> &'static Mutex<Vec<Pending>> {
    static P: OnceLock<Mutex<Vec<Pending>>> = OnceLock::new();
    P.get_or_init(Default::default)
}

/// Writes what has finished into the nodes that wait for it. Returns one line for each piece of work still going.
fn poll(s: &mut Session) -> CmdResult<Vec<String>> {
    let waiting: Vec<Pending> = std::mem::take(&mut *pending().lock().unwrap());
    let mut still = Vec::new();
    let mut going = Vec::new();
    for p in waiting {
        let (key, node) = match &p {
            Pending::Fetch { key, node } | Pending::Run { key, node } => (key.clone(), node.clone()),
        };
        let exists = s.graph.find(&node).ok().flatten().is_some();
        match work_of(&key) {
            Some(Work::Going(t)) => {
                going.push(format!("{node}: {t}"));
                still.push(p);
            }
            None => still.push(p),
            _ if !exists => {}
            Some(Work::Done(result)) => match p {
                Pending::Fetch { .. } => {
                    s.run("setAttr", json!({"args": [format!("{node}.file"), result], "type": "string"}))?;
                    if let Ok(Some(id)) = s.graph.find(&node) {
                        let _ = load_into(s, id);
                    }
                }
                Pending::Run { .. } => {
                    s.run("setAttr", json!({"args": [format!("{node}.text"), result], "type": "string"}))?;
                    s.run("setAttr", json!({"args": [format!("{node}.status"), "done"], "type": "string"}))?;
                }
            },
            Some(Work::Failed(e)) => {
                if matches!(p, Pending::Run { .. }) {
                    s.run("setAttr", json!({"args": [format!("{node}.status"), format!("failed: {e}")], "type": "string"}))?;
                } else {
                    s.run("setAttr", json!({"args": [format!("{node}.summary"), format!("fetch failed: {e}")], "type": "string"}))?;
                }
            }
        }
    }
    pending().lock().unwrap().extend(still);
    Ok(going)
}

fn ml_run(s: &mut Session, a: &aztek_ops::Args) -> CmdResult {
    let name = match a.positional.first().and_then(Value::as_str) {
        Some(n) => n.to_string(),
        None => match s.graph.selection().first() {
            Some(&n) => s.graph.path(n),
            None => fail!("mlRun: name an azInfer node, or select one"),
        },
    };
    let id = find(&s.graph, &name, &[INFER], "an azInfer node")?;
    let run = read_run(s, id)?;
    let key = format!("run:{}", run.node);
    if matches!(work_of(&key), Some(Work::Going(_))) {
        fail!("{}: it is already running", run.node);
    }
    set_work(&key, Work::Going("starting".into()));
    s.run("setAttr", json!({"args": [format!("{}.status", run.node), "running"], "type": "string"}))?;
    pending().lock().unwrap().push(Pending::Run { key: key.clone(), node: run.node.clone() });
    if a.bool("wait") {
        let r = run_now(&run);
        set_work(&key, match &r {
            Ok(t) => Work::Done(t.clone()),
            Err(e) => Work::Failed(e.clone()),
        });
        poll(s)?;
        return r.map(|t| json!(t)).map_err(CommandError::new);
    }
    std::thread::Builder::new()
        .name("ml-run".into())
        .spawn(move || {
            let r = run_now(&run);
            set_work(&key, match r {
                Ok(t) => Work::Done(t),
                Err(e) => Work::Failed(e),
            });
        })
        .map_err(|e| CommandError::new(format!("mlRun: {e}")))?;
    Ok(json!("running"))
}

/// What the Context View shows under a node of this context while work for it goes on.
pub fn status_of(g: &Graph, id: NodeId) -> Option<String> {
    let n = g.node(id)?;
    let (key, done) = match n.ty().name.as_str() {
        MODEL => (format!("fetch:{}", string(g, id, "source")), "fetched"),
        INFER => (format!("run:{}", g.path(id)), "done"),
        _ => return None,
    };
    match work_of(&key)? {
        Work::Going(t) => Some(t),
        Work::Done(_) => Some(done.to_string()),
        Work::Failed(e) => Some(format!("failed: {e}")),
    }
}

/// Whether anything is going on in the background: the view keeps asking while it is.
pub fn busy() -> bool {
    works().lock().unwrap().values().any(|w| matches!(w, Work::Going(_))) || !pending().lock().unwrap().is_empty()
}

pub fn register(s: &mut Session) {
    register_types();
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
            "Downloads a model into the models folder: a name from modelCatalog, or publisher/name on huggingface.co. It goes on in the background (-status says how far; mlPoll finishes it off); -wait stays until it is here and returns its folder. -node fetches an azModel's source and sets its file. Aztek's own.",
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
            "Runs an azInfer node: its model writes text into text, or a picture to outputFile. It goes on in the background and mlPoll brings the result back; -wait stays until it is done and returns it. Aztek's own.",
            ml_run,
        )
        .positional("azInfer node")
        .undoable(false)
        .flag(f("wait", "w", ArgType::Bool, "Stay until the run is done.")),
    );
    s.register(
        CommandDef::<Session>::new("mlPoll", "Writes into their nodes the downloads and runs that have finished in the background. Returns a line for each still going. Aztek's own.", |s, _| Ok(json!(poll(s)?))).undoable(false),
    );
}
