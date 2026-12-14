//! The learned deformer's training is done by a worker process, and nothing that happens to the worker ends Aztek or
//! changes the scene: a worker ended half way as the system ends one that ran out of memory, an error inside the
//! training, a worker that never answers, a training cancelled, one too large for the memory there is, a worker
//! program that is missing, a deformer deleted or a scene closed while it trains.
//!
//! The worker program is built by cargo the first time a test here needs it (`cargo build -p aztek_ml --bin
//! aztek-ml-worker`), unless `AZTEK_ML_WORKER` names one. The tests go one at a time: each checks that no worker and
//! no file of poses is left behind.

use aztek_host::context_graph::network;
use aztek_host::{ml, Core};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, Once};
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

/// Where the trainings of this test program pass their files through.
fn passing() -> PathBuf {
    std::env::temp_dir().join(format!("aztek-ml-train-tests-{}", std::process::id()))
}

/// One test at a time, each from a clean start: no fault asked of the workers, the system's own count of free memory.
fn alone() -> MutexGuard<'static, ()> {
    static ONE: Mutex<()> = Mutex::new(());
    let guard = ONE.lock().unwrap_or_else(|e| e.into_inner());
    worker();
    std::env::set_var("AZTEK_ML_TRAIN_DIR", passing());
    ml::worker_env("AZTEK_ML_WORKER_FAULT", "");
    ml::pretend_free_memory(None);
    guard
}

fn mel_path(p: &std::path::Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().map(|x| x.as_str().unwrap_or("").to_string()).collect()).unwrap_or_default()
}

fn point(c: &mut Core, name: &str) -> [f64; 3] {
    let v = c.mel_checked(&format!("xform -q -ws -t {name}")).unwrap();
    let a = v.as_array().unwrap();
    [a[0].as_f64().unwrap(), a[1].as_f64().unwrap(), a[2].as_f64().unwrap()]
}

fn apart(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// How far the fast mesh is from the slow one at the frame where the slow one bulges most.
fn off(c: &mut Core) -> f64 {
    c.mel_checked("currentTime 15;").unwrap();
    apart(point(c, "fast.vtx[20]"), point(c, "slow.vtx[20]"))
}

/// Two copies of one skinned tube. The slow one also has a cluster that bulges it as the joint bends.
fn tubes() -> Core {
    let mut c = Core::new();
    c.mel_checked(
        "select -cl; joint -n root -p 0 -2 0; joint -n mid -p 0 0 0; joint -n tip -p 0 2 0; \
         polyCylinder -n fast -h 4 -sy 6 -sx 8 -r 0.5; skinCluster root mid tip fast; \
         polyCylinder -n slow -h 4 -sy 6 -sx 8 -r 0.5; skinCluster root mid tip slow; \
         select -r slow.vtx[16:39]; cluster -n bulge; \
         playbackOptions -min 1 -max 29; \
         setKeyframe -t 1 -v 0 mid.rz; setKeyframe -t 15 -v 70 mid.rz; setKeyframe -t 29 -v 0 mid.rz; \
         setKeyframe -t 1 -v 0 bulgeHandle.tx; setKeyframe -t 15 -v 0.8 bulgeHandle.tx; setKeyframe -t 29 -v 0 bulgeHandle.tx; \
         keyTangent -itt linear -ott linear mid.rz bulgeHandle.tx; select -cl; currentTime 4;",
    )
    .unwrap();
    c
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

/// Waits until the training's worker has got to its passes, so that what follows meets it half way.
fn until_under_way(c: &mut Core, node: &str) {
    let start = Instant::now();
    loop {
        let going = c.mel_checked("mlPoll").unwrap();
        if going.as_array().unwrap().iter().any(|l| l.as_str().unwrap().starts_with(&format!("{node}: training: pass"))) {
            return;
        }
        assert!(start.elapsed() < Duration::from_secs(60), "{node} never got under way: {going}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn shown(c: &Core, node: &str) -> Value {
    let v = network(c, &json!({"context": "ml"}).to_string());
    v["nodes"].as_array().unwrap().iter().find(|n| n["id"] == node).unwrap_or_else(|| panic!("{node} is not in the network: {v}")).clone()
}

/// Checks that this host has no worker left, that the processes named have ended and been waited for, and that no
/// training's folder of poses is left.
fn gone(pids: &[u32]) {
    let start = Instant::now();
    // A process that has ended and was waited for has no entry any more (Linux; elsewhere the host's list is the check).
    let there = |pid: &u32| cfg!(target_os = "linux") && std::path::Path::new(&format!("/proc/{pid}")).exists();
    while !ml::worker_ids().is_empty() || pids.iter().any(there) {
        assert!(start.elapsed() < Duration::from_secs(10), "a worker is still there: {:?} {pids:?}", ml::worker_ids());
        std::thread::sleep(Duration::from_millis(20));
    }
    let left: Vec<_> = std::fs::read_dir(passing()).map(|d| d.flatten().map(|e| e.path()).collect()).unwrap_or_default();
    assert!(left.is_empty(), "left behind: {left:?}");
}

/// What a scene holds, to see that it is as it was: its nodes, the frame, the selection, and where a point is.
fn held(c: &mut Core) -> (Vec<String>, Value, Value, [f64; 3]) {
    let nodes = strings(&c.mel_checked("ls").unwrap());
    (nodes, c.mel_checked("currentTime -q").unwrap(), c.mel_checked("ls -sl").unwrap(), point(c, "fast.vtx[20]"))
}

#[test]
fn a_training_is_done_by_a_worker_and_gives_what_it_always_gave() {
    let _one = alone();
    let mut c = tubes();
    let before = off(&mut c);
    assert!(before > 0.1, "the slow mesh bulges where the fast one does not: {before}");
    c.mel_checked("currentTime 4;").unwrap();
    let r = c.mel_checked("mlDeformerTrain fast slow root").unwrap();
    let got = r.as_array().unwrap();
    assert_eq!(got[0], "mlDeformer1");
    assert!(got[1].as_f64().unwrap() < 0.01, "error on the learned poses: {}", got[1]);
    assert_eq!((got[2].as_i64(), got[3].as_i64().map(|n| n >= 1)), (Some(29), Some(true)));
    // The frame is where it was, the deformer says how its training went, and the fast mesh follows the slow one.
    assert_eq!(c.mel_checked("currentTime -q").unwrap().as_f64(), Some(4.0));
    let status = text(&mut c, "mlDeformer1.status");
    assert!(status.starts_with("trained: 29 poses, ") && status.contains("off by "), "{status}");
    // The line under the node says how far off it is first: it is cut where it is longer than its place.
    let line = shown(&c, "mlDeformer1")["info"].as_str().unwrap().to_string();
    assert!(line.starts_with("trained, off by 0.00") && status.ends_with(line.trim_start_matches("trained, ")), "{line} / {status}");
    assert!(shown(&c, "mlDeformer1")["actions"].as_array().unwrap().is_empty(), "no button once it is trained");
    assert!(off(&mut c) < 0.03);
    gone(&[]);
    // The same again gives the same model: a second deformer on top of the first has nothing left to add.
    let again = c.mel_checked("mlDeformerTrain -seed 1 fast slow root").unwrap();
    assert_eq!(again[0], "mlDeformer2");
    // One undo takes a deformer off again, as before.
    c.mel_checked("undo; undo;").unwrap();
    assert!(strings(&c.mel_checked("ls -type azMLDeformer").unwrap()).is_empty());
    assert!((off(&mut c) - before).abs() < 1e-9);
    gone(&[]);
}

#[test]
fn in_the_background_aztek_is_free_and_the_model_lands_in_the_deformer() {
    let _one = alone();
    let mut c = tubes();
    let before = off(&mut c);
    ml::worker_env("AZTEK_ML_WORKER_FAULT", "slow");
    assert_eq!(c.mel_checked("mlDeformerTrain -background -epochs 120 fast slow root").unwrap(), "mlDeformer1");
    // The deformer is there at once with no model, and says it trains; its button ends the training.
    assert_eq!(text(&mut c, "mlDeformer1.status"), "training");
    until_under_way(&mut c, "mlDeformer1");
    let node = shown(&c, "mlDeformer1");
    assert!(node["info"].as_str().unwrap().starts_with("training: pass "), "{node}");
    assert_eq!(node["actions"][0], json!(["Cancel", "mlDeformerTrain -cancel mlDeformer1"]));
    assert_eq!(ml::worker_ids().len(), 1);
    // Aztek is worked in meanwhile, and the fast mesh is as it was until the model lands.
    c.mel_checked("polyCube -n box; move 3 0 0 box; currentTime 9; select -cl;").unwrap();
    assert!((off(&mut c) - before).abs() < 1e-9);
    let lines = until_quiet(&mut c);
    let status = text(&mut c, "mlDeformer1.status");
    assert!(status.starts_with("trained: 29 poses, "), "{status}");
    assert!(lines.iter().any(|(t, k)| t.starts_with("// mlDeformerTrain: mlDeformer1: trained in ") && t.contains("29 poses") && *k != 2), "{lines:?}");
    assert!(!lines.iter().any(|(_, k)| *k == 2), "{lines:?}");
    let after = off(&mut c);
    assert!(after < before / 2.0, "{after} apart after, {before} before");
    assert!(shown(&c, "mlDeformer1")["actions"].as_array().unwrap().is_empty());
    assert!(c.mel_checked("mlDeformerTrain -cancel mlDeformer1").unwrap_err().contains("not training"));
    assert_eq!(strings(&c.mel_checked("ls box").unwrap()), vec!["box"]);
    gone(&[]);
    // The model's landing is one undo step; the deformer stays, with no model again.
    c.mel_checked("undo;").unwrap();
    assert_eq!(strings(&c.mel_checked("ls -type azMLDeformer").unwrap()), vec!["mlDeformer1"]);
    assert!((off(&mut c) - before).abs() < 1e-9);
    c.mel_checked("redo;").unwrap();
    assert!((off(&mut c) - after).abs() < 1e-9);
}

#[test]
fn a_training_cancelled_leaves_a_deformer_with_no_model_and_no_worker() {
    let _one = alone();
    let mut c = tubes();
    let before = off(&mut c);
    ml::worker_env("AZTEK_ML_WORKER_FAULT", "slow");
    c.mel_checked("mlDeformerTrain -background -epochs 100000 fast slow root").unwrap();
    until_under_way(&mut c, "mlDeformer1");
    let pids = ml::worker_ids();
    assert_eq!(c.mel_checked("mlDeformerTrain -cancel mlDeformer1").unwrap(), "cancelled");
    let lines = until_quiet(&mut c);
    assert_eq!(text(&mut c, "mlDeformer1.status"), "cancelled");
    assert!(lines.iter().any(|(t, k)| t.starts_with("// mlDeformerTrain: mlDeformer1: cancelled") && *k != 2), "{lines:?}");
    assert_eq!(shown(&c, "mlDeformer1")["info"], "cancelled");
    assert!((off(&mut c) - before).abs() < 1e-9);
    gone(&pids);
    assert!(c.mel_checked("mlDeformerTrain -cancel mlDeformer1").unwrap_err().contains("not training"));
    assert!(c.mel_checked("mlDeformerTrain -cancel fast").unwrap_err().contains("not a learned deformer"));
    assert!(c.mel_checked("mlDeformerTrain -cancel").is_err());
    // A never answering worker is ended the same way.
    ml::worker_env("AZTEK_ML_WORKER_FAULT", "hang");
    c.mel_checked("mlDeformerTrain -background -name stuck fast slow root").unwrap();
    std::thread::sleep(Duration::from_millis(300));
    let pids = ml::worker_ids();
    assert_eq!(pids.len(), 1);
    assert_eq!(c.mel_checked("mlDeformerTrain -cancel stuck").unwrap(), "cancelled");
    until_quiet(&mut c);
    assert_eq!(text(&mut c, "stuck.status"), "cancelled");
    gone(&pids);
}

#[test]
fn a_worker_ended_by_the_system_is_a_failed_training_and_nothing_more() {
    if !cfg!(unix) {
        return;
    }
    let _one = alone();
    let mut c = tubes();
    let before = off(&mut c);
    ml::worker_env("AZTEK_ML_WORKER_FAULT", "slow");
    c.mel_checked("mlDeformerTrain -background -epochs 100000 fast slow root").unwrap();
    until_under_way(&mut c, "mlDeformer1");
    let pids = ml::worker_ids();
    assert_eq!(pids.len(), 1);
    // As the system ends a process when the machine is out of memory.
    assert!(std::process::Command::new("kill").args(["-9", &pids[0].to_string()]).status().unwrap().success());
    let lines = until_quiet(&mut c);
    let status = text(&mut c, "mlDeformer1.status");
    assert!(status.starts_with("failed: the system ended the worker"), "{status}");
    assert!(lines.iter().any(|(t, k)| t.starts_with("// Error: mlDeformerTrain: mlDeformer1: the training failed: the system ended the worker") && *k == 2), "{lines:?}");
    assert!((off(&mut c) - before).abs() < 1e-9);
    gone(&pids);
    // Aztek goes on, and the next training works.
    ml::worker_env("AZTEK_ML_WORKER_FAULT", "");
    c.mel_checked("polyCube -n box;").unwrap();
    let r = c.mel_checked("mlDeformerTrain -name second fast slow root").unwrap();
    assert_eq!(r[0], "second");
    assert!(off(&mut c) < 0.03);
    gone(&[]);
}

#[test]
fn an_error_inside_a_training_is_an_error_line_and_the_scene_is_as_it_was() {
    let _one = alone();
    let mut c = tubes();
    let was = held(&mut c);
    for (fault, says) in [("panic", "an error inside the run"), ("abort", "ran out of memory"), ("exit", "stopped on an error inside it (code 3)")] {
        ml::worker_env("AZTEK_ML_WORKER_FAULT", fault);
        let e = c.mel_checked("mlDeformerTrain fast slow root").unwrap_err();
        assert!(e.contains("the training failed") && e.contains(says) && e.contains("Nothing was changed"), "{fault}: {e}");
        assert_eq!(held(&mut c), was, "{fault}");
        gone(&[]);
        // In the background the same end is the deformer's status and an error line.
        let name = format!("bg_{fault}");
        assert_eq!(c.mel_checked(&format!("mlDeformerTrain -background -name {name} fast slow root")).unwrap(), name.as_str());
        let lines = until_quiet(&mut c);
        let status = text(&mut c, &format!("{name}.status"));
        assert!(status.starts_with("failed: ") && status.contains(says), "{fault}: {status}");
        assert!(lines.iter().any(|(t, k)| t.contains(&format!("{name}: the training failed")) && *k == 2), "{fault}: {lines:?}");
        assert_eq!(point(&mut c, "fast.vtx[20]"), was.3, "{fault}");
        c.mel_checked(&format!("delete {name}; currentTime 4; select -cl;")).unwrap();
        assert_eq!(held(&mut c), was, "{fault}");
        gone(&[]);
    }
    // Lines that mean nothing among a worker's lines are passed over.
    ml::worker_env("AZTEK_ML_WORKER_FAULT", "garbage");
    assert_eq!(c.mel_checked("mlDeformerTrain fast slow root").unwrap()[0], "mlDeformer1");
    gone(&[]);
}

#[test]
fn a_training_too_large_for_the_memory_free_is_not_started() {
    let _one = alone();
    let mut c = tubes();
    let was = held(&mut c);
    ml::pretend_free_memory(Some(16 << 20));
    for flags in ["", "-background "] {
        let e = c.mel_checked(&format!("mlDeformerTrain {flags}fast slow root")).unwrap_err();
        assert!(e.contains("29 poses of 74 points need about 65 MB of memory and 16 MB is free. Nothing was started"), "{e}");
        assert_eq!(held(&mut c), was);
        assert!(ml::worker_ids().is_empty());
    }
    gone(&[]);
    // Forced, it trains all the same: the worker makes that safe for Aztek.
    assert_eq!(c.mel_checked("mlDeformerTrain -force fast slow root").unwrap()[0], "mlDeformer1");
    gone(&[]);
}

#[test]
fn a_deformer_deleted_or_a_scene_closed_ends_its_training() {
    let _one = alone();
    let mut c = tubes();
    ml::worker_env("AZTEK_ML_WORKER_FAULT", "slow");
    c.mel_checked("mlDeformerTrain -background -epochs 100000 fast slow root").unwrap();
    until_under_way(&mut c, "mlDeformer1");
    let pids = ml::worker_ids();
    c.mel_checked("delete mlDeformer1").unwrap();
    let lines = until_quiet(&mut c);
    assert!(lines.iter().any(|(t, _)| t.contains("a training was cancelled, its deformer is gone")), "{lines:?}");
    gone(&pids);
    // Undone instead of deleted: the same.
    c.mel_checked("mlDeformerTrain -background -epochs 100000 fast slow root").unwrap();
    until_under_way(&mut c, "mlDeformer1");
    let pids = ml::worker_ids();
    c.mel_checked("undo").unwrap();
    assert!(strings(&c.mel_checked("ls -type azMLDeformer").unwrap()).is_empty());
    until_quiet(&mut c);
    gone(&pids);
    // Two at once, and a new scene under both.
    c.mel_checked("mlDeformerTrain -background -epochs 100000 -name one fast slow root").unwrap();
    c.mel_checked("mlDeformerTrain -background -epochs 100000 -name two fast slow root").unwrap();
    until_under_way(&mut c, "one");
    until_under_way(&mut c, "two");
    let pids = ml::worker_ids();
    assert_eq!(pids.len(), 2);
    c.mel_checked("file -f -new").unwrap();
    let lines = until_quiet(&mut c);
    assert!(!lines.iter().any(|(_, k)| *k == 2), "{lines:?}");
    gone(&pids);
    assert!(strings(&c.mel_checked("ls -type azMLDeformer").unwrap()).is_empty());
}

#[test]
fn what_it_is_given_wrong_is_said_before_anything_is_started() {
    let _one = alone();
    let mut c = tubes();
    c.mel_checked("polyCube -n box; select -cl;").unwrap();
    let was = held(&mut c);
    let dir = std::env::temp_dir().join(format!("aztek-ml-train-wrong-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("a-file"), b"x").unwrap();
    let cases: Vec<(String, &str)> = vec![
        ("mlDeformerTrain fast box root".into(), "the same mesh"),
        ("mlDeformerTrain fast fast root".into(), "are the same"),
        ("mlDeformerTrain fast slow box".into(), "not a joint"),
        ("mlDeformerTrain fast slow".into(), "name the fast mesh"),
        ("mlDeformerTrain".into(), "name the fast mesh"),
        ("mlDeformerTrain fast slow nothing_of_that_name".into(), "No object matches"),
        ("mlDeformerTrain -time \"7:7\" fast slow root".into(), "two poses or more"),
        ("mlDeformerTrain -time \"9:3\" fast slow root".into(), "two poses or more"),
        ("mlDeformerTrain -time \"1:1000000\" -by 0.001 fast slow root".into(), "is the most one training reads"),
        (format!("mlDeformerTrain -file \"{}\" fast slow root", mel_path(&dir)), "is a folder"),
        (format!("mlDeformerTrain -file \"{}/a-file/model.safetensors\" fast slow root", mel_path(&dir)), "a-file"),
    ];
    for flags in ["", " -background"] {
        for (line, says) in &cases {
            let line = line.replacen("mlDeformerTrain", &format!("mlDeformerTrain{flags}"), 1);
            let e = c.mel_checked(&line).unwrap_err();
            assert!(e.contains(says), "{line}: {e}");
            assert_eq!(held(&mut c), was, "{line}");
        }
    }
    gone(&[]);
    // No worker program: said, and nothing changed.
    ml::worker_env("AZTEK_ML_WORKER", &mel_path(&dir.join("no-such-program")));
    for flags in ["", "-background "] {
        let e = c.mel_checked(&format!("mlDeformerTrain {flags}fast slow root")).unwrap_err();
        assert!(e.contains("is not there"), "{e}");
        assert_eq!(held(&mut c), was);
    }
    gone(&[]);
    // A program that is no worker and ends at once.
    if cfg!(unix) {
        ml::worker_env("AZTEK_ML_WORKER", "/bin/true");
        let e = c.mel_checked("mlDeformerTrain fast slow root").unwrap_err();
        assert!(e.contains("the training failed") || e.contains("ended as it started"), "{e}");
        assert_eq!(held(&mut c), was);
        gone(&[]);
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_model_file_asked_for_is_written_and_reads_as_a_deformer() {
    let _one = alone();
    let mut c = tubes();
    let dir = std::env::temp_dir().join(format!("aztek-ml-train-file-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (first, second) = (dir.join("new").join("folders").join("waited.safetensors"), dir.join("background.safetensors"));
    c.mel_checked(&format!("mlDeformerTrain -file \"{}\" fast slow root", mel_path(&first))).unwrap();
    c.mel_checked(&format!("mlDeformerTrain -background -name later -file \"{}\" fast slow root", mel_path(&second))).unwrap();
    until_quiet(&mut c);
    for file in [&first, &second] {
        c.mel_checked(&format!("createNode -n trained azModel; setAttr -type \"string\" trained.file \"{}\";", mel_path(file))).unwrap();
        let lines = strings(&c.mel_checked("modelLoad trained").unwrap());
        assert!(lines.contains(&"kind=deformer".to_string()) && lines.contains(&"architecture=pose-mlp".to_string()), "{lines:?}");
        c.mel_checked("delete trained").unwrap();
    }
    // Nothing but the two models: no file left from finding out that they could be written.
    let in_dir = |d: &std::path::Path| std::fs::read_dir(d).unwrap().flatten().filter(|e| e.path().is_file()).count();
    assert_eq!((in_dir(&dir), in_dir(first.parent().unwrap())), (1, 1));
    gone(&[]);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_model_kept_loaded_stays_loaded_through_a_training() {
    let _one = alone();
    let mut c = tubes();
    let dir = std::env::temp_dir().join(format!("aztek-ml-train-kept-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    aztek_ml::tiny::write_text_model(&dir.join("model"), 7).unwrap();
    c.mel_checked(&format!(
        "createNode -n small azModel; setAttr -type \"string\" small.file \"{}\"; createNode -n ask azInfer; connectAttr small.message ask.model[0]; \
         setAttr ask.maxTokens 6; setAttr -type \"string\" ask.prompt \"a wall of red bricks\";",
        mel_path(&dir.join("model"))
    ))
    .unwrap();
    c.mel_checked("mlRun -wait ask").unwrap();
    let kept = strings(&c.mel_checked("mlRun -loaded").unwrap());
    assert_eq!(kept.len(), 1, "{kept:?}");
    assert_eq!(c.mel_checked("mlDeformerTrain fast slow root").unwrap()[0], "mlDeformer1");
    c.mel_checked("mlDeformerTrain -background -name later fast slow root").unwrap();
    until_quiet(&mut c);
    assert_eq!(strings(&c.mel_checked("mlRun -loaded").unwrap()), kept, "the same worker keeps the same model");
    // And the other way: a training going on is not ended by a run.
    ml::worker_env("AZTEK_ML_WORKER_FAULT", "slow");
    c.mel_checked("mlDeformerTrain -background -epochs 100000 -name long fast slow root").unwrap();
    until_under_way(&mut c, "long");
    ml::worker_env("AZTEK_ML_WORKER_FAULT", "");
    c.mel_checked("mlRun -wait ask").unwrap();
    assert!(shown(&c, "long")["info"].as_str().unwrap().starts_with("training: pass "));
    c.mel_checked("mlDeformerTrain -cancel long").unwrap();
    until_quiet(&mut c);
    assert_eq!(c.mel_checked("mlRun -unload").unwrap(), 1);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_scene_saved_while_it_trained_opens_with_a_deformer_that_says_so() {
    let _one = alone();
    let mut c = tubes();
    ml::worker_env("AZTEK_ML_WORKER_FAULT", "slow");
    c.mel_checked("mlDeformerTrain -background -epochs 100000 fast slow root").unwrap();
    until_under_way(&mut c, "mlDeformer1");
    let pids = ml::worker_ids();
    let scene = std::env::temp_dir().join(format!("aztek-ml-train-scene-{}.ma", std::process::id()));
    c.mel_checked(&format!("file -rename \"{}\"; file -type \"mayaAscii\"; file -save;", mel_path(&scene))).unwrap();
    c.mel_checked(&format!("file -f -o \"{}\";", mel_path(&scene))).unwrap();
    until_quiet(&mut c);
    gone(&pids);
    assert_eq!(strings(&c.mel_checked("ls -type azMLDeformer").unwrap()), vec!["mlDeformer1"]);
    let node = shown(&c, "mlDeformer1");
    assert_eq!(node["info"], "not trained: its training did not finish");
    assert!(node["actions"].as_array().unwrap().is_empty());
    // The mesh goes through it as it came, at any frame.
    c.mel_checked("currentTime 15;").unwrap();
    let with = point(&mut c, "fast.vtx[20]");
    c.mel_checked("setAttr mlDeformer1.envelope 0;").unwrap();
    assert!(apart(point(&mut c, "fast.vtx[20]"), with) < 1e-12);
    let _ = std::fs::remove_file(scene);
}

#[test]
fn a_model_file_given_a_bare_name_goes_under_the_project() {
    let _one = alone();
    let home = std::env::temp_dir().join(format!("aztek-ml-train-project-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::env::remove_var("MAYA_PROJECT");
    std::env::set_var("MAYA_PROJECTS_DIR", home.join("projects"));
    let mut c = tubes();
    // As the application starts a session: with no project opened, the default one.
    aztek_host::default_project::start(&mut c.s).unwrap();
    assert_eq!(c.mel_checked("workspace -q -rd").unwrap().as_str().unwrap().trim_end_matches('/'), mel_path(&home.join("projects").join("default")));
    c.mel_checked("mlDeformerTrain -file \"arm.safetensors\" fast slow root").unwrap();
    c.mel_checked("mlDeformerTrain -background -name later -file \"rigs/arm_later.safetensors\" fast slow root").unwrap();
    until_quiet(&mut c);
    let data = home.join("projects").join("default").join("data");
    assert!(data.join("arm.safetensors").is_file() && data.join("rigs").join("arm_later.safetensors").is_file(), "{:?}", std::fs::read_dir(&data).map(|d| d.flatten().map(|e| e.path()).collect::<Vec<_>>()));
    // Nothing where the program was started.
    let here = std::env::current_dir().unwrap();
    assert!(!here.join("arm.safetensors").exists() && !here.join("rigs").exists());
    std::env::remove_var("MAYA_PROJECTS_DIR");
    gone(&[]);
    let _ = std::fs::remove_dir_all(home);
}
