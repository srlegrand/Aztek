//! The Compute context's `slurm` mode against a live Slurm: the job is submitted by its own files and run by the
//! cluster's nodes. Runs only with `AZTEK_BIN` set to the built program and a cluster answering (`sinfo` with a node
//! idle or mixed); `tools/slurm/local-cluster.sh start` stands one up on this machine. Otherwise each test returns at
//! once.
#![cfg(all(unix, feature = "python"))]

use aztek_host::Core;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// The interpreters' globals and the time slider are one per process.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

fn strings(v: &Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().map(|x| x.as_str().unwrap_or("").to_string()).collect()).unwrap_or_default()
}

fn slash(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

/// A MEL string literal.
fn mel(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n"))
}

/// The built program, when there is one and a cluster that can run it.
fn live() -> Option<String> {
    let bin = std::env::var("AZTEK_BIN").ok().filter(|b| !b.is_empty())?;
    let out = Command::new("sinfo").args(["-h", "-o", "%T"]).output().ok()?;
    let states = String::from_utf8_lossy(&out.stdout);
    (out.status.success() && states.lines().any(|s| s.starts_with("idle") || s.starts_with("mixed"))).then_some(bin)
}

fn project(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("aztek-slurm-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A box moving over frames 1 to 10, cached in three tasks (`geo`), and a Python script after the cache (`pack`) that
/// lists what the cache wrote: two stages, so the submission is `job.submit.sh` and two array jobs.
fn scene(c: &mut Core, name: &str, bin: &str) -> PathBuf {
    let dir = project(name);
    let d = slash(&dir);
    let pack = format!(
        "import os\nparts = sorted(f for f in os.listdir('{d}/cache') if f.startswith('geo.'))\npath = '{d}/packed.txt'\nwith open(path, 'w') as f:\n    f.write(' '.join(parts))\nazFiles.append(path)\n"
    );
    c.mel_checked(&format!(
        "file -f -new; workspace -openWorkspace \"{d}\"; polyCube -n box; setKeyframe -t 1 -v 0 box.tx; setKeyframe -t 10 -v 9 box.tx; playbackOptions -min 1 -max 10; \
         createNode -n geo azCacheOut; connectAttr -na box.message geo.objects; \
         createNode -n pack azScriptOut; setAttr pack.language 1; setAttr -type \"string\" pack.script {pack}; connectAttr -na geo.message pack.after; \
         createNode -n job azJob; setAttr job.chunkSize 4; connectAttr -na geo.message job.outputs; connectAttr -na pack.message job.outputs; \
         createNode -n farm azDispatcher; setAttr farm.mode 3; setAttr -type \"string\" farm.program \"{bin}\"; connectAttr farm.message job.dispatcher[0];",
        pack = mel(&pack),
    ))
    .unwrap();
    dir
}

/// The ids `job.submit.sh` printed, one a stage.
fn submitted(run: &Path) -> Vec<String> {
    let log = std::fs::read_to_string(run.join("task-0.log")).unwrap_or_default();
    log.lines().filter_map(|l| l.split_once(": submitted as ").map(|(_, id)| id.trim().to_string())).collect()
}

/// Waits until Slurm has none of `ids` queued or running; cancels them and fails after `limit`.
fn wait_for(ids: &[String], limit: Duration) {
    let started = Instant::now();
    loop {
        let out = Command::new("squeue").args(["-h", "-o", "%i", "-j", &ids.join(",")]).output().unwrap();
        if String::from_utf8_lossy(&out.stdout).trim().is_empty() {
            return;
        }
        if started.elapsed() > limit {
            let _ = Command::new("scancel").args(ids).status();
            panic!("the jobs {ids:?} were still queued or running after {limit:?}");
        }
        std::thread::sleep(Duration::from_secs(2));
    }
}

/// How Slurm's accounting says each of a job's array tasks ended: "COMPLETED", "FAILED", "CANCELLED" and so on.
fn states(id: &str) -> Vec<String> {
    let out = Command::new("sacct").args(["-n", "-X", "-P", "-o", "State", "-j", id]).output().unwrap();
    String::from_utf8_lossy(&out.stdout).lines().map(|l| l.split_whitespace().next().unwrap_or("").to_string()).collect()
}

#[test]
fn a_job_is_submitted_to_slurm_and_run_by_it() {
    let Some(bin) = live() else { return };
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = scene(&mut c, "run", &bin);
    assert_eq!(strings(&c.mel_checked("computePlan -tasks job").unwrap()), vec!["geo 1 4 1", "geo 5 8 1", "geo 9 10 1", "pack 1 10 1"]);

    // computeRun returns once the cluster has the jobs: the record says they were submitted, not that they ran.
    let run = PathBuf::from(c.mel_checked("computeRun job").unwrap().as_str().unwrap());
    let record: Value = serde_json::from_str(&std::fs::read_to_string(run.join("run.json")).unwrap()).unwrap();
    assert_eq!(record["mode"], "slurm");
    assert_eq!(record["exitCodes"], json!([0]));
    let ids = submitted(&run);
    assert_eq!(ids.len(), 2, "{}", std::fs::read_to_string(run.join("task-0.log")).unwrap_or_default());
    assert_eq!(record["submitted"], json!(ids));
    // The Script Editor names them.
    let line = format!("// job: submitted to Slurm as jobs {}, {}; it runs there, and squeue -j {},{} follows it //", ids[0], ids[1], ids[0], ids[1]);
    assert!(c.log.iter().any(|l| l.text == line), "no line {line}");
    wait_for(&ids, Duration::from_secs(900));

    // Every task ran on the node and ended well, the cache's three before the script.
    assert_eq!(states(&ids[0]), vec!["COMPLETED"; 3]);
    assert_eq!(states(&ids[1]), vec!["COMPLETED"]);
    for (i, part) in ["geo.1-4.abc", "geo.5-8.abc", "geo.9-10.abc"].iter().enumerate() {
        let file = dir.join("cache").join(part);
        assert!(std::fs::metadata(&file).map(|m| m.len() > 100).unwrap_or(false), "{} is missing or empty", file.display());
        // Each array task wrote its own log beside the run's copy of the scene, numbered as the tasks are.
        assert!(run.join(format!("job-{i}.log")).is_file());
    }
    assert!(run.join("job-3.log").is_file());
    assert_eq!(std::fs::read_to_string(dir.join("packed.txt")).unwrap(), "geo.1-4.abc geo.5-8.abc geo.9-10.abc");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_failed_stage_cancels_the_one_after_it() {
    let Some(bin) = live() else { return };
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = scene(&mut c, "fails", &bin);
    // The cache is to be written where nothing can be: every one of its tasks fails on the node.
    c.mel_checked("setAttr -type \"string\" geo.file \"/proc/aztek-cannot-write/geo.abc\";").unwrap();
    let run = PathBuf::from(c.mel_checked("computeRun job").unwrap().as_str().unwrap());
    let ids = submitted(&run);
    assert_eq!(ids.len(), 2);
    wait_for(&ids, Duration::from_secs(900));
    assert!(states(&ids[0]).iter().all(|s| s == "FAILED"), "{:?}", states(&ids[0]));
    // --kill-on-invalid-dep: the script's job never ran.
    assert!(states(&ids[1]).iter().all(|s| s.starts_with("CANCELLED")), "{:?}", states(&ids[1]));
    assert!(!dir.join("packed.txt").exists());
    assert!(!run.join("job-3.log").exists());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_submission_the_cluster_refuses_says_why() {
    let Some(bin) = live() else { return };
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = scene(&mut c, "refused", &bin);
    c.mel_checked("setAttr -type \"string\" farm.queue \"noSuchPartition\";").unwrap();
    let e = c.mel_checked("computeRun job").unwrap_err();
    // The submission's own words come back, not only its exit code.
    assert!(e.contains("job: the submission failed (exit 1)") && e.to_lowercase().contains("invalid partition"), "{e}");
    // Nothing was left queued.
    let out = Command::new("squeue").args(["-h", "-n", "job-0,job-1"]).output().unwrap();
    assert!(String::from_utf8_lossy(&out.stdout).trim().is_empty());
    // The run's folder is kept, with its record.
    let runs = strings(&c.mel_checked("computePlan -runs job").unwrap());
    let record: Value = serde_json::from_str(&std::fs::read_to_string(Path::new(runs.last().unwrap()).join("run.json")).unwrap()).unwrap();
    assert_eq!(record["submitted"], json!([]));
    let _ = std::fs::remove_dir_all(dir);
}
