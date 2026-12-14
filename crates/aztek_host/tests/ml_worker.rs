//! A model run is done by a worker process, and nothing that happens to the worker ends Aztek or changes the scene
//! beyond the node's status: a worker ended half way as the system ends one that ran out of memory, an error inside
//! the run, a worker that never answers, a run cancelled, a run too large for the memory there is, a worker program
//! that is missing.
//!
//! No model is fetched: `aztek_ml::tiny` writes a very small one. The worker program is built by cargo the first
//! time a test here needs it (`cargo build -p aztek_ml --bin aztek-ml-worker`), unless `AZTEK_ML_WORKER` names one.

use aztek_host::context_graph::network;
use aztek_host::{ml, Core};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Once;
use std::time::{Duration, Instant};

/// Sees to it that the worker program is where the host looks for it: beside the test programs' folder.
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

fn folder(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("aztek-ml-worker-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn mel_path(p: &std::path::Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

/// A scene with the small model and a node that asks it for `tokens` pieces of text.
fn scene(name: &str, tokens: usize) -> (Core, PathBuf) {
    worker();
    let dir = folder(name);
    aztek_ml::tiny::write_text_model(&dir.join("model"), 7).unwrap();
    let mut c = Core::new();
    c.mel_checked(&format!(
        "createNode -n small azModel; setAttr -type \"string\" small.file \"{}\"; createNode -n ask azInfer; connectAttr small.message ask.model[0]; \
         setAttr ask.maxTokens {tokens}; setAttr -type \"string\" ask.prompt \"a wall of red bricks\";",
        mel_path(&dir.join("model"))
    ))
    .unwrap();
    (c, dir)
}

fn text(c: &mut Core, plug: &str) -> String {
    c.mel_checked(&format!("getAttr {plug}")).unwrap().as_str().unwrap_or("").to_string()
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

fn log(c: &mut Core) -> Vec<(String, i64)> {
    c.take_log().as_array().into_iter().flatten().map(|l| (l["text"].as_str().unwrap_or("").to_string(), l["kind"].as_i64().unwrap_or(0))).collect()
}

/// Waits until the run's worker has said how far it is at least once, so that what follows meets it half way.
fn until_under_way(c: &mut Core, node: &str) {
    let start = Instant::now();
    loop {
        let going = c.mel_checked("mlPoll").unwrap();
        if going.as_array().unwrap().iter().any(|l| l.as_str().unwrap().starts_with(&format!("{node}: writing"))) {
            return;
        }
        assert!(start.elapsed() < Duration::from_secs(60), "{node} never got under way: {going}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn button(c: &Core, node: &str) -> Value {
    let v = network(c, &json!({"context": "ml"}).to_string());
    let found = v["nodes"].as_array().unwrap().iter().find(|n| n["id"] == node).unwrap().clone();
    found["actions"][0].clone()
}

/// Checks that this host has no worker left, and that the processes named have ended and been waited for.
fn gone(pids: &[u32]) {
    let start = Instant::now();
    // A process that has ended and was waited for has no entry any more (Linux; elsewhere the host's list is the check).
    let there = |pid: &u32| cfg!(target_os = "linux") && std::path::Path::new(&format!("/proc/{pid}")).exists();
    while !ml::worker_ids().is_empty() || pids.iter().any(there) {
        assert!(start.elapsed() < Duration::from_secs(10), "a worker is still there: {:?} {pids:?}", ml::worker_ids());
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_run_is_done_by_a_worker_and_comes_back() {
    let (mut c, dir) = scene("comes-back", 12);
    assert_eq!(c.mel_checked("mlRun ask").unwrap(), "running");
    assert_eq!(text(&mut c, "ask.status"), "running");
    let lines = until_quiet(&mut c);
    assert_eq!(text(&mut c, "ask.status"), "done");
    let answer = text(&mut c, "ask.text");
    assert_eq!(answer.split_whitespace().count(), 12, "{answer}");
    assert!(lines.iter().any(|(t, k)| t.starts_with("// mlRun: ask: done in ") && *k != 2), "{lines:?}");
    gone(&[]);
    // Asked to wait, the same worker does it, and the same seed gives the same answer.
    assert_eq!(c.mel_checked("mlRun -wait ask").unwrap().as_str().unwrap(), answer);
    assert_eq!(text(&mut c, "ask.status"), "done");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_worker_ended_by_the_system_is_a_failed_run_and_nothing_more() {
    if !cfg!(unix) {
        return;
    }
    let (mut c, dir) = scene("killed", 8000);
    ml::worker_env("AZTEK_ML_WORKER_FAULT", "slow");
    c.mel_checked("setAttr -type \"string\" ask.text \"what was here before\"; polyCube -n box;").unwrap();
    c.mel_checked("mlRun ask").unwrap();
    until_under_way(&mut c, "ask");
    // As the system ends the process that took the memory: at once, with no word.
    let pids = ml::worker_ids();
    assert_eq!(pids.len(), 1);
    assert!(std::process::Command::new("kill").args(["-9", &pids[0].to_string()]).status().unwrap().success());
    let lines = until_quiet(&mut c);
    let status = text(&mut c, "ask.status");
    assert!(status.starts_with("failed: the system ended the worker, which it does when the machine runs out of memory"), "{status}");
    assert!(lines.iter().any(|(t, k)| t.starts_with("// Error: mlRun: ask: the run failed: the system ended the worker") && *k == 2), "{lines:?}");
    // The scene is as it was, and Aztek works on.
    assert_eq!(text(&mut c, "ask.text"), "what was here before");
    assert_eq!(c.mel_checked("polyEvaluate -f box").unwrap(), 6);
    assert_eq!(button(&c, "ask"), json!(["Run", "mlRun ask"]));
    // And the node runs again.
    ml::worker_env("AZTEK_ML_WORKER_FAULT", "");
    c.mel_checked("setAttr ask.maxTokens 6;").unwrap();
    assert_eq!(c.mel_checked("mlRun -wait ask").unwrap().as_str().unwrap().split_whitespace().count(), 6);
    assert_eq!(text(&mut c, "ask.status"), "done");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn an_error_inside_a_run_is_its_status_and_a_line() {
    for (fault, want) in [
        ("panic", "failed: an error inside the run (a fault asked for by AZTEK_ML_WORKER_FAULT)"),
        ("abort", if cfg!(unix) { "failed: the worker ran out of memory: memory allocation of 1099511627776 bytes failed" } else { "failed: the worker stopped on an error inside it" }),
        ("exit", "failed: the worker stopped on an error inside it (code 3)"),
    ] {
        let (mut c, dir) = scene(&format!("fault-{fault}"), 40);
        ml::worker_env("AZTEK_ML_WORKER_FAULT", fault);
        c.mel_checked("mlRun ask").unwrap();
        let lines = until_quiet(&mut c);
        let status = text(&mut c, "ask.status");
        assert!(status.starts_with(want), "{fault}: {status}");
        assert!(lines.iter().any(|(t, k)| t.starts_with("// Error: mlRun: ask: the run failed: ") && *k == 2), "{fault}: {lines:?}");
        assert_eq!(text(&mut c, "ask.text"), "", "{fault}: nothing was written");
        // Waited for, the command's own error says it, once.
        let e = c.mel_checked("mlRun -wait ask").unwrap_err();
        assert!(e.contains("ask: the run failed: "), "{fault}: {e}");
        c.idle();
        assert!(!log(&mut c).iter().any(|(t, _)| t.starts_with("// Error: mlRun: ask")), "{fault}: said twice");
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn what_a_worker_writes_that_is_not_an_answer_means_nothing() {
    let (mut c, dir) = scene("garbage", 10);
    ml::worker_env("AZTEK_ML_WORKER_FAULT", "garbage");
    let answer = c.mel_checked("mlRun -wait ask").unwrap();
    assert_eq!(answer.as_str().unwrap().split_whitespace().count(), 10);
    assert_eq!(text(&mut c, "ask.status"), "done");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_run_is_cancelled_also_when_its_worker_never_answers() {
    for fault in ["slow", "hang"] {
        let (mut c, dir) = scene(&format!("cancel-{fault}"), 8000);
        ml::worker_env("AZTEK_ML_WORKER_FAULT", fault);
        assert!(c.mel_checked("mlRun -cancel ask").unwrap_err().contains("it is not running"));
        c.mel_checked("mlRun ask").unwrap();
        if fault == "slow" {
            until_under_way(&mut c, "ask");
        }
        assert!(c.mel_checked("mlRun ask").unwrap_err().contains("already running"), "one run of a node at a time");
        assert_eq!(button(&c, "ask"), json!(["Cancel", "mlRun -cancel ask"]));
        let pids = ml::worker_ids();
        let start = Instant::now();
        assert_eq!(c.mel_checked("mlRun -cancel ask").unwrap(), "cancelled");
        let lines = until_quiet(&mut c);
        assert!(start.elapsed() < Duration::from_secs(10), "{fault}: cancelling took {:?}", start.elapsed());
        assert_eq!(text(&mut c, "ask.status"), "cancelled", "{fault}");
        assert_eq!(text(&mut c, "ask.text"), "", "{fault}");
        assert!(lines.iter().any(|(t, k)| t == "// mlRun: ask: cancelled //" && *k != 2), "{fault}: {lines:?}");
        assert_eq!(button(&c, "ask"), json!(["Run", "mlRun ask"]));
        // The worker is gone, not left behind.
        assert_eq!(pids.len(), 1);
        gone(&pids);
        assert!(c.mel_checked("mlRun -cancel ask").unwrap_err().contains("it is not running"), "cancelling twice is an error, not a crash");
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn a_run_too_large_for_the_memory_is_not_started() {
    let (mut c, dir) = scene("memory", 10);
    ml::pretend_free_memory(Some(64 * 1024 * 1024));
    let e = c.mel_checked("mlRun ask").unwrap_err();
    assert!(e.contains("ask: it needs about 257 MB of memory and 64 MB is free") && e.contains("Nothing was started"), "{e}");
    assert!(ml::worker_ids().is_empty(), "no worker was started");
    let status = text(&mut c, "ask.status");
    assert!(status.starts_with("failed: it needs about 257 MB of memory and 64 MB is free"), "{status}");
    assert_eq!(text(&mut c, "ask.text"), "");
    assert_eq!(button(&c, "ask"), json!(["Run", "mlRun ask"]));
    // Forced, it runs: the estimate is a guard, not a wall.
    assert_eq!(c.mel_checked("mlRun -wait -force ask").unwrap().as_str().unwrap().split_whitespace().count(), 10);
    // With the memory there, it runs unasked.
    ml::pretend_free_memory(Some(8 * 1024 * 1024 * 1024));
    assert!(c.mel_checked("mlRun -wait ask").is_ok());
    ml::pretend_free_memory(None);
    assert!(ml::free_memory().is_some_and(|b| b > 0), "the system says what is free");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_missing_worker_program_is_an_error_that_says_so() {
    let (mut c, dir) = scene("no-program", 10);
    ml::worker_env("AZTEK_ML_WORKER", &mel_path(&dir.join("not-there")));
    let e = c.mel_checked("mlRun ask").unwrap_err();
    assert!(e.contains("the worker program AZTEK_ML_WORKER names is not there"), "{e}");
    assert!(text(&mut c, "ask.status").starts_with("failed: the worker program"));
    // A file that is no program at all.
    std::fs::write(dir.join("not-a-program"), b"not a program").unwrap();
    ml::worker_env("AZTEK_ML_WORKER", &mel_path(&dir.join("not-a-program")));
    let e = c.mel_checked("mlRun -wait ask").unwrap_err();
    assert!(e.contains("the worker program could not be started"), "{e}");
    assert_eq!(c.mel_checked("polyCube -n stillHere").unwrap().as_array().unwrap()[0], "stillHere");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_node_deleted_or_a_scene_closed_ends_its_run() {
    // The node deleted while it runs.
    let (mut c, dir) = scene("deleted", 8000);
    ml::worker_env("AZTEK_ML_WORKER_FAULT", "slow");
    c.mel_checked("mlRun ask").unwrap();
    until_under_way(&mut c, "ask");
    c.mel_checked("delete ask;").unwrap();
    let lines = until_quiet(&mut c);
    assert!(lines.iter().any(|(t, _)| t == "// mlRun: ask: cancelled, the node is gone //"), "{lines:?}");
    assert!(!lines.iter().any(|(_, k)| *k == 2), "{lines:?}");
    // Undo brings the node back as it was before its run ended.
    c.mel_checked("undo;").unwrap();
    assert_eq!(text(&mut c, "ask.text"), "");
    // Another scene, with a node of the same name: the first scene's run does not land in it.
    c.mel_checked("mlRun ask").unwrap();
    until_under_way(&mut c, "ask");
    c.mel_checked("file -f -new; createNode -n ask azInfer;").unwrap();
    let lines = until_quiet(&mut c);
    assert_eq!(text(&mut c, "ask.text"), "");
    assert_eq!(text(&mut c, "ask.status"), "");
    assert!(!lines.iter().any(|(_, k)| *k == 2), "{lines:?}");
    gone(&[]);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn two_nodes_run_at_once_and_one_failing_leaves_the_other() {
    let (mut c, dir) = scene("two", 30);
    c.mel_checked("createNode -n other azInfer; connectAttr small.message other.model[0]; setAttr other.maxTokens 20; setAttr -type \"string\" other.prompt \"the sky is blue\";").unwrap();
    c.mel_checked("mlRun ask; mlRun other;").unwrap();
    c.mel_checked("mlRun -cancel other;").unwrap();
    until_quiet(&mut c);
    assert_eq!(text(&mut c, "ask.status"), "done");
    assert_eq!(text(&mut c, "ask.text").split_whitespace().count(), 30);
    assert_eq!(text(&mut c, "other.status"), "cancelled");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn what_cannot_run_says_why_before_any_worker_starts() {
    let (mut c, dir) = scene("refused", 10);
    c.mel_checked("setAttr -type \"string\" ask.prompt \"   \";").unwrap();
    assert!(c.mel_checked("mlRun ask").unwrap_err().contains("its prompt is empty"));
    c.mel_checked("setAttr -type \"string\" ask.prompt \"a cube\"; setAttr -type \"string\" small.file \"/no/such/folder\";").unwrap();
    assert!(c.mel_checked("mlRun ask").is_err());
    // A model whose file went away between the look and the run: the worker says so, and that is the status.
    c.mel_checked(&format!("setAttr -type \"string\" small.file \"{}\";", mel_path(&dir.join("model")))).unwrap();
    std::fs::write(dir.join("model/model.safetensors"), b"not a model any more").unwrap();
    assert!(c.mel_checked("mlRun -wait ask").is_err());
    assert_eq!(c.mel_checked("polyCube -n stillHere").unwrap().as_array().unwrap()[0], "stillHere");
    let _ = std::fs::remove_dir_all(dir);
}
