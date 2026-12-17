//! `azScriptOut`: a script as an output of the Compute context. Aztek's own.
//!
//! The node holds MEL or Python (`script` with `language`, or a `file`) and a frame range. `outputRun` runs it here; in
//! a job it is one task (`runs` once), a task for each share of its frames (eachTask), or the same with the script run
//! at every frame of the share (eachFrame). The script is told what it runs for through variables set before it:
//! `azOutput`, `azFirstFrame`, `azLastFrame`, `azByFrame`, `azFrame` (MEL: the same as globals, `$azOutput` and so
//! on), and says what it wrote by adding paths to `azFiles`, which is what the output returns.
//!
//! A script needs the interpreters, which the host holds and the session does not: `intercept` takes `outputRun` and
//! `computeTask` when a script is among what they would run, and hands every other output to the session's own code.

use crate::core::Core;
use crate::pipeline::{self, frames_of, int, project_dir, short, string, text, Frames, SCRIPT_OUT};
use aztek_scene::attr_defs::enum_attr;
use aztek_scene::plug::{flags, AttrDef, NodeId};
use serde_json::{json, Value};
use std::path::Path;

pub const LANGUAGES: &[&str] = &["mel", "python"];
/// How often a job runs the script, in the `runs` attr's order.
pub const RUNS: &[&str] = &["once", "eachTask", "eachFrame"];

/// The node's own attributes; the frame range's are added by the caller, as for every output.
pub(crate) fn attrs() -> Vec<AttrDef> {
    vec![
        AttrDef { flags: flags::INPUT | flags::STORABLE | flags::CODE, ..text("script", "scr", "", "The script. It reads azOutput, azFirstFrame, azLastFrame, azByFrame and azFrame (in MEL the globals $azOutput and so on) and adds the files it wrote to azFiles.") },
        short(enum_attr("language", LANGUAGES, 0, "The language of script."), "lng"),
        AttrDef { flags: flags::INPUT | flags::STORABLE | flags::FILE, ..text("file", "f", "", "A script file to run in place of script: .py is Python, any other MEL. A path that is not absolute is taken from the project's folder.") },
        short(enum_attr("runs", RUNS, 0, "once: one run over the whole range, one task in a job. eachTask: a job cuts the range into tasks and the script runs once in each, over its share. eachFrame: as eachTask, and the script runs at every frame of the share with the time set to it."), "rn"),
    ]
}

/// Whether a job runs this output as one task over its whole range.
pub(crate) fn is_one_task(g: &aztek_scene::graph::Graph, id: NodeId) -> bool {
    g.node(id).is_some_and(|n| n.ty().name == SCRIPT_OUT) && int(g, id, "runs") == 0
}

/// The node's script and whether it is Python: the file when one is named, else the text.
fn source_of(core: &mut Core, id: NodeId, name: &str) -> Result<(String, bool), String> {
    let file = string(&core.s.graph, id, "file");
    if !file.is_empty() {
        let mut path = Path::new(&file).to_path_buf();
        if path.is_relative() {
            path = project_dir(&mut core.s, "").join(path);
        }
        let source = std::fs::read_to_string(&path).map_err(|e| format!("{name}: {}: {e}", path.display()))?;
        return Ok((source, path.extension().is_some_and(|x| x.eq_ignore_ascii_case("py"))));
    }
    let source = string(&core.s.graph, id, "script");
    if source.trim().is_empty() {
        return Err(format!("{name}: it has no script and names no file"));
    }
    Ok((source, int(&core.s.graph, id, "language") == 1))
}

/// A float as both languages read it back exactly.
fn literal(f: f64) -> String {
    let t = format!("{f:?}");
    if t.contains("inf") || t.contains("NaN") {
        "0.0".into()
    } else {
        t
    }
}

/// One run of the script, with its variables set first. Gives the files the script added to azFiles.
fn run_once(core: &mut Core, name: &str, source: &str, python: bool, range: Frames, frame: f64) -> Result<Vec<String>, String> {
    let (a, b, by) = range;
    let quoted = serde_json::to_string(name).unwrap_or_default();
    let found = if python {
        let before = format!("azOutput = {quoted}\nazFirstFrame = {}\nazLastFrame = {}\nazByFrame = {}\nazFrame = {}\nazFiles = []\n", literal(a), literal(b), literal(by), literal(frame));
        crate::core::python_from_mel(core, &before)?;
        crate::core::python_from_mel(core, source)?;
        crate::core::python_from_mel(core, "[str(f) for f in azFiles]")?
    } else {
        let before = format!(
            "global string $azOutput; global float $azFirstFrame; global float $azLastFrame; global float $azByFrame; global float $azFrame; global string $azFiles[];\n$azOutput = {quoted}; $azFirstFrame = {}; $azLastFrame = {}; $azByFrame = {}; $azFrame = {}; clear($azFiles);",
            literal(a),
            literal(b),
            literal(by),
            literal(frame)
        );
        crate::mel::run_callback(core, &before)?;
        crate::mel::run_callback(core, source)?;
        crate::mel::call_for_value(core, "global string $azFiles[]; $azFiles = $azFiles;")?
    };
    Ok(match found {
        Value::Array(items) => items.into_iter().filter_map(|v| v.as_str().map(str::to_string)).collect(),
        Value::String(one) => vec![one],
        _ => Vec::new(),
    })
}

/// Runs a script output over frames (its own when None). Returns the files the script said it wrote.
pub(crate) fn run(core: &mut Core, id: NodeId, frames: Option<Frames>) -> Result<Vec<Value>, String> {
    let name = core.s.graph.path(id);
    let range = frames.unwrap_or_else(|| pipeline::frame_range(&mut core.s, id));
    let (source, python) = source_of(core, id, &name)?;
    let mut files: Vec<String> = Vec::new();
    let worded = |e: String| format!("{name}: {e}");
    if int(&core.s.graph, id, "runs") == 2 {
        // At every frame, with the time set to it; the time is put back after, as a render leaves it.
        let was = aztek_scene::anim::frame(&core.s.graph);
        let mut result = Ok(());
        for f in frames_of(range) {
            result = core.s.run("currentTime", json!({"args": [f]})).map(|_| ()).map_err(|e| e.to_string()).and_then(|()| run_once(core, &name, &source, python, range, f).map(|found| files.extend(found)));
            if result.is_err() {
                break;
            }
        }
        let _ = core.s.run("currentTime", json!({"args": [was]}));
        result.map_err(worded)?;
    } else {
        files = run_once(core, &name, &source, python, range, range.0).map_err(worded)?;
    }
    for f in &files {
        if !Path::new(f).exists() {
            log::warn!("{name}: its script names {f} in azFiles, and there is no such file");
        }
    }
    let mut seen = std::collections::HashSet::new();
    files.retain(|f| seen.insert(f.clone()));
    Ok(files.into_iter().map(Value::from).collect())
}

/// `outputRun` and `computeTask`, when a script output is among what they run: the scripts run here, where the
/// interpreters are, and the other outputs as the session runs them, in the order asked. None when no script is
/// involved (or the call is wrong: the session's command says how).
pub(crate) fn intercept(core: &mut Core, name: &str, call: &Value) -> Option<Result<Value, String>> {
    if name != "outputRun" && name != "computeTask" {
        return None;
    }
    let def = core.s.commands.find(name)?.clone();
    let mut a = aztek_ops::Args::default();
    match call.get("args") {
        Some(Value::Array(items)) => a.positional = items.clone(),
        Some(Value::Null) | None => {}
        Some(one) => a.positional = vec![one.clone()],
    }
    for f in &def.flags {
        if let Some(v) = call.get(&f.name).or_else(|| if f.short_name.is_empty() { None } else { call.get(&f.short_name) }).filter(|v| !v.is_null()) {
            a.flags.insert(f.name.clone(), v.clone());
        }
    }
    // What renders in the background, and the questions about it, are the session's.
    if a.bool("cancel") || a.bool("running") || (a.bool("background") && !aztek_core::batch_mode()) {
        return None;
    }
    let work = if name == "outputRun" { pipeline::output_work(&mut core.s, &a) } else { pipeline::task_work(&mut core.s, &a) }.ok()?;
    let is_script = |core: &Core, id: NodeId| core.s.graph.node(id).is_some_and(|n| n.ty().name == SCRIPT_OUT);
    if !work.iter().any(|(id, _)| is_script(core, *id)) {
        return None;
    }
    let mut files = Vec::new();
    let mut ran = Vec::new();
    for (id, frames) in work {
        let found = if is_script(core, id) { run(core, id, frames) } else { pipeline::run_output(&mut core.s, id, frames).map_err(|e| e.to_string()) };
        match found {
            Ok(found) => {
                crate::copy_out::note(&mut core.s, id, frames, &found, !ran.contains(&id));
                ran.push(id);
                files.extend(found);
            }
            Err(e) => return Some(Err(e)),
        }
    }
    Some(Ok(json!(files)))
}

/// The line under the node in the Context View: the language or the file, and how often it runs.
pub(crate) fn summary(g: &aztek_scene::graph::Graph, id: NodeId) -> String {
    let file = string(g, id, "file");
    let what = if !file.is_empty() {
        Path::new(&file).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or(file)
    } else if string(g, id, "script").trim().is_empty() {
        return "no script yet".into();
    } else if int(g, id, "language") == 1 {
        "Python".into()
    } else {
        "MEL".into()
    };
    let runs = match int(g, id, "runs") {
        1 => "each task",
        2 => "each frame",
        _ => "once",
    };
    format!("{what}, {runs}")
}
