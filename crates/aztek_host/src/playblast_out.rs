//! `azPlayblastOut`: a playblast as an output of the Compute context. Aztek's own.
//!
//! The node holds what the reference's `playblast` is asked: the camera looked through, the file, image sequence or
//! movie, the picture's kind, size and quality, the ornaments and the frame padding, over the node's frames. In a job
//! it is one task.
//!
//! A playblast is drawn by a view, and a view needs a window. It is never drawn by the process that runs the node:
//! that writes a copy of the scene as it is, unsaved changes and all, and starts Aztek again in a window that is one
//! view of the size asked for and nothing else (`aztek --view-only WxH --script ...`), which opens the copy, looks
//! through the camera, writes the frames and quits. So a drawing that fails, hangs or runs out of memory ends that
//! process, not this one, and the scene here is untouched. With no display (`aztek --batch` on a farm) the process is
//! started under `xvfb-run` when there is one; with neither the run fails and says so. A process that writes no frame
//! for `stallTimeout` seconds is ended.
//!
//! The frames are written into a hidden folder beside their place and moved there only once every one is written, so
//! a failed or ended run never leaves some new frames among old ones.

use crate::pipeline::{self, float, full_path, int, number_text, project_dir, project_rule_dir, short, string, text, whole, Frames};
use aztek_ops::{fail, CmdResult, CommandError};
use aztek_scene::attr_defs::{bool_attr, enum_attr};
use aztek_scene::graph::Graph;
use aztek_scene::plug::{flags, AttrDef, NodeId};
use aztek_scene::session::Session;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub const FORMATS: &[&str] = &["image", "movie"];
pub const COMPRESSIONS: &[&str] = &["png", "jpg", "bmp", "tif"];
/// The cameras every scene starts with: an empty `camera` looks through another first.
const START_CAMERAS: &[&str] = &["persp", "top", "front", "side"];
/// The largest picture a side may have.
const MOST: i64 = 8192;

/// The node's own attributes; the frame range's and `after` are added by the caller, as for every output.
pub(crate) fn attrs() -> Vec<AttrDef> {
    vec![
        text("camera", "cam", "", "The camera looked through. Empty: the scene's first perspective camera that is not one every scene starts with, else persp."),
        AttrDef {
            flags: flags::INPUT | flags::STORABLE | flags::FILE | flags::FILE_WRITTEN,
            ..text("file", "f", "", "What is written: an image sequence <file>.####.<ext>, or a movie (.mov when no ending is given). A full path is used as written; a name or a relative path goes under the folder the project's movie rule names; empty is <node> there.")
        },
        short(enum_attr("format", FORMATS, 0, "An image sequence, or a movie (needs ffmpeg on the PATH)."), "fmt"),
        short(enum_attr("compression", COMPRESSIONS, 0, "The kind of picture an image sequence is written as."), "c"),
        whole("width", "w", 1280, 1.0, "The view's width in pixels."),
        whole("height", "h", 720, 1.0, "The view's height in pixels."),
        AttrDef { min_value: Some(1.0), max_value: Some(100.0), ..pipeline::number("percent", "p", 100.0, "The pictures written at this percent of the view's size.") },
        AttrDef { max_value: Some(100.0), ..whole("quality", "qlt", 90, 0.0, "The quality of a jpg, 0 to 100.") },
        short(bool_attr("showOrnaments", true, "The heads-up display, the grid and the view's other ornaments in the pictures, as the view shows them."), "orn"),
        AttrDef { max_value: Some(16.0), ..whole("framePadding", "fp", 4, 1.0, "Digits in a frame's number.") },
        AttrDef {
            min_value: Some(0.0),
            ..pipeline::number("stallTimeout", "stl", 300.0, "Seconds the drawing process may go without writing a frame (its start and the scene's opening included) before it is ended and the run fails. 0: it is never ended.")
        },
    ]
}

/// What the node writes, with no frame number or ending: a full path as written; a name or a relative path under the
/// folder the project's movie rule names, where the reference's playblast writes; empty is `<node>` there.
pub(crate) fn base(s: &mut Session, id: NodeId) -> PathBuf {
    let file = string(&s.graph, id, "file").trim().to_string();
    let path = if full_path(&file) {
        PathBuf::from(&file)
    } else {
        let dir = project_rule_dir(s, "movie", "movies");
        if file.is_empty() {
            dir.join(s.graph.node(id).map(|n| n.name().to_string()).unwrap_or_default())
        } else {
            dir.join(&file)
        }
    };
    // An image sequence's ending is its compression's: one written on the name goes.
    if !movie(&s.graph, id) {
        if let Some(ext) = path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()) {
            if COMPRESSIONS.contains(&ext.as_str()) || ext == "jpeg" || ext == "tiff" {
                return path.with_extension("");
            }
        }
    }
    path
}

fn movie(g: &Graph, id: NodeId) -> bool {
    int(g, id, "format") == 1
}

fn compression(g: &Graph, id: NodeId) -> &'static str {
    COMPRESSIONS[int(g, id, "compression").clamp(0, COMPRESSIONS.len() as i64 - 1) as usize]
}

/// The movie's file: the base with `.mov` when it has no ending.
fn movie_file(base: &Path) -> PathBuf {
    PathBuf::from(crate::panel_cmds::movie_file_name(&base.to_string_lossy(), "movie"))
}

/// The camera looked through: the node's, else the scene's first perspective camera that is not one every scene
/// starts with, else persp.
fn camera(s: &Session, id: NodeId, name: &str) -> CmdResult<String> {
    let g = &s.graph;
    let given = string(g, id, "camera").trim().to_string();
    let cameras: Vec<(NodeId, bool)> = g
        .nodes()
        .into_iter()
        .filter(|&n| g.node(n).is_some_and(|x| x.ty().name == aztek_scene::cameras::TYPE))
        .map(|n| (aztek_scene::dag::transform_of(g, n), g.node(n).unwrap().data().bool(aztek_scene::cameras::ORTHOGRAPHIC)))
        .collect();
    if given.is_empty() {
        let first = cameras.iter().find(|(t, ortho)| !ortho && g.node(*t).is_some_and(|x| !START_CAMERAS.contains(&x.name())));
        return Ok(first.map(|(t, _)| g.path(*t)).unwrap_or_else(|| "persp".into()));
    }
    let Some(found) = g.find(&given).map_err(|e| CommandError::new(e.to_string()))? else { fail!("{name}: there is no camera {given}") };
    let found = if g.node(found).is_some_and(|x| x.ty().name == aztek_scene::cameras::TYPE) { aztek_scene::dag::transform_of(g, found) } else { found };
    if !cameras.iter().any(|(t, _)| *t == found) {
        fail!("{name}: {given} is not a camera");
    }
    Ok(g.path(found))
}

/// The program the drawing is done by: `AZTEK_BIN`, else this one.
pub(crate) fn program() -> String {
    std::env::var("AZTEK_BIN").ok().filter(|p| !p.is_empty()).or_else(|| std::env::current_exe().ok().map(|p| p.to_string_lossy().into_owned())).unwrap_or_else(|| "aztek".into())
}

/// Whether windows can be opened here as things are: on Linux and the other Unix systems a display must be named.
fn has_display() -> bool {
    if cfg!(any(target_os = "windows", target_os = "macos")) {
        return true;
    }
    ["DISPLAY", "WAYLAND_DISPLAY"].iter().any(|k| std::env::var_os(k).is_some_and(|v| !v.is_empty()))
}

/// A Python text, quoted.
fn py(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into())
}

/// The script the drawing process runs: open the copy, look through the camera, write the frames, quit with a code
/// that says how it went (0 written, 2 the copy did not open, 3 the playblast failed).
fn worker_script(project: Option<&str>, copy: &str, camera: &str, call: &str, ornaments: bool) -> String {
    // Through MEL: the project is opened as `workspace -openWorkspace` opens it.
    let project = project
        .map(|p| {
            let mel = format!("workspace -openWorkspace \"{}\"", p.replace('\\', "/").replace('"', "\\\""));
            format!("    try:\n        maya.mel.eval({})\n    except Exception as e:\n        print('// Warning: the project: %s //' % e)\n", py(&mel))
        })
        .unwrap_or_default();
    format!(
        "# A playblast output's frames, written by Aztek in a process of its own.\nimport sys\nimport maya.cmds as cmds\nimport maya.mel\n\ndef az_playblast():\n{project}    try:\n        cmds.file({copy}, open=True, force=True)\n    except Exception as e:\n        print('// Error: the scene did not open: %s //' % e)\n        return 2\n    cmds.lookThru({camera})\n{hide}    try:\n        cmds.playblast({call})\n    except Exception as e:\n        print('// Error: %s //' % e)\n        return 3\n    return 0\n\ncode = az_playblast()\nsys.stdout.flush()\ncmds.quit(force=True, exitCode=code)\n",
        copy = py(copy),
        camera = py(camera),
        // The application's playblast draws the heads-up displays whatever -showOrnaments says: with ornaments off
        // they are put away here, in the process's own window.
        hide = if ornaments { "" } else { "    maya.mel.eval('headsUpDisplay -e -layoutVisibility 0')\n" },
    )
}

/// Files in a folder.
fn count_files(dir: &Path) -> usize {
    std::fs::read_dir(dir).map(|r| r.flatten().filter(|e| e.path().is_file()).count()).unwrap_or(0)
}

/// The last lines of a log that say an error, or the last few lines when none does.
fn log_tail(log: &Path) -> String {
    let text = std::fs::read_to_string(log).unwrap_or_default();
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let errors: Vec<&str> = lines.iter().copied().filter(|l| l.contains("Error") || l.contains("error:")).collect();
    let pick = if errors.is_empty() { &lines[lines.len().saturating_sub(3)..] } else { &errors[errors.len().saturating_sub(3)..] };
    pick.join(" / ")
}

/// The hidden folder a run works in, removed when the run is over whatever happened.
struct Stage(PathBuf);

impl Drop for Stage {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Runs the playblast over `frames` (its own when None). Returns the files written.
pub(crate) fn run(s: &mut Session, id: NodeId, frames: Option<Frames>) -> CmdResult<Vec<Value>> {
    let name = s.graph.path(id);
    let range = frames.unwrap_or_else(|| pipeline::frame_range(s, id));
    let list = pipeline::frames_of(range);
    let (w, h) = (int(&s.graph, id, "width"), int(&s.graph, id, "height"));
    if !(1..=MOST).contains(&w) || !(1..=MOST).contains(&h) {
        fail!("{name}: the view is {w} by {h}; each side is 1 to {MOST} pixels");
    }
    let percent = float(&s.graph, id, "percent");
    if !(percent > 0.0 && percent <= 100.0) {
        fail!("{name}: percent is {}; it is more than 0 and at most 100", number_text(percent));
    }
    let movie = movie(&s.graph, id);
    if movie && crate::panel_cmds::find_program("ffmpeg").is_none() {
        fail!("{name}: a movie needs ffmpeg, and there is none on the PATH. Install it, or set format to image.");
    }
    let camera = camera(s, id, &name)?;
    let base = base(s, id);
    let Some(stem) = base.file_name().map(|x| x.to_string_lossy().into_owned()).filter(|x| !x.is_empty()) else { fail!("{name}: {} names no file", pipeline::slashed(&base)) };
    let dir = base.parent().map(Path::to_path_buf).unwrap_or_default();
    std::fs::create_dir_all(&dir).map_err(|e| CommandError::new(format!("{name}: {}: {e}", pipeline::slashed(&dir))))?;
    // Display before anything is written: a run that cannot draw says so and leaves nothing.
    let xvfb = if has_display() {
        None
    } else {
        match crate::panel_cmds::find_program("xvfb-run") {
            Some(p) => Some(p),
            None => fail!("{name}: a playblast is drawn in a window, and there is no display here (DISPLAY is not set) and no xvfb-run to make one. Run it where there is a display, or install xvfb-run."),
        }
    };
    let prefix = format!(".{stem}.playblast-");
    crate::copy_out::clear_left_behind(&dir, &prefix);
    let stage = Stage(dir.join(format!("{prefix}{}", std::process::id())));
    let _ = std::fs::remove_dir_all(&stage.0);
    let out = stage.0.join("frames");
    std::fs::create_dir_all(&out).map_err(|e| CommandError::new(format!("{name}: {}: {e}", pipeline::slashed(&out))))?;
    // The scene as it is, written as an export is: its name, type and unsaved state stay.
    let copy = stage.0.join("scene.ma");
    aztek_scene::ma_file::write_file(s, &pipeline::slashed(&copy), aztek_scene::ma_file::Format::Ma, None).map_err(|e| CommandError::new(format!("{name}: the scene's copy: {e}")))?;
    let compression = compression(&s.graph, id);
    let padding = int(&s.graph, id, "framePadding").clamp(1, 16);
    let target = out.join(&stem);
    let movie_target = movie_file(&target);
    let mut call = vec![
        format!("filename={}", py(&pipeline::slashed(if movie { &movie_target } else { &target }))),
        format!("format={}", py(if movie { "movie" } else { "image" })),
        format!("compression={}", py(compression)),
        format!("widthHeight=[{w}, {h}]"),
        format!("percent={}", number_text(percent)),
        format!("quality={}", int(&s.graph, id, "quality").clamp(0, 100)),
        format!("framePadding={padding}"),
        format!("showOrnaments={}", if int(&s.graph, id, "showOrnaments") != 0 { "True" } else { "False" }),
        "viewer=False".into(),
        "forceOverwrite=True".into(),
        "throwOnError=True".into(),
    ];
    if range.2 == 1.0 {
        call.push(format!("startTime={}, endTime={}", number_text(range.0), number_text(range.1)));
    } else {
        call.push(format!("frame=[{}]", list.iter().map(|f| number_text(*f)).collect::<Vec<_>>().join(", ")));
    }
    let project = project_dir(s, "");
    let project = project.is_dir().then(|| pipeline::slashed(&project));
    let script = stage.0.join("playblast.py");
    std::fs::write(&script, worker_script(project.as_deref(), &pipeline::slashed(&copy), &camera, &call.join(", "), int(&s.graph, id, "showOrnaments") != 0)).map_err(|e| CommandError::new(format!("{name}: {e}")))?;
    let log = stage.0.join("worker.log");
    let log_file = std::fs::File::create(&log).map_err(|e| CommandError::new(format!("{name}: {e}")))?;
    let err_file = log_file.try_clone().map_err(|e| CommandError::new(format!("{name}: {e}")))?;
    let size = format!("{w}x{h}");
    let program = program();
    let mut cmd = match &xvfb {
        Some(x) => {
            let mut c = std::process::Command::new(x);
            c.args(["-a", "-s", &format!("-screen 0 {}x{}x24", w + 200, h + 300), &program]);
            c
        }
        None => std::process::Command::new(&program),
    };
    cmd.args(["--view-only", &size, "--script", &pipeline::slashed(&script)]).stdin(std::process::Stdio::null()).stdout(log_file).stderr(err_file);
    // The process answers to nothing of this one's: not the script history echo, not a batch's flags.
    cmd.env_remove("AZTEK_ECHO");
    let mut child = cmd.spawn().map_err(|e| CommandError::new(format!("{name}: {program} could not be started to draw the frames: {e}")))?;
    aztek_scene::sys_misc::print(format!("// {name}: drawing {} frame{} through {camera} at {size} in a process of its own //", list.len(), if list.len() == 1 { "" } else { "s" }));
    let stall = float(&s.graph, id, "stallTimeout");
    let stall = (stall > 0.0).then(|| Duration::from_secs_f64(stall));
    let mut seen = 0usize;
    let mut since = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) => {}
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                fail!("{name}: the drawing process: {e}");
            }
        }
        let now = count_files(&out);
        if now != seen {
            seen = now;
            since = Instant::now();
        }
        if let Some(limit) = stall {
            if since.elapsed() >= limit {
                let _ = child.kill();
                let _ = child.wait();
                fail!("{name}: the drawing process wrote no frame in {} seconds and was ended ({} of {} written). Raise stallTimeout if it is only slow.", number_text(limit.as_secs_f64()), seen, list.len());
            }
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    if !status.success() {
        let why = log_tail(&log);
        let how = match status.code() {
            Some(2) => "the scene's copy did not open".to_string(),
            Some(3) => "the playblast failed".to_string(),
            Some(c) => format!("it ended with code {c}"),
            None => "it was ended from outside (or ran out of memory)".to_string(),
        };
        fail!("{name}: the drawing process wrote no playblast: {how}{}", if why.is_empty() { String::new() } else { format!(": {why}") });
    }
    // Everything there, or nothing moved.
    let made: Vec<(PathBuf, PathBuf)> = if movie {
        vec![(movie_target.clone(), movie_file(&base))]
    } else {
        list.iter().map(|f| {
            let leaf = format!("{stem}.{:0width$}.{compression}", f.round() as i64, width = padding as usize);
            (out.join(&leaf), dir.join(&leaf))
        })
        .collect()
    };
    let missing = made.iter().filter(|(from, _)| !from.is_file()).count();
    if missing > 0 {
        fail!("{name}: the drawing process wrote {} of {} {}; nothing was put in place", made.len() - missing, made.len(), if movie { "movie" } else { "frames" });
    }
    let mut written = Vec::new();
    for (from, to) in &made {
        if std::fs::rename(from, to).is_err() {
            let _ = std::fs::remove_file(to);
            std::fs::rename(from, to).or_else(|_| std::fs::copy(from, to).map(|_| ())).map_err(|e| CommandError::new(format!("{name}: {}: {e}", pipeline::slashed(to))))?;
        }
        written.push(json!(pipeline::slashed(to)));
    }
    Ok(written)
}

/// The line under the node in the Context View: what it writes, the camera, the size and the frames.
pub(crate) fn summary(g: &Graph, id: NodeId) -> String {
    let file = string(g, id, "file");
    let leaf = g.node(id).map(|n| n.name().to_string()).unwrap_or_default();
    let shown = if file.trim().is_empty() { leaf } else { Path::new(file.trim()).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or(file) };
    let what = if movie(g, id) { format!("{} movie", movie_file(Path::new(&shown)).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or(shown)) } else { format!("{shown}.#.{}", compression(g, id)) };
    let camera = string(g, id, "camera");
    let camera = if camera.trim().is_empty() { "the scene's camera".to_string() } else { camera.trim().to_string() };
    let when = if int(g, id, "useTimeSlider") != 0 {
        "the time slider's frames".to_string()
    } else {
        format!("frames {} to {}", number_text(float(g, id, "startFrame")), number_text(float(g, id, "endFrame")))
    };
    format!("{what} through {camera}, {}x{}, {when}", int(g, id, "width"), int(g, id, "height"))
}
