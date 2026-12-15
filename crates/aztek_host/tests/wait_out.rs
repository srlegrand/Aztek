//! Outputs that wait: `after` on every output of the Compute context, and the wait-for, `azWaitOut`.
#![cfg(feature = "python")]

use aztek_host::context_graph::{connect_options, network};
use aztek_host::Core;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// The interpreters' globals and the time slider are one per process.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

fn strings(v: &Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().map(|x| x.as_str().unwrap_or("").to_string()).collect()).unwrap_or_default()
}

fn slash(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

fn project(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("aztek-wait-out-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A MEL string literal.
fn mel(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n"))
}

/// A MEL script that adds a line to `file`.
fn notes(file: &str, line: &str) -> String {
    mel(&format!("int $f = `fopen \"{file}\" \"a\"`; fprint $f \"{line}\\n\"; fclose $f;"))
}

/// A box moving over frames 1 to 10 in a project of its own, and a job with four outputs wired in an order that is
/// not the order they can run in: `last` after `gate`, `pack` after `geo`, `geo` (a cache, three tasks), `gate` (a
/// wait-for) after `geo` and `pack`.
fn scene(c: &mut Core, name: &str) -> PathBuf {
    let dir = project(name);
    let log = slash(&dir.join("order.txt"));
    c.mel_checked(&format!(
        "workspace -openWorkspace \"{d}\"; polyCube -n box; setKeyframe -t 1 -v 0 box.tx; setKeyframe -t 10 -v 9 box.tx; playbackOptions -min 1 -max 10; \
         createNode -n geo azCacheOut; connectAttr -na box.message geo.objects; \
         createNode -n pack azScriptOut; setAttr -type \"string\" pack.script {pack}; connectAttr -na geo.message pack.after; \
         createNode -n gate azWaitOut; connectAttr -na geo.message gate.after; connectAttr -na pack.message gate.after; \
         createNode -n last azScriptOut; setAttr -type \"string\" last.script {last}; connectAttr -na gate.message last.after; \
         createNode -n job azJob; setAttr job.chunkSize 4; \
         connectAttr -na last.message job.outputs; connectAttr -na pack.message job.outputs; connectAttr -na geo.message job.outputs; connectAttr -na gate.message job.outputs; \
         createNode -n farm azDispatcher; connectAttr farm.message job.dispatcher[0];",
        d = slash(&dir),
        pack = notes(&log, "pack"),
        last = notes(&log, "last"),
    ))
    .unwrap();
    dir
}

#[test]
fn a_job_numbers_its_tasks_so_none_comes_before_what_it_waits_for() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = scene(&mut c, "tasks");
    assert_eq!(strings(&c.mel_checked("computePlan -tasks job").unwrap()), vec!["geo 1 4 1", "geo 5 8 1", "geo 9 10 1", "pack 1 10 1", "gate 0 0 1", "last 1 10 1"]);
    // Each task waits for every task of every output its output is after.
    assert_eq!(strings(&c.mel_checked("computePlan -after job").unwrap()), vec!["", "", "", "0 1 2", "0 1 2 3", "4"]);
    // With no waiting the order is the order wired, as it always was.
    c.mel_checked("disconnectAttr gate.message last.after; disconnectAttr geo.message pack.after;").unwrap();
    assert_eq!(strings(&c.mel_checked("computePlan -tasks job").unwrap()), vec!["last 1 10 1", "pack 1 10 1", "geo 1 4 1", "geo 5 8 1", "geo 9 10 1", "gate 0 0 1"]);
    assert_eq!(strings(&c.mel_checked("computePlan -after job").unwrap()), vec!["", "", "", "", "", "1 2 3 4"]);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_ring_and_a_wait_for_an_output_outside_the_job_are_errors() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = scene(&mut c, "errors");
    c.mel_checked("connectAttr -na last.message geo.after;").unwrap();
    let e = c.mel_checked("computePlan -tasks job").unwrap_err();
    assert!(e.contains("waits for itself"), "{e}");
    assert!(c.mel_checked("computeRun job").unwrap_err().contains("waits for itself"));
    assert!(c.mel_checked("outputRun geo last pack gate").unwrap_err().contains("waits for itself"));
    c.mel_checked("disconnectAttr last.message geo.after; createNode -n other azCacheOut; connectAttr -na other.message pack.after;").unwrap();
    let e = c.mel_checked("computePlan job").unwrap_err();
    assert!(e.contains("job: pack starts after other, which is not wired into job's outputs"), "{e}");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn output_run_runs_the_ones_named_in_the_order_they_wait_in() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = scene(&mut c, "session");
    let log = dir.join("order.txt");
    // Asked for last first: it still runs after the gate, which runs after pack.
    c.mel_checked("outputRun last gate pack").unwrap();
    assert_eq!(std::fs::read_to_string(&log).unwrap(), "pack\nlast\n");
    // One that is not named is not run and not waited for: last alone runs alone.
    std::fs::remove_file(&log).unwrap();
    c.mel_checked("outputRun last").unwrap();
    assert_eq!(std::fs::read_to_string(&log).unwrap(), "last\n");
    // Outputs that do not wait for each other keep the order given.
    c.mel_checked("disconnectAttr gate.message last.after;").unwrap();
    std::fs::remove_file(&log).unwrap();
    c.mel_checked("outputRun last pack").unwrap();
    assert_eq!(std::fs::read_to_string(&log).unwrap(), "last\npack\n");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_wait_for_waits_for_the_files_it_names() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = project("files");
    std::fs::create_dir_all(dir.join("plates")).unwrap();
    std::fs::write(dir.join("plates/a.txt"), "a").unwrap();
    let outside = project("files-outside").join("b.txt");
    c.mel_checked(&format!("workspace -openWorkspace \"{}\"; createNode -n gate azWaitOut;", slash(&dir))).unwrap();
    // Nothing to wait for: done at once, and it writes nothing.
    assert!(strings(&c.mel_checked("outputRun gate").unwrap()).is_empty());
    // A path that is not absolute is the project's; several are cut at ; and an absolute one is taken as it is.
    c.mel_checked(&format!("setAttr -type \"string\" gate.files \"plates/a.txt; {}\";", slash(&outside))).unwrap();
    let e = c.mel_checked("outputRun gate").unwrap_err();
    assert!(e.contains(&format!("gate: there is no {}", slash(&outside))), "{e}");
    // With a timeout it looks again until the file is there.
    c.mel_checked("setAttr gate.timeout 20;").unwrap();
    let late = outside.clone();
    let writer = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(700));
        std::fs::write(late, "b").unwrap();
    });
    let started = std::time::Instant::now();
    assert!(strings(&c.mel_checked("outputRun gate").unwrap()).is_empty());
    writer.join().unwrap();
    let took = started.elapsed().as_secs_f64();
    assert!((0.6..10.0).contains(&took), "{took}");
    // And gives up when the time is over.
    c.mel_checked("setAttr gate.timeout 1; setAttr -type \"string\" gate.files \"plates/never.txt\";").unwrap();
    let started = std::time::Instant::now();
    let e = c.mel_checked("outputRun gate").unwrap_err();
    assert!(e.contains("gate: after 1 s there is still no") && e.contains("plates/never.txt"), "{e}");
    assert!(started.elapsed().as_secs_f64() >= 0.9);
    let _ = std::fs::remove_dir_all(dir);
    let _ = std::fs::remove_dir_all(outside.parent().unwrap());
}

/// A stand-in for the program on the far side: it notes when each task starts and ends in `order.txt`, takes a
/// moment over it, and fails the task whose number is in `fail.txt`.
#[cfg(unix)]
fn stand_in(dir: &Path) -> String {
    use std::os::unix::fs::PermissionsExt;
    let path = dir.join("far-side.sh");
    let d = slash(dir);
    std::fs::write(
        &path,
        format!("#!/bin/sh\ni=$(printf '%s' \"$4\" | sed 's/.*-index \\([0-9]*\\).*/\\1/')\necho \"start $i\" >> {d}/ran.txt\nsleep 0.3\nif [ -f {d}/fail.txt ] && [ \"$(cat {d}/fail.txt)\" = \"$i\" ]; then echo \"end $i\" >> {d}/ran.txt; exit 3; fi\necho \"end $i\" >> {d}/ran.txt\n"),
    )
    .unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    slash(&path)
}

#[cfg(unix)]
#[test]
fn a_local_run_starts_a_task_only_when_the_ones_it_waits_for_have_ended() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = scene(&mut c, "local");
    let program = stand_in(&dir);
    c.mel_checked(&format!("setAttr -type \"string\" farm.program \"{program}\"; setAttr farm.maxTasks 6;")).unwrap();
    let run = c.mel_checked("computeRun job").unwrap().as_str().unwrap().to_string();
    let ran = std::fs::read_to_string(dir.join("ran.txt")).unwrap();
    let at = |what: &str| ran.lines().position(|l| l == what).unwrap_or_else(|| panic!("{what} is not in {ran}"));
    let after: [&[usize]; 6] = [&[], &[], &[], &[0, 1, 2], &[0, 1, 2, 3], &[4]];
    for (i, waits) in after.iter().enumerate() {
        for w in waits.iter() {
            assert!(at(&format!("end {w}")) < at(&format!("start {i}")), "task {i} started before {w} ended:\n{ran}");
        }
    }
    // The three tasks nothing holds back ran together: six at once were allowed.
    assert!(at("start 2") < at("end 0"), "{ran}");
    let record: Value = serde_json::from_str(&std::fs::read_to_string(Path::new(&run).join("run.json")).unwrap()).unwrap();
    assert_eq!(record["exitCodes"], json!([0, 0, 0, 0, 0, 0]));
    assert_eq!(record["after"], json!([[], [], [], [0, 1, 2], [0, 1, 2, 3], [4]]));
    assert_eq!(record["stages"], json!([[0, 2], [3, 3], [4, 4], [5, 5]]));

    // A task that fails: what waits for it is not started, and what waits for that neither; the others end.
    std::fs::write(dir.join("fail.txt"), "1").unwrap();
    std::fs::remove_file(dir.join("ran.txt")).unwrap();
    let e = c.mel_checked("computeRun job").unwrap_err();
    assert!(e.contains("4 of 6 failed: 1 (exit 3), 3 (not started: what it waits for failed), 4 (not started: what it waits for failed), 5 (not started: what it waits for failed)"), "{e}");
    let ran = std::fs::read_to_string(dir.join("ran.txt")).unwrap();
    assert!(ran.contains("end 0") && ran.contains("end 2") && !ran.contains("start 3") && !ran.contains("start 5"), "{ran}");
    let runs = strings(&c.mel_checked("computePlan -runs job").unwrap());
    let record: Value = serde_json::from_str(&std::fs::read_to_string(Path::new(runs.last().unwrap()).join("run.json")).unwrap()).unwrap();
    assert_eq!(record["exitCodes"], json!([0, 3, 0, null, null, null]));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn hosts_and_mpi_keep_the_order() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = scene(&mut c, "lines");
    c.mel_checked("setAttr -type \"string\" farm.program \"/opt/aztek/aztek\"; setAttr -type \"string\" farm.hosts \"render01, render02\"; setAttr farm.mode 1;").unwrap();
    // hosts: a line a task as before; the runner holds each back as it does for local.
    let hosts = strings(&c.mel_checked("computePlan job").unwrap());
    assert_eq!(hosts.len(), 6);
    assert!(hosts[5].starts_with("ssh render02 ") && hosts[5].contains("computeTask -index 5 job"), "{}", hosts[5]);
    // mpi: the ranks of one mpirun cannot wait for each other, so a stage is an mpirun.
    c.mel_checked("setAttr farm.mode 2; setAttr farm.maxTasks 2;").unwrap();
    let mpi = strings(&c.mel_checked("computePlan job").unwrap());
    assert_eq!(mpi.len(), 4, "{mpi:?}");
    for (k, line) in mpi.iter().enumerate() {
        assert!(line.starts_with("mpirun -np 2 --host render01,render02 /opt/aztek/aztek --batch ") && line.ends_with(&format!("--command \"computeTask -rank -stage {k} job\"")), "{line}");
    }
    // A rank's share of a stage is of that stage's tasks only. Alone, a rank is the only one.
    std::env::remove_var("OMPI_COMM_WORLD_RANK");
    std::env::remove_var("OMPI_COMM_WORLD_SIZE");
    let first = strings(&c.mel_checked("computeTask -rank -stage 0 job").unwrap());
    assert_eq!(first.len(), 3, "{first:?}");
    assert!(first.iter().all(|f| f.contains("/cache/geo.") && f.ends_with(".abc")), "{first:?}");
    assert!(strings(&c.mel_checked("computeTask -rank -stage 2 job").unwrap()).is_empty(), "the gate writes nothing");
    assert_eq!(std::fs::read_to_string(dir.join("order.txt")).ok(), None, "no script ran in stages 0 and 2");
    c.mel_checked("computeTask -rank -stage 1 job").unwrap();
    assert_eq!(std::fs::read_to_string(dir.join("order.txt")).unwrap(), "pack\n");
    assert!(c.mel_checked("computeTask -rank -stage 4 job").unwrap_err().contains("job has stages 0 to 3"));
    // No waiting: one mpirun, worded as before.
    c.mel_checked("disconnectAttr gate.message last.after; disconnectAttr geo.message pack.after; disconnectAttr geo.message gate.after; disconnectAttr pack.message gate.after;").unwrap();
    let mpi = strings(&c.mel_checked("computePlan job").unwrap());
    assert_eq!(mpi.len(), 1);
    assert!(mpi[0].ends_with("--command \"computeTask -rank job\""), "{}", mpi[0]);
    let _ = std::fs::remove_dir_all(dir);
}

/// Writes a job's submission into a folder and runs its submit script there with stand-ins for the queue's tools
/// first on the PATH. Each stand-in notes how it was called in `calls.txt` and answers as `answer` (shell) says.
#[cfg(unix)]
fn submit_with_stand_ins(c: &mut Core, dir: &Path, tools: &[(&str, &str)]) -> (Vec<String>, String, std::process::Output) {
    use std::os::unix::fs::PermissionsExt;
    let out = dir.join("submit");
    let _ = std::fs::remove_dir_all(&out);
    let written = strings(&c.mel_checked(&format!("computePlan -write \"{}\" job", slash(&out))).unwrap());
    let bin = dir.join("bin");
    let _ = std::fs::remove_dir_all(&bin);
    std::fs::create_dir_all(&bin).unwrap();
    for (tool, answer) in tools {
        let path = bin.join(tool);
        std::fs::write(&path, format!("#!/bin/sh\necho \"{tool} $*\" >> \"{}/calls.txt\"\n{answer}\n", slash(&out))).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let submit = written.last().unwrap().clone();
    let ran = std::process::Command::new("sh").arg("-c").arg(&submit).current_dir(&out).env("PATH", format!("{}:{}", slash(&bin), std::env::var("PATH").unwrap_or_default())).output().unwrap();
    let calls = std::fs::read_to_string(out.join("calls.txt")).unwrap_or_default();
    (written, calls, ran)
}

#[cfg(unix)]
#[test]
fn the_queues_and_clouds_submit_a_stage_after_the_one_before() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = scene(&mut c, "queues");
    let read = |written: &[String], ending: &str| std::fs::read_to_string(written.iter().find(|w| w.ends_with(ending)).unwrap_or_else(|| panic!("no {ending} in {written:?}"))).unwrap();
    c.mel_checked("setAttr -type \"string\" farm.program \"/opt/aztek/aztek\"; setAttr -type \"string\" farm.queue \"gpu\"; setAttr -type \"string\" farm.image \"aztek-task:3\"; setAttr farm.maxTasks 2;").unwrap();

    // Slurm: an array a stage, numbered as the tasks are; each after the first submitted to start when the one
    // before it has ended well. sbatch --parsable answers with the id, and the cluster's name after a ;.
    c.mel_checked("setAttr farm.mode 3;").unwrap();
    let count = "n=$(cat count 2>/dev/null || echo 100); n=$((n + 1)); echo $n > count; echo \"$n;cluster\"";
    let (written, calls, ran) = submit_with_stand_ins(&mut c, &dir, &[("sbatch", count)]);
    assert!(ran.status.success(), "{}", String::from_utf8_lossy(&ran.stderr));
    assert_eq!(written.last().unwrap(), "sh job.submit.sh");
    assert_eq!(
        calls.lines().collect::<Vec<_>>(),
        vec![
            "sbatch --parsable job-0.sbatch",
            "sbatch --parsable --dependency=afterok:101 --kill-on-invalid-dep=yes job-1.sbatch",
            "sbatch --parsable --dependency=afterok:102 --kill-on-invalid-dep=yes job-2.sbatch",
            "sbatch --parsable --dependency=afterok:103 --kill-on-invalid-dep=yes job-3.sbatch",
        ]
    );
    let first = read(&written, "job-0.sbatch");
    assert!(first.contains("#SBATCH --array=0-2%2") && first.contains("#SBATCH --partition=gpu") && first.contains("computeTask -index $SLURM_ARRAY_TASK_ID job"), "{first}");
    assert!(read(&written, "job-3.sbatch").contains("#SBATCH --array=5-5%2"));
    // Each id is said as it comes back, so the run can name the jobs.
    let said = String::from_utf8_lossy(&ran.stdout);
    assert_eq!(said.lines().collect::<Vec<_>>(), vec!["job-0: submitted as 101", "job-1: submitted as 102", "job-2: submitted as 103", "job-3: submitted as 104"]);
    // A submission that fails stops the script: nothing after it is submitted, and the stages already queued are
    // cancelled again, so a half submitted job is not left running.
    let (_, calls, ran) = submit_with_stand_ins(&mut c, &dir, &[("sbatch", "[ -f count ] && exit 1; echo 7 > count; echo '7;cluster'"), ("scancel", "")]);
    assert!(!ran.status.success());
    assert_eq!(calls.lines().collect::<Vec<_>>(), vec!["sbatch --parsable job-0.sbatch", "sbatch --parsable --dependency=afterok:7 --kill-on-invalid-dep=yes job-1.sbatch", "scancel 7"], "{calls}");
    // The first submission refused: nothing to cancel.
    let (_, calls, ran) = submit_with_stand_ins(&mut c, &dir, &[("sbatch", "exit 1"), ("scancel", "")]);
    assert!(!ran.status.success());
    assert_eq!(calls.lines().collect::<Vec<_>>(), vec!["sbatch --parsable job-0.sbatch"], "{calls}");

    // Deadline: a job a stage over its tasks' numbers, the next given the id of the one before as its dependency.
    c.mel_checked("setAttr farm.mode 4;").unwrap();
    let (written, calls, ran) = submit_with_stand_ins(&mut c, &dir, &[("deadlinecommand", "n=$(cat count 2>/dev/null || echo 0); n=$((n + 1)); echo $n > count; echo Result=Success; echo JobID=id$n")]);
    assert!(ran.status.success(), "{}", String::from_utf8_lossy(&ran.stderr));
    assert_eq!(written.len(), 2, "one script and the command: {written:?}");
    let calls: Vec<&str> = calls.lines().collect();
    assert_eq!(calls.len(), 4);
    assert!(calls[0].contains("-frames 0-2 -chunksize 1 -name job-0 -pool gpu") && !calls[0].contains("JobDependencies"), "{}", calls[0]);
    assert!(calls[1].ends_with("-frames 3-3 -chunksize 1 -name job-1 -pool gpu -prop JobDependencies=id1"), "{}", calls[1]);
    assert!(calls[3].ends_with("-name job-3 -pool gpu -prop JobDependencies=id3") && calls[3].contains("computeTask -index <STARTFRAME> job"), "{}", calls[3]);
    // No id back: the script stops there.
    let (_, calls, ran) = submit_with_stand_ins(&mut c, &dir, &[("deadlinecommand", "echo Error")]);
    assert!(!ran.status.success());
    assert_eq!(calls.lines().count(), 1);

    // AWS Batch: a job a stage (an array where it has several tasks), each depending on the one before.
    c.mel_checked("setAttr farm.mode 5;").unwrap();
    let (written, calls, ran) = submit_with_stand_ins(&mut c, &dir, &[("aws", "n=$(cat count 2>/dev/null || echo 0); n=$((n + 1)); echo $n > count; echo aws-$n")]);
    assert!(ran.status.success(), "{}", String::from_utf8_lossy(&ran.stderr));
    assert_eq!(
        calls.lines().collect::<Vec<_>>(),
        vec![
            "aws batch submit-job --cli-input-json file://job-0.aws.json --query jobId --output text",
            "aws batch submit-job --cli-input-json file://job-1.aws.json --depends-on jobId=aws-1 --query jobId --output text",
            "aws batch submit-job --cli-input-json file://job-2.aws.json --depends-on jobId=aws-2 --query jobId --output text",
            "aws batch submit-job --cli-input-json file://job-3.aws.json --depends-on jobId=aws-3 --query jobId --output text",
        ]
    );
    let first: Value = serde_json::from_str(&read(&written, "job-0.aws.json")).unwrap();
    assert_eq!(first["arrayProperties"]["size"], 3);
    assert!(first["containerOverrides"]["command"][2].as_str().unwrap().contains("computeTask -index ${AWS_BATCH_JOB_ARRAY_INDEX:-0} job"));
    let second: Value = serde_json::from_str(&read(&written, "job-1.aws.json")).unwrap();
    assert!(second["arrayProperties"].is_null(), "one task is a plain job");
    assert!(second["containerOverrides"]["command"][2].as_str().unwrap().contains("computeTask -index $((${AWS_BATCH_JOB_ARRAY_INDEX:-0} + 3)) job"), "{second}");

    // Azure Batch: one file as before, each task naming the tasks it waits for.
    c.mel_checked("setAttr farm.mode 6;").unwrap();
    let azure = strings(&c.mel_checked("computePlan job").unwrap());
    let tasks: Value = serde_json::from_str(&azure[0]).unwrap();
    assert_eq!(tasks.as_array().unwrap().len(), 6);
    assert!(tasks[0]["dependsOn"].is_null());
    assert_eq!(tasks[3]["dependsOn"]["taskIds"], json!(["job-0", "job-1", "job-2"]));
    assert_eq!(tasks[5]["dependsOn"]["taskIds"], json!(["job-4"]));

    // Google Cloud Batch: a job a stage; the script asks for each one's state until it has ended before the next.
    c.mel_checked("setAttr farm.mode 7;").unwrap();
    let states = "case \"$3\" in describe) n=$(cat count 2>/dev/null || echo 0); n=$((n + 1)); echo $n > count; if [ $((n % 2)) = 0 ]; then echo SUCCEEDED; else echo RUNNING; fi ;; esac";
    let quick = |c: &mut Core, tools: &[(&str, &str)]| {
        // The script sleeps between two looks at a job; the stand-in for sleep does not.
        let mut all = tools.to_vec();
        all.push(("sleep", "exit 0"));
        submit_with_stand_ins(c, &dir, &all)
    };
    let (written, calls, ran) = quick(&mut c, &[("gcloud", states)]);
    assert!(ran.status.success(), "{}", String::from_utf8_lossy(&ran.stderr));
    let gcloud: Vec<&str> = calls.lines().filter(|l| l.starts_with("gcloud")).collect();
    assert_eq!(
        gcloud,
        vec![
            "gcloud batch jobs submit job-0 --location gpu --config job-0.gcp.json",
            "gcloud batch jobs describe job-0 --location gpu --format=value(status.state)",
            "gcloud batch jobs describe job-0 --location gpu --format=value(status.state)",
            "gcloud batch jobs submit job-1 --location gpu --config job-1.gcp.json",
            "gcloud batch jobs describe job-1 --location gpu --format=value(status.state)",
            "gcloud batch jobs describe job-1 --location gpu --format=value(status.state)",
            "gcloud batch jobs submit job-2 --location gpu --config job-2.gcp.json",
            "gcloud batch jobs describe job-2 --location gpu --format=value(status.state)",
            "gcloud batch jobs describe job-2 --location gpu --format=value(status.state)",
            "gcloud batch jobs submit job-3 --location gpu --config job-3.gcp.json",
        ]
    );
    let first: Value = serde_json::from_str(&read(&written, "job-0.gcp.json")).unwrap();
    assert_eq!(first["taskGroups"][0]["taskCount"], 3);
    assert!(first["taskGroups"][0]["taskSpec"]["runnables"][0]["container"]["commands"][1].as_str().unwrap().contains("computeTask -index $BATCH_TASK_INDEX job"));
    let last: Value = serde_json::from_str(&read(&written, "job-3.gcp.json")).unwrap();
    assert!(last["taskGroups"][0]["taskSpec"]["runnables"][0]["container"]["commands"][1].as_str().unwrap().contains("computeTask -index $((BATCH_TASK_INDEX + 5)) job"));
    // A stage that fails: the next is not submitted.
    let (_, calls, ran) = quick(&mut c, &[("gcloud", "case \"$3\" in describe) echo FAILED ;; esac")]);
    assert!(!ran.status.success());
    assert_eq!(calls.lines().filter(|l| l.contains("jobs submit")).count(), 1, "{calls}");

    // Kubernetes: an indexed Job a stage, named by the job and the run (here the folder written, `submit`); each is
    // watched until it is complete before the next is made.
    c.mel_checked("setAttr farm.mode 8;").unwrap();
    let watch = "case \"$*\" in *condition=complete*) n=$(cat count 2>/dev/null || echo 0); n=$((n + 1)); echo $n > count; [ $((n % 2)) = 0 ] ;; *condition=failed*) exit 1 ;; esac";
    let (written, calls, ran) = quick(&mut c, &[("kubectl", watch)]);
    assert!(ran.status.success(), "{}", String::from_utf8_lossy(&ran.stderr));
    let kubectl: Vec<&str> = calls.lines().filter(|l| l.starts_with("kubectl") && !l.contains("condition=failed") && !l.contains("get pods") && !l.contains("get -n gpu --request-timeout")).collect();
    assert_eq!(
        kubectl,
        vec![
            "kubectl create -f job-0.k8s.yaml",
            "kubectl wait -n gpu --for=condition=complete --timeout=0 job/job-submit-0",
            "kubectl wait -n gpu --for=condition=complete --timeout=0 job/job-submit-0",
            "kubectl create -f job-1.k8s.yaml",
            "kubectl wait -n gpu --for=condition=complete --timeout=0 job/job-submit-1",
            "kubectl wait -n gpu --for=condition=complete --timeout=0 job/job-submit-1",
            "kubectl create -f job-2.k8s.yaml",
            "kubectl wait -n gpu --for=condition=complete --timeout=0 job/job-submit-2",
            "kubectl wait -n gpu --for=condition=complete --timeout=0 job/job-submit-2",
            "kubectl create -f job-3.k8s.yaml",
        ]
    );
    // Each Job's name is printed as it is made, as Slurm's ids are.
    let said = String::from_utf8_lossy(&ran.stdout);
    assert!(said.contains("job-0: submitted as job-submit-0") && said.contains("job-3: submitted as job-submit-3"), "{said}");
    let first = read(&written, "job-0.k8s.yaml");
    assert!(
        first.contains("name: job-submit-0") && first.contains("aztek-job: job") && first.contains("namespace: gpu") && first.contains("completions: 3") && first.contains("parallelism: 2") && first.contains("backoffLimit: 0") && first.contains("i=$JOB_COMPLETION_INDEX;") && first.contains("computeTask -index $i job"),
        "{first}"
    );
    // The run's folder is the copy's: each task writes its log there and prints it again for kubectl logs.
    assert!(first.contains("/submit/job-$i.log") && first.contains("exit $code"), "{first}");
    assert!(!first.contains("volumes:"), "no mounts asked for: {first}");
    let last = read(&written, "job-3.k8s.yaml");
    assert!(last.contains("completions: 1") && last.contains("parallelism: 1") && last.contains("i=$((JOB_COMPLETION_INDEX + 5));"), "{last}");
    // A Job that fails: the next is not made.
    let (_, calls, ran) = quick(&mut c, &[("kubectl", "case \"$*\" in *condition=complete*) exit 1 ;; *condition=failed*) exit 0 ;; esac")]);
    assert!(!ran.status.success());
    assert!(String::from_utf8_lossy(&ran.stderr).contains("job-submit-0: a task failed"), "{}", String::from_utf8_lossy(&ran.stderr));
    assert_eq!(calls.lines().filter(|l| l.contains("create -f")).count(), 1, "{calls}");
    // A pod whose container cannot start (an image the node cannot fetch) is waited for by Kubernetes for ever: the
    // Job is deleted, the script fails with the reason, and nothing after it is made.
    let stuck = "case \"$*\" in *condition=*) exit 1 ;; *get\\ pods*) echo 'ErrImagePull: failed to pull image \"nowhere:0\"' ;; esac";
    let (_, calls, ran) = quick(&mut c, &[("kubectl", stuck)]);
    assert!(!ran.status.success());
    let said = String::from_utf8_lossy(&ran.stderr);
    assert!(said.contains("job-submit-0: a task's container cannot start (ErrImagePull: failed to pull image \"nowhere:0\")"), "{said}");
    assert!(calls.lines().any(|l| l == "kubectl delete -n gpu job job-submit-0 --wait=false"), "{calls}");
    assert_eq!(calls.lines().filter(|l| l.contains("create -f")).count(), 1, "{calls}");
    // A cluster that stops answering while a stage runs (or a Job deleted from outside): the script gives up after
    // three looks in a row (two minutes when the server is not there) rather than waiting for ever.
    let gone = "case \"$*\" in *condition=*) exit 1 ;; *get\\ -n\\ gpu\\ --request-timeout*) echo 'The connection to the server was refused' >&2; exit 1 ;; esac";
    let (_, calls, ran) = quick(&mut c, &[("kubectl", gone)]);
    assert!(!ran.status.success());
    assert!(String::from_utf8_lossy(&ran.stderr).contains("job-submit-0: the cluster stopped answering, or the Job was deleted"), "{}", String::from_utf8_lossy(&ran.stderr));
    assert_eq!(calls.lines().filter(|l| l.contains("--request-timeout=20s job job-submit-0")).count(), 3, "{calls}");
    assert_eq!(calls.lines().filter(|l| l.contains("create -f")).count(), 1, "{calls}");
    // The Job refused (a name taken, a namespace not there): nothing after it, and the script fails.
    let (_, calls, ran) = quick(&mut c, &[("kubectl", "case \"$1\" in create) echo 'Error from server (NotFound): namespaces \"gpu\" not found' >&2; exit 1 ;; esac")]);
    assert!(!ran.status.success());
    assert_eq!(calls.lines().count(), 1, "{calls}");

    // Mounts: a folder of the node (hostPath) at its own path or another, and a claim; anything else is refused.
    c.mel_checked("setAttr -type \"string\" farm.mounts \"/var/tmp/projects, /opt/aztek:/aztek ,renders:/mnt/renders\";").unwrap();
    let (written, _, _) = quick(&mut c, &[("kubectl", watch)]);
    let first = read(&written, "job-0.k8s.yaml");
    for part in [
        "volumeMounts:\n            - name: m0\n              mountPath: \"/var/tmp/projects\"",
        "- name: m1\n              mountPath: \"/aztek\"",
        "- name: m2\n              mountPath: \"/mnt/renders\"",
        "volumes:\n        - name: m0\n          hostPath:\n            path: \"/var/tmp/projects\"",
        "- name: m1\n          hostPath:\n            path: \"/opt/aztek\"",
        "- name: m2\n          persistentVolumeClaim:\n            claimName: \"renders\"",
    ] {
        assert!(first.contains(part), "{part:?} not in {first}");
    }
    for bad in ["renders", "renders:mnt", ":/mnt"] {
        c.mel_checked(&format!("setAttr -type \"string\" farm.mounts \"{bad}\";")).unwrap();
        let e = c.mel_checked("computePlan job").unwrap_err();
        assert!(e.contains("mounts"), "{bad}: {e}");
    }
    // <program> and <project>: the program's folder and the project's, where the tasks look for them.
    c.mel_checked("setAttr -type \"string\" farm.mounts \"<program>,<project>\"; setAttr -type \"string\" farm.program \"/opt/aztek-9/AppRun\";").unwrap();
    let (written, _, _) = quick(&mut c, &[("kubectl", watch)]);
    let first = read(&written, "job-0.k8s.yaml");
    let project = slash(&dir);
    assert!(first.contains("path: \"/opt/aztek-9\"") && first.contains(&format!("path: \"{project}\"")) && first.contains(&format!("mountPath: \"{project}\"")), "{first}");
    c.mel_checked("setAttr -type \"string\" farm.remoteProject \"/mnt/shows/one\";").unwrap();
    let (written, _, _) = quick(&mut c, &[("kubectl", watch)]);
    let first = read(&written, "job-0.k8s.yaml");
    assert!(first.contains(&format!("path: \"{project}\"")) && first.contains("mountPath: \"/mnt/shows/one\"") && first.contains("/mnt/shows/one/submit/job-$i.log"), "{first}");
    c.mel_checked("setAttr -type \"string\" farm.mounts \"\"; setAttr -type \"string\" farm.remoteProject \"\"; setAttr -type \"string\" farm.program \"/opt/aztek/aztek\";").unwrap();

    // No waiting: every mode's submission is the one file and the one command it always was.
    c.mel_checked("disconnectAttr gate.message last.after; disconnectAttr geo.message pack.after; disconnectAttr geo.message gate.after; disconnectAttr pack.message gate.after; setAttr farm.mode 3;").unwrap();
    let slurm = strings(&c.mel_checked("computePlan job").unwrap());
    assert_eq!(slurm.len(), 2);
    assert!(slurm[0].contains("#SBATCH --array=0-5%2"), "{}", slurm[0]);
    assert_eq!(slurm[1], "sbatch job.sbatch");
    c.mel_checked("setAttr farm.mode 6;").unwrap();
    let tasks: Value = serde_json::from_str(&strings(&c.mel_checked("computePlan job").unwrap())[0]).unwrap();
    assert!(tasks.as_array().unwrap().iter().all(|t| t["dependsOn"].is_null()));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_compute_context_shows_what_waits_for_what() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    c.mel_checked("createNode -n geo azCacheOut; createNode -n beauty azRenderOut; createNode -n pack azScriptOut; createNode -n gate azWaitOut; createNode -n job azJob;").unwrap();
    let net = |c: &Core| network(c, &json!({"context": "compute"}).to_string());
    let node = |c: &Core, id: &str| net(c)["nodes"].as_array().unwrap().iter().find(|n| n["id"] == id).cloned().unwrap();
    let n = node(&c, "gate");
    assert_eq!(n["type"], "azWaitOut");
    assert_eq!(n["info"], "waits for nothing yet");
    assert_eq!(n["actions"][0], json!(["Run", "outputRun gate"]));
    assert!(net(&c)["tools"].as_array().unwrap().iter().any(|t| t[0] == "Outputs" && t[1] == "Wait" && t[2] == "createNode azWaitOut"), "{}", net(&c)["tools"]);
    // A wire dropped from one output onto another makes the second start after the first.
    let options = |c: &Core, from: &str, to: &str| connect_options(c, &json!({"context": "compute", "from": from, "to": to}).to_string());
    let opts = options(&c, "geo", "gate");
    assert_eq!(opts[0], json!(["Start gate after geo", "connectAttr -na geo.message gate.after"]));
    c.mel_checked(opts[0][1].as_str().unwrap()).unwrap();
    c.mel_checked(options(&c, "beauty", "gate")[0][1].as_str().unwrap()).unwrap();
    c.mel_checked(options(&c, "gate", "pack")[0][1].as_str().unwrap()).unwrap();
    assert_eq!(node(&c, "gate")["info"], "waits for 2 outputs");
    c.mel_checked("setAttr -type \"string\" gate.files \"plates/a.exr; plates/b.exr; plates/c.exr\";").unwrap();
    assert_eq!(node(&c, "gate")["info"], "waits for 2 outputs, 3 files");
    c.mel_checked("disconnectAttr geo.message gate.after; disconnectAttr beauty.message gate.after; setAttr -type \"string\" gate.files \"plates/a.exr\";").unwrap();
    assert_eq!(node(&c, "gate")["info"], "waits for 1 file");
    c.mel_checked("connectAttr -na geo.message gate.after; connectAttr -na beauty.message gate.after;").unwrap();
    // Not offered twice, and not the other way round, straight or through the gate: that would be a ring.
    assert_eq!(options(&c, "geo", "gate"), json!([]));
    assert_eq!(options(&c, "gate", "geo"), json!([]));
    assert_eq!(options(&c, "pack", "geo"), json!([]));
    // An output onto a job is still the job running it.
    assert_eq!(options(&c, "gate", "job")[0][1], "connectAttr -na gate.message job.outputs");
    // The waiting shows as wires, and the one that waits stands below what it waits for.
    let wires = strings(&c.mel_checked("contextView -wires -context compute;").unwrap());
    for w in ["geo>gate", "beauty>gate", "gate>pack"] {
        assert!(wires.contains(&w.to_string()), "{w} is not in {wires:?}");
    }
    let y = |id: &str| node(&c, id)["y"].as_f64().unwrap();
    assert!(y("geo") < y("gate") && y("beauty") < y("gate") && y("gate") < y("pack"), "{} {} {} {}", y("geo"), y("beauty"), y("gate"), y("pack"));
}

#[test]
fn what_waits_for_what_comes_back_from_a_saved_scene() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = scene(&mut c, "saved");
    let file = slash(&dir.join("waits.ma"));
    c.mel_checked(&format!("setAttr gate.timeout 30; setAttr -type \"string\" gate.files \"plates/a.exr; plates/b.exr\"; file -rename \"{file}\"; file -type \"mayaAscii\"; file -save; file -new -force; file -open \"{file}\";")).unwrap();
    assert_eq!(c.mel_checked("nodeType gate").unwrap(), json!("azWaitOut"));
    assert_eq!(c.mel_checked("getAttr gate.timeout").unwrap(), json!(30.0));
    assert_eq!(c.mel_checked("getAttr gate.files").unwrap(), json!("plates/a.exr; plates/b.exr"));
    assert_eq!(strings(&c.mel_checked("listConnections -s 1 -d 0 gate.after").unwrap()), vec!["geo", "pack"]);
    assert_eq!(strings(&c.mel_checked("computePlan -after job").unwrap()), vec!["", "", "", "0 1 2", "0 1 2 3", "4"]);
    let _ = std::fs::remove_dir_all(dir);
}

/// A job run for real, with the built program: a cache in three tasks, a script that starts only when all of it is
/// written and says what it found, a wait-for that waits for the script and for the file it writes, and a script
/// after that. Each task is a process that opens the run's copy.
#[cfg(unix)]
#[test]
fn a_real_run_waits() {
    let Some(bin) = std::env::var_os("AZTEK_BIN") else { return };
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = scene(&mut c, "real");
    let d = slash(&dir);
    let pack = format!(
        "import os\nparts = sorted(f for f in os.listdir('{d}/cache') if f.startswith('geo.'))\npath = '{d}/packed.txt'\nwith open(path, 'w') as f:\n    f.write(' '.join(parts))\nazFiles.append(path)\n"
    );
    let last = format!("import os\npath = '{d}/last.txt'\nwith open(path, 'w') as f:\n    f.write(open('{d}/packed.txt').read())\nazFiles.append(path)\n");
    c.mel_checked(&format!(
        "setAttr pack.language 1; setAttr -type \"string\" pack.script {}; setAttr last.language 1; setAttr -type \"string\" last.script {}; \
         setAttr -type \"string\" gate.files \"packed.txt\"; setAttr -type \"string\" farm.program \"{}\"; setAttr farm.maxTasks 4;",
        mel(&pack),
        mel(&last),
        slash(Path::new(&bin))
    ))
    .unwrap();
    let run = c.mel_checked("computeRun job").unwrap().as_str().unwrap().to_string();
    let record: Value = serde_json::from_str(&std::fs::read_to_string(Path::new(&run).join("run.json")).unwrap()).unwrap();
    assert_eq!(record["exitCodes"], json!([0, 0, 0, 0, 0, 0]));
    // The script saw all three parts of the cache: it started when the last of them was written.
    assert_eq!(std::fs::read_to_string(dir.join("packed.txt")).unwrap(), "geo.1-4.abc geo.5-8.abc geo.9-10.abc");
    assert_eq!(std::fs::read_to_string(dir.join("last.txt")).unwrap(), "geo.1-4.abc geo.5-8.abc geo.9-10.abc");
    // A gate that waits for a file nobody writes fails its task, and the script after it is not started.
    c.mel_checked("setAttr -type \"string\" gate.files \"never.txt\";").unwrap();
    std::fs::remove_file(dir.join("last.txt")).unwrap();
    let e = c.mel_checked("computeRun job").unwrap_err();
    assert!(e.contains("2 of 6 failed: 4 (exit 1), 5 (not started: what it waits for failed)"), "{e}");
    assert!(!dir.join("last.txt").exists());
    let runs = strings(&c.mel_checked("computePlan -runs job").unwrap());
    let log = std::fs::read_to_string(Path::new(runs.last().unwrap()).join("task-4.log")).unwrap();
    assert!(log.contains("gate: there is no") && log.contains("never.txt"), "{log}");
    let _ = std::fs::remove_dir_all(dir);
}
