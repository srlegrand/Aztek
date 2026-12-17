//! A render output (`azRenderOut`) by a USD stage's render settings. Aztek's own.
//!
//! With `usdRenderSettings` naming a stage's settings (`proxy,/Render/settings`, or the proxy alone for the one its
//! `renderSettingsPrimPath` names), the render is the stage's: its camera, its resolution, each product to its file
//! with the AOVs its vars name, as `usdRenderSettings -render` does it. The node's `camera` and `renderLayers` are not
//! used then.
//!
//! In the application the render is never done in Aztek's own process. The process that runs the node writes a copy
//! of the scene as it is, unsaved changes and all, and starts Aztek again with no window (`aztek --batch --script ...`),
//! which opens the copy, renders by the settings and writes the files it made to a list beside the copy. So a render
//! that fails, panics or runs out of memory ends that process, not this one, and the scene here is untouched. A batch
//! process (a task of a job, `aztek --batch`) is already apart from the application: it renders by the settings itself.
//!
//! What is wrong with the node is said before anything is started: no settings named, no proxy of that name, a stage
//! with no such settings. The worker's own refusals (no camera, a size past what is rendered, more memory than is free)
//! come back as the run's error.

use crate::pipeline::{self, project_dir, slashed, string, Frames};
use aztek_ops::{fail, CmdResult, CommandError};
use aztek_scene::graph::Graph;
use aztek_scene::plug::NodeId;
use aztek_scene::session::Session;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The attr of `azRenderOut` that names a stage's render settings.
pub const ATTR: &str = "usdRenderSettings";
/// The list of files the worker writes beside the copy.
const LIST: &str = "rendered.json";

/// The stage's settings a render node names, when it names some.
pub(crate) fn named(g: &Graph, id: NodeId) -> Option<String> {
    let t = string(g, id, ATTR).trim().to_string();
    (!t.is_empty()).then_some(t)
}

/// The proxy part of a settings name: `stage1` of `stage1,/Render/shot`.
pub(crate) fn proxy_of(name: &str) -> &str {
    name.split_once(',').map_or(name, |(p, _)| p)
}

/// A Python text, quoted.
fn py(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into())
}

/// The script the worker runs: open the copy, render by the settings, write the files made to the list, quit with a
/// code that says how it went (0 rendered, 2 the copy did not open, 3 the render failed).
fn worker_script(project: Option<&str>, copy: &str, settings: &str, frames: Frames, numbered: bool, images: &str, list: &str) -> String {
    let project = project
        .map(|p| {
            let mel = format!("workspace -openWorkspace \"{}\"", p.replace('\\', "/").replace('"', "\\\""));
            format!("    try:\n        maya.mel.eval({})\n    except Exception as e:\n        print('// Warning: the project: %s //' % e)\n", py(&mel))
        })
        .unwrap_or_default();
    format!(
        "# A render by a stage's render settings, done by Aztek in a process of its own.\nimport json\nimport sys\nimport maya.cmds as cmds\nimport maya.mel\n\ndef az_render():\n{project}    try:\n        cmds.file({copy}, open=True, force=True)\n    except Exception as e:\n        print('// Error: the scene did not open: %s //' % e)\n        return 2\n    try:\n        files = cmds.usdRenderSettings({settings}, render=True, startFrame={a}, endFrame={b}, byFrame={by}, numbered={numbered}, imagesFolder={images})\n    except Exception as e:\n        print('// Error: %s //' % e)\n        return 3\n    with open({list}, 'w') as f:\n        json.dump(list(files or []), f)\n    return 0\n\ncode = az_render()\nsys.stdout.flush()\ncmds.quit(force=True, exitCode=code)\n",
        copy = py(copy),
        settings = py(settings),
        a = pipeline::number_text(frames.0),
        b = pipeline::number_text(frames.1),
        by = pipeline::number_text(frames.2),
        numbered = if numbered { "True" } else { "False" },
        images = py(images),
        list = py(list),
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

/// The folder a worker's copy and list are in, removed when the run is over whatever happened.
struct Stage(PathBuf);

impl Drop for Stage {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Renders the node by the stage's settings it names, over `frames`; `numbered` numbers the files even for one frame
/// (a share of a longer range). Returns the files written.
pub(crate) fn run(s: &mut Session, id: NodeId, settings_name: &str, frames: Frames, numbered: bool) -> CmdResult<Vec<Value>> {
    let name = s.graph.path(id);
    let list = pipeline::frames_of(frames);
    if list.is_empty() {
        fail!("{name}: no frame to render");
    }
    // The settings are found here first, so a wrong name fails at once and starts nothing.
    let (shape, settings) = aztek_usd::render_settings::find(&mut s.graph, settings_name).map_err(|e| CommandError::new(format!("{name}: {e}")))?;
    for (attr, what) in [("camera", "camera"), ("renderLayers", "render layers")] {
        if !string(&s.graph, id, attr).trim().is_empty() {
            log::warn!("{name}: it renders by {settings_name}'s render settings, which name the {what}; its {attr} is not used");
        }
    }
    let images = aztek_scene::harold::commands::images_dir(s);
    if aztek_core::batch_mode() {
        let at = aztek_usd::render_settings::Where { numbered: Some(numbered), images: Some(images) };
        let files = aztek_usd::render_settings::render_with(s, shape, &settings, &list, &at).map_err(|e| CommandError::new(format!("{name}: {e}")))?;
        return Ok(files.into_iter().map(Value::from).collect());
    }
    in_worker(s, &name, settings_name, &settings.path, frames, numbered, &images)
}

fn in_worker(s: &mut Session, name: &str, settings_name: &str, settings_path: &str, frames: Frames, numbered: bool, images: &Path) -> CmdResult<Vec<Value>> {
    let err = |e: String| CommandError::new(format!("{name}: {e}"));
    std::fs::create_dir_all(images).map_err(|e| err(format!("{}: {e}", slashed(images))))?;
    let leaf = name.rsplit(['|', ':']).next().unwrap_or(name).to_string();
    let prefix = format!(".{leaf}.render-");
    crate::copy_out::clear_left_behind(images, &prefix);
    let stage = Stage(images.join(format!("{prefix}{}", std::process::id())));
    let _ = std::fs::remove_dir_all(&stage.0);
    std::fs::create_dir_all(&stage.0).map_err(|e| err(format!("{}: {e}", slashed(&stage.0))))?;
    // The scene as it is, written as an export is: its name, type and unsaved state stay.
    let copy = stage.0.join("scene.ma");
    aztek_scene::ma_file::write_file(s, &slashed(&copy), aztek_scene::ma_file::Format::Ma, None).map_err(|e| err(format!("the scene's copy: {e}")))?;
    let project = project_dir(s, "");
    let project = project.is_dir().then(|| slashed(&project));
    let listed = stage.0.join(LIST);
    let script = stage.0.join("render.py");
    // The settings are named by their path, so the worker renders the ones found here even when a proxy has several.
    let full = format!("{},{settings_path}", proxy_of(settings_name));
    std::fs::write(&script, worker_script(project.as_deref(), &slashed(&copy), &full, frames, numbered, &slashed(images), &slashed(&listed))).map_err(|e| err(e.to_string()))?;
    let log = stage.0.join("worker.log");
    let log_file = std::fs::File::create(&log).map_err(|e| err(e.to_string()))?;
    let err_file = log_file.try_clone().map_err(|e| err(e.to_string()))?;
    let program = crate::playblast_out::program();
    let mut cmd = std::process::Command::new(&program);
    cmd.args(["--batch", "--script", &slashed(&script)]).stdin(std::process::Stdio::null()).stdout(log_file).stderr(err_file);
    // The worker answers to nothing of this one's: not the script history echo.
    cmd.env_remove("AZTEK_ECHO");
    let mut child = cmd.spawn().map_err(|e| err(format!("{program} could not be started to render: {e}")))?;
    let count = pipeline::frames_of(frames).len();
    aztek_scene::sys_misc::print(format!("// {name}: rendering {count} frame{} by {full} in a process of its own //", if count == 1 { "" } else { "s" }));
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) => std::thread::sleep(Duration::from_millis(50)),
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(err(format!("the render process: {e}")));
            }
        }
    };
    if !status.success() {
        let why = log_tail(&log);
        let how = match status.code() {
            Some(2) => "the scene's copy did not open".to_string(),
            Some(3) => "the render failed".to_string(),
            Some(c) => format!("it ended with code {c}"),
            None => "it was ended from outside (or ran out of memory)".to_string(),
        };
        let line = format!("the render process wrote nothing: {how}{}; the scene is as it was", if why.is_empty() { String::new() } else { format!(": {why}") });
        log::error!("{name}: {line}");
        return Err(err(line));
    }
    let files: Vec<String> = std::fs::read_to_string(&listed).ok().and_then(|t| serde_json::from_str(&t).ok()).ok_or_else(|| err(format!("the render process ended well but said nothing of what it wrote: {}", log_tail(&log))))?;
    let missing: Vec<&String> = files.iter().filter(|f| !Path::new(f).is_file()).collect();
    if let Some(m) = missing.first() {
        fail!("{name}: the render process named {m}, which is not there");
    }
    if files.is_empty() {
        fail!("{name}: the render process wrote no file");
    }
    Ok(files.into_iter().map(|f| json!(f)).collect())
}

/// The line under the node in the Context View, when it renders by a stage's settings: `by stage1's shot`.
pub(crate) fn summary(g: &Graph, id: NodeId) -> String {
    match named(g, id) {
        Some(n) => match n.split_once(',') {
            Some((proxy, path)) => format!("by {proxy}'s {}", path.rsplit('/').next().unwrap_or(path)),
            None => format!("by {n}'s default render settings"),
        },
        None => String::new(),
    }
}
