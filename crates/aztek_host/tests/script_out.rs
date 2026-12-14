//! `azScriptOut`: a script as an output of the Compute context.
#![cfg(feature = "python")]

use aztek_host::context_graph::{connect_options, network};
use aztek_host::Core;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// The interpreters' globals (`$azFiles`, `azFiles`) and the time slider are one per process.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

fn strings(v: &Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().map(|x| x.as_str().unwrap_or("").to_string()).collect()).unwrap_or_default()
}

fn slash(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

fn project(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("aztek-script-out-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A MEL string literal.
fn mel(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n"))
}

fn scene(c: &mut Core, name: &str) -> PathBuf {
    let dir = project(name);
    c.mel_checked(&format!("workspace -openWorkspace \"{}\"; polyCube -n box; setKeyframe -t 1 -v 0 box.tx; setKeyframe -t 10 -v 9 box.tx; keyTangent -itt linear -ott linear box.tx; playbackOptions -min 1 -max 10; currentTime 4;", slash(&dir))).unwrap();
    dir
}

#[test]
fn a_mel_script_runs_once_and_gives_the_files_it_names() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = scene(&mut c, "mel");
    let file = slash(&dir.join("range.txt"));
    let script = format!(
        "global string $azOutput; global float $azFirstFrame; global float $azLastFrame; global float $azByFrame; global float $azFrame; global string $azFiles[];\n\
         int $f = `fopen \"{file}\" \"w\"`;\n\
         fprint $f ($azOutput + \" \" + $azFirstFrame + \" \" + $azLastFrame + \" \" + $azByFrame + \" \" + $azFrame + \" \" + `currentTime -q`);\n\
         fclose $f;\n\
         $azFiles[size($azFiles)] = \"{file}\";"
    );
    c.mel_checked(&format!("createNode -n note azScriptOut; setAttr -type \"string\" note.script {};", mel(&script))).unwrap();
    assert_eq!(strings(&c.mel_checked("outputRun note").unwrap()), vec![file.clone()]);
    // Once over the whole range: the first frame is the frame it is told, and the time is left where it was.
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "note 1 10 1 1 4");
    assert_eq!(strings(&c.mel_checked("outputRun -frames \"3 7 2\" note").unwrap()), vec![file.clone()]);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "note 3 7 2 3 4");
    // A second run starts with no files named: the list is the run's own.
    c.mel_checked("setAttr -type \"string\" note.script \"int $n = 1;\";").unwrap();
    assert!(strings(&c.mel_checked("outputRun note").unwrap()).is_empty());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_python_script_runs_at_every_frame() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = scene(&mut c, "python");
    let script = format!(
        "import maya.cmds as cmds\npath = '{}/box.%04d.txt' % azFrame\nwith open(path, 'w') as f:\n    f.write('%s %g %g %g' % (azOutput, azFrame, cmds.currentTime(q=True), cmds.getAttr('box.tx')))\nazFiles.append(path)\n",
        slash(&dir)
    );
    c.mel_checked(&format!(
        "createNode -n perFrame azScriptOut; setAttr perFrame.language 1; setAttr perFrame.runs 2; setAttr perFrame.useTimeSlider 0; setAttr perFrame.startFrame 1; setAttr perFrame.endFrame 10; setAttr perFrame.byFrame 3; \
         setAttr -type \"string\" perFrame.script {};",
        mel(&script)
    ))
    .unwrap();
    let files = strings(&c.mel_checked("outputRun perFrame").unwrap());
    assert_eq!(files, [1, 4, 7, 10].map(|f| format!("{}/box.{f:04}.txt", slash(&dir))));
    // The time was set to each frame, so the scene was read as it is there; then put back.
    assert_eq!(std::fs::read_to_string(&files[1]).unwrap(), "perFrame 4 4 3");
    assert_eq!(std::fs::read_to_string(&files[3]).unwrap(), "perFrame 10 10 9");
    assert_eq!(c.mel_checked("currentTime -q").unwrap().as_f64(), Some(4.0));
    // The same from Python: the files come back as a list.
    assert_eq!(c.mel_checked("python(\"import maya.cmds as cmds\"); python(\"len(cmds.outputRun('perFrame', frames='2 3'))\")").unwrap(), json!(2));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_script_file_runs_in_place_of_the_text() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = scene(&mut c, "file");
    std::fs::create_dir_all(dir.join("scripts")).unwrap();
    std::fs::write(dir.join("scripts/stamp.py"), format!("p = '{}/stamp.txt'\nopen(p, 'w').write('%g-%g' % (azFirstFrame, azLastFrame))\nazFiles.append(p)\n", slash(&dir))).unwrap();
    std::fs::write(dir.join("scripts/stamp.mel"), format!("global string $azFiles[];\nsysFile -makeDir \"{d}/made\";\n$azFiles[0] = \"{d}/made\";\n", d = slash(&dir))).unwrap();
    // A path that is not absolute is taken from the project; .py is Python whatever language says.
    c.mel_checked("createNode -n stamp azScriptOut; setAttr -type \"string\" stamp.script \"error \\\"the text ran\\\";\"; setAttr -type \"string\" stamp.file \"scripts/stamp.py\";").unwrap();
    assert_eq!(strings(&c.mel_checked("outputRun stamp").unwrap()), vec![format!("{}/stamp.txt", slash(&dir))]);
    assert_eq!(std::fs::read_to_string(dir.join("stamp.txt")).unwrap(), "1-10");
    c.mel_checked(&format!("setAttr stamp.language 1; setAttr -type \"string\" stamp.file \"{}/scripts/stamp.mel\";", slash(&dir))).unwrap();
    assert_eq!(strings(&c.mel_checked("outputRun stamp").unwrap()), vec![format!("{}/made", slash(&dir))]);
    assert!(dir.join("made").is_dir());
    let e = c.mel_checked("setAttr -type \"string\" stamp.file \"scripts/gone.mel\"; outputRun stamp").unwrap_err();
    assert!(e.contains("stamp: ") && e.contains("gone.mel"), "{e}");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_script_that_fails_fails_the_output_and_says_which() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = scene(&mut c, "fails");
    c.mel_checked("createNode -n empty azScriptOut; createNode -n bad azScriptOut; setAttr -type \"string\" bad.script \"error \\\"no licence\\\";\";").unwrap();
    let e = c.mel_checked("outputRun empty").unwrap_err();
    assert!(e.contains("empty: it has no script and names no file"), "{e}");
    let e = c.mel_checked("outputRun bad").unwrap_err();
    assert!(e.contains("bad: ") && e.contains("no licence"), "{e}");
    c.mel_checked("setAttr bad.language 1; setAttr -type \"string\" bad.script \"raise RuntimeError('no seat')\";").unwrap();
    let e = c.mel_checked("outputRun bad").unwrap_err();
    assert!(e.contains("bad: ") && e.contains("no seat"), "{e}");
    // At every frame, the first failure ends it and the time is put back.
    c.mel_checked("setAttr bad.runs 2; setAttr -type \"string\" bad.script \"if azFrame == 3: raise RuntimeError('frame three')\";").unwrap();
    let e = c.mel_checked("outputRun bad").unwrap_err();
    assert!(e.contains("frame three"), "{e}");
    assert_eq!(c.mel_checked("currentTime -q").unwrap().as_f64(), Some(4.0));
    // An output after a failed one does not run.
    c.mel_checked(&format!("createNode -n after azScriptOut; setAttr -type \"string\" after.script \"sysFile -makeDir \\\"{}/after\\\";\";", slash(&dir))).unwrap();
    assert!(c.mel_checked("outputRun bad after").is_err());
    assert!(!dir.join("after").exists());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_job_runs_a_script_as_one_task_or_a_task_a_share() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = scene(&mut c, "tasks");
    let script = format!(
        "global string $azFiles[]; global float $azFirstFrame; global float $azLastFrame; global float $azFrame;\n\
         string $p = \"{}/share.\" + $azFirstFrame + \"-\" + $azLastFrame + \".\" + $azFrame + \".txt\";\n\
         int $f = `fopen $p \"w\"`; fprint $f \"x\"; fclose $f;\n$azFiles[size($azFiles)] = $p;",
        slash(&dir)
    );
    c.mel_checked(&format!(
        "createNode -n geo azCacheOut; connectAttr -na box.message geo.objects; createNode -n pack azScriptOut; setAttr -type \"string\" pack.script {}; \
         createNode -n job azJob; setAttr job.chunkSize 4; connectAttr -na geo.message job.outputs; connectAttr -na pack.message job.outputs;",
        mel(&script)
    ))
    .unwrap();
    let tasks = |c: &mut Core| strings(&c.mel_checked("computePlan -tasks job").unwrap());
    // Once: one task over the whole range, whatever the job's chunk.
    assert_eq!(tasks(&mut c), vec!["geo 1 4 1", "geo 5 8 1", "geo 9 10 1", "pack 1 10 1"]);
    assert_eq!(strings(&c.mel_checked("computeTask -index 3 job").unwrap()), vec![format!("{}/share.1-10.1.txt", slash(&dir))]);
    // Each task: the range is cut as a render's is, and the script runs once in each share.
    c.mel_checked("setAttr pack.runs 1;").unwrap();
    assert_eq!(tasks(&mut c), vec!["geo 1 4 1", "geo 5 8 1", "geo 9 10 1", "pack 1 4 1", "pack 5 8 1", "pack 9 10 1"]);
    assert_eq!(strings(&c.mel_checked("computeTask -index 4 job").unwrap()), vec![format!("{}/share.5-8.5.txt", slash(&dir))]);
    // Each frame: the same tasks, the script at every frame of the share.
    c.mel_checked("setAttr pack.runs 2;").unwrap();
    assert_eq!(tasks(&mut c).len(), 6);
    assert_eq!(strings(&c.mel_checked("computeTask -index 5 job").unwrap()), [9, 10].map(|f| format!("{}/share.9-10.{f}.txt", slash(&dir))));
    // A task that is not a script's is the session's own work, as before.
    let cache = strings(&c.mel_checked("computeTask -index 0 job").unwrap());
    assert!(cache[0].ends_with("geo.1-4.abc"), "{cache:?}");
    // A rank's share with both kinds in it runs them in the tasks' order.
    c.mel_checked("setAttr pack.runs 0; setAttr job.chunkSize 10;").unwrap();
    std::env::remove_var("OMPI_COMM_WORLD_RANK");
    std::env::remove_var("OMPI_COMM_WORLD_SIZE");
    let all = strings(&c.mel_checked("computeTask -rank job").unwrap());
    assert_eq!(all.len(), 2, "{all:?}");
    assert!(all[0].ends_with("geo.abc") && all[1].ends_with("share.1-10.1.txt"), "{all:?}");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_compute_context_shows_a_script_and_runs_it() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    c.mel_checked("createNode -n pack azScriptOut; createNode -n job azJob;").unwrap();
    let node = |c: &Core, id: &str| network(c, &json!({"context": "compute"}).to_string())["nodes"].as_array().unwrap().iter().find(|n| n["id"] == id).cloned().unwrap();
    let n = node(&c, "pack");
    assert_eq!(n["type"], "azScriptOut");
    assert_eq!(n["info"], "no script yet");
    assert_eq!(n["actions"][0], json!(["Run", "outputRun pack"]));
    assert!(n["button"].is_array());
    c.mel_checked("setAttr -type \"string\" pack.script \"print 1;\";").unwrap();
    assert_eq!(node(&c, "pack")["info"], "MEL, once");
    c.mel_checked("setAttr pack.language 1; setAttr pack.runs 2;").unwrap();
    assert_eq!(node(&c, "pack")["info"], "Python, each frame");
    c.mel_checked("setAttr pack.runs 1; setAttr -type \"string\" pack.file \"scripts/publish.mel\";").unwrap();
    assert_eq!(node(&c, "pack")["info"], "publish.mel, each task");
    // The Tab menu makes one, and a wire dropped on a job puts it in the job.
    let net = network(&c, &json!({"context": "compute"}).to_string());
    assert!(net["tools"].as_array().unwrap().iter().any(|t| t[0] == "Outputs" && t[1] == "Script" && t[2] == "createNode azScriptOut"), "{}", net["tools"]);
    let opts = connect_options(&c, &json!({"context": "compute", "from": "pack", "to": "job"}).to_string());
    assert_eq!(opts[0][1], "connectAttr -na pack.message job.outputs");
    c.mel_checked(opts[0][1].as_str().unwrap()).unwrap();
    assert_eq!(strings(&c.mel_checked("contextView -wires -context compute;").unwrap()), vec!["pack>job"]);
}

#[test]
fn a_script_of_several_lines_comes_back_from_a_file_as_it_was() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = project("file-format");
    let script = "import os\nif azFrame > 1:\n\tprint(\"frame \\\"%g\\\" of 'box'\" % azFrame)\nazFiles.append(os.getcwd())\n";
    c.mel_checked(&format!(
        "createNode -n pack azScriptOut; setAttr pack.language 1; setAttr pack.runs 2; setAttr -type \"string\" pack.script {}; setAttr -type \"string\" pack.file \"scripts/pack.py\"; \
         file -rename \"{}/scripted.ma\"; file -type \"mayaAscii\"; file -save; file -f -new; file -f -open \"{}/scripted.ma\";",
        mel(script),
        slash(&dir),
        slash(&dir)
    ))
    .unwrap();
    assert_eq!(c.mel_checked("nodeType pack").unwrap(), json!("azScriptOut"));
    assert_eq!(c.mel_checked("getAttr pack.script").unwrap(), json!(script));
    assert_eq!(c.mel_checked("getAttr pack.file").unwrap(), json!("scripts/pack.py"));
    assert_eq!(c.mel_checked("getAttr pack.language").unwrap(), json!(1));
    assert_eq!(c.mel_checked("getAttr pack.runs").unwrap(), json!(2));
    let _ = std::fs::remove_dir_all(dir);
}

/// A job run for real, with the built program: a cache and a script, each task a process that opens the run's copy.
#[cfg(unix)]
#[test]
fn a_local_run_runs_a_script_in_its_own_process() {
    let Some(bin) = std::env::var_os("AZTEK_BIN") else { return };
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = scene(&mut c, "run");
    let script = format!(
        "import maya.cmds as cmds\npath = '{}/report.txt'\nwith open(path, 'w') as f:\n    f.write('%s|%d|%s|%g-%g' % (cmds.file(q=True, sceneName=True), cmds.about(batch=True), cmds.objExists('notSaved'), azFirstFrame, azLastFrame))\nazFiles.append(path)\n",
        slash(&dir)
    );
    c.mel_checked(&format!(
        "file -rename \"{d}/shot.ma\"; file -type \"mayaAscii\"; file -save; \
         createNode -n geo azCacheOut; connectAttr -na box.message geo.objects; createNode -n report azScriptOut; setAttr report.language 1; setAttr -type \"string\" report.script {}; \
         createNode -n fails azScriptOut; setAttr -type \"string\" fails.script \"error \\\"no licence\\\";\"; \
         createNode -n job azJob; connectAttr -na geo.message job.outputs; connectAttr -na report.message job.outputs; \
         createNode -n farm azDispatcher; connectAttr farm.message job.dispatcher[0]; setAttr -type \"string\" farm.program \"{}\"; polySphere -n notSaved;",
        mel(&script),
        slash(Path::new(&bin)),
        d = slash(&dir)
    ))
    .unwrap();
    let run = c.mel_checked("computeRun job").unwrap().as_str().unwrap().to_string();
    // The script ran in a batch, in the run's copy opened as the scene, with the work not saved in it.
    assert_eq!(std::fs::read_to_string(dir.join("report.txt")).unwrap(), format!("{}/shot.ma|1|True|1-10", slash(&dir)));
    assert!(dir.join("cache/geo.abc").is_file());
    let record: Value = serde_json::from_str(&std::fs::read_to_string(Path::new(&run).join("run.json")).unwrap()).unwrap();
    assert_eq!(record["tasks"], json!(["geo 1 10 1", "report 1 10 1"]));
    assert_eq!(record["exitCodes"], json!([0, 0]));
    // A script that fails fails its task: the run says which, and the log has the script's error.
    c.mel_checked("connectAttr -na fails.message job.outputs;").unwrap();
    let e = c.mel_checked("computeRun job").unwrap_err();
    assert!(e.contains("1 of 3 failed: 2 (exit 1)"), "{e}");
    let runs = strings(&c.mel_checked("computePlan -runs job").unwrap());
    let log = std::fs::read_to_string(Path::new(runs.last().unwrap()).join("task-2.log")).unwrap();
    assert!(log.contains("no licence"), "{log}");
    let _ = std::fs::remove_dir_all(dir);
}
