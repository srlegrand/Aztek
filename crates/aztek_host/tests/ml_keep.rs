//! The worker of the last run that ended well is kept with its model loaded, so the next run of that model does not
//! load it again, and it is ended when its memory is wanted: another model is run, the machine runs short, the user
//! asks. A kept worker that goes missing is no error. What is kept is one worker for the whole program.
//!
//! No model is fetched: `aztek_ml::tiny` writes very small ones. The tests here take turns, since each looks at the
//! one worker the program keeps.

use aztek_host::context_graph::network;
use aztek_host::{ml, Core};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, Once};
use std::time::{Duration, Instant};

fn worker() {
    static BUILT: Once = Once::new();
    BUILT.call_once(|| {
        if std::env::var_os("AZTEK_ML_WORKER").is_some() {
            return;
        }
        let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
        let mut build = std::process::Command::new(cargo);
        build.args(["build", "-p", "aztek_ml", "--bin", "aztek-ml-worker"]);
        if !cfg!(debug_assertions) {
            build.arg("--release");
        }
        assert!(build.status().expect("cargo builds the worker").success(), "the worker program did not build");
    });
}

/// One test at a time, and nothing kept from the one before.
fn turn() -> MutexGuard<'static, ()> {
    static TURN: Mutex<()> = Mutex::new(());
    let guard = TURN.lock().unwrap_or_else(|e| e.into_inner());
    ml::keep_while_free(Some(0), Duration::from_secs(2));
    ml::unload();
    nothing_kept();
    guard
}

fn folder(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("aztek-ml-keep-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn mel_path(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

/// A scene with two small models, `small` and `other`, and a node `ask` wired to the first.
fn scene(name: &str, tokens: usize) -> (Core, PathBuf) {
    worker();
    let dir = folder(name);
    aztek_ml::tiny::write_text_model(&dir.join("model"), 7).unwrap();
    aztek_ml::tiny::write_text_model(&dir.join("other"), 8).unwrap();
    let mut c = Core::new();
    c.mel_checked(&format!(
        "createNode -n small azModel; setAttr -type \"string\" small.file \"{}\"; createNode -n other azModel; setAttr -type \"string\" other.file \"{}\"; \
         createNode -n ask azInfer; connectAttr small.message ask.model[0]; setAttr ask.maxTokens {tokens}; setAttr -type \"string\" ask.prompt \"a wall of red bricks\"; \
         createNode -n askOther azInfer; connectAttr other.message askOther.model[0]; setAttr askOther.maxTokens {tokens}; setAttr -type \"string\" askOther.prompt \"a wall of red bricks\";",
        mel_path(&dir.join("model")),
        mel_path(&dir.join("other"))
    ))
    .unwrap();
    (c, dir)
}

fn text(c: &mut Core, plug: &str) -> String {
    c.mel_checked(&format!("getAttr {plug}")).unwrap().as_str().unwrap_or("").to_string()
}

fn log(c: &mut Core) -> Vec<(String, i64)> {
    c.take_log().as_array().into_iter().flatten().map(|l| (l["text"].as_str().unwrap_or("").to_string(), l["kind"].as_i64().unwrap_or(0))).collect()
}

/// The idle step, as the shell takes it, until nothing is going on. Returns the lines the script history got.
fn until_quiet(c: &mut Core) -> Vec<(String, i64)> {
    let start = Instant::now();
    let mut lines = Vec::new();
    loop {
        c.idle();
        lines.extend(log(c));
        if !ml::busy() || c.mel_checked("mlPoll").unwrap().as_array().is_none_or(|a| a.is_empty()) {
            c.idle();
            lines.extend(log(c));
            return lines;
        }
        assert!(start.elapsed() < Duration::from_secs(120), "still going after two minutes: {:?}", c.mel_checked("mlPoll"));
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// A run from the button's command, to its end. Returns the line that says how it ended.
fn run(c: &mut Core, node: &str) -> String {
    assert_eq!(c.mel_checked(&format!("mlRun {node}")).unwrap(), "running");
    let lines = until_quiet(c);
    lines.iter().map(|(t, _)| t.clone()).find(|t| t.starts_with(&format!("// mlRun: {node}: ")) || t.starts_with(&format!("// Error: mlRun: {node}: "))).unwrap_or_else(|| panic!("{node}: no line says how it ended: {lines:?}"))
}

fn there(pid: u32) -> bool {
    cfg!(target_os = "linux") && Path::new(&format!("/proc/{pid}")).exists()
}

fn until(what: &str, mut done: impl FnMut() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < Duration::from_secs(10), "{what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn nothing_kept() {
    until("a worker is still kept", || ml::kept().is_empty());
}

/// The one model kept loaded.
fn kept_one() -> ml::Kept {
    let mut kept = Vec::new();
    until("one worker should be kept", || {
        kept = ml::kept();
        kept.len() == 1
    });
    kept.remove(0)
}

fn model_node(c: &Core, node: &str) -> Value {
    let v = network(c, &json!({"context": "ml"}).to_string());
    v["nodes"].as_array().unwrap().iter().find(|n| n["id"] == node).unwrap().clone()
}

#[test]
fn a_second_run_of_a_model_does_not_load_it_again() {
    let _turn = turn();
    let (mut c, dir) = scene("second", 12);
    assert_eq!(c.mel_checked("mlRun -loaded").unwrap(), json!([]));
    let first = run(&mut c, "ask");
    assert!(first.starts_with("// mlRun: ask: done in ") && !first.contains("loaded already"), "{first}");
    let answer = text(&mut c, "ask.text");
    let kept = kept_one();
    assert_eq!((kept.kind.as_str(), kept.model.as_path()), ("text", dir.join("model").as_path()));
    assert!(kept.held > 0 || !cfg!(target_os = "linux"), "Linux says what the kept worker holds");
    let listed = c.mel_checked("mlRun -loaded").unwrap();
    assert_eq!(listed.as_array().unwrap().len(), 1);
    assert!(listed[0].as_str().unwrap().starts_with(&format!("{}|text|", mel_path(&dir.join("model")))), "{listed}");
    // The same worker does the second run, says the model was there, and writes what a model just loaded writes.
    c.mel_checked("setAttr -type \"string\" ask.text \"\";").unwrap();
    let second = run(&mut c, "ask");
    assert!(second.starts_with("// mlRun: ask: done in ") && second.ends_with(", the model was loaded already //"), "{second}");
    assert_eq!(text(&mut c, "ask.text"), answer);
    assert_eq!(kept_one().pid, kept.pid);
    // Waited for, and from another node on the same model: the same worker still.
    c.mel_checked("createNode -n again azInfer; connectAttr small.message again.model[0]; setAttr again.maxTokens 12; setAttr -type \"string\" again.prompt \"a wall of red bricks\";").unwrap();
    assert_eq!(c.mel_checked("mlRun -wait again").unwrap().as_str().unwrap(), answer);
    assert_eq!(kept_one().pid, kept.pid);
    // The view says so on the model, and offers to let it go.
    let node = model_node(&c, "small");
    assert!(node["info"].as_str().unwrap().starts_with("loaded, text: "), "{node}");
    assert_eq!(node["actions"], json!([["Read", "modelLoad small"], ["Unload", "mlRun -unload"]]));
    assert!(!model_node(&c, "other")["info"].as_str().unwrap().contains("loaded"));
    assert_eq!(model_node(&c, "other")["actions"], json!([["Read", "modelLoad other"]]));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn another_model_run_lets_the_kept_one_go() {
    let _turn = turn();
    let (mut c, dir) = scene("another", 10);
    run(&mut c, "ask");
    let first = kept_one();
    let line = run(&mut c, "askOther");
    assert!(!line.contains("loaded already"), "{line}");
    assert_ne!(text(&mut c, "askOther.text"), text(&mut c, "ask.text"), "the other model's own answer");
    let second = kept_one();
    assert_ne!(second.pid, first.pid);
    assert_eq!(second.model, dir.join("other"));
    until("the first worker should be gone", || !there(first.pid));
    // And back: the first model is loaded again, by a third worker, and one is kept.
    let line = run(&mut c, "ask");
    assert!(!line.contains("loaded already"), "{line}");
    assert_eq!(kept_one().model, dir.join("model"));
    until("the second worker should be gone", || !there(second.pid));
    // Both at once: each has a worker while it runs, and one is kept afterwards.
    c.mel_checked("setAttr ask.maxTokens 200; setAttr askOther.maxTokens 200;").unwrap();
    c.mel_checked("mlRun ask; mlRun askOther;").unwrap();
    until_quiet(&mut c);
    assert_eq!((text(&mut c, "ask.status"), text(&mut c, "askOther.status")), ("done".into(), "done".into()));
    kept_one();
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn unload_ends_the_kept_worker_and_the_next_run_loads_again() {
    let _turn = turn();
    let (mut c, dir) = scene("unload", 10);
    assert_eq!(c.mel_checked("mlRun -unload").unwrap(), 0, "nothing kept, nothing ended, no error");
    run(&mut c, "ask");
    let kept = kept_one();
    assert_eq!(c.mel_checked("mlRun -unload").unwrap(), 1);
    assert_eq!(c.mel_checked("mlRun -unload").unwrap(), 0, "twice is nothing more");
    nothing_kept();
    until("the worker should be gone", || !there(kept.pid));
    assert_eq!(c.mel_checked("mlRun -loaded").unwrap(), json!([]));
    c.idle();
    assert!(!model_node(&c, "small")["info"].as_str().unwrap().contains("loaded"));
    let line = run(&mut c, "ask");
    assert!(line.starts_with("// mlRun: ask: done in ") && !line.contains("loaded already"), "{line}");
    // A run that is going is not what -unload ends.
    ml::worker_env("AZTEK_ML_WORKER_FAULT", "slow");
    c.mel_checked("setAttr ask.maxTokens 8000; mlRun ask;").unwrap();
    assert_eq!(c.mel_checked("mlRun -unload").unwrap(), 0);
    assert_eq!(ml::worker_ids().len(), 1);
    c.mel_checked("mlRun -cancel ask;").unwrap();
    until_quiet(&mut c);
    ml::worker_env("AZTEK_ML_WORKER_FAULT", "");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_kept_worker_that_is_gone_is_no_error() {
    if !cfg!(unix) {
        return;
    }
    let _turn = turn();
    let (mut c, dir) = scene("gone", 10);
    let answer = c.mel_checked("mlRun -wait ask").unwrap();
    // Ended from outside while idle, as the system ends the largest process when memory runs out. The next run
    // comes at once, before or after Aztek has seen the worker go: either way it is done, by a new worker.
    for wait in [0u64, 0, 1, 3, 10, 50] {
        let kept = kept_one();
        assert!(std::process::Command::new("kill").args(["-9", &kept.pid.to_string()]).status().unwrap().success());
        std::thread::sleep(Duration::from_millis(wait));
        let line = run(&mut c, "ask");
        assert!(line.starts_with("// mlRun: ask: done in ") && !line.contains("loaded already"), "after {wait} ms: {line}");
        assert_eq!(c.mel_checked("getAttr ask.text").unwrap(), answer);
        assert_ne!(kept_one().pid, kept.pid);
    }
    // The same with a script that waits.
    let kept = kept_one();
    assert!(std::process::Command::new("kill").args(["-9", &kept.pid.to_string()]).status().unwrap().success());
    assert_eq!(c.mel_checked("mlRun -wait ask").unwrap(), answer);
    // Gone and nothing run after it: it is forgotten, and the view stops saying loaded.
    let kept = kept_one();
    assert!(std::process::Command::new("kill").args(["-9", &kept.pid.to_string()]).status().unwrap().success());
    nothing_kept();
    c.idle();
    assert!(!model_node(&c, "small")["info"].as_str().unwrap().contains("loaded"));
    assert!(!log(&mut c).iter().any(|(_, k)| *k == 2), "no error line for a worker nobody was waiting on");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_run_cancelled_or_failed_on_the_kept_worker_keeps_nothing() {
    let _turn = turn();
    let (mut c, dir) = scene("cancelled", 10);
    ml::worker_env("AZTEK_ML_WORKER_FAULT", "slow");
    run(&mut c, "ask");
    let kept = kept_one();
    // Cancelled half way on the worker that was kept: the worker goes, as any cancelled run's does.
    c.mel_checked("setAttr ask.maxTokens 8000; mlRun ask;").unwrap();
    until("the run should be on the kept worker", || ml::worker_ids() == vec![kept.pid]);
    assert_eq!(ml::kept(), vec![], "at work, it is not kept idle");
    assert_eq!(c.mel_checked("mlRun -cancel ask").unwrap(), "cancelled");
    let lines = until_quiet(&mut c);
    assert!(lines.iter().any(|(t, _)| t == "// mlRun: ask: cancelled //"), "{lines:?}");
    until("the cancelled worker should be gone", || !there(kept.pid));
    nothing_kept();
    // The next run loads the model again and is kept.
    c.mel_checked("setAttr ask.maxTokens 10;").unwrap();
    assert!(!run(&mut c, "ask").contains("loaded already"));
    let kept = kept_one();
    // The model's file changed for the worse under the kept worker, in a way Aztek's own look at the model does not
    // see: the worker reads the model again, fails and says why, the model that was loaded is not used in its place,
    // and nothing is kept.
    let good = std::fs::read(dir.join("model/tokenizer.json")).unwrap();
    std::thread::sleep(Duration::from_millis(20));
    std::fs::write(dir.join("model/tokenizer.json"), b"not a tokenizer any more").unwrap();
    let e = c.mel_checked("mlRun -wait ask").unwrap_err();
    assert!(e.contains("ask: the run failed: ") && e.contains("tokenizer.json"), "{e}");
    assert!(text(&mut c, "ask.status").starts_with("failed: "));
    nothing_kept();
    until("the failed worker should be gone", || !there(kept.pid));
    // Put right, it runs.
    std::fs::write(dir.join("model/tokenizer.json"), good).unwrap();
    assert!(c.mel_checked("mlRun -wait ask").is_ok());
    // A model Aztek itself sees is broken is refused before any worker hears of it, and the kept worker stays.
    let kept = kept_one();
    let good = std::fs::read(dir.join("model/model.safetensors")).unwrap();
    std::fs::write(dir.join("model/model.safetensors"), b"not a model any more").unwrap();
    assert!(c.mel_checked("mlRun -wait ask").unwrap_err().contains("not a safetensors file"));
    assert_eq!(kept_one().pid, kept.pid);
    std::fs::write(dir.join("model/model.safetensors"), good).unwrap();
    assert!(c.mel_checked("mlRun -wait ask").is_ok());
    // An error inside a run on the kept worker: failed, said once, and Aztek goes on.
    kept_one();
    ml::worker_env("AZTEK_ML_WORKER_FAULT", "panic");
    let line = run(&mut c, "ask");
    assert!(line.starts_with("// Error: mlRun: ask: the run failed: "), "{line}");
    ml::worker_env("AZTEK_ML_WORKER_FAULT", "");
    assert!(c.mel_checked("mlRun -wait ask").is_ok());
    assert_eq!(c.mel_checked("polyCube -n stillHere").unwrap().as_array().unwrap()[0], "stillHere");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_kept_worker_is_let_go_when_memory_runs_short() {
    let _turn = turn();
    let (mut c, dir) = scene("short", 10);
    run(&mut c, "ask");
    let kept = kept_one();
    // Told that any amount free is too little, the watch lets the worker go and says so.
    ml::keep_while_free(Some(u64::MAX), Duration::from_millis(20));
    nothing_kept();
    until("the worker should be gone", || !there(kept.pid));
    let mut lines = Vec::new();
    until("a line should say the model was let go", || {
        c.idle();
        lines.extend(log(&mut c));
        lines.iter().any(|(t, k)| t.starts_with(&format!("// mlRun: the model kept loaded ({})", dir.join("model").display())) && t.contains(" was let go: ") && *k != 2)
    });
    // While memory stays short each run's worker is let go after it; the runs themselves are done.
    assert!(c.mel_checked("mlRun -wait ask").is_ok());
    nothing_kept();
    ml::keep_while_free(Some(0), Duration::from_secs(2));
    // With memory there again, a worker is kept again.
    std::thread::sleep(Duration::from_millis(60));
    assert!(c.mel_checked("mlRun -wait ask").is_ok());
    kept_one();
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn what_the_kept_worker_holds_counts_as_free_for_the_next_run() {
    let _turn = turn();
    let (mut c, dir) = scene("counts", 10);
    let needs = aztek_ml::estimate::text(&dir.join("model"));
    // A megabyte short with nothing kept: refused.
    ml::pretend_free_memory(Some(needs - (1 << 20)));
    let e = c.mel_checked("mlRun ask").unwrap_err();
    assert!(e.contains("Nothing was started") && !e.contains("kept loaded"), "{e}");
    assert!(c.mel_checked("mlRun -wait -force ask").is_ok());
    let kept = kept_one();
    if kept.held >= 1 << 20 {
        // The same megabyte short with the model loaded: what the worker holds is this run's own, and it runs.
        assert!(c.mel_checked("mlRun -wait ask").is_ok());
        assert_eq!(kept_one().pid, kept.pid);
        // Another model: the kept worker would be let go for it, so its memory counts too.
        assert!(c.mel_checked("mlRun -wait askOther").is_ok());
    }
    // Far too little even so: refused with both amounts, and the kept worker stays.
    let kept = kept_one();
    ml::pretend_free_memory(Some(1 << 20));
    let e = c.mel_checked("mlRun ask").unwrap_err();
    assert!(e.contains("and 1 MB is free") && e.contains("Nothing was started"), "{e}");
    if kept.held > 0 {
        assert!(e.contains(" more with what the model kept loaded holds"), "{e}");
    }
    assert_eq!(kept_one().pid, kept.pid, "a run refused ends nothing");
    ml::pretend_free_memory(None);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_kept_worker_outlives_its_node_and_its_scene() {
    let _turn = turn();
    let (mut c, dir) = scene("outlives", 10);
    let answer = c.mel_checked("mlRun -wait ask").unwrap();
    let kept = kept_one();
    c.mel_checked("delete ask;").unwrap();
    c.idle();
    assert_eq!(kept_one().pid, kept.pid, "the model stays loaded with its node gone");
    // A new scene, the same model on disk: the first run in it finds the model loaded.
    c.mel_checked("file -f -new;").unwrap();
    c.idle();
    c.mel_checked(&format!(
        "createNode -n m azModel; setAttr -type \"string\" m.file \"{}\"; createNode -n q azInfer; connectAttr m.message q.model[0]; setAttr q.maxTokens 10; setAttr -type \"string\" q.prompt \"a wall of red bricks\";",
        mel_path(&dir.join("model"))
    ))
    .unwrap();
    let line = run(&mut c, "q");
    assert!(line.ends_with(", the model was loaded already //"), "{line}");
    assert_eq!(c.mel_checked("getAttr q.text").unwrap(), answer);
    assert_eq!(kept_one().pid, kept.pid);
    // A second Aztek in the same program (as the tests and an embedding host have) shares the one kept worker.
    let mut second = Core::new();
    second
        .mel_checked(&format!(
            "createNode -n m azModel; setAttr -type \"string\" m.file \"{}\"; createNode -n q azInfer; connectAttr m.message q.model[0]; setAttr q.maxTokens 10; setAttr -type \"string\" q.prompt \"a wall of red bricks\";",
            mel_path(&dir.join("model"))
        ))
        .unwrap();
    assert_eq!(second.mel_checked("mlRun -wait q").unwrap(), answer);
    assert_eq!(kept_one().pid, kept.pid);
    let _ = std::fs::remove_dir_all(dir);
}

/// Through the program itself, when `AZTEK_BIN` names one: a batch script runs a model twice, ends the kept worker
/// from outside and runs again, and when the program has ended no worker is left. In the program a write to a worker
/// that is gone must be an error it reads, not a signal that ends it: this is the test that would catch that.
#[test]
fn through_the_program_a_kept_worker_gone_ends_nothing_and_none_outlives_it() {
    let Some(bin) = std::env::var_os("AZTEK_BIN") else { return };
    if !cfg!(unix) {
        return;
    }
    let _turn = turn();
    let dir = folder("program");
    aztek_ml::tiny::write_text_model(&dir.join("model"), 7).unwrap();
    let script = format!(
        r#"import os, signal, time
import maya.cmds as cmds
cmds.createNode('azModel', name='small')
cmds.setAttr('small.file', r'{model}', type='string')
cmds.createNode('azInfer', name='ask')
cmds.connectAttr('small.message', 'ask.model[0]')
cmds.setAttr('ask.maxTokens', 10)
cmds.setAttr('ask.prompt', 'a wall of red bricks', type='string')
first = cmds.mlRun('ask', wait=True)
kept = cmds.mlRun(loaded=True)
assert len(kept) == 1, kept
pid = int(kept[0].split('|')[3])
assert cmds.mlRun('ask', wait=True) == first
assert int(cmds.mlRun(loaded=True)[0].split('|')[3]) == pid, 'the same worker did the second run'
# The kept worker ended from outside, and time for the system to close its pipes: the next write meets a closed pipe.
os.kill(pid, signal.SIGKILL)
time.sleep(0.3)
assert cmds.mlRun('ask', wait=True) == first
last = int(cmds.mlRun(loaded=True)[0].split('|')[3])
assert last != pid
open(r'{out}', 'w').write(str(last))
"#,
        model = mel_path(&dir.join("model")),
        out = mel_path(&dir.join("pid.txt"))
    );
    std::fs::write(dir.join("keep.py"), script).unwrap();
    let out = std::process::Command::new(bin).args(["--batch", "--script"]).arg(dir.join("keep.py")).env_remove("DISPLAY").env_remove("WAYLAND_DISPLAY").output().unwrap();
    assert_eq!(out.status.code(), Some(0), "{}\n{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    let pid: u32 = std::fs::read_to_string(dir.join("pid.txt")).unwrap().trim().parse().unwrap();
    // Aztek has closed: the worker it kept ends with it, with no one to end it.
    until("the kept worker should end when the program does", || !there(pid));
    let _ = std::fs::remove_dir_all(dir);
}

/// With real models at hand (`AZTEK_TEST_MODELS`, the folder `modelFetch` fills): a picture model's largest part
/// stays loaded, the second picture is the same picture for the same seed and holds no more memory at its most than
/// the first did, and a text model after it lets the picture model go.
#[test]
fn a_real_picture_model_stays_loaded_and_draws_the_same_picture() {
    let Some(models) = std::env::var_os("AZTEK_TEST_MODELS").map(PathBuf::from) else { return };
    let model = models.join("stable-diffusion-v1-5--stable-diffusion-v1-5");
    if !model.join("unet").is_dir() {
        eprintln!("skipped: no Stable Diffusion 1.x model in AZTEK_TEST_MODELS");
        return;
    }
    let _turn = turn();
    worker();
    let dir = folder("picture");
    let mut c = Core::new();
    c.mel_checked(&format!(
        "createNode -n sd azModel; setAttr -type \"string\" sd.file \"{}\"; \
         createNode -n one azInfer; connectAttr sd.message one.model[0]; setAttr one.width 128; setAttr one.height 128; setAttr one.steps 2; setAttr -type \"string\" one.prompt \"red bricks\"; setAttr -type \"string\" one.outputFile \"{}\"; \
         createNode -n two azInfer; connectAttr sd.message two.model[0]; setAttr two.width 128; setAttr two.height 128; setAttr two.steps 2; setAttr -type \"string\" two.prompt \"red bricks\"; setAttr -type \"string\" two.outputFile \"{}\";",
        mel_path(&model),
        mel_path(&dir.join("one.png")),
        mel_path(&dir.join("two.png"))
    ))
    .unwrap();
    let peak = |line: &str| -> f64 {
        let at = line.find(" of memory at most").unwrap_or_else(|| panic!("{line}"));
        let mut words = line[..at].rsplit(' ');
        let (unit, number) = (words.next().unwrap(), words.next().unwrap().parse::<f64>().unwrap());
        if unit == "GB" { number * 1024.0 } else { number }
    };
    let first = run(&mut c, "one");
    assert!(first.starts_with("// mlRun: one: done in ") && !first.contains("loaded already"), "{first}");
    let kept = kept_one();
    assert_eq!(kept.kind, "image");
    if cfg!(target_os = "linux") {
        assert!(kept.held > 3 << 30 && kept.held < 4 << 30, "the largest part and little else stays: {} MB", kept.held >> 20);
    }
    let second = run(&mut c, "two");
    assert!(second.ends_with(", the model was loaded already //"), "{second}");
    assert_eq!(kept_one().pid, kept.pid);
    assert_eq!(std::fs::read(dir.join("one.png")).unwrap(), std::fs::read(dir.join("two.png")).unwrap(), "the same seed and words give the same picture from a model kept loaded");
    if cfg!(target_os = "linux") {
        assert!(peak(&second) <= peak(&first) * 1.03, "no more held at most with the model kept: {first} then {second}");
    }
    // And the estimate made before the run covers what the run held.
    let estimate = aztek_ml::estimate::image(&model, 128, 128, true) as f64 / (1024.0 * 1024.0);
    if cfg!(target_os = "linux") {
        assert!(peak(&first) <= estimate && peak(&second) <= estimate, "estimated {estimate:.0} MB: {first} then {second}");
    }
    println!("{first}\n{second}");
    // A larger picture on the kept model: the part kept is the same for every size.
    c.mel_checked("setAttr two.width 192; setAttr two.height 128;").unwrap();
    assert!(run(&mut c, "two").ends_with(", the model was loaded already //"));
    // A text model run lets it go.
    aztek_ml::tiny::write_text_model(&dir.join("small"), 7).unwrap();
    c.mel_checked(&format!(
        "createNode -n small azModel; setAttr -type \"string\" small.file \"{}\"; createNode -n ask azInfer; connectAttr small.message ask.model[0]; setAttr ask.maxTokens 8; setAttr -type \"string\" ask.prompt \"a wall\";",
        mel_path(&dir.join("small"))
    ))
    .unwrap();
    run(&mut c, "ask");
    assert_eq!(kept_one().kind, "text");
    until("the picture model's worker should be gone", || !there(kept.pid));
    let _ = std::fs::remove_dir_all(dir);
}
