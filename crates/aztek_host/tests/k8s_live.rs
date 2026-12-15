//! The Compute context's `kubernetes` mode against a live cluster: the job's indexed Jobs are made by its own files
//! and run in pods. Runs only with `AZTEK_BIN` set to the built program and a cluster answering (`kubectl get nodes`
//! with a node Ready) that has the task image; `tools/kind/local-cluster.sh start` and `image` stand one up on this
//! machine with kind. Otherwise each test returns at once.
//!
//! The projects are made under `AZTEK_K8S_DIR` (default /var/tmp/aztek-k8s), which the cluster's node has to mount at
//! the same path, as the program's folder; the dispatcher mounts both into each task's container.
#![cfg(all(unix, feature = "python"))]

use aztek_host::Core;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

/// The interpreters' globals and the time slider are one per process.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

const IMAGE: &str = "aztek-task:local";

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

fn kubectl(args: &[&str]) -> (bool, String) {
    match Command::new("kubectl").args(args).output() {
        Ok(out) => (out.status.success(), format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr))),
        Err(e) => (false, e.to_string()),
    }
}

/// The built program, when there is one and a cluster that can run it.
fn live() -> Option<String> {
    let bin = std::env::var("AZTEK_BIN").ok().filter(|b| !b.is_empty())?;
    let (ok, nodes) = kubectl(&["get", "nodes", "--no-headers"]);
    (ok && nodes.lines().any(|l| l.split_whitespace().nth(1) == Some("Ready"))).then_some(bin)
}

fn root() -> PathBuf {
    PathBuf::from(std::env::var("AZTEK_K8S_DIR").ok().filter(|d| !d.is_empty()).unwrap_or_else(|| "/var/tmp/aztek-k8s".into()))
}

fn project(name: &str) -> PathBuf {
    let dir = root().join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A box moving over frames 1 to 10, cached in three tasks (`geo`), and a Python script after the cache (`pack`)
/// that lists what the cache wrote: two stages, so two indexed Jobs, the second made once the first is complete.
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
         createNode -n farm azDispatcher; setAttr farm.mode 8; setAttr -type \"string\" farm.program \"{bin}\"; setAttr -type \"string\" farm.image \"{IMAGE}\"; \
         setAttr -type \"string\" farm.mounts \"<program>, <project>\"; connectAttr farm.message job.dispatcher[0];",
        pack = mel(&pack),
    ))
    .unwrap();
    dir
}

/// Waits for a Job to be complete or failed, and says which.
fn ended(job: &str) -> &'static str {
    for _ in 0..300 {
        let (_, conditions) = kubectl(&["get", "job", job, "-o", "jsonpath={range .status.conditions[*]}{.type}={.status} {end}"]);
        if conditions.contains("Complete=True") {
            return "complete";
        }
        if conditions.contains("Failed=True") {
            return "failed";
        }
        std::thread::sleep(std::time::Duration::from_secs(2));
    }
    panic!("{job} had not ended after ten minutes");
}

#[test]
fn a_job_is_run_by_kubernetes_twice() {
    let Some(bin) = live() else { return };
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = scene(&mut c, "run", &bin);
    let mut names = Vec::new();
    for round in 0..2 {
        if round == 1 {
            // Something changed since: the second run's copy has it, and the second run is Jobs of its own.
            c.mel_checked("setKeyframe -t 10 -v 20 box.tx;").unwrap();
            let _ = std::fs::remove_dir_all(dir.join("cache"));
            let _ = std::fs::remove_file(dir.join("packed.txt"));
        }
        // computeRun stays while the cache's Job runs and returns once the script's Job is made.
        let run = PathBuf::from(c.mel_checked("computeRun job").unwrap().as_str().unwrap());
        let record: Value = serde_json::from_str(&std::fs::read_to_string(run.join("run.json")).unwrap()).unwrap();
        assert_eq!(record["mode"], "kubernetes");
        assert_eq!(record["exitCodes"], json!([0]), "{}", std::fs::read_to_string(run.join("task-0.log")).unwrap_or_default());
        let ids = strings(&record["submitted"]);
        assert_eq!(ids.len(), 2, "{}", std::fs::read_to_string(run.join("task-0.log")).unwrap_or_default());
        let stamp = run.file_name().unwrap().to_string_lossy().to_string();
        assert_eq!(ids, vec![format!("job-{stamp}-0"), format!("job-{stamp}-1")]);
        let line = format!("// job: submitted to Kubernetes as Jobs {}, {}; it runs there, and kubectl get jobs -l aztek-job=job follows it //", ids[0], ids[1]);
        assert!(c.log.iter().any(|l| l.text == line), "no line {line}");
        // The first was complete before the second was made.
        assert_eq!(ended(&ids[0]), "complete");
        assert_eq!(ended(&ids[1]), "complete", "{}", kubectl(&["logs", &format!("job/{}", ids[1])]).1);
        for (i, part) in ["geo.1-4.abc", "geo.5-8.abc", "geo.9-10.abc"].iter().enumerate() {
            let file = dir.join("cache").join(part);
            assert!(std::fs::metadata(&file).map(|m| m.len() > 100).unwrap_or(false), "{} is missing or empty", file.display());
            // Each task wrote its log beside the run's copy of the scene, and printed it for kubectl logs.
            assert!(run.join(format!("job-{i}.log")).is_file(), "no job-{i}.log in {}", run.display());
        }
        assert!(run.join("job-3.log").is_file());
        assert_eq!(std::fs::read_to_string(dir.join("packed.txt")).unwrap(), "geo.1-4.abc geo.5-8.abc geo.9-10.abc");
        names.extend(ids);
    }
    assert_eq!(names.iter().collect::<std::collections::HashSet<_>>().len(), 4, "{names:?}");
    for name in &names {
        let _ = kubectl(&["delete", "job", name, "--wait=false"]);
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_failed_stage_keeps_the_next_from_being_made() {
    let Some(bin) = live() else { return };
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = scene(&mut c, "fails", &bin);
    // The cache is to be written where nothing can be: every one of its tasks fails in its pod.
    c.mel_checked("setAttr -type \"string\" geo.file \"/proc/aztek-cannot-write/geo.abc\";").unwrap();
    let e = c.mel_checked("computeRun job").unwrap_err();
    assert!(e.contains("job: the submission failed (exit 1)") && e.contains("a task failed, so the stages after it were not submitted"), "{e}");
    let runs = strings(&c.mel_checked("computePlan -runs job").unwrap());
    let run = PathBuf::from(runs.last().unwrap());
    let stamp = run.file_name().unwrap().to_string_lossy().to_string();
    let record: Value = serde_json::from_str(&std::fs::read_to_string(run.join("run.json")).unwrap()).unwrap();
    assert_eq!(record["submitted"], json!([format!("job-{stamp}-0")]));
    assert_eq!(ended(&format!("job-{stamp}-0")), "failed");
    let (made, said) = kubectl(&["get", "job", &format!("job-{stamp}-1")]);
    assert!(!made && said.contains("NotFound"), "{said}");
    assert!(!dir.join("packed.txt").exists());
    // The session is as it was and a scene of it can still be worked in.
    assert_eq!(c.mel_checked("getAttr geo.file").unwrap(), json!("/proc/aztek-cannot-write/geo.abc"));
    let _ = kubectl(&["delete", "job", &format!("job-{stamp}-0"), "--wait=false"]);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_submission_the_cluster_refuses_says_why() {
    let Some(bin) = live() else { return };
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = scene(&mut c, "refused", &bin);
    c.mel_checked("setAttr -type \"string\" farm.queue \"no-such-namespace\";").unwrap();
    let e = c.mel_checked("computeRun job").unwrap_err();
    // The cluster's own words come back, not only the exit code.
    assert!(e.contains("job: the submission failed (exit 1)") && e.contains("namespaces \"no-such-namespace\" not found"), "{e}");
    let runs = strings(&c.mel_checked("computePlan -runs job").unwrap());
    let record: Value = serde_json::from_str(&std::fs::read_to_string(Path::new(runs.last().unwrap()).join("run.json")).unwrap()).unwrap();
    assert_eq!(record["submitted"], json!([]));

    // An image the node does not have and cannot fetch: the Job is made, its pod never starts, and the run says so
    // rather than waiting for ever.
    c.mel_checked("setAttr -type \"string\" farm.queue \"\"; setAttr -type \"string\" farm.image \"aztek-no-such-image:0\";").unwrap();
    let e = c.mel_checked("computeRun job").unwrap_err();
    assert!(e.contains("job: the submission failed (exit 1): job-") && e.contains("a task's container cannot start (") && e.contains("aztek-no-such-image:0"), "{e}");
    // The line naming the Job made is in run.json, not in the reason.
    assert!(!e.contains("submitted as"), "{e}");
    let runs = strings(&c.mel_checked("computePlan -runs job").unwrap());
    let record: Value = serde_json::from_str(&std::fs::read_to_string(Path::new(runs.last().unwrap()).join("run.json")).unwrap()).unwrap();
    for name in strings(&record["submitted"]) {
        let _ = kubectl(&["delete", "job", &name, "--wait=false"]);
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_cluster_that_stops_answering_ends_the_run() {
    let Some(bin) = live() else { return };
    // Pauses the node's container: only for kind, and only when asked, since it stops the whole cluster for minutes.
    if std::env::var("AZTEK_K8S_PAUSE").ok().as_deref() != Some("1") {
        return;
    }
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = scene(&mut c, "stops", &bin);
    // The cache's tasks take a while: long enough to pause the cluster under them.
    c.mel_checked("setAttr -type \"string\" pack.script \"print('late')\"; createNode -n slow azScriptOut; setAttr slow.language 1; setAttr -type \"string\" slow.script \"import time\\ntime.sleep(60)\"; connectAttr -na slow.message job.outputs; connectAttr -na slow.message pack.after;").unwrap();
    let pause = std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_secs(20));
        let _ = Command::new("docker").args(["pause", "aztek-control-plane"]).status();
    });
    let started = std::time::Instant::now();
    let e = c.mel_checked("computeRun job").unwrap_err();
    pause.join().unwrap();
    let _ = Command::new("docker").args(["unpause", "aztek-control-plane"]).status();
    assert!(e.contains("the cluster stopped answering"), "{e}");
    assert!(started.elapsed() < std::time::Duration::from_secs(400), "{:?}", started.elapsed());
    let _ = std::fs::remove_dir_all(dir);
}
