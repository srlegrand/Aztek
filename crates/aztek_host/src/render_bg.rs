//! A render output (`azRenderOut`) run in the background: `outputRun -background`, which the node's Run in the
//! Compute context is. Aztek's own.
//!
//! The render is done by a process of its own, Aztek started again with no window (`aztek --batch --script ...`), from
//! a copy of the scene as it is, unsaved changes and all. The command returns at once and the application goes on:
//! the idle step looks at the process, says under the node how many frames are done, and when it ends writes a line
//! to the Script Editor and notes the files it wrote, as `outputRun` notes them for a copy output. Whatever happens to
//! the process (it fails, panics, runs out of memory and is ended by the system, is killed from outside) is a failed
//! run and nothing more: the scene here is never touched by it.
//!
//! The render is by the scene through the node's camera and layers, or by a stage's settings when the node names some
//! (`stage_render_out.rs`): the process runs `outputRun` on its copy one frame at a time, and after each frame writes how
//! far it is to a file beside the copy.
//!
//! `outputRun -cancel` ends the process. A process that finishes no frame for the node's `stallLimit` seconds is ended
//! as stopped. A new scene opened, or the node deleted, ends it too: nobody is left to hear of it. When Aztek closes it
//! ends what it started; should Aztek be ended without closing, the process stops at the end of its frame (and at once
//! on Linux, where the system ends it with Aztek).

use crate::core::{Core, LineKind};
use crate::pipeline::{self, project_dir, slashed, string, Frames};
use aztek_ops::{fail, CmdResult, CommandError};
use aztek_scene::graph::Graph;
use aztek_scene::plug::NodeId;
use aztek_scene::session::Session;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// The node's attribute: seconds with no frame finished after which the process is taken as stopped and ended.
pub const STALL: &str = "stallLimit";
/// What the process writes after each frame, and at the end.
const PROGRESS: &str = "progress.json";
const LIST: &str = "rendered.json";
/// How often the progress file is read.
const LOOK_EVERY: Duration = Duration::from_millis(250);

/// The folder a run's copy, script, log and progress are in, removed when the run is over whatever happened.
struct Stage(PathBuf);

impl Drop for Stage {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A render going on in the background.
struct Running {
    /// The node's path, and the scene it was started in.
    node: String,
    scene: u64,
    frames: Frames,
    total: usize,
    done: usize,
    child: Child,
    stage: Stage,
    images: PathBuf,
    started: Instant,
    /// When the last frame was finished, or the run started.
    moved: Instant,
    looked: Instant,
    stall: Option<Duration>,
    /// What ended it from here, when something did: said in its last line.
    ended: Option<String>,
}

impl Running {
    fn end(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        // Never left behind: a run let go of is a run ended.
        if matches!(self.child.try_wait(), Ok(None)) {
            self.end();
        }
    }
}

thread_local! {
    // Per thread, as the host is: the session that started a render hears of it, and no other.
    static RUNNING: RefCell<Vec<Running>> = const { RefCell::new(Vec::new()) };
}

/// Whether a node renders in the background now.
pub fn running(g: &Graph, id: NodeId) -> bool {
    let path = g.path(id);
    let serial = g.scene_serial();
    RUNNING.with(|r| r.borrow().iter().any(|x| x.node == path && x.scene == serial && x.ended.is_none()))
}

/// The line under a node that renders in the background: how far it is.
pub fn progress(g: &Graph, id: NodeId) -> Option<String> {
    let path = g.path(id);
    let serial = g.scene_serial();
    RUNNING.with(|r| {
        r.borrow().iter().find(|x| x.node == path && x.scene == serial && x.ended.is_none()).map(|x| {
            if x.done == 0 {
                format!("rendering {} frame{} in the background", x.total, if x.total == 1 { "" } else { "s" })
            } else {
                format!("rendering in the background, {} of {} frames done", x.done, x.total)
            }
        })
    })
}

/// The nodes that render in the background, for `outputRun -running`.
pub(crate) fn names(g: &Graph) -> Vec<String> {
    let serial = g.scene_serial();
    RUNNING.with(|r| r.borrow().iter().filter(|x| x.scene == serial && x.ended.is_none()).map(|x| x.node.clone()).collect())
}

/// `outputRun -cancel`: ends the process of a node that renders in the background. Its line comes at the next idle step.
pub(crate) fn cancel(g: &Graph, id: NodeId) -> CmdResult<()> {
    let path = g.path(id);
    let serial = g.scene_serial();
    let found = RUNNING.with(|r| {
        let mut r = r.borrow_mut();
        match r.iter_mut().find(|x| x.node == path && x.scene == serial && x.ended.is_none()) {
            Some(x) => {
                x.ended = Some("cancelled".into());
                x.end();
                true
            }
            None => false,
        }
    });
    if !found {
        fail!("{path}: it is not rendering in the background");
    }
    Ok(())
}

/// Ends every render this thread started: Aztek closes.
pub fn end_all() {
    RUNNING.with(|r| r.borrow_mut().clear());
}

/// A Python text, quoted.
fn py(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into())
}

/// The script the process runs: open the copy, render a frame at a time with `outputRun`, write how far it is after
/// each frame and the files at the end, quit with a code that says how it went (0 rendered, 2 the copy did not open,
/// 3 a frame failed, 4 Aztek is gone).
fn worker_script(project: Option<&str>, copy: &str, node: &str, frames: &[f64], images: &str, progress: &str, list: &str) -> String {
    let project = project
        .map(|p| {
            let mel = format!("workspace -openWorkspace \"{}\"", p.replace('\\', "/").replace('"', "\\\""));
            format!("    try:\n        maya.mel.eval({})\n    except Exception as e:\n        print('// Warning: the project: %s //' % e)\n", py(&mel))
        })
        .unwrap_or_default();
    let frames: Vec<String> = frames.iter().map(|&f| py(&pipeline::number_text(f))).collect();
    format!(
        r#"# A render output run in the background, done by Aztek in a process of its own.
# progress: {progress_path}
# list: {list_path}
import json
import os
import sys
import maya.cmds as cmds
import maya.mel

AZTEK = {parent}
FIRST_PARENT = os.getppid()

def aztek_is_there():
    # Aztek gone, this process is taken in by another: what it renders is for nobody.
    if os.name == 'nt':
        import ctypes
        k = ctypes.windll.kernel32
        h = k.OpenProcess(0x1000, False, AZTEK)
        if not h:
            return False
        code = ctypes.c_ulong()
        ok = k.GetExitCodeProcess(h, ctypes.byref(code))
        k.CloseHandle(h)
        return (not ok) or code.value == 259
    return os.getppid() == FIRST_PARENT

def write(path, value):
    with open(path + '.part', 'w') as f:
        json.dump(value, f)
    os.replace(path + '.part', path)

def az_render():
{project}    try:
        cmds.file({copy}, open=True, force=True)
    except Exception as e:
        print('// Error: the scene did not open: %s //' % e)
        return 2
    frames = [{frames}]
    files = []
    for i, frame in enumerate(frames):
        if not aztek_is_there():
            print('// Error: Aztek is gone; the render stops //')
            return 4
        try:
            got = cmds.outputRun({node}, frames='%s %s 1' % (frame, frame), imagesFolder={images})
        except Exception as e:
            print('// Error: frame %s: %s //' % (frame, e))
            return 3
        files.extend(got or [])
        write({progress}, {{'done': i + 1, 'total': len(frames), 'files': files}})
    write({list}, files)
    return 0

code = az_render()
sys.stdout.flush()
cmds.quit(force=True, exitCode=code)
"#,
        parent = std::process::id(),
        copy = py(copy),
        node = py(node),
        frames = frames.join(", "),
        images = py(images),
        progress = py(progress),
        list = py(list),
        progress_path = progress,
        list_path = list,
    )
}

/// The last lines of a log that say an error, or the last few lines when none does.
fn log_tail(log: &Path) -> String {
    let text = std::fs::read_to_string(log).unwrap_or_default();
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let errors: Vec<&str> = lines.iter().copied().filter(|l| l.contains("Error") || l.contains("error:")).collect();
    let pick = if errors.is_empty() { &lines[lines.len().saturating_sub(3)..] } else { &errors[errors.len().saturating_sub(3)..] };
    pick.join(" / ")
}

/// The file name of the copy: the scene's own, so images named after the scene (`<Scene>`) are named the same.
fn copy_name(s: &Session) -> String {
    let stem = s.scene_path.as_deref().and_then(|p| Path::new(p).file_stem()).map(|x| x.to_string_lossy().into_owned()).filter(|x| !x.is_empty());
    format!("{}.ma", stem.unwrap_or_else(|| "untitled".into()))
}

/// `outputRun -background`: starts the render of one render output in a process of its own and returns at once.
/// What is wrong with the node is said here, before anything is started.
pub(crate) fn start(s: &mut Session, id: NodeId, frames: Frames, images: Option<PathBuf>) -> CmdResult<Value> {
    let name = s.graph.path(id);
    let err = |e: String| CommandError::new(format!("{name}: {e}"));
    if running(&s.graph, id) {
        fail!("{name}: it is rendering in the background already; outputRun -cancel {name} ends it");
    }
    let list = pipeline::frames_of(frames);
    if list.is_empty() {
        fail!("{name}: no frame to render");
    }
    match crate::stage_render_out::named(&s.graph, id) {
        Some(settings) => {
            aztek_usd::render_settings::find(&mut s.graph, &settings).map_err(|e| err(e.to_string()))?;
        }
        None => {
            let camera = string(&s.graph, id, "camera");
            if !camera.trim().is_empty() && aztek_scene::harold::find_camera(&s.graph, Some(camera.trim())).is_none() {
                fail!("{name}: {camera} is not a camera");
            }
            if aztek_scene::harold::find_camera(&s.graph, None).is_none() && camera.trim().is_empty() {
                fail!("{name}: the scene has no camera to render through");
            }
            aztek_scene::harold::commands::batch_layers(&s.graph, Some(&string(&s.graph, id, "renderLayers"))).map_err(err)?;
        }
    }
    let images = images.unwrap_or_else(|| aztek_scene::harold::commands::images_dir(s));
    std::fs::create_dir_all(&images).map_err(|e| err(format!("{}: {e}", slashed(&images))))?;
    let leaf = name.rsplit(['|', ':']).next().unwrap_or(&name).to_string();
    let prefix = format!(".{leaf}.render-");
    crate::copy_out::clear_left_behind(&images, &prefix);
    let stage = Stage(images.join(format!("{prefix}{}", std::process::id())));
    let _ = std::fs::remove_dir_all(&stage.0);
    std::fs::create_dir_all(&stage.0).map_err(|e| err(format!("{}: {e}", slashed(&stage.0))))?;
    let copy = stage.0.join(copy_name(s));
    aztek_scene::ma_file::write_file(s, &slashed(&copy), aztek_scene::ma_file::Format::Ma, None).map_err(|e| err(format!("the scene's copy: {e}")))?;
    let project = project_dir(s, "");
    let project = project.is_dir().then(|| slashed(&project));
    let script = stage.0.join("render.py");
    let text = worker_script(project.as_deref(), &slashed(&copy), &name, &list, &slashed(&images), &slashed(&stage.0.join(PROGRESS)), &slashed(&stage.0.join(LIST)));
    std::fs::write(&script, text).map_err(|e| err(e.to_string()))?;
    let log = std::fs::File::create(stage.0.join("worker.log")).map_err(|e| err(e.to_string()))?;
    let log_err = log.try_clone().map_err(|e| err(e.to_string()))?;
    let program = crate::playblast_out::program();
    let mut cmd = Command::new(&program);
    cmd.args(["--batch", "--script", &slashed(&script)]).stdin(Stdio::null()).stdout(log).stderr(log_err);
    // The process answers to nothing of this one's: not the script history echo.
    cmd.env_remove("AZTEK_ECHO");
    // Below the application in the machine's eyes, so the window it shares the processors with goes on answering.
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        unsafe {
            cmd.pre_exec(|| {
                libc::setpriority(libc::PRIO_PROCESS, 0, 10);
                // Ended by the system with Aztek, should Aztek be ended without closing.
                #[cfg(target_os = "linux")]
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
                Ok(())
            });
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x0000_4000;
        cmd.creation_flags(BELOW_NORMAL_PRIORITY_CLASS);
    }
    let child = cmd.spawn().map_err(|e| err(format!("{program} could not be started to render: {e}")))?;
    let limit = pipeline::float(&s.graph, id, STALL);
    let by = crate::stage_render_out::named(&s.graph, id).map(|n| format!(" by {n}")).unwrap_or_default();
    aztek_scene::sys_misc::print(format!(
        "// {name}: rendering {} frame{}{by} in the background, in a process of its own; outputRun -cancel {name} ends it //",
        list.len(),
        if list.len() == 1 { "" } else { "s" }
    ));
    let now = Instant::now();
    RUNNING.with(|r| {
        r.borrow_mut().push(Running {
            node: name.clone(),
            scene: s.graph.scene_serial(),
            frames,
            total: list.len(),
            done: 0,
            child,
            stage,
            images,
            started: now,
            moved: now,
            looked: now,
            stall: (limit > 0.0).then(|| Duration::from_secs_f64(limit)),
            ended: None,
        })
    });
    Ok(json!(name))
}

/// How long a run took, said short.
fn took(d: Duration) -> String {
    let s = d.as_secs_f64();
    if s < 10.0 {
        format!("{s:.1} s")
    } else if s < 120.0 {
        format!("{s:.0} s")
    } else {
        format!("{:.0} min", s / 60.0)
    }
}

/// What a run that ended came to: its line, and the files to note when it rendered.
fn outcome(x: &mut Running, status: std::process::ExitStatus) -> ((String, LineKind), Option<Vec<String>>) {
    let name = x.node.clone();
    let log = x.stage.0.join("worker.log");
    let kept = || {
        if x.done > 0 {
            format!("; the {} frame{} done {} kept in {}", x.done, if x.done == 1 { "" } else { "s" }, if x.done == 1 { "is" } else { "are" }, slashed(&x.images))
        } else {
            String::new()
        }
    };
    if let Some(why) = x.ended.clone() {
        // Cancelled, by Cancel or by what it rendered for going, is no error; stopped or not watched is.
        let kind = if why.starts_with("cancelled") { LineKind::Info } else { LineKind::Error };
        let line = if kind == LineKind::Error { format!("// Error: {name}: {why}{} //", kept()) } else { format!("// {name}: {why}{} //", kept()) };
        return ((line, kind), None);
    }
    if status.success() {
        let listed: Option<Vec<String>> = std::fs::read_to_string(x.stage.0.join(LIST)).ok().and_then(|t| serde_json::from_str(&t).ok());
        let Some(files) = listed else {
            let why = log_tail(&log);
            return ((format!("// Error: {name}: the render process ended well but said nothing of what it wrote{} //", if why.is_empty() { String::new() } else { format!(": {why}") }), LineKind::Error), None);
        };
        if let Some(m) = files.iter().find(|f| !Path::new(f).is_file()) {
            return ((format!("// Error: {name}: the render process named {m}, which is not there //"), LineKind::Error), None);
        }
        if files.is_empty() {
            return ((format!("// Error: {name}: the render process wrote no file //"), LineKind::Error), None);
        }
        let line = format!(
            "// {name}: rendered {} frame{} in {}, {} file{} in {} //",
            x.total,
            if x.total == 1 { "" } else { "s" },
            took(x.started.elapsed()),
            files.len(),
            if files.len() == 1 { "" } else { "s" },
            slashed(&x.images)
        );
        return ((line, LineKind::Info), Some(files));
    }
    let why = log_tail(&log);
    let how = match status.code() {
        Some(2) => "the scene's copy did not open".to_string(),
        Some(3) => "a frame failed".to_string(),
        Some(4) => "it found Aztek gone".to_string(),
        Some(c) => format!("it ended with code {c}"),
        None => "it was ended from outside (or ran out of memory)".to_string(),
    };
    let line = format!("// Error: {name}: the render failed: {how}{}{}; the scene is as it was //", if why.is_empty() { String::new() } else { format!(": {why}") }, kept());
    ((line, LineKind::Error), None)
}

/// The host's idle step: each run's progress read, the ones that ended said and their files noted, the ones that
/// stopped or lost their scene or node ended.
pub(crate) fn idle(core: &mut Core) {
    if RUNNING.with(|r| r.borrow().is_empty()) {
        return;
    }
    let serial = core.s.graph.scene_serial();
    let mut lines = Vec::new();
    let mut notes = Vec::new();
    let mut changed = false;
    let mut runs: Vec<Running> = RUNNING.with(|r| std::mem::take(&mut *r.borrow_mut()));
    let mut still = Vec::new();
    for mut x in runs.drain(..) {
        let node = core.s.graph.find(&x.node).ok().flatten();
        if x.ended.is_none() {
            let why = if x.scene != serial {
                Some("cancelled: another scene was opened")
            } else if node.is_none() {
                Some("cancelled: the node is gone")
            } else {
                None
            };
            if let Some(why) = why {
                x.ended = Some(why.to_string());
                x.end();
            }
        }
        // A run that has finished no frame for its limit is ended here, and said at once below.
        if x.ended.is_none() && matches!(x.child.try_wait(), Ok(None)) {
            if x.looked.elapsed() >= LOOK_EVERY {
                x.looked = Instant::now();
                if read_progress(&mut x) {
                    changed = true;
                }
            }
            if let Some(limit) = x.stall.filter(|&l| x.moved.elapsed() >= l) {
                x.ended = Some(format!("stopped: no frame was finished in {}, so the render process was ended (stallLimit)", took(limit)));
                x.end();
            }
        }
        match x.child.try_wait() {
            Ok(Some(status)) => {
                // A last look, so frames finished before the end are counted.
                read_progress(&mut x);
                let (line, files) = outcome(&mut x, status);
                lines.push(line);
                if let (Some(files), Some(id)) = (files, node.filter(|_| x.scene == serial)) {
                    notes.push((id, x.frames, files));
                }
                changed = true;
            }
            Ok(None) => still.push(x),
            Err(e) => {
                x.ended = Some(format!("the render process could not be watched: {e}"));
                x.end();
                lines.push((format!("// Error: {}: {} //", x.node, x.ended.as_deref().unwrap_or_default()), LineKind::Error));
                changed = true;
            }
        }
    }
    RUNNING.with(|r| r.borrow_mut().extend(still));
    for (id, frames, files) in notes {
        let files: Vec<Value> = files.into_iter().map(Value::from).collect();
        crate::copy_out::note(&mut core.s, id, Some(frames), &files, true);
    }
    for (line, kind) in lines {
        core.push(line, kind);
    }
    if changed {
        core.version += 1;
    }
}

/// Reads how far a run is; whether that moved.
fn read_progress(x: &mut Running) -> bool {
    let Some(v) = std::fs::read_to_string(x.stage.0.join(PROGRESS)).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else {
        return false;
    };
    let done = v["done"].as_u64().unwrap_or(0) as usize;
    if done > x.done {
        x.done = done.min(x.total);
        x.moved = Instant::now();
        return true;
    }
    false
}
