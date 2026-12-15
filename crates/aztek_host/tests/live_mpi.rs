//! Compute's `mpi` mode run by a real `mpirun` on this machine, the tasks done by the built program.
//!
//! Runs only where `AZTEK_BIN` names the built program and `mpirun` is on the PATH; otherwise each test returns at
//! once. As root, Open MPI wants its two allow-as-root variables, which the tests set for the runs they start.

use aztek_host::Core;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// The time slider and the environment are one per process.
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

fn mpirun_found() -> bool {
    std::process::Command::new("sh").arg("-c").arg("command -v mpirun").output().map(|o| o.status.success()).unwrap_or(false)
}

/// The built program, when there is one and mpirun can start it.
fn live() -> Option<String> {
    let bin = std::env::var_os("AZTEK_BIN")?;
    if !mpirun_found() {
        eprintln!("live_mpi: no mpirun on the PATH, skipped");
        return None;
    }
    std::env::set_var("OMPI_ALLOW_RUN_AS_ROOT", "1");
    std::env::set_var("OMPI_ALLOW_RUN_AS_ROOT_CONFIRM", "1");
    Some(slash(Path::new(&bin)))
}

fn project(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("aztek-live-mpi-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A MEL script that writes the rank and the size mpirun gave the process that ran it into `<name>.txt`.
fn rank_script(dir: &Path, name: &str) -> String {
    let file = slash(&dir.join(format!("{name}.txt")));
    mel(&format!(
        "global string $azFiles[];\nint $f = `fopen \"{file}\" \"w\"`;\nfprint $f (`getenv \"OMPI_COMM_WORLD_RANK\"` + \"/\" + `getenv \"OMPI_COMM_WORLD_SIZE\"`);\nfclose $f;\n$azFiles[size($azFiles)] = \"{file}\";"
    ))
}

/// A script output that runs `rank_script`.
fn rank_note(dir: &Path, name: &str) -> String {
    format!("createNode -n {name} azScriptOut; setAttr -type \"string\" {name}.script {};", rank_script(dir, name))
}

/// A shot with two notes, a cache of 20 frames in five tasks and a note after the cache, in an mpi job of two
/// ranks run by `bin`. Nothing is saved.
fn shot(c: &mut Core, dir: &Path, bin: &str) {
    c.mel_checked(&format!(
        "workspace -openWorkspace \"{d}\"; polyCube -n box; setKeyframe -t 1 -v 0 box.tx; setKeyframe -t 20 -v 5 box.tx; playbackOptions -min 1 -max 20; \
         file -rename \"{d}/shot.ma\"; file -type \"mayaAscii\"; file -save; polySphere -n notSaved; \
         {a} {b} {last} \
         createNode -n geo azCacheOut; connectAttr -na box.message geo.objects; connectAttr -na notSaved.message geo.objects; \
         createNode -n job azJob; setAttr job.chunkSize 4; \
         connectAttr -na a.message job.outputs; connectAttr -na b.message job.outputs; connectAttr -na geo.message job.outputs; connectAttr -na last.message job.outputs; \
         connectAttr geo.message last.after; \
         createNode -n farm azDispatcher; connectAttr farm.message job.dispatcher[0]; setAttr farm.mode 2; setAttr farm.maxTasks 2; \
         setAttr -type \"string\" farm.program \"{bin}\";",
        d = slash(dir),
        a = rank_note(dir, "a"),
        b = rank_note(dir, "b"),
        last = rank_note(dir, "last"),
    ))
    .unwrap();
}

#[test]
fn an_mpi_job_runs_under_a_real_mpirun() {
    let Some(bin) = live() else { return };
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = project("run");
    shot(&mut c, &dir, &bin);
    assert_eq!(strings(&c.mel_checked("computePlan -tasks job").unwrap()), vec!["a 1 20 1", "b 1 20 1", "geo 1 4 1", "geo 5 8 1", "geo 9 12 1", "geo 13 16 1", "geo 17 20 1", "last 1 20 1"]);
    let plan = strings(&c.mel_checked("computePlan job").unwrap());
    assert_eq!(plan.len(), 2, "a stage an mpirun: {plan:?}");
    assert!(plan[0].starts_with("mpirun -np 2 ") && plan[0].ends_with("--command \"computeTask -rank -stage 0 job\""), "{}", plan[0]);

    let run = c.mel_checked("computeRun job").unwrap().as_str().unwrap().to_string();
    // Two ranks shared stage 0: task 0 fell to rank 0, task 1 to rank 1. The note after the cache is stage 1's only
    // task (task 7): a stage is shared from its own first task, so rank 0 took it.
    assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "0/2");
    assert_eq!(std::fs::read_to_string(dir.join("b.txt")).unwrap(), "1/2");
    assert_eq!(std::fs::read_to_string(dir.join("last.txt")).unwrap(), "0/2");
    // Each share of the cache went to a file of its own, from the copy: the sphere never saved is in it.
    for part in ["1-4", "5-8", "9-12", "13-16", "17-20"] {
        let f = dir.join(format!("cache/geo.{part}.abc"));
        assert!(f.is_file() && std::fs::metadata(&f).unwrap().len() > 100, "{}", f.display());
        assert!(std::fs::read(&f).unwrap().windows(8).any(|w| w == b"notSaved"), "{} lacks the unsaved sphere", f.display());
    }
    let record: Value = serde_json::from_str(&std::fs::read_to_string(Path::new(&run).join("run.json")).unwrap()).unwrap();
    assert_eq!(record["mode"], json!("mpi"));
    assert_eq!(record["exitCodes"], json!([0, 0]), "a code a stage");
    assert_eq!(record["stages"], json!([[0, 6], [7, 7]]));
    // The session is as it was: unsaved, the sphere still in it, the scene's own file untouched.
    assert_eq!(c.mel_checked("file -q -modified").unwrap(), json!(true));
    assert!(!std::fs::read_to_string(dir.join("shot.ma")).unwrap().contains("notSaved"));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_stage_is_shared_from_its_first_task() {
    // No mpirun needed: the rank and the size are what mpirun would have set.
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = project("share");
    shot(&mut c, &dir, "/opt/aztek/aztek");
    std::env::set_var("OMPI_COMM_WORLD_SIZE", "2");
    std::env::set_var("OMPI_COMM_WORLD_RANK", "1");
    let one = c.mel_checked("computeTask -rank -stage 1 job");
    std::env::set_var("OMPI_COMM_WORLD_RANK", "0");
    let zero = c.mel_checked("computeTask -rank -stage 1 job");
    std::env::remove_var("OMPI_COMM_WORLD_RANK");
    std::env::remove_var("OMPI_COMM_WORLD_SIZE");
    // Stage 1 is task 7 alone: rank 0 runs it, rank 1 has nothing, though 7 is odd.
    assert!(strings(&one.unwrap()).is_empty());
    assert_eq!(strings(&zero.unwrap()), vec![slash(&dir.join("last.txt"))]);
    assert_eq!(std::fs::read_to_string(dir.join("last.txt")).unwrap(), "0/2");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn more_ranks_than_hosts_get_slots_and_run() {
    let Some(bin) = live() else { return };
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = project("slots");
    shot(&mut c, &dir, &bin);
    // Four ranks on one host: mpirun refuses four ranks for a host named alone, so the host carries its slots.
    c.mel_checked("disconnectAttr geo.message last.after; setAttr farm.maxTasks 4; setAttr -type \"string\" farm.hosts \"localhost\";").unwrap();
    let plan = strings(&c.mel_checked("computePlan job").unwrap());
    assert_eq!(plan.len(), 1, "{plan:?}");
    assert!(plan[0].starts_with("mpirun -np 4 --host localhost:4 "), "{}", plan[0]);
    c.mel_checked("computeRun job").unwrap();
    // Eight tasks over four ranks: 0 and 4 to rank 0, 1 and 5 to rank 1, 2 and 6 to rank 2, 3 and 7 to rank 3.
    assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "0/4");
    assert_eq!(std::fs::read_to_string(dir.join("b.txt")).unwrap(), "1/4");
    assert_eq!(std::fs::read_to_string(dir.join("last.txt")).unwrap(), "3/4");
    assert!(dir.join("cache/geo.17-20.abc").is_file());
    // Slots written by hand are kept.
    c.mel_checked("setAttr -type \"string\" farm.hosts \"localhost:4\";").unwrap();
    assert!(strings(&c.mel_checked("computePlan job").unwrap())[0].starts_with("mpirun -np 4 --host localhost:4 "));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_rank_that_fails_fails_its_stage_and_holds_back_the_next() {
    let Some(bin) = live() else { return };
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = project("fails");
    shot(&mut c, &dir, &bin);
    c.mel_checked("setAttr -type \"string\" b.script \"error \\\"no licence\\\";\";").unwrap();
    let e = c.mel_checked("computeRun job").unwrap_err();
    assert!(e.contains("2 of 2 failed: 0 (exit 1), 1 (not started: what it waits for failed)"), "{e}");
    assert!(!dir.join("last.txt").exists(), "the stage after a failed one never starts");
    let runs = strings(&c.mel_checked("computePlan -runs job").unwrap());
    let log = std::fs::read_to_string(Path::new(runs.last().unwrap()).join("task-0.log")).unwrap();
    assert!(log.contains("no licence"), "{log}");
    let record: Value = serde_json::from_str(&std::fs::read_to_string(Path::new(runs.last().unwrap()).join("run.json")).unwrap()).unwrap();
    assert_eq!(record["exitCodes"], json!([1, null]));
    // The session is untouched by the failure and a second run, the script fixed, goes through.
    assert_eq!(c.mel_checked("objExists notSaved").unwrap(), json!(true));
    c.mel_checked(&format!("setAttr -type \"string\" b.script {};", rank_script(&dir, "b"))).unwrap();
    c.mel_checked("computeRun job").unwrap();
    assert_eq!(std::fs::read_to_string(dir.join("b.txt")).unwrap(), "1/2");
    assert_eq!(std::fs::read_to_string(dir.join("last.txt")).unwrap(), "0/2");
    let _ = std::fs::remove_dir_all(dir);
}

#[cfg(unix)]
#[test]
fn no_mpirun_is_a_failed_run_and_nothing_more() {
    let Some(bin) = live() else { return };
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = project("missing");
    shot(&mut c, &dir, &bin);
    // A PATH with the shell and nothing of MPI's.
    let only_sh = dir.join("only-sh");
    std::fs::create_dir_all(&only_sh).unwrap();
    std::os::unix::fs::symlink("/bin/sh", only_sh.join("sh")).unwrap();
    let path = std::env::var("PATH").unwrap_or_default();
    std::env::set_var("PATH", &only_sh);
    let e = c.mel_checked("computeRun job");
    std::env::set_var("PATH", &path);
    let e = e.unwrap_err();
    assert!(e.contains("2 of 2 failed: 0 (exit 127), 1 (not started: what it waits for failed)"), "{e}");
    let runs = strings(&c.mel_checked("computePlan -runs job").unwrap());
    let log = std::fs::read_to_string(Path::new(runs.last().unwrap()).join("task-0.log")).unwrap();
    assert!(log.contains("mpirun"), "{log}");
    assert_eq!(c.mel_checked("objExists notSaved").unwrap(), json!(true));
    let _ = std::fs::remove_dir_all(dir);
}
