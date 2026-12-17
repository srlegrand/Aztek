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

/// Every .exr under a folder.
fn exrs(dir: &std::path::Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            found.extend(exrs(&p));
        } else if p.extension().is_some_and(|x| x == "exr") {
            found.push(p);
        }
    }
    found.sort();
    found
}

#[test]
fn a_run_s_render_names_the_copy_of_the_scene_it_came_from() {
    // Two renders in a job, one asked to name its scene, and work not saved when the run is written.
    let root = dir().join("compute_metadata");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("shots")).unwrap();
    let p = root.to_string_lossy().replace('\\', "/");
    let hand_off = format!(
        "file -f -new;\nworkspace -openWorkspace \"{p}\";\npolyCube -n box;\ncamera -n shotCam;\nmove 0 0 6 shotCam;\n\
         setAttr defaultResolution.width 16;\nsetAttr defaultResolution.height 12;\nsetAttr defaultHaroldRenderOptions.AASamples 1;\n\
         createNode -n named azRenderOut;\nsetAttr -type \"string\" named.camera \"shotCam\";\nsetAttr named.useTimeSlider 0;\nsetAttr named.startFrame 2;\nsetAttr named.endFrame 2;\n\
         setAttr named.sceneInMetadata 1;\n\
         createNode -n plain azRenderOut;\nsetAttr -type \"string\" plain.camera \"shotCam\";\nsetAttr plain.useTimeSlider 0;\nsetAttr plain.startFrame 2;\nsetAttr plain.endFrame 2;\n\
         createNode -n job azJob;\nconnectAttr -na named.message job.outputs;\nconnectAttr -na plain.message job.outputs;\n\
         file -rename \"{p}/shots/shot.ma\";\nfile -f -save -type \"mayaAscii\";\npolySphere -n notSaved;\n\
         computePlan -write \"{p}/handoff\" job;\n"
    );
    assert_eq!(status(&["--script", &script("metadata_hand_off.mel", &hand_off)]), 0);
    let copy = root.join("handoff").join("shot.ma");
    let copy_text = copy.to_string_lossy().replace('\\', "/");
    let record: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(root.join("handoff").join("run.json")).unwrap()).unwrap();
    let hash = record["sha256"].as_str().unwrap().to_string();
    assert_eq!(record["scene"], serde_json::json!(copy_text));
    let images = root.join("images");

    // The render not asked to name its scene writes an image with nothing added.
    assert_eq!(status(&[&copy_text, "--command", "computeTask -index 1 job"]), 0);
    let plain = exrs(&images);
    assert_eq!(plain.len(), 1, "{plain:?}");
    assert_eq!(aztek_render::output::exr_attributes(&plain[0]).unwrap(), Vec::new());
    let _ = std::fs::remove_dir_all(&images);

    // The one asked to names the copy it was rendered from and the copy's hash, and imageScene finds it unchanged.
    let check = format!(
        "string $files[] = `computeTask -index 0 job`;\nstring $from[] = `imageScene $files[0]`;\n\
         if (size($from) != 3) error (\"imageScene gave \" + size($from) + \" values\");\n\
         if ($from[0] != \"{copy_text}\") error (\"the image names \" + $from[0]);\n\
         if ($from[1] != \"{hash}\") error (\"the image's hash is \" + $from[1]);\n\
         if ($from[2] != \"same\") error (\"the copy is \" + $from[2]);\n\
         if (`file -q -sceneName` != \"{p}/shots/shot.ma\") error (\"the scene is \" + `file -q -sceneName`);\n"
    );
    assert_eq!(status(&[&copy_text, "--script", &script("metadata_far_side.mel", &check)]), 0);
    let named = exrs(&images);
    assert_eq!(named.len(), 1, "{named:?}");
    assert_eq!(
        aztek_render::output::exr_attributes(&named[0]).unwrap(),
        vec![("aztek:scene".to_string(), copy_text.clone()), ("aztek:sceneSha256".to_string(), hash.clone())]
    );

    // Opened by its own name, the first scene is not a run's copy: the same node names nothing.
    let _ = std::fs::remove_dir_all(&images);
    let here = format!("workspace -openWorkspace \"{p}\";");
    assert_eq!(status(&["--command", &here, &format!("{p}/shots/shot.ma"), "--command", "outputRun named"]), 0);
    let direct = exrs(&images);
    assert_eq!(direct.len(), 1, "{direct:?}");
    assert_eq!(aztek_render::output::exr_attributes(&direct[0]).unwrap(), Vec::new());

    // A copy written to since is told apart, and so is one that is gone. The image is kept out of the way of the
    // render above.
    let kept = root.join("kept.exr");
    std::fs::remove_file(&kept).ok();
    assert_eq!(status(&[&copy_text, "--command", "computeTask -index 0 job"]), 0);
    std::fs::copy(&exrs(&images)[0], &kept).unwrap();
    let kept_text = kept.to_string_lossy().replace('\\', "/");
    let state = |want: &str| format!("string $from[] = `imageScene \"{kept_text}\"`;\nif ($from[2] != \"{want}\") error (\"the copy is \" + $from[2]);\n");
    assert_eq!(status(&["--script", &script("metadata_same.mel", &state("same"))]), 0);
    let mut bytes = std::fs::read(&copy).unwrap();
    bytes.extend_from_slice(b"// touched\n");
    std::fs::write(&copy, &bytes).unwrap();
    assert_eq!(status(&["--script", &script("metadata_changed.mel", &state("changed"))]), 0);
    // A task that opens the changed copy writes the hash of what it opened, not the one run.json has.
    let _ = std::fs::remove_dir_all(&images);
    assert_eq!(status(&[&copy_text, "--command", "computeTask -index 0 job"]), 0);
    let after = aztek_render::output::exr_attributes(&exrs(&images)[0]).unwrap();
    assert_eq!(after[0].1, copy_text);
    assert!(after[1].1 != hash && after[1].1.len() == 64, "{after:?}");
    std::fs::remove_file(&copy).unwrap();
    assert_eq!(status(&["--script", &script("metadata_missing.mel", &state("missing"))]), 0);
}

/// Quitting with editor windows open ends cleanly (found 17/12/2026: a window opened by name, such as Skin Tools or
/// Render Setup, crashed Aztek on the way out, as the main window's list of them was gone before they were). Needs
/// the real program (AZTEK_BIN) and xvfb-run; without them it says so and passes.
#[test]
fn quitting_with_editor_windows_open_ends_cleanly() {
    let Some(bin) = std::env::var_os("AZTEK_BIN") else {
        eprintln!("quitting_with_editor_windows_open_ends_cleanly: no AZTEK_BIN, not run");
        return;
    };
    if Command::new("xvfb-run").arg("--help").output().is_err() {
        eprintln!("quitting_with_editor_windows_open_ends_cleanly: no xvfb-run, not run");
        return;
    }
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let d = dir().join("quit_with_windows");
    std::fs::create_dir_all(&d).unwrap();
    let marker = d.join("opened.txt");
    let body = format!(
        r#"import time
from PySide6.QtWidgets import QApplication
from maya import mel
names = ["RenderSetupWindow", "SkinToolsWindow", "SpreadSheetEditor", "ComponentEditorWindow", "ConnectionEditor",
         "NamespaceEditor", "ChannelControlEditor", "ShapeEditor", "GridOptions", "UVSetEditor", "ExpressionEditor"]
opened = []
for n in names:
    mel.eval(n)
    end = time.time() + 0.3
    while time.time() < end:
        QApplication.processEvents()
        time.sleep(0.02)
    opened.append(n)
open({marker:?}, "w").write("\n".join(opened))
QApplication.instance().quit()
"#,
        marker = marker.to_string_lossy()
    );
    let script = d.join("open_and_quit.py");
    std::fs::write(&script, body).unwrap();
    let out = Command::new("xvfb-run")
        .args(["-a", "-s", "-screen 0 1600x1000x24"])
        .arg(&bin)
        .arg("--script")
        .arg(&script)
        .env("XDG_CONFIG_HOME", d.join("config"))
        .env("AZTEK_PREFS", d.join("prefs"))
        .env("AZTEK_APP_DIR", d.join("app"))
        .output()
        .unwrap();
    let opened = std::fs::read_to_string(&marker).unwrap_or_default();
    assert_eq!(opened.lines().count(), 11, "not every window opened: {opened}\n{}", String::from_utf8_lossy(&out.stderr));
    assert!(out.status.success(), "Aztek ended with {:?} after opening the windows: {}", out.status, String::from_utf8_lossy(&out.stderr));
}
