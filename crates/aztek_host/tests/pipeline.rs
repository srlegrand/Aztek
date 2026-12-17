//! The Compute context's nodes: outputs, jobs and dispatchers.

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
    // The Job is named by the job and the run (the folder's name): a second run is a Job of its own, which `create`
    // makes and `apply` would have refused, since a Job's spec cannot change.
    assert!(yaml.contains("name: job-submit\n"), "{yaml}");
    assert_eq!(written[1], "kubectl create -f job.k8s.yaml && echo \"job: submitted as job-submit\"");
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
fn a_job_needs_an_output_but_no_saved_scene() {
    let mut c = Core::new();
    let dir = project("unsaved");
    c.mel_checked(&format!("workspace -openWorkspace \"{}\"; createNode -n job azJob;", slash(&dir))).unwrap();
    let e = c.mel_checked("computePlan job").unwrap_err();
    assert!(e.contains("no output is wired"), "{e}");
    c.mel_checked("createNode -n out azRenderOut; connectAttr -na out.message job.outputs; playbackOptions -min 1 -max 20;").unwrap();
    // A scene that was never saved has no file to open: the plan names the copy a run would write.
    let lines = strings(&c.mel_checked("computePlan job").unwrap());
    assert_eq!(lines.len(), 2);
    let scene = lines[0].split(" --batch ").nth(1).unwrap().split(" --command ").next().unwrap().to_string();
    assert!(scene.starts_with(&format!("{}/compute/job/", slash(&dir))) && scene.ends_with("/untitled.ma"), "{scene}");
    // A plan writes nothing.
    assert!(!dir.join("compute").exists());
    assert_eq!(c.mel_checked("file -q -sceneName").unwrap(), json!(""));
    let _ = std::fs::remove_dir_all(dir);
}

// The time slider's range is one for the whole process, and tests run side by side: every test here keeps it 1 to 20.
fn slash(p: &std::path::Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

fn project(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("aztek-pipeline-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A stand-in for the program on the far side: it notes how it was called and says all went well.
#[cfg(unix)]
fn stand_in(dir: &std::path::Path) -> String {
    use std::os::unix::fs::PermissionsExt;
    let path = dir.join("far-side.sh");
    std::fs::write(&path, "#!/bin/sh\nfor a in \"$@\"; do printf '%s\\n' \"$a\"; done\n").unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    slash(&path)
}

#[cfg(unix)]
#[test]
fn a_run_writes_its_own_copy_and_leaves_the_scene_alone() {
    let mut c = Core::new();
    let dir = job_scene(&mut c);
    let shot = dir.join("shot.ma");
    c.mel_checked(&format!("workspace -openWorkspace \"{}\"; setAttr -type \"string\" farm.program \"{}\"; file -save;", slash(&dir), stand_in(&dir))).unwrap();
    let on_disk = std::fs::read(&shot).unwrap();
    // Work that is not saved: a new object, and the cache now takes it too.
    c.mel_checked("polySphere -n notSavedYet; connectAttr -na notSavedYet.message cacheOut.objects;").unwrap();
    assert_eq!(c.mel_checked("file -q -modified").unwrap(), json!(true));

    let run = c.mel_checked("computeRun job").unwrap().as_str().unwrap().to_string();
    let run = std::path::Path::new(&run);
    assert_eq!(run.parent().unwrap(), dir.join("compute").join("job"), "{}", run.display());

    // The user's file, its name and its unsaved state are as they were.
    assert_eq!(std::fs::read(&shot).unwrap(), on_disk);
    assert_eq!(c.mel_checked("file -q -modified").unwrap(), json!(true));
    assert_eq!(c.mel_checked("file -q -sceneName").unwrap(), json!(slash(&shot)));

    // The copy holds the scene as it was when the run started, the unsaved work included, and stays.
    let copy = run.join("shot.ma");
    let text = std::fs::read_to_string(&copy).unwrap();
    assert!(text.contains("notSavedYet") && !String::from_utf8_lossy(&on_disk).contains("notSavedYet"));
    let record: Value = serde_json::from_str(&std::fs::read_to_string(run.join("run.json")).unwrap()).unwrap();
    assert_eq!(record["job"], "job");
    assert_eq!(record["mode"], "local");
    assert_eq!(record["scene"], json!(slash(&copy)));
    assert_eq!(record["sceneCopied"], true);
    assert_eq!(record["source"], json!(slash(&shot)));
    assert_eq!(record["unsavedChanges"], true);
    assert_eq!(record["runAs"]["scene"], json!(slash(&shot)));
    assert_eq!(record["runAs"]["project"].as_str().unwrap().trim_end_matches('/'), slash(&dir));
    assert_eq!(strings(&record["tasks"]), vec!["cacheOut 1 8 1", "cacheOut 9 16 1", "cacheOut 17 20 1"]);
    assert_eq!(record["exitCodes"], json!([0, 0, 0]));
    let started = record["started"].as_str().unwrap();
    assert!(started.len() == 20 && started.ends_with('Z') && &started[10..11] == "T", "{started}");
    // The hash is the copy's, so a render that carries it can be matched to its scene.
    let hash = record["sha256"].as_str().unwrap();
    assert_eq!(hash.len(), 64);
    let sum = std::process::Command::new("sha256sum").arg(&copy).output();
    if let Ok(out) = sum {
        if out.status.success() {
            assert!(String::from_utf8_lossy(&out.stdout).starts_with(hash));
        }
    }

    // Every task was handed the copy, not the user's file.
    for i in 0..3 {
        let log = std::fs::read_to_string(run.join(format!("task-{i}.log"))).unwrap();
        let words: Vec<&str> = log.lines().collect();
        assert_eq!(words, vec!["--batch", slash(&copy).as_str(), "--command", format!("computeTask -index {i} job").as_str()], "{log}");
    }

    // A second run is a second folder with its own copy; the first is still there.
    c.mel_checked("polyCone -n later;").unwrap();
    let second = c.mel_checked("computeRun job").unwrap().as_str().unwrap().to_string();
    assert_ne!(std::path::Path::new(&second), run);
    assert!(std::fs::read_to_string(std::path::Path::new(&second).join("shot.ma")).unwrap().contains("later"));
    assert!(!std::fs::read_to_string(&copy).unwrap().contains("later"));
    assert_eq!(strings(&c.mel_checked("computePlan -runs job").unwrap()), vec![slash(run), second]);
    let _ = std::fs::remove_dir_all(dir);
}

#[cfg(unix)]
#[test]
fn a_scene_never_saved_runs_from_its_copy() {
    let mut c = Core::new();
    let dir = project("never-saved");
    c.mel_checked(&format!(
        "workspace -openWorkspace \"{}\"; polyCube -n box; playbackOptions -min 1 -max 20; createNode -n geo azCacheOut; createNode -n job azJob; connectAttr -na geo.message job.outputs; \
         createNode -n farm azDispatcher; connectAttr farm.message job.dispatcher[0]; setAttr -type \"string\" farm.program \"{}\";",
        slash(&dir),
        stand_in(&dir)
    ))
    .unwrap();
    let run = c.mel_checked("computeRun job").unwrap().as_str().unwrap().to_string();
    let run = std::path::Path::new(&run);
    assert!(std::fs::read_to_string(run.join("untitled.ma")).unwrap().contains("box"));
    let record: Value = serde_json::from_str(&std::fs::read_to_string(run.join("run.json")).unwrap()).unwrap();
    assert_eq!(record["source"], "");
    assert_eq!(record["runAs"]["scene"], "");
    // Still a scene with no name and no file.
    assert_eq!(c.mel_checked("file -q -sceneName").unwrap(), json!(""));
    let _ = std::fs::remove_dir_all(dir);
}

#[cfg(unix)]
#[test]
fn a_failed_task_is_named_and_the_run_is_kept() {
    use std::os::unix::fs::PermissionsExt;
    let mut c = Core::new();
    let dir = job_scene(&mut c);
    let bad = dir.join("fails.sh");
    std::fs::write(&bad, "#!/bin/sh\necho no licence >&2\nexit 3\n").unwrap();
    std::fs::set_permissions(&bad, std::fs::Permissions::from_mode(0o755)).unwrap();
    c.mel_checked(&format!("workspace -openWorkspace \"{}\"; setAttr -type \"string\" farm.program \"{}\"; setAttr job.chunkSize 20;", slash(&dir), slash(&bad))).unwrap();
    let e = c.mel_checked("computeRun job").unwrap_err();
    assert!(e.contains("1 of 1 failed: 0 (exit 3)"), "{e}");
    let runs = strings(&c.mel_checked("computePlan -runs job").unwrap());
    assert_eq!(runs.len(), 1);
    let run = std::path::Path::new(&runs[0]);
    let record: Value = serde_json::from_str(&std::fs::read_to_string(run.join("run.json")).unwrap()).unwrap();
    assert_eq!(record["exitCodes"], json!([3]));
    assert!(run.join("shot.ma").is_file());
    assert!(std::fs::read_to_string(run.join("task-0.log")).unwrap().contains("no licence"));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_far_side_can_see_the_project_somewhere_else() {
    let mut c = Core::new();
    let dir = job_scene(&mut c);
    c.mel_checked(&format!("workspace -openWorkspace \"{}\"; setAttr -type \"string\" farm.program \"/opt/aztek/aztek\"; setAttr -type \"string\" farm.remoteProject \"/mnt/shows/demo\";", slash(&dir))).unwrap();
    let lines = strings(&c.mel_checked("computePlan job").unwrap());
    assert!(lines[0].starts_with("/opt/aztek/aztek --batch /mnt/shows/demo/compute/job/") && lines[0].contains("/shot.ma --command "), "{}", lines[0]);
    // Written out by hand into a folder of the project: the copy is there, and the record says what a task takes
    // itself to be.
    let submit = dir.join("submit");
    c.mel_checked(&format!("setAttr farm.mode 3; computePlan -write \"{}\" job;", slash(&submit))).unwrap();
    assert!(submit.join("shot.ma").is_file());
    let script = std::fs::read_to_string(submit.join("job.sbatch")).unwrap();
    assert!(script.contains("--batch /mnt/shows/demo/submit/shot.ma --command"), "{script}");
    let record: Value = serde_json::from_str(&std::fs::read_to_string(submit.join("run.json")).unwrap()).unwrap();
    assert_eq!(record["scene"], json!(slash(&submit.join("shot.ma"))));
    assert_eq!(record["runAs"], json!({"scene": "/mnt/shows/demo/shot.ma", "project": "/mnt/shows/demo"}));
    // Written by hand is not a run of the job.
    assert!(strings(&c.mel_checked("computePlan -runs job").unwrap()).is_empty());
    let _ = std::fs::remove_dir_all(dir);
}

#[cfg(unix)]
#[test]
fn a_dispatcher_with_a_scene_of_its_own_copies_nothing() {
    let mut c = Core::new();
    let dir = job_scene(&mut c);
    c.mel_checked(&format!("workspace -openWorkspace \"{}\"; setAttr -type \"string\" farm.program \"{}\"; setAttr -type \"string\" farm.scene \"/mnt/shows/demo/shot_v3.ma\"; setAttr job.chunkSize 20;", slash(&dir), stand_in(&dir))).unwrap();
    assert!(strings(&c.mel_checked("computePlan job").unwrap())[0].contains(" --batch /mnt/shows/demo/shot_v3.ma "));
    let run = c.mel_checked("computeRun job").unwrap().as_str().unwrap().to_string();
    let run = std::path::Path::new(&run);
    assert!(!run.join("shot.ma").exists());
    let record: Value = serde_json::from_str(&std::fs::read_to_string(run.join("run.json")).unwrap()).unwrap();
    assert_eq!(record["scene"], "/mnt/shows/demo/shot_v3.ma");
    assert_eq!(record["sceneCopied"], false);
    assert!(record.get("sha256").is_none());
    assert!(std::fs::read_to_string(run.join("task-0.log")).unwrap().contains("/mnt/shows/demo/shot_v3.ma"));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn outputs_jobs_and_dispatchers_show_in_one_context() {
    let mut c = Core::new();
    let dir = job_scene(&mut c);
    let ids = |v: &Value| -> Vec<String> { v["nodes"].as_array().unwrap().iter().map(|n| n["id"].as_str().unwrap().to_string()).collect() };
    let wired = |v: &Value, a: &str, b: &str| v["wires"].as_array().unwrap().iter().any(|w| w[0] == a && w[1] == b);
    let node = |v: &Value, id: &str| v["nodes"].as_array().unwrap().iter().find(|n| n["id"] == id).cloned().unwrap_or_else(|| panic!("no {id}"));
    // What is cached, the cache, the job that runs it and where it runs: one network, top down.
    let compute = network(&c, &json!({"context": "compute"}).to_string());
    assert_eq!(compute["context"], "compute");
    for want in ["box", "cacheOut", "job", "farm"] {
        assert!(ids(&compute).contains(&want.to_string()), "{want} in {:?}", ids(&compute));
    }
    assert!(wired(&compute, "box", "cacheOut") && wired(&compute, "cacheOut", "job") && wired(&compute, "farm", "job"), "{}", compute["wires"]);
    let y = |id: &str| node(&compute, id)["y"].as_f64().unwrap();
    assert!(y("box") < y("cacheOut") && y("cacheOut") < y("job"), "{} {} {}", y("box"), y("cacheOut"), y("job"));
    // A dispatcher sits in the row above its job, beside the job's outputs, not at the top with the objects.
    assert_eq!(y("farm"), y("cacheOut"));
    assert!(y("box") < y("farm") && y("farm") < y("job"));
    // The object is another context's and stands at the edge; the output is at home here.
    assert_eq!(node(&compute, "box")["edge"], true);
    assert_eq!(node(&compute, "cacheOut")["edge"], false);
    assert_eq!(node(&compute, "cacheOut")["home"], "compute");
    assert_eq!(node(&compute, "cacheOut")["actions"][0], json!(["Run", "outputRun cacheOut"]));
    assert_eq!(node(&compute, "job")["actions"][0], json!(["Run", "computeRun job"]));
    // Dragging a wire means the same connections.
    let option = |from: &str, to: &str| aztek_host::context_graph::connect_options(&c, &json!({"context": "compute", "from": from, "to": to}).to_string())[0][1].clone();
    assert_eq!(option("farm", "job"), "connectAttr -f farm.message job.dispatcher[0]");
    assert_eq!(option("cacheOut", "job"), "connectAttr -na cacheOut.message job.outputs");
    assert_eq!(option("box", "cacheOut"), "connectAttr -na box.message cacheOut.objects");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn cache_and_render_is_no_longer_a_context_of_its_own() {
    let mut c = Core::new();
    c.mel_checked("camera -n shotCam; createNode -n beauty azRenderOut; createNode -n geo azCacheOut; createNode -n job azJob; createNode -n farm azDispatcher;").unwrap();
    let compute = network(&c, &json!({"context": "compute"}).to_string());
    let contexts: Vec<(String, String, u64)> = compute["contexts"].as_array().unwrap().iter().map(|k| (k[0].as_str().unwrap().to_string(), k[1].as_str().unwrap().to_string(), k[2].as_u64().unwrap())).collect();
    let keys: Vec<&str> = contexts.iter().map(|k| k.0.as_str()).collect();
    assert_eq!(keys, vec!["scene", "geometry", "simulation", "rig", "materials", "lighting", "compute", "compositing", "ml", "realtime"]);
    assert!(contexts.iter().all(|k| k.1 != "Cache & Render"), "{contexts:?}");
    // The tab counts outputs, jobs and dispatchers together.
    let before = contexts.iter().find(|k| k.0 == "compute").unwrap().2;
    c.mel_checked("delete beauty geo job farm;").unwrap();
    let after = network(&c, &json!({"context": "compute"}).to_string())["contexts"].as_array().unwrap().iter().find(|k| k[0] == "compute").unwrap()[2].as_u64().unwrap();
    assert_eq!(before - after, 4);
    // Its Tab menu makes all nine.
    let tools: Vec<(String, String)> = compute["tools"].as_array().unwrap().iter().map(|t| (t[0].as_str().unwrap().to_string(), t[2].as_str().unwrap().to_string())).collect();
    assert_eq!(
        tools,
        vec![
            ("Outputs".to_string(), "createNode azRenderOut".to_string()),
            ("Outputs".to_string(), "createNode azCacheOut".to_string()),
            ("Outputs".to_string(), "createNode azScriptOut".to_string()),
            ("Outputs".to_string(), "createNode azWaitOut".to_string()),
            ("Outputs".to_string(), "createNode azCopyOut".to_string()),
            ("Outputs".to_string(), "createNode azUsdOut".to_string()),
            ("Outputs".to_string(), "createNode azPlayblastOut".to_string()),
            ("Jobs".to_string(), "createNode azJob".to_string()),
            ("Jobs".to_string(), "createNode azDispatcher".to_string()),
        ]
    );
    // The old key is refused by name and falls back to the scene as any unknown key does.
    let e = c.mel_checked("contextView -context output;").unwrap_err();
    assert!(e.contains("output is not a context"), "{e}");
    assert_eq!(network(&c, &json!({"context": "output"}).to_string())["context"], "scene");
    // What is left is what every scene starts with: the renderer's driver and filter nodes and the render layer.
    let left = strings(&c.mel_checked("contextView -nodes -context compute;").unwrap());
    assert_eq!(left, strings(&Core::new().mel_checked("contextView -nodes -context compute;").unwrap()));
    assert!(!left.iter().any(|n| ["beauty", "geo", "job", "farm"].contains(&n.as_str())), "{left:?}");
    c.mel_checked("createNode -n beauty azRenderOut; createNode -n job azJob; connectAttr -na beauty.message job.outputs;").unwrap();
    assert_eq!(strings(&c.mel_checked("contextView -wires -context compute;").unwrap()), vec!["beauty>job"]);
    // A camera dragged onto a render is the camera it renders through.
    let opts = aztek_host::context_graph::connect_options(&c, &json!({"context": "compute", "from": "shotCam", "to": "beauty"}).to_string());
    assert_eq!(opts[0][1], "setAttr -type \"string\" beauty.camera \"shotCam\"");
}

#[test]
fn a_render_shows_the_camera_it_names() {
    let mut c = Core::new();
    c.mel_checked("camera -n shotCam; camera -n otherCam; polyCube -n box; createNode -n beauty azRenderOut; createNode -n plain azRenderOut;").unwrap();
    let wires = |c: &mut Core| strings(&c.mel_checked("contextView -wires -context compute;").unwrap());
    let nodes = |c: &mut Core| strings(&c.mel_checked("contextView -nodes -context compute;").unwrap());
    assert!(wires(&mut c).is_empty(), "{:?}", wires(&mut c));
    assert!(!nodes(&mut c).contains(&"shotCam".to_string()));
    c.mel_checked("setAttr -type \"string\" beauty.camera \"shotCam\";").unwrap();
    assert_eq!(wires(&mut c), vec!["shotCam>beauty"]);
    let net = network(&c, &json!({"context": "compute"}).to_string());
    let cam = net["nodes"].as_array().unwrap().iter().find(|n| n["id"] == "shotCam").unwrap();
    assert_eq!(cam["edge"], true);
    assert_eq!(cam["type"], "camera");
    // The shape's name means the same camera; a name that is no camera, or no node, draws nothing.
    c.mel_checked("setAttr -type \"string\" beauty.camera \"shotCamShape\"; setAttr -type \"string\" plain.camera \"box\";").unwrap();
    assert_eq!(wires(&mut c), vec!["shotCam>beauty"]);
    c.mel_checked("setAttr -type \"string\" plain.camera \"gone\";").unwrap();
    assert_eq!(wires(&mut c), vec!["shotCam>beauty"]);
    // Two renders through one camera: one camera node, two wires.
    c.mel_checked("setAttr -type \"string\" plain.camera \"shotCam\";").unwrap();
    assert_eq!(wires(&mut c), vec!["shotCam>beauty", "shotCam>plain"]);
    assert_eq!(nodes(&mut c).iter().filter(|n| *n == "shotCam").count(), 1);
}

/// A small picture's worth of render settings and a render node of one frame, in a project of its own.
fn render_scene(c: &mut Core, name: &str) -> std::path::PathBuf {
    let dir = project(name);
    c.mel_checked(&format!(
        "workspace -openWorkspace \"{}\"; polyCube -n box; camera -n shotCam; move 0 0 6 shotCam; \
         setAttr defaultResolution.width 16; setAttr defaultResolution.height 12; setAttr defaultHaroldRenderOptions.AASamples 1; \
         createNode -n beauty azRenderOut; setAttr -type \"string\" beauty.camera \"shotCam\"; \
         setAttr beauty.useTimeSlider 0; setAttr beauty.startFrame 3; setAttr beauty.endFrame 3;",
        slash(&dir)
    ))
    .unwrap();
    dir
}

#[test]
fn a_render_run_from_the_session_names_no_scene() {
    let mut c = Core::new();
    let dir = render_scene(&mut c, "names-no-scene");
    // Off until asked for, and kept by the scene's file.
    assert_eq!(c.mel_checked("getAttr beauty.sceneInMetadata").unwrap(), json!(false));
    assert_eq!(c.mel_checked("getAttr beauty.sim").unwrap(), json!(false));
    c.mel_checked("setAttr beauty.sceneInMetadata 1;").unwrap();
    // outputRun has no copy of the scene to name: the image is written, and names nothing.
    let files = strings(&c.mel_checked("outputRun beauty").unwrap());
    assert_eq!(files.len(), 1, "{files:?}");
    assert!(files[0].ends_with(".exr"), "{files:?}");
    assert_eq!(aztek_render::output::exr_attributes(std::path::Path::new(&files[0])).unwrap(), Vec::new());
    assert_eq!(strings(&c.mel_checked(&format!("imageScene \"{}\"", slash(std::path::Path::new(&files[0])))).unwrap()), Vec::<String>::new());
    // What it was handed for the render does not stay behind for the next one.
    assert!(c.s.extras.harold.exr_attributes.is_empty());
    assert!(c.mel_checked("imageScene").is_err());
    assert!(c.mel_checked(&format!("imageScene \"{}/no-such.exr\"", slash(&dir))).is_err());

    let scene = slash(&dir.join("shot.ma"));
    c.mel_checked(&format!("file -rename \"{scene}\"; file -type \"mayaAscii\"; file -save;")).unwrap();
    assert!(std::fs::read_to_string(dir.join("shot.ma")).unwrap().contains("setAttr \".sceneInMetadata\" yes;"), "the attribute is in the file");
    let mut c = Core::new();
    c.mel_checked(&format!("file -f -o \"{scene}\";")).unwrap();
    assert_eq!(c.mel_checked("getAttr beauty.sceneInMetadata").unwrap(), json!(true));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_tasks_of_a_render_never_write_the_same_file() {
    let mut c = Core::new();
    let dir = render_scene(&mut c, "one-frame-shares");
    // One frame in all: the file has no number, as a still has none.
    let still = strings(&c.mel_checked("outputRun beauty").unwrap());
    // Three frames cut into tasks of one: each share is a file of its own, numbered as the whole range would be.
    c.mel_checked("setAttr beauty.endFrame 5; createNode -n job azJob; setAttr job.chunkSize 1; connectAttr -na beauty.message job.outputs;").unwrap();
    assert_eq!(strings(&c.mel_checked("computePlan -tasks job").unwrap()), vec!["beauty 3 3 1", "beauty 4 4 1", "beauty 5 5 1"]);
    let mut shares = Vec::new();
    for i in 0..3 {
        let files = strings(&c.mel_checked(&format!("computeTask -index {i} job")).unwrap());
        assert_eq!(files.len(), 1, "{files:?}");
        assert!(std::path::Path::new(&files[0]).is_file(), "{files:?}");
        shares.extend(files);
    }
    let whole = strings(&c.mel_checked("outputRun beauty").unwrap());
    assert_eq!(shares, whole, "the shares are the files the whole range writes");
    assert!(shares[0] != shares[1] && shares[1] != shares[2] && !shares.contains(&still[0]), "{shares:?} {still:?}");
    assert!(shares[0].contains("0003") && shares[2].contains("0005"), "{shares:?}");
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

#[test]
fn a_kubernetes_job_name_is_one_kubernetes_takes() {
    let mut c = Core::new();
    let dir = job_scene(&mut c);
    c.mel_checked("setAttr farm.mode 8; setAttr -type \"string\" farm.image \"aztek-task:local\"; rename job aVeryLongJobNameThatGoesOnAndOnPastWhatKubernetesTakes_2;").unwrap();
    let write = |c: &mut Core, folder: &str| {
        let written = strings(&c.mel_checked(&format!("computePlan -write \"{}\" aVeryLongJobNameThatGoesOnAndOnPastWhatKubernetesTakes_2", slash(&dir.join(folder)))).unwrap());
        std::fs::read_to_string(&written[0]).unwrap()
    };
    let yaml = write(&mut c, "20261215-080000-2");
    let name = yaml.lines().find_map(|l| l.strip_prefix("  name: ")).unwrap().to_string();
    // Lower case letters, digits and dashes, a letter first, no longer than 52, and the run's time kept whole.
    assert!(name.len() <= 52 && name.starts_with(|ch: char| ch.is_ascii_lowercase()), "{name}");
    assert!(name.chars().all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-') && !name.contains("--"), "{name}");
    assert!(name.ends_with("-20261215-080000-2") && name.starts_with("avery"), "{name}");
    // Two runs, two names.
    assert_ne!(name, write(&mut c, "20261215-080001").lines().find_map(|l| l.strip_prefix("  name: ")).unwrap());
    let _ = std::fs::remove_dir_all(dir);
}

/// A render node renders every renderable layer, each into its folder, or the layers it names; a name that is no
/// layer fails the run and the scene's current layer stays.
#[test]
fn a_render_node_renders_by_layer() {
    let mut c = Core::new();
    let dir = render_scene(&mut c, "by-layer");
    c.mel_checked("polySphere -n ball; createRenderLayer -n ballPass ball; createRenderLayer -n boxPass -mc box; createRenderLayer -n offPass -empty; setAttr offPass.renderable 0;").unwrap();
    assert_eq!(c.mel_checked("getAttr beauty.renderLayers").unwrap(), json!(""));
    let files = strings(&c.mel_checked("outputRun beauty").unwrap());
    let tail: Vec<String> = files.iter().map(|f| f.replace('\\', "/").rsplit('/').take(2).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("/")).collect();
    assert_eq!(tail.len(), 3, "{files:?}");
    assert!(tail[0].starts_with("masterLayer/") && tail[1].starts_with("ballPass/") && tail[2].starts_with("boxPass/"), "{tail:?}");
    for f in &files {
        assert!(std::path::Path::new(f).is_file(), "{f}");
    }
    assert_eq!(c.mel_checked("editRenderLayerGlobals -q -crl").unwrap(), json!("boxPass"));
    c.mel_checked("setAttr -type \"string\" beauty.renderLayers \"ballPass\";").unwrap();
    let files = strings(&c.mel_checked("outputRun beauty").unwrap());
    assert_eq!(files.len(), 1, "{files:?}");
    assert!(files[0].replace('\\', "/").contains("/ballPass/"), "{files:?}");
    c.mel_checked("setAttr -type \"string\" beauty.renderLayers \"ballPass,nothing\";").unwrap();
    let e = c.mel_checked("outputRun beauty").unwrap_err();
    assert!(e.to_string().contains("nothing is not a render layer"), "{e}");
    assert_eq!(c.mel_checked("editRenderLayerGlobals -q -crl").unwrap(), json!("boxPass"));
    let _ = std::fs::remove_dir_all(dir);
}
