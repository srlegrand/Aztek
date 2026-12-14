//! `mlDeformerTrain`: the learned deformer's training, done by a worker process and never in Aztek's own.
//!
//! The scene is read here (`aztek_scene::deform_ml::read_poses` steps through the frames and writes each pose to a
//! file), the worker is handed the file and trains (`aztek_ml::worker`, kind `train`), and the model it writes comes
//! back into an `azMLDeformer` on the fast mesh. A training that would need more memory than is free is refused
//! before it starts, with both numbers. One that fails, dies, runs out of memory or is cancelled is an error or a
//! status and a line in the script history, and the scene is as it was.
//!
//! The command stays until the training is done and returns what it always did. With `-background` it returns at
//! once: the deformer is on the mesh already, with no model yet (the mesh goes through as it came), Aztek is free to
//! work in, the node's line in the Context View says how far the training is and its button cancels it
//! (`mlDeformerTrain -cancel node`), and the model lands in the node when the worker is through.

use crate::core::LineKind;
use crate::ml::{set_work, work_of, Work};
use crate::ml_worker;
use aztek_ml::estimate;
use aztek_ml::worker::Job;
use aztek_ops::{fail, ArgType, CmdResult, CommandDef, CommandError, FlagDef};
use aztek_scene::deform_ml::{self, Asked, Model, TYPE};
use aztek_scene::graph::Graph;
use aztek_scene::plug::{NodeId, PlugValue};
use aztek_scene::session::Session;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

/// A training that goes on in the background, and what its end needs.
struct Pending {
    key: String,
    node: NodeId,
    scene: u64,
    /// The folder the poses and the model go through: this training's own, removed when it ends.
    dir: PathBuf,
    /// Where the model is also written, when a file was asked for.
    file: Option<PathBuf>,
    joints: usize,
    points: usize,
}

thread_local! {
    // Per thread, as the host is: the session that asked hears of its trainings, and no other.
    static PENDING: RefCell<Vec<Pending>> = const { RefCell::new(Vec::new()) };
}

/// How many trainings go on in the background for this thread's host.
pub(crate) fn pending() -> usize {
    PENDING.with(|p| p.borrow().len())
}

/// The folder trainings pass their files through: `aztek-ml-train` in the system's folder for such things, or the
/// folder `AZTEK_ML_TRAIN_DIR` names.
fn base_dir() -> PathBuf {
    match std::env::var_os("AZTEK_ML_TRAIN_DIR").filter(|d| !d.is_empty()) {
        Some(d) => PathBuf::from(d),
        None => std::env::temp_dir().join("aztek-ml-train"),
    }
}

/// A new folder for one training. Folders left by an Aztek that was ended while it trained are cleared away when
/// they are a day old.
fn work_dir() -> Result<PathBuf, String> {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let base = base_dir();
    if let Ok(entries) = std::fs::read_dir(&base) {
        for e in entries.flatten() {
            let old = e.metadata().ok().and_then(|m| m.modified().ok()).and_then(|t| t.elapsed().ok()).is_some_and(|age| age > Duration::from_secs(24 * 3600));
            if old {
                let _ = std::fs::remove_dir_all(e.path());
            }
        }
    }
    let dir = base.join(format!("{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    // A folder of that name left by another process that had the same number: its files are not this training's.
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| format!("mlDeformerTrain: no folder to pass the poses through ({}): {e}", dir.display()))?;
    Ok(dir)
}

fn done_with(dir: &Path) {
    let _ = std::fs::remove_dir_all(dir);
}

/// Whether the file asked for can be written, found out before the training and not after it.
fn can_write(file: &Path) -> Result<(), String> {
    if file.is_dir() {
        return Err(format!("mlDeformerTrain: {} is a folder, not a file to write the model to", file.display()));
    }
    let wrong = |e: std::io::Error| format!("mlDeformerTrain: {}: {e}", file.display());
    let dir = file.parent().filter(|d| !d.as_os_str().is_empty()).map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).map_err(wrong)?;
    let mut name = file.file_name().map(|n| n.to_os_string()).ok_or_else(|| format!("mlDeformerTrain: {} names no file", file.display()))?;
    name.push(format!(".{}.try", std::process::id()));
    let probe = dir.join(name);
    std::fs::write(&probe, b"").map_err(wrong)?;
    let _ = std::fs::remove_file(&probe);
    Ok(())
}

/// The model as a worker left it, checked against what was asked: a file can hold anything.
fn read_model(file: &Path, joints: usize, points: usize) -> Result<Model, String> {
    let model = Model::load(file)?;
    if model.joints != joints || model.points != points {
        return Err(format!("the worker's model is for {} joints and {} points, not the {joints} and {points} asked for", model.joints, model.points));
    }
    Ok(model)
}

/// What a worker said when it was done: how far off the model is, the poses read and the shapes kept.
fn result_of(result: &str) -> (f64, usize, usize) {
    let v: Value = serde_json::from_str(result).unwrap_or(Value::Null);
    (v["error"].as_f64().unwrap_or(f64::NAN), v["poses"].as_u64().unwrap_or(0) as usize, v["shapes"].as_u64().unwrap_or(0) as usize)
}

fn plural(n: usize, word: &str) -> String {
    format!("{n} {word}{}", if n == 1 { "" } else { "s" })
}

/// A deformer's status once it is trained.
fn trained_status(error: f64, poses: usize, shapes: usize) -> String {
    format!("trained: {}, {}, off by {}", plural(poses, "pose"), plural(shapes, "shape"), crate::mel::fmt_float(error))
}

fn copy_to(model: &Model, file: &Path) -> Result<(), String> {
    model.save(file).map_err(|e| format!("{}: {e}", file.display()))
}

fn deformer(s: &Session, a: &aztek_ops::Args) -> CmdResult<NodeId> {
    let name = match a.positional.first().and_then(Value::as_str) {
        Some(n) => n.to_string(),
        None => match s.graph.selection().first() {
            Some(&n) => s.graph.path(n),
            None => fail!("mlDeformerTrain -cancel: name the deformer whose training is to end, or select it"),
        },
    };
    crate::pipeline::find(&s.graph, &name, &[TYPE], "a learned deformer (azMLDeformer)")
}

fn pending_of(g: &Graph, id: NodeId) -> Option<String> {
    PENDING.with(|p| p.borrow().iter().find(|p| p.node == id && p.scene == g.scene_serial()).map(|p| p.key.clone()))
}

/// Whether a deformer's training is going: its button then offers to cancel it.
pub fn running(g: &Graph, id: NodeId) -> bool {
    pending_of(g, id).is_some_and(|key| matches!(work_of(&key), Some(Work::Going(_))) && ml_worker::is_running(&key))
}

/// The line under a learned deformer in the Context View: how far its training is, else how it went.
pub fn line(g: &Graph, id: NodeId) -> String {
    if let Some(Work::Going(t)) = pending_of(g, id).and_then(|key| work_of(&key)) {
        return format!("training: {t}");
    }
    let status = match g.node(id).and_then(|n| n.ty().attr_index("status").map(|i| n.value(i).clone())) {
        Some(PlugValue::String(s)) => s,
        _ => String::new(),
    };
    let has = deform_ml::has_model(g, id);
    match status.as_str() {
        // Said by a scene saved while it trained, or by a training whose end is on its way to the node.
        "training" if !has => "not trained: its training did not finish".into(),
        "" | "training" => if has { "trained" } else { "no model yet" }.into(),
        // The line is cut where it is longer than its place: how far off the model is comes before the counts, which
        // the status keeps.
        _ => match status.strip_prefix("trained: ").and_then(|rest| rest.rsplit_once("off by ")) {
            Some((_, error)) => format!("trained, off by {error}"),
            None => status,
        },
    }
}

fn train_cmd(s: &mut Session, a: &aztek_ops::Args) -> CmdResult {
    if a.bool("cancel") {
        let id = deformer(s, a)?;
        let node = s.graph.path(id);
        let Some(key) = pending_of(&s.graph, id).filter(|key| matches!(work_of(key), Some(Work::Going(_)))) else { fail!("{node}: it is not training") };
        if !ml_worker::cancel(&key) {
            fail!("{node}: it is not training");
        }
        // The worker is ended; the node hears of it as of any other end, at the next idle step or mlPoll.
        return Ok(json!("cancelled"));
    }
    let background = a.bool("background");
    // A full path is used as written; a name or a relative path goes under the project's `data` folder, never where
    // Aztek was started. With no project opened the project is the default one.
    let file = a.get("file").and_then(Value::as_str).map(|f| f.trim().replace('\\', "/")).filter(|f| !f.is_empty()).map(|f| if crate::pipeline::full_path(&f) { PathBuf::from(f) } else { crate::pipeline::project_dir(s, "data").join(f) });
    if let Some(file) = &file {
        can_write(file).map_err(CommandError::new)?;
    }
    let dir = work_dir().map_err(CommandError::new)?;
    let (samples, output) = (dir.join("poses.bin"), dir.join("model.safetensors"));
    // From here on the folder is removed whatever way this ends, but for a training left going in the background.
    let r = start(s, a, background, &dir, &samples, &output, file);
    if !matches!(r, Ok((_, true))) {
        done_with(&dir);
    }
    r.map(|(value, _)| value)
}

/// Reads the poses, hands the training to a worker and, unless it is left going in the background, waits for it and
/// places the deformer. Returns the command's result and whether a training was left going.
fn start(s: &mut Session, a: &aztek_ops::Args, background: bool, dir: &Path, samples: &Path, output: &Path, file: Option<PathBuf>) -> CmdResult<(Value, bool)> {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let asked: Asked = deform_ml::read_poses(s, a, samples)?;
    let (joints, points) = (asked.joints.len(), asked.size / 3);
    // A training that would need more memory than there is stops here, before anything is started.
    let needs = aztek_mldeform::memory_needed(asked.poses, asked.width, asked.size, asked.settings.shapes, asked.settings.hidden);
    if !a.bool("force") {
        if let Some(free) = ml_worker::free_memory().filter(|&free| needs > free) {
            let half = aztek_mldeform::memory_needed(asked.poses.div_ceil(2), asked.width, asked.size, asked.settings.shapes, asked.settings.hidden);
            // Said only where it helps: a small training is mostly the room any training works in.
            let fewer = if half < needs / 10 * 8 { format!(" Fewer poses need less: every second one (-by) about {}.", estimate::said(half)) } else { String::new() };
            fail!(
                "mlDeformerTrain: {} of {} points need about {} of memory and {} is free.{fewer} Nothing was started; -force trains all the same",
                plural(asked.poses, "pose"),
                points,
                estimate::said(needs),
                estimate::said(free)
            );
        }
    }
    // The key is not a node's name: `#` is in no name, so no run of a node can be taken for this.
    let key = format!("run:{}:{}:#train#{}", crate::ml::host(), s.graph.scene_serial(), NEXT.fetch_add(1, Ordering::Relaxed));
    let job = Job {
        id: key.clone(),
        kind: "train".into(),
        seed: asked.settings.seed,
        samples: samples.to_path_buf(),
        output: output.to_path_buf(),
        shapes: asked.settings.shapes,
        hidden: asked.settings.hidden,
        epochs: asked.settings.epochs,
        ..Default::default()
    };
    if let Err(e) = ml_worker::start(&key, &job) {
        set_work(&key, Work::Failed(e.clone()));
        fail!("mlDeformerTrain: {e}");
    }
    if background {
        // The deformer is there at once, with no model: the mesh goes through as it came until the model lands.
        let node = match deform_ml::place(s, a, &asked, None, "training") {
            Ok(n) => n,
            Err(e) => {
                ml_worker::cancel(&key);
                return Err(e);
            }
        };
        PENDING.with(|p| p.borrow_mut().push(Pending { key, node, scene: s.graph.scene_serial(), dir: dir.to_path_buf(), file, joints, points }));
        return Ok((json!(s.graph.path(node)), true));
    }
    // The command only stays until the worker is through.
    while matches!(work_of(&key), Some(Work::Going(_))) {
        std::thread::sleep(Duration::from_millis(5));
    }
    ml_worker::take_note(&key);
    match work_of(&key) {
        Some(Work::Done(result)) => {
            let model = read_model(output, joints, points).map_err(|e| CommandError::new(format!("mlDeformerTrain: the training failed: {e}")))?;
            if let Some(file) = &file {
                copy_to(&model, file).map_err(|e| CommandError::new(format!("mlDeformerTrain: {e}")))?;
            }
            let (error, poses, shapes) = result_of(&result);
            let node = deform_ml::place(s, a, &asked, Some(&model), &trained_status(error, poses, shapes))?;
            Ok((json!([s.graph.path(node), error, poses, shapes]), false))
        }
        Some(Work::Failed(e)) => fail!("mlDeformerTrain: the training failed: {e}. Nothing was changed"),
        _ => fail!("mlDeformerTrain: the training was cancelled. Nothing was changed"),
    }
}

/// Writes the trainings that have ended into their deformers. Returns the lines for the script history, one line
/// for each training still going, and what went wrong on the way, if anything did.
pub(crate) fn poll(s: &mut Session) -> (Vec<(String, LineKind)>, Vec<String>, Option<CommandError>) {
    let waiting: Vec<Pending> = PENDING.with(|p| std::mem::take(&mut *p.borrow_mut()));
    let (mut still, mut lines, mut going) = (Vec::new(), Vec::new(), Vec::new());
    let mut wrong: Option<CommandError> = None;
    for p in waiting {
        let here = p.scene == s.graph.scene_serial();
        let exists = here && s.graph.node(p.node).is_some_and(|n| n.ty().name == TYPE);
        if !exists {
            // A training belongs to the scene and deformer it was started for. Another scene opened, or the deformer
            // deleted or undone, and nobody waits for it: its worker is ended and what it had is dropped.
            let was_going = matches!(work_of(&p.key), Some(Work::Going(_)));
            ml_worker::cancel(&p.key);
            ml_worker::take_note(&p.key);
            done_with(&p.dir);
            if here && was_going {
                lines.push(("// mlDeformerTrain: a training was cancelled, its deformer is gone //".to_string(), LineKind::Info));
            }
            continue;
        }
        let node = s.graph.path(p.node);
        match work_of(&p.key) {
            Some(Work::Going(t)) => {
                going.push(format!("{node}: training: {t}"));
                still.push(p);
                continue;
            }
            None => {
                still.push(p);
                continue;
            }
            Some(Work::Done(result)) => {
                let took = crate::ml::took(&p.key);
                match read_model(&p.dir.join("model.safetensors"), p.joints, p.points) {
                    Ok(model) => {
                        let (error, poses, shapes) = result_of(&result);
                        match deform_ml::set_model(&mut s.graph, p.node, &model, &trained_status(error, poses, shapes)) {
                            Ok(()) => lines.push((format!("// mlDeformerTrain: {node}: trained{took}: {}, {}, off by {} //", plural(poses, "pose"), plural(shapes, "shape"), crate::mel::fmt_float(error)), LineKind::Info)),
                            Err(e) => {
                                wrong.get_or_insert(e);
                            }
                        }
                        if let Some(Err(e)) = p.file.as_ref().map(|file| copy_to(&model, file)) {
                            lines.push((format!("// Error: mlDeformerTrain: {node}: the model is in the deformer, but its file could not be written: {e} //"), LineKind::Error));
                        }
                    }
                    Err(e) => {
                        if let Err(e) = deform_ml::set_status(&mut s.graph, p.node, &format!("failed: {e}")) {
                            wrong.get_or_insert(e);
                        }
                        lines.push((format!("// Error: mlDeformerTrain: {node}: the training failed: {e}. The deformer holds no model and its mesh goes through as it came //"), LineKind::Error));
                    }
                }
            }
            Some(Work::Failed(e)) => {
                ml_worker::take_note(&p.key);
                if let Err(e) = deform_ml::set_status(&mut s.graph, p.node, &format!("failed: {e}")) {
                    wrong.get_or_insert(e);
                }
                lines.push((format!("// Error: mlDeformerTrain: {node}: the training failed: {e}. The deformer holds no model and its mesh goes through as it came //"), LineKind::Error));
            }
            Some(Work::Cancelled) => {
                ml_worker::take_note(&p.key);
                if let Err(e) = deform_ml::set_status(&mut s.graph, p.node, "cancelled") {
                    wrong.get_or_insert(e);
                }
                lines.push((format!("// mlDeformerTrain: {node}: cancelled. The deformer holds no model and its mesh goes through as it came //"), LineKind::Info));
            }
        }
        done_with(&p.dir);
    }
    PENDING.with(|p| p.borrow_mut().extend(still));
    (lines, going, wrong)
}

pub(crate) fn register(s: &mut Session) {
    let f = |l: &str, sh: &str, t: ArgType, d: &str| FlagDef::new(l, sh, t, Value::Null, d);
    s.register(
        deform_ml::flags(CommandDef::<Session>::new(
            "mlDeformerTrain",
            "Learns a slow deformation so it can run fast: mlDeformerTrain fastMesh slowMesh rootJoint. Both meshes have the same points; the slow one carries the expensive deformation. Every frame of the range is a pose to learn from. Leaves an azMLDeformer on the fast mesh. Returns its name, how far off it is on the poses it learned (root mean square, scene units), the poses and the shapes used. A worker process does the training, so no training can end Aztek: one that fails or is ended changes nothing and says why, and one that needs more memory than is free is not started and says both amounts. With -background the command returns the deformer's name at once and Aztek stays free: the deformer has no model until the training is done, its status and the script history say how it ended, and -cancel ends it. Aztek's own.",
            train_cmd,
        ))
        .flag(f("background", "bg", ArgType::Bool, "Return at once and train while Aztek is worked in. The deformer is made at once and gets its model when the training is done."))
        .flag(f("cancel", "c", ArgType::Bool, "End the training going on for the deformer named. Its status becomes cancelled."))
        .flag(f("force", "fo", ArgType::Bool, "Train even when the memory free looks too small for it.")),
    );
}
