//! `aztek --batch`: exit status from the script, output as it happens, `about -batch` true. In-process here; with
//! AZTEK_BIN set (CI, after the build) the same cases also run through the real binary with no display.
#![cfg(feature = "python")]

use std::path::PathBuf;
use std::process::Command;
use std::sync::Mutex;

static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

fn dir() -> PathBuf {
    let d = std::env::temp_dir().join(format!("aztek_batch_test_{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn script(name: &str, body: &str) -> String {
    let p = dir().join(name);
    std::fs::write(&p, body).unwrap();
    p.to_string_lossy().into_owned()
}

/// The status, in this process and, when there's a binary to try, through it with no display.
fn status(args: &[&str]) -> i32 {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut full = vec!["aztek".to_string(), "--batch".to_string()];
    full.extend(args.iter().map(|s| s.to_string()));
    let here = aztek_host::batch_run(&full);
    if let Some(bin) = std::env::var_os("AZTEK_BIN") {
        let out = Command::new(bin).args(&full[1..]).env_remove("DISPLAY").env_remove("WAYLAND_DISPLAY").output().unwrap();
        assert_eq!(out.status.code(), Some(here), "binary and library differ on {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    }
    here
}

#[test]
fn a_clean_script_is_zero() {
    assert_eq!(status(&["--script", &script("ok.py", "import maya.cmds as cmds\ncmds.polyCube()\nassert cmds.objExists('pCube1')\n")]), 0);
    assert_eq!(status(&["--script", &script("ok.mel", "polyCube -n batchCube;\n")]), 0);
}

#[test]
fn an_uncaught_error_is_one() {
    assert_eq!(status(&["--script", &script("bad.py", "raise ValueError('no')\n")]), 1);
    assert_eq!(status(&["--script", &script("bad.mel", "error \"no\";\n")]), 1);
    assert_eq!(status(&["--script", &script("nocmd.mel", "thereIsNoSuchCommand;\n")]), 1);
    assert_eq!(status(&["--script", "/nonexistent/x.py"]), 1);
}

#[test]
fn a_caught_error_is_zero() {
    let body = "import maya.cmds as cmds\ntry:\n    cmds.getAttr('nothing.tx')\nexcept Exception:\n    pass\n";
    assert_eq!(status(&["--script", &script("caught.py", body)]), 0);
}

#[test]
fn sys_exit_sets_the_status() {
    assert_eq!(status(&["--script", &script("exit3.py", "import sys\nsys.exit(3)\n")]), 3);
    assert_eq!(status(&["--script", &script("exit0.py", "import sys\nsys.exit()\n")]), 0);
}

#[test]
fn about_says_batch() {
    let body = "import maya.cmds as cmds\nimport maya.mel as mel\nassert cmds.about(batch=True) is True\nassert mel.eval('about -batch') == 1\n";
    assert_eq!(status(&["--script", &script("about.py", body)]), 0);
}

#[test]
fn deferred_work_runs_and_counts() {
    let body = "import maya.utils\ndef boom():\n    raise ValueError('later')\nmaya.utils.executeDeferred(boom)\n";
    assert_eq!(status(&["--script", &script("later.py", body)]), 1);
}

#[test]
fn steps_run_in_order_and_a_failure_stops_them() {
    let ma = dir().join("batch_scene.ma").to_string_lossy().replace('\\', "/");
    let save = format!("import maya.cmds as cmds\ncmds.file(new=True, force=True)\ncmds.polyCube(n='kept')\ncmds.file(rename='{ma}')\ncmds.file(save=True, type='mayaAscii')\n");
    assert_eq!(status(&["--script", &script("save.py", &save)]), 0);
    let check = script("check.py", "import maya.cmds as cmds\nimport sys\nsys.exit(0 if cmds.objExists('kept') else 5)\n");
    assert_eq!(status(&[&ma, "--script", &check]), 0);
    assert_eq!(status(&["--command", "error \"stop\";", "--script", &script("after.py", "import sys\nsys.exit(9)\n")]), 1);
    assert_eq!(status(&["--file", "/nonexistent/scene.ma"]), 1);
}

#[test]
fn a_bad_option_is_two() {
    assert_eq!(status(&["--nonsense"]), 2);
}

#[test]
fn the_basics_run_end_to_end() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/batch/basics.py");
    assert_eq!(status(&["--script", path]), 0);
}

#[test]
fn opening_a_scene_from_python_leaves_the_startup_jobs_as_mel() {
    // The scene-opened job the startup scripts defer is MEL, though a Python call is what lets it register: it runs
    // with no error at the end.
    let file = dir().join("opened.ma");
    let body = format!(
        "import maya.cmds as cmds\ncmds.polyCube()\ncmds.file(rename={f:?})\ncmds.file(save=True, type='mayaAscii')\ncmds.file({f:?}, open=True, force=True)\nassert cmds.objExists('pCube1')\n",
        f = file.to_string_lossy()
    );
    assert_eq!(status(&["--script", &script("opened.py", &body)]), 0);
}

#[test]
fn a_new_scene_has_its_render_globals() {
    // The scene-opened callbacks read the render globals: they are there in a new scene before anything asks.
    let body = "file -f -new;\npolyCube;\nfile -f -new;\nstring $r = `getAttr defaultRenderGlobals.currentRenderer`;\nif ($r == \"\") error \"no renderer named\";\n";
    assert_eq!(status(&["--script", &script("new_scene.mel", body)]), 0);
}

#[test]
fn a_compute_run_s_copy_opens_as_the_scene_it_was_taken_from() {
    // A project whose shot references a file beside it by name alone, with work not saved when the run is written.
    let root = dir().join("compute_project");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("shots")).unwrap();
    let elsewhere = dir().join("compute_elsewhere");
    std::fs::create_dir_all(&elsewhere).unwrap();
    let p = root.to_string_lossy().replace('\\', "/");
    let hand_off = format!(
        "file -f -new;\nworkspace -openWorkspace \"{p}\";\npolyCube -n seat;\nfile -rename \"{p}/shots/chair.ma\";\nfile -f -save -type \"mayaAscii\";\n\
         file -f -new;\nfile -rename \"{p}/shots/shot.ma\";\nfile -r -ns \"chair\" \"chair.ma\";\nsetAttr chair:seat.translateY 3;\npolyCube -n box;\nplaybackOptions -min 1 -max 3;\n\
         createNode -n geo azCacheOut;\nconnectAttr -na box.message geo.objects;\ncreateNode -n job azJob;\nconnectAttr -na geo.message job.outputs;\n\
         file -f -save -type \"mayaAscii\";\npolySphere -n notSaved;\nconnectAttr -na notSaved.message geo.objects;\n\
         computePlan -write \"{p}/handoff\" job;\n\
         if (`file -q -sceneName` != \"{p}/shots/shot.ma\") error (\"the scene was renamed to \" + `file -q -sceneName`);\n\
         if (!`file -q -modified`) error \"the scene was marked saved\";\n"
    );
    assert_eq!(status(&["--script", &script("hand_off.mel", &hand_off)]), 0);
    let copy = root.join("handoff").join("shot.ma");
    let before = std::fs::read(&copy).unwrap();
    assert!(!std::fs::read_to_string(root.join("shots").join("shot.ma")).unwrap().contains("notSaved"));

    // The far side: another process, another project in force, handed only the copy and the task.
    let check = format!(
        "if (`file -q -sceneName` != \"{p}/shots/shot.ma\") error (\"the scene is \" + `file -q -sceneName`);\n\
         if (`workspace -q -rootDirectory` != \"{p}/\") error (\"the project is \" + `workspace -q -rootDirectory`);\n\
         if (!`objExists \"chair:seat\"`) error \"the reference beside the first scene was not found\";\n\
         if (`getAttr chair:seat.translateY` != 3) error \"the scene's change to the reference was lost\";\n\
         if (!`objExists notSaved`) error \"the work not saved is not in the copy\";\n\
         if (!`filetest -f \"{p}/cache/geo.abc\"`) error \"the cache was not written in the project\";\n"
    );
    let _ = std::fs::remove_dir_all(root.join("cache"));
    let away = format!("workspace -openWorkspace \"{}\";", elsewhere.to_string_lossy().replace('\\', "/"));
    assert_eq!(status(&["--command", &away, &copy.to_string_lossy(), "--command", "computeTask -index 0 job", "--script", &script("far_side.mel", &check)]), 0);
    // Nothing wrote to the copy, and nothing landed beside it or in the other project.
    assert_eq!(std::fs::read(&copy).unwrap(), before);
    assert!(!root.join("handoff").join("cache").exists() && !elsewhere.join("cache").exists());
}
