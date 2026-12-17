//! The Compute context's own nodes and commands. They are Aztek's: the reference has neither.
//!
//! An output node (`azRenderOut`, `azCacheOut`, `azScriptOut`) holds what one render, cache or script writes;
//! `outputRun` runs it here. A script output is in `script_out.rs`, which runs it where the interpreters are. A copy
//! or publish of what other outputs wrote (`azCopyOut`) is in `copy_out.rs`, a USD export of the scene (`azUsdOut`) in
//! `usd_out.rs`, a playblast (`azPlayblastOut`), drawn by Aztek started again in a window of its own, in
//! `playblast_out.rs`. Any
//! output can wait for others: the ones wired into its `after` are done before it starts, in a job and under
//! `outputRun`. A wait-for (`azWaitOut`) writes nothing: it is the point several outputs are waited for at, and it can
//! wait for files to be there. `work` gives a job's tasks with what each waits for and the stages they fall into;
//! every dispatcher mode keeps that order its own way (`Plan::lines`, `Plan::submission`). A job
//! (`azJob`) cuts the frames of the outputs wired into it into tasks, and its dispatcher (`azDispatcher`) says where the
//! tasks run: this machine's cores, other machines over ssh, MPI ranks, a queue (Slurm, Deadline) or a cloud's batch
//! service. Every way runs the same thing on the far side: `aztek --batch <scene> --command "computeTask -index i <job>"`,
//! so what a task does never depends on who ran it. `computePlan` shows the command lines or writes the submission
//! files; `computeRun` runs them.
//!
//! A run never asks for a save. It writes its own copy of the scene as it is now, unsaved changes and all, into the
//! run's folder (`compute/<job>/<time>/` in the project) with `run.json` beside it, and that copy is the scene the
//! tasks open. The user's file, its name and its unsaved state are left alone, and the folder is kept: the scene behind
//! any render is the one in its run's folder. A task that opens a copy works as if it were the scene the copy was
//! taken from (`open_scene`): same project, same name, same folder to find references and textures from.
//!
//! A render with `sceneInMetadata` on names that copy in every EXR a run's task writes: the copy's path and its
//! SHA-256, as two text attributes of the header (`SCENE_ATTRIBUTE`, `HASH_ATTRIBUTE`). `imageScene` reads them back
//! and says whether the copy is still the file that was rendered.

use aztek_ops::{fail, ArgType, CmdResult, CommandDef, CommandError, FlagDef};
use aztek_scene::attr_defs::{bool_attr, enum_attr};
use aztek_scene::graph::Graph;
use aztek_scene::node::{types, NodeType, Plain};
use aztek_scene::plug::{flags, AttrDef, NodeId, PlugType, PlugValue};
use aztek_scene::session::Session;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub const RENDER_OUT: &str = "azRenderOut";
pub const CACHE_OUT: &str = "azCacheOut";
pub const SCRIPT_OUT: &str = "azScriptOut";
pub const WAIT_OUT: &str = "azWaitOut";
pub const COPY_OUT: &str = "azCopyOut";
pub const USD_OUT: &str = "azUsdOut";
pub const PLAYBLAST_OUT: &str = "azPlayblastOut";
/// Every output node type: what a job's `outputs` takes and `outputRun` runs.
pub const OUTPUTS: &[&str] = &[RENDER_OUT, CACHE_OUT, SCRIPT_OUT, WAIT_OUT, COPY_OUT, USD_OUT, PLAYBLAST_OUT];
/// The attr of every output that takes the outputs to be done before it starts.
pub const AFTER: &str = "after";
/// First frame, last frame, step.
pub type Frames = (f64, f64, f64);
pub const JOB: &str = "azJob";
pub const DISPATCHER: &str = "azDispatcher";

/// Where a dispatcher sends tasks, in its `mode` attr's order.
pub const MODES: &[&str] = &["local", "hosts", "mpi", "slurm", "deadline", "awsBatch", "azureBatch", "gcpBatch", "kubernetes"];
pub const CACHE_FORMATS: &[&str] = &["alembic", "usd"];
/// The file in a run's folder that says what the run was: job, mode, time, the scene's copy and its hash, the tasks.
pub const RUN_FILE: &str = "run.json";
/// The EXR header attributes a render with `sceneInMetadata` writes: the run's copy of the scene, and its SHA-256.
pub const SCENE_ATTRIBUTE: &str = "aztek:scene";
pub const HASH_ATTRIBUTE: &str = "aztek:sceneSha256";

/// The run's copy this process opened as its scene, if it did: what `open_scene` found, for the tasks that follow.
struct RunCopy {
    /// The copy's path as run.json has it: where the machine that started the run sees it.
    path: String,
    /// The run's folder as this machine sees it: the one the copy was opened from.
    folder: PathBuf,
    /// The SHA-256 of the file that was opened.
    sha256: String,
    /// The name the scene carries since: the scene the copy was taken from. A scene of another name is not the copy.
    run_as: Option<String>,
}

static RUN_COPY: std::sync::Mutex<Option<RunCopy>> = std::sync::Mutex::new(None);

/// The run's folder, as this machine sees it, when this session's scene is a run's copy: a task of a job's run.
pub(crate) fn run_folder(s: &Session) -> Option<PathBuf> {
    let held = RUN_COPY.lock().unwrap_or_else(|e| e.into_inner());
    held.as_ref().filter(|c| c.run_as == s.scene_path).map(|c| c.folder.clone())
}

/// The copy and hash to name in a render of this session's scene, when the scene is a run's copy.
fn run_copy_of(s: &Session) -> Option<(String, String)> {
    let held = RUN_COPY.lock().unwrap_or_else(|e| e.into_inner());
    held.as_ref().filter(|c| c.run_as == s.scene_path).map(|c| (c.path.clone(), c.sha256.clone()))
}


pub(crate) fn stored(name: &str, short: &str, ty: PlugType, d: PlugValue, doc: &str) -> AttrDef {
    AttrDef { name: name.into(), short_name: short.into(), ty, default_value: d, flags: flags::INPUT | flags::STORABLE, doc: doc.into(), ..Default::default() }
}

pub(crate) fn text(name: &str, short: &str, d: &str, doc: &str) -> AttrDef {
    stored(name, short, PlugType::String, PlugValue::String(d.into()), doc)
}

pub(crate) fn number(name: &str, short: &str, d: f64, doc: &str) -> AttrDef {
    stored(name, short, PlugType::Float, PlugValue::Float(d), doc)
}

pub(crate) fn whole(name: &str, short: &str, d: i64, lo: f64, doc: &str) -> AttrDef {
    AttrDef { min_value: Some(lo), ..stored(name, short, PlugType::Int, PlugValue::Int(d), doc) }
}

pub(crate) fn wires_in(name: &str, short: &str, doc: &str) -> AttrDef {
    AttrDef { name: name.into(), short_name: short.into(), ty: PlugType::Int, default_value: PlugValue::Int(0), flags: flags::INPUT | flags::ARRAY, doc: doc.into(), ..Default::default() }
}

pub(crate) fn short(a: AttrDef, s: &str) -> AttrDef {
    AttrDef { short_name: s.into(), ..a }
}

pub fn register_types() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let frames = || {
            vec![
                short(bool_attr("useTimeSlider", true, "Take the frames from the time slider's range; off, from startFrame and endFrame."), "uts"),
                number("startFrame", "sf", 1.0, "First frame, with useTimeSlider off."),
                number("endFrame", "ef", 24.0, "Last frame, with useTimeSlider off."),
                AttrDef { min_value: Some(0.001), ..number("byFrame", "bf", 1.0, "Frames between the ones written.") },
            ]
        };
        let after = || wires_in(AFTER, "aft", "The outputs to be done before this one starts, in a job and when outputRun runs them together: wire each one's message here.");
        let make = |name: &str, icon: &str, doc: &str, attrs: Vec<AttrDef>| {
            let _ = types::register_type(NodeType { name: name.into(), icon: icon.into(), doc: doc.into(), own_attrs: attrs, create: Some(Arc::new(|| Box::new(Plain))), ..Default::default() });
        };
        let mut render = vec![
            text("camera", "cam", "", "The camera rendered through; empty, the render settings' camera."),
            text("renderLayers", "rls", "", "The render layers rendered, comma between names (masterLayer is the default layer); empty, every renderable one, each into a folder of its own when the scene has layers, as a batch render does."),
            text(crate::stage_render_out::ATTR, "urs", "", "A USD stage's render settings to render by: proxy,/Render/settings, or the proxy alone for the ones its renderSettingsPrimPath names. Set, the render is the stage's (its camera, resolution and products, each to its file) and camera and renderLayers are not used; in the application it is done by a process of its own."),
            number(crate::render_bg::STALL, "stl", 1800.0, "Run in the background (the Compute context's Run, outputRun -background): seconds with no frame finished after which the render process is taken as stopped and ended; 0, never."),
            short(bool_attr("sceneInMetadata", false, "In a job's run, write the path of the run's copy of the scene and the copy's SHA-256 into each EXR's header (aztek:scene, aztek:sceneSha256). imageScene reads them back."), "sim"),
        ];
        render.extend(frames());
        render.push(after());
        make(RENDER_OUT, "photo", "A render to run: Harold through one camera over a frame range, written where the render settings say. outputRun runs it; a job spreads its frames over machines.", render);
        let mut cache = vec![
            wires_in("objects", "obj", "The objects cached: wire each one's message here. None wired, objectNames is used."),
            text("objectNames", "on", "", "Names of the objects cached, space separated, when none is wired in. Empty and none wired: every object."),
            AttrDef { flags: flags::INPUT | flags::STORABLE | flags::FILE | flags::FILE_WRITTEN, ..text("file", "f", "", "The file written. A full path is used as written; a name or a relative path goes under the project's cache folder; empty is <node>.abc or .usd there.") },
            short(enum_attr("format", CACHE_FORMATS, 0, "The file's format."), "fmt"),
        ];
        cache.extend(frames());
        cache.push(after());
        let mut script = crate::script_out::attrs();
        script.extend(frames());
        script.push(after());
        make(
            WAIT_OUT,
            "hourglass",
            "A wait-for: an output that writes nothing and is done when the outputs wired into its after are done and the files it names are there. Outputs wired after it start then.",
            vec![
                after(),
                AttrDef { flags: flags::INPUT | flags::STORABLE | flags::FILE | flags::FILE_AWAITED, ..text("files", "fls", "", "Files that must be there too, separated by ; when several. A path that is not absolute is taken from the project's folder.") },
                AttrDef { min_value: Some(0.0), ..number("timeout", "to", 0.0, "Seconds to wait for files that are not there yet, looking twice a second. 0: they are there when it starts, or it fails.") },
            ],
        );
        let mut copy = vec![after()];
        copy.extend(crate::copy_out::attrs());
        make(
            COPY_OUT,
            "copy",
            "A copy or publish of what the outputs wired into its after wrote, and of the files it names: into a new version's folder with a manifest each run (versioned), or into one folder. outputRun runs it; in a job it is one task.",
            copy,
        );
        let mut usd = crate::usd_out::attrs();
        usd.extend(frames());
        usd.push(after());
        make(USD_OUT, "file-export", "A USD export of the scene, or of the objects wired in, with the exporter's options as attributes: one static sample, or the frames of the range into one file. outputRun writes it; in a job it is one task.", usd);
        let mut blast = crate::playblast_out::attrs();
        blast.extend(frames());
        blast.push(after());
        make(PLAYBLAST_OUT, "movie", "A playblast: the frames of the range as the view draws them through a camera, as an image sequence or a movie. outputRun writes it, the drawing done by Aztek started again in a window of its own; in a job it is one task.", blast);
        make(SCRIPT_OUT, "script", "A script to run as an output: MEL or Python, once, once in each task of a job, or at every frame. outputRun runs it; what it adds to azFiles is what it wrote.", script);
        make(CACHE_OUT, "database-export", "A geometry cache to write: objects over a frame range to an Alembic or USD file. outputRun writes it.", cache);
        make(
            JOB,
            "stack-2",
            "Work to hand out: the frames of the outputs wired in, cut into tasks of chunkSize frames. Its dispatcher says where they run.",
            vec![
                wires_in("outputs", "out", "The output nodes this job runs: wire each one's message here."),
                wires_in("dispatcher", "dsp", "The dispatcher that runs the tasks: wire its message to dispatcher[0]. None: this machine."),
                whole("chunkSize", "cs", 10, 1.0, "Frames in a task."),
            ],
        );
        make(
            DISPATCHER,
            "topology-star-3",
            "Where a job's tasks run: this machine's cores, machines over ssh, MPI ranks, a queue or a cloud's batch service.",
            vec![
                short(enum_attr("mode", MODES, 0, "local: processes on this machine. hosts: over ssh on the machines named. mpi: one mpirun, a rank per share of the tasks. The rest write what the queue or cloud's own tool submits."), "md"),
                whole("maxTasks", "mt", 0, 0.0, "Tasks running at once (local, hosts) or ranks (mpi). 0: one per core, or per host."),
                text("hosts", "hs", "", "Machines, comma separated: for hosts and for mpi's --host (a host's slots as host:n; with more ranks than hosts and none given, each gets its share)."),
                text("program", "prg", "", "The aztek program on the machines that run tasks. Empty: this one's path."),
                text("scene", "scn", "", "A scene file already where the tasks run, to run in place of a copy of this scene. Empty: each run writes its own copy of the scene as it is and runs that."),
                text("remoteProject", "rpj", "", "The project's folder as the machines that run tasks see it, when it is not the same path as here. Empty: the same."),
                text("queue", "q", "", "The queue, partition, pool or job queue submitted to, as the mode's tool names it."),
                text("image", "img", "", "The container image tasks run in: awsBatch's job definition, azureBatch's job id, gcpBatch's and kubernetes' image."),
                text("mounts", "mnt", "", "kubernetes: what each task's container mounts, comma separated, each source:path. A source that starts with / is a folder of the node (hostPath), any other the name of a PersistentVolumeClaim. A folder given alone is mounted at the same path. <program> is the program's folder and <project> the project's, each mounted where the tasks look for it."),
            ],
        );
    });
}

pub(crate) fn find(g: &Graph, name: &str, types_wanted: &[&str], what: &str) -> CmdResult<NodeId> {
    let Some(id) = g.find(name).map_err(|e| CommandError::new(e.to_string()))? else { fail!("No object matches name: {name}") };
    if !g.node(id).is_some_and(|n| types_wanted.iter().any(|t| n.ty().name == *t)) {
        fail!("{name} is not {what}");
    }
    Ok(id)
}

pub(crate) fn value(g: &Graph, id: NodeId, attr: &str) -> Option<PlugValue> {
    let n = g.node(id)?;
    n.ty().attr_index(attr).map(|i| n.value(i).clone())
}

pub(crate) fn string(g: &Graph, id: NodeId, attr: &str) -> String {
    match value(g, id, attr) {
        Some(PlugValue::String(s)) => s,
        _ => String::new(),
    }
}

pub(crate) fn float(g: &Graph, id: NodeId, attr: &str) -> f64 {
    match value(g, id, attr) {
        Some(PlugValue::Float(f)) => f,
        Some(PlugValue::Int(i)) => i as f64,
        _ => 0.0,
    }
}

pub(crate) fn int(g: &Graph, id: NodeId, attr: &str) -> i64 {
    match value(g, id, attr) {
        Some(PlugValue::Int(i)) => i,
        Some(PlugValue::Float(f)) => f as i64,
        Some(PlugValue::Bool(b)) => b as i64,
        _ => 0,
    }
}

/// The nodes wired into an array attr, by element.
pub(crate) fn wired(g: &Graph, id: NodeId, attr: &str) -> Vec<NodeId> {
    let mut found: Vec<(i32, NodeId)> = g.connections().into_iter().filter(|(d, _)| d.node == id && g.attr(d).name == attr).map(|(d, s)| (d.element, s.node)).collect();
    found.sort();
    found.into_iter().map(|(_, n)| n).collect()
}

fn ask_float(s: &mut Session, command: &str, flag: &str) -> Option<f64> {
    s.run(command, json!({"query": true, "queried": [flag]})).ok().and_then(|v| v.as_f64().or_else(|| v.as_array().and_then(|a| a.first()).and_then(Value::as_f64)))
}

/// An output node's frames: first, last, step.
pub fn frame_range(s: &mut Session, id: NodeId) -> (f64, f64, f64) {
    let by = float(&s.graph, id, "byFrame").max(0.001);
    if int(&s.graph, id, "useTimeSlider") != 0 {
        let a = ask_float(s, "playbackOptions", "minTime").unwrap_or(1.0);
        let b = ask_float(s, "playbackOptions", "maxTime").unwrap_or(a);
        return (a, b.max(a), by);
    }
    let a = float(&s.graph, id, "startFrame");
    (a, float(&s.graph, id, "endFrame").max(a), by)
}

pub(crate) fn frames_of(range: (f64, f64, f64)) -> Vec<f64> {
    let (a, b, by) = range;
    let n = ((b - a) / by + 1e-6).floor() as usize + 1;
    (0..n).map(|k| a + k as f64 * by).collect()
}

pub(crate) fn number_text(f: f64) -> String {
    crate::mel::fmt_float(f)
}

/// The folder a file rule of the project names (`images`, `scene`, `diskCache`), full; `fallback` where the project
/// has no such rule. A rule may name a folder outside the project by a full path.
pub(crate) fn project_rule_dir(s: &mut Session, rule: &str, fallback: &str) -> PathBuf {
    let root = project_dir(s, "");
    let entry = s.run("workspace", json!({"fileRuleEntry": rule})).ok().and_then(|v| v.as_str().map(|t| t.trim().to_string())).filter(|t| !t.is_empty()).unwrap_or_else(|| fallback.to_string());
    if full_path(&entry) {
        PathBuf::from(entry)
    } else {
        root.join(entry)
    }
}

/// Whether a path written on a node is a full one, to be used as written: one from a root, or one with a drive,
/// on any system, so a scene made on another is not taken for a name under the project.
pub(crate) fn full_path(written: &str) -> bool {
    let b = written.as_bytes();
    Path::new(written).is_absolute() || written.starts_with('/') || written.starts_with('\\') || (b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':')
}

/// A folder of the project. With no project opened it is the default project's, which is made again here if it
/// was deleted since the start.
pub(crate) fn project_dir(s: &mut Session, sub: &str) -> PathBuf {
    if let Err(e) = crate::default_project::ensure(s) {
        log::warn!("{e}");
    }
    let root = s.run("workspace", json!({"query": true, "queried": ["rootDirectory"]})).ok().and_then(|v| v.as_str().map(str::to_string)).filter(|p| !p.is_empty());
    match (root, s.scene_path.as_deref().and_then(|p| Path::new(p).parent())) {
        (Some(r), _) => Path::new(&r).join(sub),
        (None, Some(p)) => p.join(sub),
        (None, None) => std::env::temp_dir().join("aztek").join(sub),
    }
}

/// The file a cache node writes when it writes the whole of its range. A full path is used as written; a name or a
/// relative path goes under the project's cache folder, so a cache never lands in the folder the program was started
/// from; with nothing written it is `<node>.abc` or `.usd` there.
pub(crate) fn cache_file(s: &mut Session, id: NodeId) -> PathBuf {
    let usd = int(&s.graph, id, "format") == 1;
    let file = string(&s.graph, id, "file").trim().to_string();
    if file.is_empty() {
        let leaf = s.graph.node(id).map(|n| n.name().to_string()).unwrap_or_default();
        project_dir(s, "cache").join(format!("{leaf}.{}", if usd { "usd" } else { "abc" }))
    } else if full_path(&file) {
        PathBuf::from(file)
    } else {
        project_dir(s, "cache").join(&file)
    }
}

/// The files a wait-for names: `files` cut at ; and at line ends, each taken from the project's folder when it is
/// not absolute.
pub(crate) fn wait_files(s: &mut Session, id: NodeId) -> Vec<PathBuf> {
    let named = string(&s.graph, id, "files");
    let names: Vec<&str> = named.split([';', '\n']).map(str::trim).filter(|f| !f.is_empty()).collect();
    if names.is_empty() {
        return Vec::new();
    }
    let project = project_dir(s, "");
    names.into_iter().map(|f| if Path::new(f).is_absolute() { PathBuf::from(f) } else { project.join(f) }).collect()
}

/// What a wait-for does when its turn comes: the outputs it is after are done by then (the job's order saw to it),
/// so only its files are left to wait for, up to `timeout` seconds.
fn wait_for_files(s: &mut Session, id: NodeId, name: &str) -> CmdResult<()> {
    let files = wait_files(s, id);
    let timeout = float(&s.graph, id, "timeout").max(0.0);
    let started = std::time::Instant::now();
    loop {
        let Some(missing) = files.iter().find(|f| !f.exists()) else { return Ok(()) };
        if started.elapsed().as_secs_f64() >= timeout {
            if timeout > 0.0 {
                fail!("{name}: after {} s there is still no {}", number_text(timeout), slashed(missing));
            }
            fail!("{name}: there is no {}", slashed(missing));
        }
        std::thread::sleep(std::time::Duration::from_millis(500).min(std::time::Duration::from_secs_f64((timeout - started.elapsed().as_secs_f64()).max(0.01))));
    }
}

/// The outputs wired into an output's `after`.
pub(crate) fn after_of(g: &Graph, id: NodeId) -> Vec<NodeId> {
    wired(g, id, AFTER).into_iter().filter(|&n| g.node(n).is_some_and(|x| OUTPUTS.contains(&x.ty().name.as_str()))).collect()
}

/// How far down the waiting each output is: 0 for one that waits for nothing among `outputs`, else one more than the
/// furthest of the ones it is after. An output after itself, straight or round a ring, is an error that names it.
/// With `strict`, so is one after an output that is not among `outputs`; without, that one is taken as done.
fn levels(g: &Graph, outputs: &[NodeId], strict: Option<&str>) -> CmdResult<Vec<usize>> {
    // 0: not looked at, 1: being worked out, 2: known.
    fn level(g: &Graph, outputs: &[NodeId], strict: Option<&str>, i: usize, state: &mut [u8], known: &mut [usize]) -> CmdResult<usize> {
        if state[i] == 2 {
            return Ok(known[i]);
        }
        if state[i] == 1 {
            fail!("{}: it waits for itself: the outputs wired into after come back round to it", g.path(outputs[i]));
        }
        state[i] = 1;
        let mut found = 0;
        for dep in after_of(g, outputs[i]) {
            match outputs.iter().position(|&o| o == dep) {
                Some(j) => found = found.max(level(g, outputs, strict, j, state, known)? + 1),
                None => {
                    if let Some(job) = strict {
                        fail!("{job}: {} starts after {}, which is not wired into {job}'s outputs", g.path(outputs[i]), g.path(dep));
                    }
                }
            }
        }
        state[i] = 2;
        known[i] = found;
        Ok(found)
    }
    let mut state = vec![0u8; outputs.len()];
    let mut known = vec![0usize; outputs.len()];
    for i in 0..outputs.len() {
        level(g, outputs, strict, i, &mut state, &mut known)?;
    }
    Ok(known)
}

/// Runs one output node over frames (its own when None). Returns the files written.
pub(crate) fn run_output(s: &mut Session, id: NodeId, frames: Option<(f64, f64, f64)>) -> CmdResult<Vec<Value>> {
    let ty = s.graph.node(id).map(|n| n.ty().name.clone()).unwrap_or_default();
    let name = s.graph.path(id);
    if ty == SCRIPT_OUT {
        // The application's commands never get here with a script: script_out::intercept takes them first.
        fail!("{name}: a script output runs where the interpreters are, in the application or aztek --batch");
    }
    if ty == WAIT_OUT {
        wait_for_files(s, id, &name)?;
        return Ok(Vec::new());
    }
    if ty == COPY_OUT {
        return crate::copy_out::run(s, id);
    }
    if ty == USD_OUT {
        return crate::usd_out::run(s, id, frames);
    }
    if ty == PLAYBLAST_OUT {
        return crate::playblast_out::run(s, id, frames);
    }
    let (a, b, by) = frames.unwrap_or_else(|| frame_range(s, id));
    if ty == RENDER_OUT {
        let camera = string(&s.graph, id, "camera");
        // A share of a range of several frames is numbered even when the share is one frame, so the tasks of a job
        // never write the same file.
        let whole = frames_of(frame_range(s, id)).len();
        let request = aztek_scene::harold::Request { camera: (!camera.is_empty()).then_some(camera), numbered: whole > 1, ..Default::default() };
        if let Some(settings) = crate::stage_render_out::named(&s.graph, id) {
            let named = int(&s.graph, id, "sceneInMetadata") != 0;
            let copy = if named { run_copy_of(s) } else { None };
            if named && copy.is_none() {
                log::warn!("{name}: sceneInMetadata is on, but this is not a job's run: there is no copy of the scene to name, and none is named in the images");
            }
            let attrs = copy.map(|(path, sha256)| vec![(SCENE_ATTRIBUTE.to_string(), path), (HASH_ATTRIBUTE.to_string(), sha256)]).unwrap_or_default();
            let before = std::mem::replace(&mut s.extras.harold.exr_attributes, attrs);
            let result = crate::stage_render_out::run(s, id, &settings, (a, b, by), whole > 1);
            s.extras.harold.exr_attributes = before;
            return result;
        }
        let share = frames_of((a, b, by));
        // A task of a run names the run's copy of the scene in each EXR, when the node asks for it. Run here, from
        // the session, there is no copy to name.
        let mut named = Vec::new();
        if int(&s.graph, id, "sceneInMetadata") != 0 {
            match run_copy_of(s) {
                Some((path, sha256)) => named = vec![(SCENE_ATTRIBUTE.to_string(), path), (HASH_ATTRIBUTE.to_string(), sha256)],
                None => log::warn!("{name}: sceneInMetadata is on, but this is not a job's run: there is no copy of the scene to name, and none is named in the images"),
            }
        }
        let before = std::mem::replace(&mut s.extras.harold.exr_attributes, named);
        let layers = string(&s.graph, id, "renderLayers");
        let result = aztek_scene::harold::commands::batch_layers(&s.graph, Some(&layers)).and_then(|l| aztek_scene::harold::commands::render_layers(s, &request, &share, &l));
        let named = std::mem::replace(&mut s.extras.harold.exr_attributes, before);
        let files: Vec<Value> = result.map_err(|e| CommandError::new(format!("{name}: {e}")))?.into_iter().map(Value::from).collect();
        if !named.is_empty() {
            if let Some(other) = files.iter().filter_map(Value::as_str).find(|f| !f.to_ascii_lowercase().ends_with(".exr")) {
                log::warn!("{name}: sceneInMetadata is on, but {other} is not an EXR and names no scene");
            }
        }
        return Ok(files);
    }
    // A cache: the objects wired in, else the ones named, else every object.
    let mut objects: Vec<String> = wired(&s.graph, id, "objects").into_iter().map(|n| s.graph.full_path(n)).collect();
    if objects.is_empty() {
        for n in string(&s.graph, id, "objectNames").split_whitespace() {
            let Some(found) = s.graph.find(n).map_err(|e| CommandError::new(e.to_string()))? else { fail!("{name}: No object matches name: {n}") };
            objects.push(s.graph.full_path(found));
        }
    }
    if objects.is_empty() {
        objects = s.graph.roots().iter().copied().filter(|&r| s.graph.node(r).is_some_and(|n| n.ty().dag && !aztek_scene::defaults::is_default_node(n.name()))).map(|r| s.graph.full_path(r)).collect();
    }
    if objects.is_empty() {
        fail!("{name}: there is nothing to cache");
    }
    let usd = int(&s.graph, id, "format") == 1;
    let mut file = cache_file(s, id).to_string_lossy().into_owned();
    // A share of the frames goes to its own file, so tasks never write the same one.
    if frames.is_some() && frames != Some(frame_range(s, id)) {
        let p = Path::new(&file);
        let stem = p.file_stem().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default();
        let ext = p.extension().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default();
        file = p.with_file_name(format!("{stem}.{}-{}.{ext}", number_text(a), number_text(b))).to_string_lossy().into_owned();
    }
    if let Some(dir) = Path::new(&file).parent() {
        std::fs::create_dir_all(dir).map_err(|e| CommandError::new(format!("{name}: {}: {e}", dir.display())))?;
    }
    if usd {
        let was: Vec<NodeId> = s.graph.selection().to_vec();
        s.run("select", json!({"args": objects, "replace": true}))?;
        let r = s.run("mayaUSDExport", json!({"file": file, "selection": true, "frameRange": [a, b], "frameStride": by}));
        let names: Vec<String> = was.iter().map(|&n| s.graph.full_path(n)).collect();
        if names.is_empty() {
            let _ = s.run("select", json!({"clear": true}));
        } else {
            let _ = s.run("select", json!({"args": names, "replace": true}));
        }
        r?;
    } else {
        let roots: String = objects.iter().map(|o| format!(" -root {o}")).collect();
        let job = format!("-frameRange {} {} -step {}{roots} -file {file}", number_text(a), number_text(b), number_text(by));
        s.run("AbcExport", json!({"jobArg": [job]}))?;
    }
    Ok(vec![json!(file)])
}

/// What outputRun is asked to run, in order: each output node, and the frames given in place of its own.
pub(crate) fn output_work(s: &mut Session, a: &aztek_ops::Args) -> CmdResult<Vec<(NodeId, Option<Frames>)>> {
    let mut names: Vec<String> = a.positional.iter().filter_map(Value::as_str).map(str::to_string).collect();
    if names.is_empty() {
        names = s.graph.selection().iter().map(|&n| s.graph.path(n)).collect();
    }
    if names.is_empty() {
        fail!("outputRun: name the output nodes to run, or select them");
    }
    let frames = match a.get("frames").and_then(Value::as_str) {
        Some(t) => {
            let n: Vec<f64> = t.split_whitespace().filter_map(|x| x.parse().ok()).collect();
            match n.as_slice() {
                [one] => Some((*one, *one, 1.0)),
                [x, y] => Some((*x, y.max(*x), 1.0)),
                [x, y, by] if *by > 0.0 => Some((*x, y.max(*x), *by)),
                _ => fail!("outputRun: -frames takes \"first last\", \"first last step\" or one frame"),
            }
        }
        None => None,
    };
    let mut ids = Vec::new();
    for n in names {
        ids.push(find(&s.graph, &n, OUTPUTS, "an output node")?);
    }
    // In the order asked, but never before one of the others that it is after. One it is after that was not asked
    // for is not run: it is taken as done.
    let level = levels(&s.graph, &ids, None)?;
    let mut order: Vec<usize> = (0..ids.len()).collect();
    order.sort_by_key(|&i| level[i]);
    Ok(order.into_iter().map(|i| (ids[i], frames)).collect())
}

fn output_run(s: &mut Session, a: &aztek_ops::Args) -> CmdResult {
    if a.bool("running") {
        return Ok(json!(crate::render_bg::names(&s.graph)));
    }
    if a.bool("cancel") {
        let names: Vec<String> = a.positional.iter().filter_map(Value::as_str).map(str::to_string).collect();
        let names = if names.is_empty() { crate::render_bg::names(&s.graph) } else { names };
        if names.is_empty() {
            fail!("outputRun -cancel: nothing renders in the background");
        }
        for n in &names {
            let id = find(&s.graph, n, &[RENDER_OUT], "a render output")?;
            crate::render_bg::cancel(&s.graph, id)?;
        }
        return Ok(json!(names));
    }
    let images = match a.get("imagesFolder").and_then(Value::as_str).map(str::trim) {
        Some("") => fail!("outputRun: -imagesFolder names no folder"),
        Some(f) => Some(PathBuf::from(f)),
        None => None,
    };
    let work = output_work(s, a)?;
    for (id, _) in &work {
        if crate::render_bg::running(&s.graph, *id) {
            let again = if a.bool("background") { " already" } else { "" };
            fail!("{}: it is rendering in the background{again}; outputRun -cancel {} ends it", s.graph.path(*id), s.graph.path(*id));
        }
    }
    if a.bool("background") && !aztek_core::batch_mode() {
        let [(id, frames)] = work.as_slice() else {
            fail!("outputRun -background: one render output at a time ({} named)", work.len());
        };
        if s.graph.node(*id).is_none_or(|n| n.ty().name != RENDER_OUT) {
            fail!("outputRun -background: {} is not a render output (azRenderOut); run it without -background", s.graph.path(*id));
        }
        let range = frames.unwrap_or_else(|| frame_range(s, *id));
        return crate::render_bg::start(s, *id, range, images);
    }
    // A batch process is apart from the application already: in the background or not, it runs here.
    let folder = images.or_else(|| s.extras.harold.images_folder.clone());
    let before = std::mem::replace(&mut s.extras.harold.images_folder, folder);
    let result = output_run_work(s, work);
    s.extras.harold.images_folder = before;
    result
}

fn output_run_work(s: &mut Session, work: Vec<(NodeId, Option<Frames>)>) -> CmdResult {
    let mut files = Vec::new();
    let mut ran = Vec::new();
    for (id, frames) in work {
        let found = run_output(s, id, frames)?;
        crate::copy_out::note(s, id, frames, &found, !ran.contains(&id));
        ran.push(id);
        files.extend(found);
    }
    Ok(json!(files))
}

/// One piece of a job: an output node and the frames of it this task does.
#[derive(Clone, Debug, PartialEq)]
pub struct Task {
    pub output: String,
    pub first: f64,
    pub last: f64,
    pub by: f64,
}

/// A job's tasks and the order they keep.
pub struct Work {
    /// The tasks, in the order they are numbered: never one before a task it waits for.
    pub tasks: Vec<Task>,
    /// For each task, the tasks to be done before it starts: every task of every output its output is after.
    pub after: Vec<Vec<usize>>,
    /// The tasks as stages, first and last number of each: the outputs that wait for nothing, then the ones that
    /// wait only for those, and so on. A stage done, the next can start; a job with no waiting is one stage.
    pub stages: Vec<(usize, usize)>,
}

/// A job's tasks: each output's frames in chunks, the outputs in the order wired except that one that waits comes
/// after the ones it waits for.
pub fn work(s: &mut Session, job: NodeId) -> CmdResult<Work> {
    let chunk = int(&s.graph, job, "chunkSize").max(1) as usize;
    let outputs = wired(&s.graph, job, "outputs");
    let name = s.graph.path(job);
    if outputs.is_empty() {
        fail!("{name}: no output is wired into its outputs");
    }
    for &o in &outputs {
        if !s.graph.node(o).is_some_and(|n| OUTPUTS.contains(&n.ty().name.as_str())) {
            fail!("{name}: {} is not an output node", s.graph.path(o));
        }
    }
    let level = levels(&s.graph, &outputs, Some(&name))?;
    let mut order: Vec<usize> = (0..outputs.len()).collect();
    order.sort_by_key(|&i| level[i]);
    let mut out = Work { tasks: Vec::new(), after: Vec::new(), stages: Vec::new() };
    // The numbers of each output's tasks, by the output's place in `outputs`.
    let mut numbers: Vec<Vec<usize>> = vec![Vec::new(); outputs.len()];
    for &i in &order {
        let o = outputs[i];
        let mut waits: Vec<usize> = after_of(&s.graph, o).into_iter().filter_map(|d| outputs.iter().position(|&x| x == d)).flat_map(|j| numbers[j].clone()).collect();
        waits.sort_unstable();
        waits.dedup();
        let path = s.graph.path(o);
        let first_task = out.tasks.len();
        if s.graph.node(o).is_some_and(|n| n.ty().name == WAIT_OUT || n.ty().name == COPY_OUT) {
            // A wait-for or a copy has no frames: one task.
            out.tasks.push(Task { output: path, first: 0.0, last: 0.0, by: 1.0 });
        } else if s.graph.node(o).is_some_and(|n| n.ty().name == USD_OUT) {
            // A USD export writes one file: one task, over its range or at the current time.
            let (a, b, by) = crate::usd_out::task_frames(s, o);
            out.tasks.push(Task { output: path, first: a, last: b, by });
        } else {
            let range = frame_range(s, o);
            // A script that runs once is one task, whatever its range and the job's chunk; so is a playblast, whose
            // drawing process starts once and whose movie is one file.
            if crate::script_out::is_one_task(&s.graph, o) || s.graph.node(o).is_some_and(|n| n.ty().name == PLAYBLAST_OUT) {
                out.tasks.push(Task { output: path, first: range.0, last: range.1, by: range.2 });
            } else {
                for part in frames_of(range).chunks(chunk) {
                    out.tasks.push(Task { output: path.clone(), first: part[0], last: *part.last().unwrap(), by: range.2 });
                }
            }
        }
        numbers[i].extend(first_task..out.tasks.len());
        for _ in first_task..out.tasks.len() {
            out.after.push(waits.clone());
        }
        let last_task = out.tasks.len() - 1;
        if level[i] + 1 == out.stages.len() {
            out.stages[level[i]].1 = last_task;
        } else {
            out.stages.push((first_task, last_task));
        }
    }
    Ok(out)
}

/// A job's tasks, in order.
pub fn tasks(s: &mut Session, job: NodeId) -> CmdResult<Vec<Task>> {
    Ok(work(s, job)?.tasks)
}

fn dispatcher_of(g: &Graph, job: NodeId) -> Option<NodeId> {
    wired(g, job, "dispatcher").into_iter().find(|&d| g.node(d).is_some_and(|n| n.ty().name == DISPATCHER))
}

fn quoted(s: &str) -> String {
    if !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_./=:,@+".contains(c)) {
        return s.to_string();
    }
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// What a job hands out and how: read once, then every mode words it its own way.
pub struct Plan {
    pub job: String,
    pub mode: String,
    pub count: usize,
    pub program: String,
    pub scene: String,
    pub hosts: Vec<String>,
    pub max_tasks: usize,
    pub queue: String,
    pub image: String,
    /// Where this run's copy of the scene is written, here. None: the dispatcher names a scene of its own.
    pub copy: Option<PathBuf>,
    /// The project's folder here, and as the machines that run tasks see it.
    pub project: String,
    pub remote_project: String,
    /// For each task, the tasks to be done before it starts, and the tasks as stages (`Work`).
    pub after: Vec<Vec<usize>>,
    pub stages: Vec<(usize, usize)>,
    /// The run's own name (its folder's, in lower case), which a Kubernetes Job's name carries so that every run is
    /// a Job of its own.
    pub run: String,
    /// kubernetes: what a task's container mounts, as source and path.
    pub mounts: Vec<(String, String)>,
}

pub(crate) fn slashed(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

/// A job's name as a file or queue name.
fn folder_name(job: &str) -> String {
    job.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect::<String>().trim_matches('-').to_string()
}

/// Days since 01/01/1970 as year, month, day.
fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(month <= 2), month as u32, (doy - (153 * mp + 2) / 5 + 1) as u32)
}

/// The time now, UTC: as a folder name that sorts by time, and as ISO 8601.
pub(crate) fn time_now() -> (String, String) {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let (y, m, d) = civil(secs.div_euclid(86_400));
    let t = secs.rem_euclid(86_400);
    let (h, mi, sec) = (t / 3600, t % 3600 / 60, t % 60);
    (format!("{y:04}{m:02}{d:02}-{h:02}{mi:02}{sec:02}"), format!("{y:04}-{m:02}-{d:02}T{h:02}:{mi:02}:{sec:02}Z"))
}

/// The folder of a job's runs: `compute/<job>/` in the project.
fn runs_dir(s: &mut Session, job: NodeId) -> PathBuf {
    let name = folder_name(&s.graph.path(job));
    project_dir(s, "compute").join(name)
}

/// A folder for a run that starts now, named by the time; a second run within the second gets a number after it.
fn new_run_dir(s: &mut Session, job: NodeId) -> PathBuf {
    let base = runs_dir(s, job);
    let stamp = time_now().0;
    let mut dir = base.join(&stamp);
    let mut n = 2;
    while dir.exists() {
        dir = base.join(format!("{stamp}-{n}"));
        n += 1;
    }
    dir
}

/// A job's runs so far, oldest first: the folders that hold a run.json.
fn runs_of(s: &mut Session, job: NodeId) -> Vec<String> {
    let mut found: Vec<String> = std::fs::read_dir(runs_dir(s, job)).map(|r| r.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.join(RUN_FILE).is_file()).map(|p| slashed(&p)).collect()).unwrap_or_default();
    found.sort();
    found
}

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

impl Plan {
    /// A path here as the machines that run tasks see it: under the project, the project's folder is swapped.
    pub fn far(&self, here: &str) -> String {
        let here = here.replace('\\', "/");
        let root = format!("{}/", self.project.trim_end_matches('/'));
        match here.strip_prefix(&root) {
            Some(rest) if !self.remote_project.is_empty() && root.len() > 1 => format!("{}/{rest}", self.remote_project.trim_end_matches('/')),
            _ => here,
        }
    }

    /// Writes the run's copy of the scene and its run.json into `dir`, and gives the record back. The scene's own
    /// file, name and unsaved state are not touched.
    pub fn write_run(&self, s: &mut Session, dir: &Path, tasks: &[Task]) -> CmdResult<Value> {
        std::fs::create_dir_all(dir).map_err(|e| CommandError::new(format!("{}: {e}", dir.display())))?;
        let source = s.scene_path.clone().unwrap_or_default().replace('\\', "/");
        let unsaved = s.is_modified();
        let mut record = json!({
            "job": self.job,
            "mode": self.mode,
            "started": time_now().1,
            "source": source,
            "unsavedChanges": unsaved,
            "project": self.project,
            "references": s.extras.references.entries.iter().filter(|e| e.loaded).map(|e| e.rfn.clone()).collect::<Vec<_>>(),
            "tasks": tasks.iter().map(|t| format!("{} {} {} {}", t.output, number_text(t.first), number_text(t.last), number_text(t.by))).collect::<Vec<_>>(),
        });
        // Only a job with waiting in it says so: for each task the tasks it waits for, and the stages.
        if self.stages.len() > 1 {
            record["after"] = json!(self.after);
            record["stages"] = json!(self.stages.iter().map(|&(a, b)| [a, b]).collect::<Vec<_>>());
        }
        match &self.copy {
            Some(copy) => {
                let path = slashed(copy);
                // Written as an export is: the scene keeps its name, its type and its unsaved state.
                aztek_scene::ma_file::write_file(s, &path, aztek_scene::ma_file::Format::Ma, None).map_err(CommandError::new)?;
                let bytes = std::fs::read(copy).map_err(|e| CommandError::new(format!("{path}: {e}")))?;
                record["scene"] = json!(path);
                record["sceneCopied"] = json!(true);
                record["sha256"] = json!(sha256_hex(&bytes));
                // What a task takes itself to be once it has opened the copy.
                record["runAs"] = json!({"scene": self.far(&source), "project": if self.remote_project.is_empty() { self.project.clone() } else { self.remote_project.clone() }});
            }
            None => {
                record["scene"] = json!(self.scene);
                record["sceneCopied"] = json!(false);
            }
        }
        write_record(dir, &record)?;
        Ok(record)
    }

    /// The command a machine runs for task `index` (a number, or a shell expression that gives one).
    pub fn task_command(&self, index: &str) -> String {
        let mel = format!("computeTask -index {index} {}", self.job);
        format!("{} --batch {} --command \"{mel}\"", quoted(&self.program), quoted(&self.scene))
    }

    fn name(&self) -> String {
        folder_name(&self.job)
    }

    /// The command lines that run the job, for the modes that are command lines: local, hosts, mpi.
    pub fn lines(&self) -> Vec<String> {
        match self.mode.as_str() {
            "hosts" => (0..self.count).map(|i| format!("ssh {} {}", quoted(&self.hosts[i % self.hosts.len()]), quoted(&self.task_command(&i.to_string())))).collect(),
            "mpi" => {
                let ranks = if self.max_tasks > 0 { self.max_tasks } else { self.hosts.len().max(1) }.min(self.count.max(1));
                // mpirun gives a host named alone one slot and refuses more ranks than slots, so with more ranks
                // than hosts each host is named with its share (`render01:2`), unless its slots are written already.
                let named = if ranks > self.hosts.len() && !self.hosts.is_empty() {
                    let each = ranks.div_ceil(self.hosts.len());
                    self.hosts.iter().map(|h| if h.contains(':') { h.clone() } else { format!("{h}:{each}") }).collect::<Vec<_>>()
                } else {
                    self.hosts.clone()
                };
                let hosts = if named.is_empty() { String::new() } else { format!(" --host {}", quoted(&named.join(","))) };
                let line = |mel: String| format!("mpirun -np {ranks}{hosts} {} --batch {} --command \"{mel}\"", quoted(&self.program), quoted(&self.scene));
                if self.stages.len() > 1 {
                    // The ranks of one mpirun cannot wait for each other: a stage each, one after the other.
                    return (0..self.stages.len()).map(|k| line(format!("computeTask -rank -stage {k} {}", self.job))).collect();
                }
                vec![line(format!("computeTask -rank {}", self.job))]
            }
            _ => (0..self.count).map(|i| self.task_command(&i.to_string())).collect(),
        }
    }

    /// For each of `lines`, the lines to have ended well before it starts: a task's own for local and hosts, the
    /// stage before for mpi's.
    pub fn lines_after(&self) -> Vec<Vec<usize>> {
        match self.mode.as_str() {
            "local" | "hosts" => self.after.clone(),
            "mpi" if self.stages.len() > 1 => (0..self.stages.len()).map(|k| if k == 0 { Vec::new() } else { vec![k - 1] }).collect(),
            _ => vec![Vec::new()],
        }
    }

    /// A Kubernetes Job's name: the job's, then the run's, so that a second run is a Job of its own (a Job's spec
    /// cannot be changed once it is made). Cut to 52 characters, since a task's pod is named after it with its index.
    fn k8s_name(&self, stage: Option<usize>) -> String {
        let mut name = self.name();
        if !self.run.is_empty() {
            name = format!("{name}-{}", self.run);
        }
        if let Some(k) = stage {
            name = format!("{name}-{k}");
        }
        if name.len() > 52 {
            let tail = name.split_off(name.len() - 30);
            name.truncate(21);
            name = format!("{}-{}", name.trim_end_matches('-'), tail.trim_start_matches('-'));
        }
        if name.starts_with(|c: char| !c.is_ascii_alphabetic()) {
            name = format!("j{name}");
        }
        name
    }

    /// An indexed Job of `size` tasks counted from `first`, named `job_name`. With the run's folder in reach (no
    /// scene of the dispatcher's own), each task also writes its log there, as `<job>-<task>.log`.
    fn k8s_job(&self, job_name: &str, size: usize, first: usize) -> String {
        let parallel = if self.max_tasks > 0 { self.max_tasks.min(size) } else { size };
        let namespace = if self.queue.is_empty() { String::new() } else { format!("  namespace: {}\n", self.queue) };
        let index = Self::numbered_from("JOB_COMPLETION_INDEX", first);
        let index = if first == 0 { format!("${index}") } else { index };
        let mut command = self.task_command("$i");
        if let Some(dir) = self.copy.as_ref().and_then(|c| c.parent()) {
            let log = format!("{}/{}-$i.log", self.far(&slashed(dir)), self.name());
            command = format!("{command} > {log} 2>&1; code=$?; cat {log}; exit $code", log = format!("\"{log}\""));
        }
        let command = serde_json::to_string(&format!("i={index}; {command}")).unwrap_or_default();
        let (mut mounts, mut volumes) = (String::new(), String::new());
        for (k, (source, path)) in self.mounts.iter().enumerate() {
            let q = |t: &str| serde_json::to_string(t).unwrap_or_default();
            mounts.push_str(&format!("            - name: m{k}\n              mountPath: {}\n", q(path)));
            if source.starts_with('/') {
                volumes.push_str(&format!("        - name: m{k}\n          hostPath:\n            path: {}\n", q(source)));
            } else {
                volumes.push_str(&format!("        - name: m{k}\n          persistentVolumeClaim:\n            claimName: {}\n", q(source)));
            }
        }
        if !mounts.is_empty() {
            mounts = format!("          volumeMounts:\n{mounts}");
            volumes = format!("      volumes:\n{volumes}");
        }
        format!(
            "apiVersion: batch/v1\nkind: Job\nmetadata:\n  name: {job_name}\n{namespace}  labels:\n    aztek-job: {}\nspec:\n  completions: {size}\n  parallelism: {parallel}\n  completionMode: Indexed\n  backoffLimit: 0\n  template:\n    spec:\n      restartPolicy: Never\n      containers:\n        - name: aztek\n          image: {}\n          command: [\"/bin/sh\", \"-c\", {command}]\n{mounts}{volumes}",
            self.name(),
            serde_json::to_string(&self.image).unwrap_or_default()
        )
    }

    /// A task's number for a queue that counts a stage's tasks from 0 in `variable`.
    fn numbered_from(variable: &str, first: usize) -> String {
        if first == 0 {
            variable.to_string()
        } else {
            format!("$(({variable} + {first}))")
        }
    }

    /// The submission of a job whose outputs wait for each other, for the queues and clouds that take a stage at a
    /// time: the files of each stage, and a shell script that submits them so that each starts when the one before
    /// it has ended well. Azure Batch is not here: its tasks name the tasks they wait for.
    fn staged_submission(&self) -> (Vec<(String, String)>, String) {
        let name = self.name();
        let mut files: Vec<(String, String)> = Vec::new();
        let mut script = format!("#!/bin/sh\n# {}: {} stages, each submitted to start when the one before it has ended well.\nset -e\n", self.job, self.stages.len());
        let location = if self.queue.is_empty() { "us-central1".to_string() } else { self.queue.clone() };
        let namespace = if self.queue.is_empty() { String::new() } else { format!(" -n {}", quoted(&self.queue)) };
        match self.mode.as_str() {
            "gcpBatch" => script.push_str(&format!(
                "# Batch has no order between jobs: the state of each is asked for until it has ended.\nended() {{\n  while :; do\n    state=$(gcloud batch jobs describe \"$1\" --location {loc} --format='value(status.state)')\n    case \"$state\" in\n      SUCCEEDED) return 0 ;;\n      FAILED|CANCELLED|CANCELLATION_IN_PROGRESS|DELETION_IN_PROGRESS) echo \"$1: $state\" >&2; return 1 ;;\n    esac\n    sleep 15\n  done\n}}\n",
                loc = quoted(&location)
            )),
            "kubernetes" => script.push_str(&format!(
                "# A Job waits for no other Job: each is watched until it is complete or has failed.\nended() {{\n  misses=0\n  until kubectl wait{namespace} --for=condition=complete --timeout=0 \"job/$1\" >/dev/null 2>&1; do\n    if kubectl wait{namespace} --for=condition=failed --timeout=0 \"job/$1\" >/dev/null 2>&1; then echo \"$1: a task failed, so the stages after it were not submitted\" >&2; return 1; fi\n    # A cluster that stops answering, or a Job deleted from outside, would leave this waiting for ever.\n    if kubectl get{namespace} --request-timeout=20s job \"$1\" >/dev/null 2>&1; then misses=0; else misses=$((misses + 1)); fi\n    if [ \"$misses\" -ge 3 ]; then echo \"$1: the cluster stopped answering, or the Job was deleted, so the stages after it were not submitted\" >&2; return 1; fi\n    # A container that cannot start (an image not there, a claim not bound) is waited for by Kubernetes for ever.\n    stuck=$(kubectl get pods{namespace} -l \"job-name=$1\" -o jsonpath='{{range .items[*]}}{{range .status.containerStatuses[*]}}{{.state.waiting.reason}}: {{.state.waiting.message}}{{\"\\n\"}}{{end}}{{end}}' 2>/dev/null | grep -E '^(ErrImagePull|ImagePullBackOff|ErrImageNeverPull|InvalidImageName|CreateContainerConfigError|CreateContainerError)' | head -n 1)\n    if [ -n \"$stuck\" ]; then\n      kubectl delete{namespace} job \"$1\" --wait=false >/dev/null 2>&1\n      echo \"$1: a task's container cannot start ($stuck), so the Job was deleted and the stages after it were not submitted\" >&2; return 1\n    fi\n    sleep 5\n  done\n}}\n"
            )),
            // A stage refused leaves none of the stages before it queued: they are cancelled again.
            "slurm" => script.push_str("ids=\ntrap '[ $? -eq 0 ] || [ -z \"$ids\" ] || scancel $ids' EXIT\n"),
            _ => {}
        }
        let stages = self.stages.len();
        for (k, &(first, last)) in self.stages.iter().enumerate() {
            let stage = format!("{name}-{k}");
            let size = last - first + 1;
            match self.mode.as_str() {
                "slurm" => {
                    let partition = if self.queue.is_empty() { String::new() } else { format!("#SBATCH --partition={}\n", self.queue) };
                    let limit = if self.max_tasks > 0 { format!("%{}", self.max_tasks) } else { String::new() };
                    let text = format!("#!/bin/sh\n#SBATCH --job-name={stage}\n#SBATCH --array={first}-{last}{limit}\n{partition}#SBATCH --output={name}-%a.log\n{}\n", self.task_command("$SLURM_ARRAY_TASK_ID"));
                    files.push((format!("{stage}.sbatch"), text));
                    // --parsable prints the job's id, and after a ; the cluster's name when there is one.
                    let waits = if k == 0 { String::new() } else { " --dependency=afterok:$id --kill-on-invalid-dep=yes".to_string() };
                    script.push_str(&format!("id=$(sbatch --parsable{waits} {stage}.sbatch)\nid=${{id%%;*}}\nids=\"$ids $id\"\necho \"{stage}: submitted as $id\"\n"));
                }
                "deadline" => {
                    let pool = if self.queue.is_empty() { String::new() } else { format!(" -pool {}", quoted(&self.queue)) };
                    let arguments = format!("--batch {} --command \"computeTask -index <STARTFRAME> {}\"", self.scene, self.job);
                    let waits = if k == 0 { String::new() } else { " -prop JobDependencies=$id".to_string() };
                    script.push_str(&format!(
                        "id=$(deadlinecommand -SubmitCommandLineJob -executable {} -arguments {} -frames {first}-{last} -chunksize 1 -name {stage}{pool}{waits} | sed -n 's/^JobID=//p')\n[ -n \"$id\" ] || {{ echo \"{stage}: no job id came back\" >&2; exit 1; }}\n",
                        quoted(&self.program),
                        quoted(&arguments)
                    ));
                }
                "awsBatch" => {
                    let index = Self::numbered_from("${AWS_BATCH_JOB_ARRAY_INDEX:-0}", first);
                    let mut job = json!({"jobName": stage, "jobQueue": self.queue, "jobDefinition": self.image, "containerOverrides": {"command": ["sh", "-c", self.task_command(&index)]}});
                    if size > 1 {
                        job["arrayProperties"] = json!({"size": size});
                    }
                    files.push((format!("{stage}.aws.json"), format!("{}\n", serde_json::to_string_pretty(&job).unwrap_or_default())));
                    let waits = if k == 0 { String::new() } else { " --depends-on jobId=$id".to_string() };
                    script.push_str(&format!("id=$(aws batch submit-job --cli-input-json file://{stage}.aws.json{waits} --query jobId --output text)\n"));
                }
                "gcpBatch" => {
                    let index = Self::numbered_from("BATCH_TASK_INDEX", first);
                    let index = if first == 0 { format!("${index}") } else { index };
                    let mut runnable = json!({"script": {"text": self.task_command(&index)}});
                    if !self.image.is_empty() {
                        runnable = json!({"container": {"imageUri": self.image, "entrypoint": "/bin/sh", "commands": ["-c", self.task_command(&index)]}});
                    }
                    let mut group = json!({"taskCount": size, "taskSpec": {"runnables": [runnable]}});
                    if self.max_tasks > 0 {
                        group["parallelism"] = json!(self.max_tasks);
                    }
                    let job = json!({"taskGroups": [group], "logsPolicy": {"destination": "CLOUD_LOGGING"}});
                    files.push((format!("{stage}.gcp.json"), format!("{}\n", serde_json::to_string_pretty(&job).unwrap_or_default())));
                    script.push_str(&format!("gcloud batch jobs submit {stage} --location {} --config {stage}.gcp.json\n", quoted(&location)));
                    if k + 1 < stages {
                        script.push_str(&format!("ended {stage}\n"));
                    }
                }
                "kubernetes" => {
                    let job_name = self.k8s_name(Some(k));
                    files.push((format!("{stage}.k8s.yaml"), self.k8s_job(&job_name, size, first)));
                    script.push_str(&format!("kubectl create -f {stage}.k8s.yaml >/dev/null\necho \"{stage}: submitted as {job_name}\"\n"));
                    if k + 1 < stages {
                        script.push_str(&format!("ended {job_name}\n"));
                    }
                }
                _ => {}
            }
        }
        files.push((format!("{name}.submit.sh"), script));
        (files, format!("sh {name}.submit.sh"))
    }

    /// The files a queue or cloud mode submits: name and text, then the command that submits them.
    pub fn submission(&self) -> (Vec<(String, String)>, String) {
        let n = self.count;
        let name = self.name();
        let last = n.saturating_sub(1);
        if self.stages.len() > 1 && matches!(self.mode.as_str(), "slurm" | "deadline" | "awsBatch" | "gcpBatch" | "kubernetes") {
            return self.staged_submission();
        }
        match self.mode.as_str() {
            "slurm" => {
                let partition = if self.queue.is_empty() { String::new() } else { format!("#SBATCH --partition={}\n", self.queue) };
                let limit = if self.max_tasks > 0 { format!("%{}", self.max_tasks) } else { String::new() };
                let text = format!("#!/bin/sh\n#SBATCH --job-name={name}\n#SBATCH --array=0-{last}{limit}\n{partition}#SBATCH --output={name}-%a.log\n{}\n", self.task_command("$SLURM_ARRAY_TASK_ID"));
                (vec![(format!("{name}.sbatch"), text)], format!("sbatch {name}.sbatch"))
            }
            "deadline" => {
                let pool = if self.queue.is_empty() { String::new() } else { format!(" -pool {}", quoted(&self.queue)) };
                let arguments = format!("--batch {} --command \"computeTask -index <STARTFRAME> {}\"", self.scene, self.job);
                (Vec::new(), format!("deadlinecommand -SubmitCommandLineJob -executable {} -arguments {} -frames 0-{last} -chunksize 1 -name {name}{pool}", quoted(&self.program), quoted(&arguments)))
            }
            "awsBatch" => {
                let overrides = json!({"command": ["sh", "-c", self.task_command("${AWS_BATCH_JOB_ARRAY_INDEX:-0}")]});
                let mut job = json!({"jobName": name, "jobQueue": self.queue, "jobDefinition": self.image, "containerOverrides": overrides});
                // An array job needs two tasks or more: one task is a plain job.
                if n > 1 {
                    job["arrayProperties"] = json!({"size": n});
                }
                (vec![(format!("{name}.aws.json"), format!("{}\n", serde_json::to_string_pretty(&job).unwrap_or_default()))], format!("aws batch submit-job --cli-input-json file://{name}.aws.json"))
            }
            "azureBatch" => {
                // A task names the tasks it waits for; the Batch job has to have been made with usesTaskDependencies.
                let tasks: Vec<Value> = (0..n)
                    .map(|i| {
                        let mut task = json!({"id": format!("{name}-{i}"), "commandLine": format!("/bin/sh -c {}", quoted(&self.task_command(&i.to_string())))});
                        if let Some(waits) = self.after.get(i).filter(|w| !w.is_empty()) {
                            task["dependsOn"] = json!({"taskIds": waits.iter().map(|w| format!("{name}-{w}")).collect::<Vec<_>>()});
                        }
                        task
                    })
                    .collect();
                (vec![(format!("{name}.azure.json"), format!("{}\n", serde_json::to_string_pretty(&json!(tasks)).unwrap_or_default()))], format!("az batch task create --job-id {} --json-file {name}.azure.json", quoted(&self.image)))
            }
            "gcpBatch" => {
                let mut runnable = json!({"script": {"text": self.task_command("$BATCH_TASK_INDEX")}});
                if !self.image.is_empty() {
                    runnable = json!({"container": {"imageUri": self.image, "entrypoint": "/bin/sh", "commands": ["-c", self.task_command("$BATCH_TASK_INDEX")]}});
                }
                let mut group = json!({"taskCount": n, "taskSpec": {"runnables": [runnable]}});
                if self.max_tasks > 0 {
                    group["parallelism"] = json!(self.max_tasks);
                }
                let job = json!({"taskGroups": [group], "logsPolicy": {"destination": "CLOUD_LOGGING"}});
                let location = if self.queue.is_empty() { "us-central1".to_string() } else { self.queue.clone() };
                (vec![(format!("{name}.gcp.json"), format!("{}\n", serde_json::to_string_pretty(&job).unwrap_or_default()))], format!("gcloud batch jobs submit {name} --location {} --config {name}.gcp.json", quoted(&location)))
            }
            "kubernetes" => {
                let job_name = self.k8s_name(None);
                // create, not apply: a Job of that name already there is refused rather than left as it was.
                (vec![(format!("{name}.k8s.yaml"), self.k8s_job(&job_name, n, 0))], format!("kubectl create -f {name}.k8s.yaml && echo \"{name}: submitted as {job_name}\""))
            }
            _ => (Vec::new(), String::new()),
        }
    }
}

fn write_record(dir: &Path, record: &Value) -> CmdResult<()> {
    let path = dir.join(RUN_FILE);
    std::fs::write(&path, format!("{}\n", serde_json::to_string_pretty(record).unwrap_or_default())).map_err(|e| CommandError::new(format!("{}: {e}", path.display())))
}

/// The record of the run a scene file is the copy of: the run.json beside it, when it names this file.
fn run_of_copy(path: &str) -> Option<Value> {
    let p = Path::new(path);
    let record: Value = serde_json::from_str(&std::fs::read_to_string(p.parent()?.join(RUN_FILE)).ok()?).ok()?;
    let named = record["scene"].as_str().map(Path::new).and_then(Path::file_name)?;
    (record["sceneCopied"] == true && Some(named) == p.file_name()).then_some(record)
}

/// Opens a scene for a batch. A run's copy opens as the scene it was taken from: the project is the run's, and once
/// it is open the scene carries the first scene's name, so a render is named, and files are found and written, as if
/// the task ran where the run was started. A reference that was loaded when the run started and was not found from
/// the copy's folder (one written by name alone, beside the first scene) is loaded then, from the first scene's
/// folder; one that still can't be found fails the task. The copy is not written to. Any other file opens as it
/// always did.
pub(crate) fn open_scene(core: &mut crate::Core, path: &str) -> Result<(), String> {
    let held = |copy: Option<RunCopy>| *RUN_COPY.lock().unwrap_or_else(|e| e.into_inner()) = copy;
    held(None);
    let Some(record) = run_of_copy(path) else { return core.open(path) };
    // The hash is taken from the file as it is opened, so an image never names a scene other than the one rendered.
    let sha256 = sha256_hex(&std::fs::read(path).map_err(|e| format!("{path}: {e}"))?);
    if record["sha256"].as_str().is_some_and(|was| was != sha256) {
        log::warn!("{path}: this copy is not the file its run wrote (its SHA-256 was {}, and is {sha256})", record["sha256"].as_str().unwrap_or(""));
    }
    let text = |key: &str| record["runAs"][key].as_str().unwrap_or("").to_string();
    let (scene, project) = (text("scene"), text("project"));
    if !project.is_empty() {
        let _ = core.s.run("workspace", json!({"openWorkspace": project}));
    }
    core.open(path)?;
    core.s.scene_path = (!scene.is_empty()).then_some(scene);
    let folder = Path::new(path).parent().map(Path::to_path_buf).unwrap_or_default();
    held(Some(RunCopy { path: record["scene"].as_str().unwrap_or(path).replace('\\', "/"), folder, sha256, run_as: core.s.scene_path.clone() }));
    for wanted in record["references"].as_array().into_iter().flatten().filter_map(Value::as_str) {
        if core.s.extras.references.entries.iter().any(|e| e.rfn == wanted && !e.loaded) {
            core.s.run("file", json!({"loadReference": wanted})).map_err(|e| format!("{wanted}: {e}"))?;
        }
    }
    Ok(())
}

/// What a run of the job into `run_dir` hands out. Nothing is written.
pub fn plan(s: &mut Session, job: NodeId, run_dir: &Path) -> CmdResult<Plan> {
    let Work { tasks: all, after, stages } = work(s, job)?;
    let count = all.len();
    let d = dispatcher_of(&s.graph, job);
    let g = &s.graph;
    let mode = d.map(|d| MODES.get(int(g, d, "mode") as usize).copied().unwrap_or("local")).unwrap_or("local").to_string();
    let get = |attr: &str| d.map(|d| string(g, d, attr)).unwrap_or_default();
    let mut program = get("program");
    if program.is_empty() {
        program = std::env::var("AZTEK_BIN").ok().filter(|p| !p.is_empty()).or_else(|| std::env::current_exe().ok().map(|p| p.to_string_lossy().into_owned())).unwrap_or_else(|| "aztek".into());
    }
    if mode == "kubernetes" && get("program").is_empty() {
        // A container starts with none of this machine's environment: the bundle's AppRun sets up what the program
        // needs, where there is one beside it.
        let exe = Path::new(&program);
        if let Some(app_run) = exe.parent().and_then(Path::parent).and_then(Path::parent).map(|b| b.join("AppRun")).filter(|a| exe.ends_with("usr/bin/aztek") && a.is_file()) {
            program = slashed(&app_run);
        }
    }
    let scene = get("scene");
    let remote_project = get("remoteProject");
    let name = g.path(job);
    // No scene of the dispatcher's own: the run's copy, named as the scene is.
    let copy = scene.is_empty().then(|| {
        let stem = s.scene_path.as_deref().and_then(|p| Path::new(p).file_stem()).map(|x| x.to_string_lossy().into_owned()).filter(|x| !x.is_empty()).unwrap_or_else(|| "untitled".into());
        std::path::absolute(run_dir).unwrap_or_else(|_| run_dir.to_path_buf()).join(format!("{stem}.ma"))
    });
    let hosts: Vec<String> = get("hosts").split(',').map(|h| h.trim().to_string()).filter(|h| !h.is_empty()).collect();
    if mode == "hosts" && hosts.is_empty() {
        fail!("{name}: its dispatcher's hosts is empty");
    }
    let (queue, image) = (get("queue"), get("image"));
    for (wanted, value, what) in [("awsBatch", &queue, "queue (the job queue)"), ("awsBatch", &image, "image (the job definition)"), ("azureBatch", &image, "image (the Batch job's id)"), ("kubernetes", &image, "image")] {
        if mode == wanted && value.is_empty() {
            fail!("{name}: its dispatcher's {what} is empty");
        }
    }
    let max_tasks = d.map(|d| int(g, d, "maxTasks").max(0) as usize).unwrap_or(0);
    let mounts_text = get("mounts");
    let project = slashed(&project_dir(s, ""));
    let mut mounts = Vec::new();
    let program_dir = Path::new(&program).parent().map(slashed).unwrap_or_default();
    for entry in mounts_text.split(',').map(str::trim).filter(|m| !m.is_empty()) {
        // <program> and <project> stand for the program's folder and the project's, mounted where the far side
        // looks for them.
        let entry = match entry {
            "<program>" => program_dir.clone(),
            "<project>" if remote_project.is_empty() => project.trim_end_matches('/').to_string(),
            "<project>" => format!("{}:{}", project.trim_end_matches('/'), remote_project.trim_end_matches('/')),
            other => other.to_string(),
        };
        let entry = entry.as_str();
        let (source, path) = match entry.split_once(':') {
            Some((source, path)) => (source.trim().to_string(), path.trim().to_string()),
            None if entry.starts_with('/') => (entry.to_string(), entry.to_string()),
            None => fail!("{name}: its dispatcher's mounts: {entry} has no path to mount it at (claim:path)"),
        };
        if source.is_empty() || !path.starts_with('/') {
            fail!("{name}: its dispatcher's mounts: {entry} is not source:/path");
        }
        mounts.push((source, path));
    }
    let run = folder_name(&run_dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
    let mut p = Plan { job: name, mode, count, program, scene, hosts, max_tasks, queue, image, copy, project, remote_project, after, stages, run, mounts };
    if let Some(copy) = &p.copy {
        p.scene = p.far(&slashed(copy));
    }
    Ok(p)
}

fn job_arg(s: &Session, a: &aztek_ops::Args, command: &str) -> CmdResult<NodeId> {
    let name = match a.positional.first().and_then(Value::as_str) {
        Some(n) => n.to_string(),
        None => match s.graph.selection().first() {
            Some(&n) => s.graph.path(n),
            None => fail!("{command}: name a job, or select one"),
        },
    };
    find(&s.graph, &name, &[JOB], "a job")
}

fn compute_plan(s: &mut Session, a: &aztek_ops::Args) -> CmdResult {
    let job = job_arg(s, a, "computePlan")?;
    if a.bool("tasks") {
        return Ok(json!(tasks(s, job)?.into_iter().map(|t| format!("{} {} {} {}", t.output, number_text(t.first), number_text(t.last), number_text(t.by))).collect::<Vec<_>>()));
    }
    if a.bool("after") {
        return Ok(json!(work(s, job)?.after.into_iter().map(|w| w.iter().map(usize::to_string).collect::<Vec<_>>().join(" ")).collect::<Vec<_>>()));
    }
    if a.bool("runs") {
        return Ok(json!(runs_of(s, job)));
    }
    // With -write the folder given is the run's: the copy of the scene goes there and the lines name it. Without,
    // the lines name the copy a run started now would write.
    let write = a.get("write").and_then(Value::as_str).map(str::to_string);
    let dir = match &write {
        Some(d) => PathBuf::from(d),
        None => new_run_dir(s, job),
    };
    let p = plan(s, job, &dir)?;
    if write.is_some() {
        let all = tasks(s, job)?;
        p.write_run(s, &dir, &all)?;
    }
    if matches!(p.mode.as_str(), "local" | "hosts" | "mpi") {
        return Ok(json!(p.lines()));
    }
    let (files, submit) = p.submission();
    if let Some(dir) = write.as_deref() {
        let mut out = Vec::new();
        for (name, text) in &files {
            let path = Path::new(dir).join(name);
            std::fs::write(&path, text).map_err(|e| CommandError::new(format!("computePlan: {}: {e}", path.display())))?;
            out.push(path.to_string_lossy().into_owned());
        }
        out.push(submit);
        return Ok(json!(out));
    }
    let mut out: Vec<String> = files.into_iter().map(|(_, text)| text).collect();
    out.push(submit);
    Ok(json!(out))
}

/// What computeTask is asked to run, in order: the output node and the frames of each task that is this call's.
pub(crate) fn task_work(s: &mut Session, a: &aztek_ops::Args) -> CmdResult<Vec<(NodeId, Option<Frames>)>> {
    let job = job_arg(s, a, "computeTask")?;
    let Work { tasks: all, stages, .. } = work(s, job)?;
    // With -stage, a rank's share is of that stage's tasks only.
    let within = match a.get("stage").and_then(Value::as_i64) {
        Some(k) => match usize::try_from(k).ok().and_then(|k| stages.get(k)) {
            Some(&(first, last)) => first..=last,
            None => fail!("computeTask: {} has stages 0 to {}", s.graph.path(job), stages.len().saturating_sub(1)),
        },
        None => 0..=all.len().saturating_sub(1),
    };
    let mine: Vec<usize> = if a.bool("rank") {
        // Under mpirun every rank is this same command: each takes the tasks whose number falls to it.
        let env = |names: &[&str]| names.iter().find_map(|n| std::env::var(n).ok()).and_then(|v| v.parse::<usize>().ok());
        let rank = env(&["OMPI_COMM_WORLD_RANK", "PMIX_RANK", "PMI_RANK"]).unwrap_or(0);
        let size = env(&["OMPI_COMM_WORLD_SIZE", "PMI_SIZE"]).unwrap_or(1).max(1);
        // Counted from the stage's first task, so a stage smaller than the ranks still starts on rank 0, 1, ...
        // and two tasks of one stage never fall to one rank while another has none.
        let first = *within.start();
        within.filter(|i| (i - first) % size == rank).collect()
    } else {
        let Some(i) = a.get("index").and_then(Value::as_i64) else { fail!("computeTask: give -index or -rank") };
        if i < 0 || i as usize >= all.len() {
            fail!("computeTask: {} has tasks 0 to {}", s.graph.path(job), all.len().saturating_sub(1));
        }
        vec![i as usize]
    };
    let mut work = Vec::new();
    for i in mine {
        let t = &all[i];
        work.push((find(&s.graph, &t.output, OUTPUTS, "an output node")?, Some((t.first, t.last, t.by))));
    }
    Ok(work)
}

/// One task, or a rank's share of them, on whatever machine was handed it.
fn compute_task(s: &mut Session, a: &aztek_ops::Args) -> CmdResult {
    let mut files = Vec::new();
    let mut ran = Vec::new();
    for (id, frames) in task_work(s, a)? {
        let found = run_output(s, id, frames)?;
        crate::copy_out::note(s, id, frames, &found, !ran.contains(&id));
        ran.push(id);
        files.extend(found);
    }
    Ok(json!(files))
}

/// The scene an image was rendered from: what a render with sceneInMetadata wrote into the EXR's header, and how the
/// copy it names stands now.
fn image_scene(_s: &mut Session, a: &aztek_ops::Args) -> CmdResult {
    let Some(file) = a.positional.first().and_then(Value::as_str) else { fail!("imageScene: name an EXR file") };
    let found = aztek_render::output::exr_attributes(Path::new(file)).map_err(|e| CommandError::new(format!("imageScene: {e}")))?;
    let get = |name: &str| found.iter().find(|(n, _)| n == name).map(|(_, v)| v.clone());
    let Some(scene) = get(SCENE_ATTRIBUTE) else { return Ok(json!(Vec::<String>::new())) };
    let sha256 = get(HASH_ATTRIBUTE).unwrap_or_default();
    let state = match std::fs::read(&scene) {
        Ok(bytes) if sha256_hex(&bytes) == sha256 => "same",
        Ok(_) => "changed",
        Err(_) => "missing",
    };
    Ok(json!([scene, sha256, state]))
}

/// Runs command lines through the shell, `at_once` at a time, each only once the lines in its `after` have ended
/// with 0. Gives each one's exit code, in order; None for a line never started because one it waits for failed or
/// was not started itself.
fn run_pool(lines: &[String], after: &[Vec<usize>], at_once: usize, log_dir: &Path) -> Vec<Option<i32>> {
    #[derive(Clone, Copy, PartialEq)]
    enum State {
        Waiting,
        Running,
        Ended(i32),
        NotStarted,
    }
    let states = std::sync::Mutex::new(vec![State::Waiting; lines.len()]);
    let changed = std::sync::Condvar::new();
    let waits = |i: usize| after.get(i).map(Vec::as_slice).unwrap_or(&[]);
    std::thread::scope(|scope| {
        for _ in 0..at_once.clamp(1, lines.len().max(1)) {
            scope.spawn(|| loop {
                // The next line that can start; lines that can never start are marked on the way.
                let i = {
                    let mut st = states.lock().unwrap();
                    loop {
                        for i in 0..st.len() {
                            if st[i] == State::Waiting && waits(i).iter().any(|&w| matches!(st.get(w), Some(State::NotStarted)) || matches!(st.get(w), Some(State::Ended(c)) if *c != 0)) {
                                st[i] = State::NotStarted;
                                changed.notify_all();
                            }
                        }
                        let ready = (0..st.len()).find(|&i| st[i] == State::Waiting && waits(i).iter().all(|&w| matches!(st.get(w), Some(State::Ended(0)) | None)));
                        if let Some(i) = ready {
                            st[i] = State::Running;
                            break Some(i);
                        }
                        // Nothing can start: over when nothing is running either, since only an end changes that.
                        if !st.iter().any(|s| *s == State::Running) {
                            break None;
                        }
                        st = changed.wait(st).unwrap();
                    }
                };
                let Some(i) = i else {
                    changed.notify_all();
                    break;
                };
                let log = std::fs::File::create(log_dir.join(format!("task-{i}.log")));
                let mut c = if cfg!(windows) { std::process::Command::new("cmd") } else { std::process::Command::new("sh") };
                c.arg(if cfg!(windows) { "/C" } else { "-c" }).arg(&lines[i]).stdin(std::process::Stdio::null());
                if let Ok(f) = log {
                    if let Ok(g) = f.try_clone() {
                        c.stdout(f).stderr(g);
                    }
                }
                let code = c.status().ok().and_then(|st| st.code()).unwrap_or(-1);
                states.lock().unwrap()[i] = State::Ended(code);
                changed.notify_all();
            });
        }
    });
    states
        .into_inner()
        .unwrap()
        .into_iter()
        .map(|s| match s {
            State::Ended(code) => Some(code),
            _ => None,
        })
        .collect()
}

/// The job ids in what a Slurm submission printed: `sbatch`'s own "Submitted batch job N", or a staged
/// submission's "name: submitted as N" a stage.
fn slurm_ids(said: &str) -> Vec<String> {
    said.lines()
        .filter_map(|l| l.trim().strip_prefix("Submitted batch job ").or_else(|| l.split_once(": submitted as ").map(|(_, id)| id)))
        .map(|id| id.split(|c: char| c == ';' || c.is_whitespace()).next().unwrap_or("").to_string())
        .filter(|id| !id.is_empty())
        .collect()
}

fn compute_run(s: &mut Session, a: &aztek_ops::Args) -> CmdResult {
    let job = job_arg(s, a, "computeRun")?;
    let logs = new_run_dir(s, job);
    let p = plan(s, job, &logs)?;
    let all = tasks(s, job)?;
    // The far side opens the run's own copy of the scene as it is now: nothing has to be saved, and nothing is.
    let mut record = p.write_run(s, &logs, &all)?;
    let (lines, at_once) = match p.mode.as_str() {
        "local" => {
            let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
            (p.lines(), if p.max_tasks > 0 { p.max_tasks } else { cores })
        }
        "hosts" => (p.lines(), if p.max_tasks > 0 { p.max_tasks } else { p.hosts.len() }),
        "mpi" => (p.lines(), 1),
        _ => {
            let (files, submit) = p.submission();
            for (name, text) in &files {
                std::fs::write(logs.join(name), text).map_err(|e| CommandError::new(format!("computeRun: {name}: {e}")))?;
            }
            (vec![format!("cd {} && {submit}", quoted(&logs.to_string_lossy()))], 1)
        }
    };
    let codes = run_pool(&lines, &p.lines_after(), at_once, &logs);
    let queued = !matches!(p.mode.as_str(), "local" | "hosts" | "mpi");
    // A queue or cloud mode has run one thing here, its submission; what it printed is task-0.log.
    let said = if queued { std::fs::read_to_string(logs.join("task-0.log")).unwrap_or_default() } else { String::new() };
    record["finished"] = json!(time_now().1);
    record["exitCodes"] = json!(codes);
    if matches!(p.mode.as_str(), "slurm" | "kubernetes") {
        // The ids the cluster gave (Slurm) or the Jobs' names (Kubernetes), a stage each, to follow them.
        record["submitted"] = json!(slurm_ids(&said));
    }
    write_record(&logs, &record)?;
    if queued && codes.first().copied().flatten() != Some(0) {
        let code = codes.first().copied().flatten().map_or("did not start".to_string(), |c| format!("exit {c}"));
        // The lines that name what was submitted are in run.json already: the reason is what is left.
        let words: Vec<&str> = said.lines().map(str::trim).filter(|l| !l.is_empty() && !l.contains(": submitted as ")).collect();
        let tail = words[words.len().saturating_sub(3)..].join(" ");
        let tail = if tail.is_empty() { String::new() } else { format!(": {tail}") };
        fail!("{}: the submission failed ({code}){tail}. Logs: {}", p.job, logs.display());
    }
    if let Some(ids) = record["submitted"].as_array().filter(|ids| !ids.is_empty()) {
        let ids: Vec<&str> = ids.iter().filter_map(Value::as_str).collect();
        let plural = if ids.len() == 1 { "" } else { "s" };
        if p.mode == "slurm" {
            aztek_scene::sys_misc::print(format!("// {}: submitted to Slurm as job{plural} {}; it runs there, and squeue -j {} follows it //", p.job, ids.join(", "), ids.join(",")));
        } else {
            let namespace = if p.queue.is_empty() { String::new() } else { format!(" -n {}", p.queue) };
            aztek_scene::sys_misc::print(format!("// {}: submitted to Kubernetes as Job{plural} {}; it runs there, and kubectl get jobs{namespace} -l aztek-job={} follows it //", p.job, ids.join(", "), folder_name(&p.job)));
        }
    }
    let failed: Vec<String> = codes
        .iter()
        .enumerate()
        .filter_map(|(i, c)| match c {
            Some(0) => None,
            Some(c) => Some(format!("{i} (exit {c})")),
            None => Some(format!("{i} (not started: what it waits for failed)")),
        })
        .collect();
    if !failed.is_empty() {
        fail!("{}: {} of {} failed: {}. Logs: {}", p.job, failed.len(), codes.len(), failed.join(", "), logs.display());
    }
    Ok(json!(slashed(&logs)))
}

pub fn register(s: &mut Session) {
    register_types();
    s.register(
        CommandDef::<Session>::new(
            "outputRun",
            "Runs output nodes (azRenderOut, azCacheOut, azScriptOut, azWaitOut, azCopyOut, azUsdOut, azPlayblastOut) here: the ones named, or selected, in the order given except that one wired after another of them runs after it. Each runs over its own frames, or over -frames. Returns the files written; for a script, the ones it added to azFiles; for a copy, the copies. Aztek's own.",
            output_run,
        )
        .positional("output nodes")
        .undoable(false)
        .flag(FlagDef::new("frames", "f", ArgType::String, Value::Null, "\"first last\", \"first last step\" or one frame, in place of each node's own."))
        .flag(FlagDef::new("background", "bg", ArgType::Bool, Value::Null, "In the application, one render output rendered by a process of its own from a copy of the scene as it is: returns its name at once, and the Script Editor says when it ends. The Compute context's Run. In a batch process it runs here as without the flag."))
        .flag(FlagDef::new("cancel", "c", ArgType::Bool, Value::Null, "Ends the render the outputs named (or every one) do in the background."))
        .flag(FlagDef::new("running", "rn", ArgType::Bool, Value::Null, "The render outputs rendering in the background."))
        .flag(FlagDef::new("imagesFolder", "if", ArgType::String, Value::Null, "The folder render outputs write their images into, in place of the project's images.")),
    );
    s.register(
        CommandDef::<Session>::new(
            "computePlan",
            "What running a job (azJob) would do, without doing it: the command lines for local, hosts and mpi; for a queue or cloud mode the submission file's text, then the command that submits it. The scene they name is the copy a run started now would write. Aztek's own.",
            compute_plan,
        )
        .positional("job")
        .undoable(false)
        .flag(FlagDef::new("tasks", "t", ArgType::Bool, Value::Null, "The tasks instead: \"output first last step\" each."))
        .flag(FlagDef::new("after", "a", ArgType::Bool, Value::Null, "For each task instead, the numbers of the tasks to be done before it starts, space separated; empty for one that waits for nothing."))
        .flag(FlagDef::new("runs", "r", ArgType::Bool, Value::Null, "The job's runs so far instead, oldest first: each one's folder, which holds run.json, the copy of the scene it ran and a log per task."))
        .flag(FlagDef::new("write", "w", ArgType::String, Value::Null, "A folder to write the copy of the scene, run.json and the submission files into, ready to submit by hand; returns the submission files' paths, then the command.")),
    );
    s.register(
        CommandDef::<Session>::new(
            "computeRun",
            "Runs a job (azJob) through its dispatcher and waits: processes here, over ssh, under mpirun, or the queue's or cloud's own submit command. Nothing has to be saved and nothing is: the run writes its own copy of the scene as it is now into its folder, compute/<job>/<time>/ in the project, and the tasks open that. Returns the folder, which keeps the copy, run.json and a log per task. Aztek's own.",
            compute_run,
        )
        .positional("job")
        .undoable(false),
    );
    s.register(
        CommandDef::<Session>::new(
            "imageScene",
            "The scene an EXR was rendered from, when a render with sceneInMetadata wrote it in a job's run: the path of the run's copy of the scene, the copy's SHA-256 as the image has it, and how the file at that path stands now (same, changed, or missing). Nothing, for an image that names no scene. Aztek's own.",
            image_scene,
        )
        .positional("EXR file")
        .undoable(false),
    );
    s.register(
        CommandDef::<Session>::new("computeTask", "One task of a job, as the machine handed it runs it: -index n, or under mpirun -rank for this rank's share. Returns the files written. Aztek's own.", compute_task)
            .positional("job")
            .undoable(false)
            .flag(FlagDef::new("index", "i", ArgType::Int, Value::Null, "Which task, from 0."))
            .flag(FlagDef::new("rank", "r", ArgType::Bool, Value::Null, "This MPI rank's tasks: every task whose number, divided by the number of ranks, leaves this rank."))
            .flag(FlagDef::new("stage", "s", ArgType::Int, Value::Null, "With -rank, only the tasks of this stage, from 0: a job whose outputs wait for each other runs a stage at a time.")),
    );
}
