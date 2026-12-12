//! The Cache & Render and Compute contexts' nodes: outputs, jobs and dispatchers.

use aztek_host::context_graph::network;
use aztek_host::Core;
use serde_json::{json, Value};

fn strings(v: &Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().map(|x| x.as_str().unwrap_or("").to_string()).collect()).unwrap_or_default()
}

fn job_scene(c: &mut Core) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("aztek-pipeline-{}-{:?}", std::process::id(), std::thread::current().id()));
    std::fs::create_dir_all(&dir).unwrap();
    let scene = dir.join("shot.ma");
    c.mel_checked(&format!(
        "polyCube -n box; setKeyframe -t 1 -v 0 box.tx; setKeyframe -t 20 -v 5 box.tx; playbackOptions -min 1 -max 20; \
         createNode -n cacheOut azCacheOut; setAttr -type \"string\" cacheOut.file \"{}\"; connectAttr -na box.message cacheOut.objects; \
         createNode -n job azJob; setAttr job.chunkSize 8; connectAttr -na cacheOut.message job.outputs; \
         createNode -n farm azDispatcher; connectAttr farm.message job.dispatcher[0]; \
         file -rename \"{}\"; file -type \"mayaAscii\"; file -save;",
        dir.join("box.abc").to_string_lossy().replace('\\', "/"),
        scene.to_string_lossy().replace('\\', "/")
    ))
    .unwrap();
    dir
}

#[test]
fn a_cache_output_writes_its_file() {
    let mut c = Core::new();
    let dir = job_scene(&mut c);
    let files = strings(&c.mel_checked("outputRun cacheOut").unwrap());
    assert_eq!(files.len(), 1);
    assert!(std::path::Path::new(&files[0]).is_file(), "{files:?}");
    assert!(std::fs::metadata(&files[0]).unwrap().len() > 100);
    // A share of the frames goes to a file of its own.
    let part = strings(&c.mel_checked("outputRun -frames \"1 8\" cacheOut").unwrap());
    assert!(part[0].ends_with("box.1-8.abc"), "{part:?}");
    assert!(c.mel_checked("outputRun box").is_err());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_job_cuts_its_outputs_into_tasks() {
    let mut c = Core::new();
    let dir = job_scene(&mut c);
    assert_eq!(strings(&c.mel_checked("computePlan -tasks job").unwrap()), vec!["cacheOut 1 8 1", "cacheOut 9 16 1", "cacheOut 17 20 1"]);
    c.mel_checked("setAttr cacheOut.useTimeSlider 0; setAttr cacheOut.startFrame 10; setAttr cacheOut.endFrame 12; setAttr cacheOut.byFrame 2;").unwrap();
    assert_eq!(strings(&c.mel_checked("computePlan -tasks job").unwrap()), vec!["cacheOut 10 12 2"]);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn every_dispatcher_mode_words_the_same_task() {
    let mut c = Core::new();
    let dir = job_scene(&mut c);
    c.mel_checked("setAttr -type \"string\" farm.program \"/opt/aztek/aztek\";").unwrap();
    let local = strings(&c.mel_checked("computePlan job").unwrap());
    assert_eq!(local.len(), 3);
    assert!(local[1].starts_with("/opt/aztek/aztek --batch ") && local[1].ends_with("--command \"computeTask -index 1 job\""), "{}", local[1]);

    c.mel_checked("setAttr farm.mode 1;").unwrap();
    assert!(c.mel_checked("computePlan job").is_err(), "hosts needs machines");
    c.mel_checked("setAttr -type \"string\" farm.hosts \"render01, render02\";").unwrap();
    let hosts = strings(&c.mel_checked("computePlan job").unwrap());
    assert!(hosts[0].starts_with("ssh render01 ") && hosts[1].starts_with("ssh render02 ") && hosts[2].starts_with("ssh render01 "), "{hosts:?}");

    c.mel_checked("setAttr farm.mode 2; setAttr farm.maxTasks 2;").unwrap();
    let mpi = strings(&c.mel_checked("computePlan job").unwrap());
    assert_eq!(mpi.len(), 1);
    assert!(mpi[0].starts_with("mpirun -np 2 --host render01,render02 /opt/aztek/aztek --batch ") && mpi[0].contains("computeTask -rank job"), "{}", mpi[0]);

    c.mel_checked("setAttr farm.mode 3; setAttr -type \"string\" farm.queue \"gpu\";").unwrap();
    let slurm = strings(&c.mel_checked("computePlan job").unwrap());
    assert!(slurm[0].contains("#SBATCH --array=0-2%2") && slurm[0].contains("#SBATCH --partition=gpu") && slurm[0].contains("computeTask -index $SLURM_ARRAY_TASK_ID job"), "{}", slurm[0]);
    assert_eq!(slurm[1], "sbatch job.sbatch");

    c.mel_checked("setAttr farm.mode 4;").unwrap();
    let deadline = strings(&c.mel_checked("computePlan job").unwrap());
    assert!(deadline[0].starts_with("deadlinecommand -SubmitCommandLineJob ") && deadline[0].contains("-frames 0-2") && deadline[0].contains("<STARTFRAME>"), "{}", deadline[0]);

    c.mel_checked("setAttr farm.mode 5;").unwrap();
    assert!(c.mel_checked("computePlan job").is_err(), "awsBatch needs a job definition");
    c.mel_checked("setAttr -type \"string\" farm.image \"aztek-task:3\";").unwrap();
    let aws = strings(&c.mel_checked("computePlan job").unwrap());
    let spec: Value = serde_json::from_str(&aws[0]).unwrap();
    assert_eq!(spec["arrayProperties"]["size"], 3);
    assert_eq!(spec["jobQueue"], "gpu");
    assert_eq!(spec["jobDefinition"], "aztek-task:3");
    assert!(spec["containerOverrides"]["command"][2].as_str().unwrap().contains("AWS_BATCH_JOB_ARRAY_INDEX"));

    c.mel_checked("setAttr farm.mode 6;").unwrap();
    let azure = strings(&c.mel_checked("computePlan job").unwrap());
    let tasks: Value = serde_json::from_str(&azure[0]).unwrap();
    assert_eq!(tasks.as_array().unwrap().len(), 3);
    assert!(tasks[2]["commandLine"].as_str().unwrap().contains("computeTask -index 2 job"));

    c.mel_checked("setAttr farm.mode 7;").unwrap();
    let gcp: Value = serde_json::from_str(&strings(&c.mel_checked("computePlan job").unwrap())[0]).unwrap();
    assert_eq!(gcp["taskGroups"][0]["taskCount"], 3);
    assert_eq!(gcp["taskGroups"][0]["parallelism"], 2);

    c.mel_checked("setAttr farm.mode 8;").unwrap();
    let written = strings(&c.mel_checked(&format!("computePlan -write \"{}\" job", dir.join("submit").to_string_lossy().replace('\\', "/"))).unwrap());
    let yaml = std::fs::read_to_string(&written[0]).unwrap();
    assert!(yaml.contains("completionMode: Indexed") && yaml.contains("completions: 3") && yaml.contains("parallelism: 2") && yaml.contains("JOB_COMPLETION_INDEX"), "{yaml}");
    assert_eq!(written[1], "kubectl apply -f job.k8s.yaml");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_task_runs_its_share_and_a_rank_takes_every_nth() {
    let mut c = Core::new();
    let dir = job_scene(&mut c);
    let one = strings(&c.mel_checked("computeTask -index 2 job").unwrap());
    assert!(one[0].ends_with("box.17-20.abc") && std::path::Path::new(&one[0]).is_file(), "{one:?}");
    assert!(c.mel_checked("computeTask -index 3 job").is_err());
    // Alone, a rank is the only one: it runs them all.
    assert_eq!(strings(&c.mel_checked("computeTask -rank job").unwrap()).len(), 3);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_job_needs_a_saved_scene_and_an_output() {
    let mut c = Core::new();
    c.mel_checked("createNode -n job azJob;").unwrap();
    let e = c.mel_checked("computePlan job").unwrap_err();
    assert!(e.contains("no output is wired"), "{e}");
    c.mel_checked("createNode -n out azRenderOut; connectAttr -na out.message job.outputs;").unwrap();
    let e = c.mel_checked("computePlan job").unwrap_err();
    assert!(e.contains("save the scene first"), "{e}");
}

#[test]
fn outputs_jobs_and_dispatchers_show_in_their_contexts() {
    let mut c = Core::new();
    let dir = job_scene(&mut c);
    let ids = |v: &Value| -> Vec<String> { v["nodes"].as_array().unwrap().iter().map(|n| n["id"].as_str().unwrap().to_string()).collect() };
    let wired = |v: &Value, a: &str, b: &str| v["wires"].as_array().unwrap().iter().any(|w| w[0] == a && w[1] == b);
    let out = network(&c, &json!({"context": "output"}).to_string());
    assert!(ids(&out).contains(&"cacheOut".to_string()));
    assert!(wired(&out, "box", "cacheOut"), "{}", out["wires"]);
    let compute = network(&c, &json!({"context": "compute"}).to_string());
    assert!(wired(&compute, "cacheOut", "job") && wired(&compute, "farm", "job"), "{}", compute["wires"]);
    // Dragging a wire means the same connections.
    let opts = aztek_host::context_graph::connect_options(&c, &json!({"context": "compute", "from": "farm", "to": "job"}).to_string());
    assert_eq!(opts[0][1], "connectAttr -f farm.message job.dispatcher[0]");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn outputs_and_jobs_come_back_from_a_saved_scene() {
    let mut c = Core::new();
    let dir = job_scene(&mut c);
    c.mel_checked("setAttr farm.mode 1; setAttr -type \"string\" farm.hosts \"render01\"; setAttr cacheOut.byFrame 2; file -save;").unwrap();
    let scene = dir.join("shot.ma").to_string_lossy().replace('\\', "/");
    let mut c = Core::new();
    c.mel_checked(&format!("file -f -o \"{scene}\";")).unwrap();
    assert_eq!(strings(&c.mel_checked("computePlan -tasks job").unwrap()), vec!["cacheOut 1 15 2", "cacheOut 17 19 2"]);
    let lines = strings(&c.mel_checked("computePlan job").unwrap());
    assert!(lines[0].starts_with("ssh render01 "), "{lines:?}");
    assert_eq!(strings(&c.mel_checked("listConnections cacheOut.objects").unwrap()), vec!["box"]);
    let _ = std::fs::remove_dir_all(dir);
}
