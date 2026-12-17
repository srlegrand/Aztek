//! A render output (`azRenderOut`) run in the background (`outputRun -background`, the Compute context's Run): done by a
//! process of its own while the application goes on, watched by the idle step, ended by Cancel, by a stall, by a new
//! scene or by the node going.
//!
//! Most tests start a stand-in for the process (a shell script set as `AZTEK_BIN`) that does one thing: renders frames
//! slowly, sleeps, fails, dies or says nothing. The last test starts the real program when `AZTEK_BIN` names it
//! (`build/Aztek/AppRun`), and says so and passes when it does not.

#![cfg(unix)]

use aztek_host::context_graph::network;
use aztek_host::Core;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// The environment and the project are one per process.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

fn slash(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().map(|x| x.as_str().unwrap_or("").to_string()).collect()).unwrap_or_default()
}

fn project(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("aztek-render-bg-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A small coloured scene in a project of its own: a red box and a blue ball on a green floor, lit, a camera, and a
/// render node `shots` over frames 1 to 3 through it, as PNGs of 32 by 24. The time is at frame 2.
fn scene(c: &mut Core, name: &str) -> PathBuf {
    let dir = project(name);
    c.mel_checked(&format!("workspace -openWorkspace \"{}\";", slash(&dir))).unwrap();
    c.mel_checked(
        "polyCube -n box; move -1 0.5 0; polySphere -n ball -r 0.6; move 1 0.6 0; polyPlane -n floor -w 6 -h 6; \
         shadingNode -asShader lambert -n red; setAttr red.color -type double3 0.8 0.1 0.1; select box; hyperShade -assign red; \
         shadingNode -asShader lambert -n blue; setAttr blue.color -type double3 0.1 0.2 0.8; select ball; hyperShade -assign blue; \
         shadingNode -asShader lambert -n green; setAttr green.color -type double3 0.2 0.6 0.2; select floor; hyperShade -assign green; \
         directionalLight -n sun; rotate -45 30 0 sun; \
         camera -n shotCam; move 0 2 8; rotate -12 0 0; \
         setAttr defaultResolution.width 32; setAttr defaultResolution.height 24; \
         setAttr -type \"string\" defaultHaroldDriver.ai_translator png; setAttr defaultHaroldRenderOptions.AASamples 1; \
         createNode -n shots azRenderOut; setAttr -type \"string\" shots.camera shotCam; \
         setAttr shots.useTimeSlider 0; setAttr shots.startFrame 1; setAttr shots.endFrame 3; currentTime 2; select -clear;",
    )
    .unwrap();
    dir
}

/// The stand-in for the render process: notes how it was called, then does what `AZTEK_STANDIN` says. Its files are
/// written into the notes folder, which outlives the run's own folder.
fn stand_in(dir: &Path) -> PathBuf {
    let path = dir.join("stand-in.sh");
    std::fs::write(
        &path,
        r#"#!/bin/sh
# Called as: --batch --script <stage>/render.py
script="$3"
progress=$(sed -n 's/^# progress: //p' "$script")
list=$(sed -n 's/^# list: //p' "$script")
cp "$script" "$AZTEK_STANDIN_NOTES/render.py"
cp "$(dirname "$script")"/*.ma "$AZTEK_STANDIN_NOTES/"
# Last, so a test that sees it finds the rest there.
echo "$@" > "$AZTEK_STANDIN_NOTES/args"
frame() {
  touch "$AZTEK_STANDIN_NOTES/frame.$1.png"
  printf '{"done": %s, "total": 3, "files": []}' "$1" > "$progress"
}
case "$AZTEK_STANDIN" in
  frames)
    for f in 1 2 3; do sleep 0.3; frame $f; done
    printf '["%s/frame.1.png", "%s/frame.2.png", "%s/frame.3.png"]' "$AZTEK_STANDIN_NOTES" "$AZTEK_STANDIN_NOTES" "$AZTEK_STANDIN_NOTES" > "$list"
    exit 0 ;;
  slow)
    frame 1
    exec sleep 60 ;;
  sleep)
    exec sleep 60 ;;
  fail)
    frame 1
    echo "// Error: frame 2: shotCam is not a camera //"
    exit 3 ;;
  die)
    kill -9 $$ ;;
  quiet)
    exit 0 ;;
  ghost)
    echo '["/no/such/folder/shots.0001.png"]' > "$list"
    exit 0 ;;
esac
"#,
    )
    .unwrap();
    std::process::Command::new("chmod").arg("+x").arg(&path).status().unwrap();
    path
}

/// The real program, when one was given, is kept for the test that starts it before `AZTEK_BIN` is set to another.
fn keep_real() {
    if let Some(real) = std::env::var("AZTEK_BIN").ok().filter(|b| Path::new(b).is_file() && !b.ends_with(".sh")) {
        if std::env::var_os("AZTEK_REAL_BIN").is_none() {
            std::env::set_var("AZTEK_REAL_BIN", real);
        }
    }
}

fn use_stand_in(dir: &Path, what: &str) -> PathBuf {
    let notes = dir.join("notes");
    let _ = std::fs::remove_dir_all(&notes);
    std::fs::create_dir_all(&notes).unwrap();
    keep_real();
    std::env::set_var("AZTEK_BIN", stand_in(dir));
    std::env::set_var("AZTEK_STANDIN", what);
    std::env::set_var("AZTEK_STANDIN_NOTES", &notes);
    notes
}

fn node(c: &Core, name: &str) -> Value {
    let net = network(c, &json!({"context": "compute"}).to_string());
    net["nodes"].as_array().unwrap().iter().find(|n| n["id"] == name).cloned().unwrap_or_else(|| panic!("{name} is not in Compute: {net}"))
}

fn lines(c: &Core) -> Vec<String> {
    c.log.iter().map(|l| l.text.clone()).collect()
}

/// Idle steps until `done` holds, at most `secs` seconds; whether it did.
fn wait_for(c: &mut Core, secs: u64, mut done: impl FnMut(&mut Core) -> bool) -> bool {
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(secs) {
        c.idle();
        if done(c) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    false
}

fn running(c: &mut Core) -> Vec<String> {
    strings(&c.mel_checked("outputRun -running").unwrap())
}

/// No hidden folder of a run is left in the images.
fn no_stage_left(dir: &Path) {
    let images = dir.join("images");
    let left: Vec<String> = std::fs::read_dir(&images).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.starts_with('.')).collect();
    assert!(left.is_empty(), "{left:?}");
}

#[test]
fn run_returns_at_once_says_how_far_it_is_and_notes_what_it_wrote() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = scene(&mut c, "frames");
    let notes = use_stand_in(&dir, "frames");
    // The node's button runs it in the background.
    let run = node(&c, "shots")["actions"][0].clone();
    assert_eq!(run, json!(["Run", "outputRun -background shots"]));
    let before = c.mel_checked("ls").unwrap();
    let t = Instant::now();
    assert_eq!(c.mel_checked(run[1].as_str().unwrap()).unwrap(), json!("shots"));
    assert!(t.elapsed() < Duration::from_millis(800), "it waited: {:?}", t.elapsed());
    // The process was started on a copy of the scene named as the scene is, rendering frame by frame by outputRun.
    assert!(wait_for(&mut c, 5, |_| notes.join("args").exists()));
    let script = std::fs::read_to_string(notes.join("render.py")).unwrap();
    for part in ["cmds.outputRun(\"shots\", frames='%s %s 1' % (frame, frame)", "frames = [\"1\", \"2\", \"3\"]", &format!("imagesFolder=\"{}\"", slash(&dir.join("images"))), "workspace -openWorkspace"] {
        assert!(script.contains(part), "{part}: {script}");
    }
    assert!(notes.join("untitled.ma").is_file());
    // While it goes: in the list, Cancel on the button, how far under the node, and asked again it says so.
    assert_eq!(running(&mut c), vec!["shots"]);
    assert_eq!(node(&c, "shots")["actions"][0], json!(["Cancel", "outputRun -cancel shots"]));
    assert!(node(&c, "shots")["info"].as_str().unwrap().starts_with("rendering"), "{}", node(&c, "shots")["info"]);
    let e = c.mel_checked("outputRun -background shots").unwrap_err().to_string();
    assert!(e.contains("rendering in the background already"), "{e}");
    let e = c.mel_checked("outputRun shots").unwrap_err().to_string();
    assert!(e.contains("it is rendering in the background"), "{e}");
    // The application goes on meanwhile.
    c.mel_checked("polyCube -n meanwhile").unwrap();
    assert!(wait_for(&mut c, 3, |c| node(c, "shots")["info"].as_str().unwrap_or("").contains("of 3 frames done")));
    assert!(wait_for(&mut c, 10, |c| running(c).is_empty()), "{:?}", lines(&c));
    let done = lines(&c).into_iter().find(|l| l.contains("shots: rendered 3 frames")).unwrap_or_else(|| panic!("{:?}", lines(&c)));
    assert!(done.contains("3 files in"), "{done}");
    assert_eq!(node(&c, "shots")["actions"][0][0], "Run");
    assert_eq!(node(&c, "shots")["info"], "");
    // The scene is as it was, but for what was done meanwhile; the time where it was; nothing is left behind.
    c.mel_checked("delete meanwhile").unwrap();
    assert_eq!(c.mel_checked("ls").unwrap(), before);
    assert_eq!(c.mel_checked("currentTime -q").unwrap(), json!(2));
    no_stage_left(&dir);
    // What it wrote is known to a copy output wired after it, as when outputRun ran it.
    c.mel_checked("createNode -n pub azCopyOut; connectAttr shots.message pub.after[0];").unwrap();
    c.mel_checked(&format!("setAttr -type \"string\" pub.destination \"{}\"; setAttr pub.versioned 0;", slash(&dir.join("published")))).unwrap();
    let copied = strings(&c.mel_checked("outputRun pub").unwrap());
    assert_eq!(copied.len(), 3, "{copied:?}");
}

#[test]
fn cancel_ends_the_process_and_keeps_the_frames_done() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = scene(&mut c, "cancel");
    let notes = use_stand_in(&dir, "slow");
    c.mel_checked("outputRun -background shots").unwrap();
    assert!(wait_for(&mut c, 5, |c| node(c, "shots")["info"].as_str().unwrap_or("").contains("1 of 3 frames done")));
    assert!(notes.join("frame.1.png").is_file());
    let cancel = node(&c, "shots")["actions"][0][1].as_str().unwrap().to_string();
    assert_eq!(c.mel_checked(&cancel).unwrap(), json!(["shots"]));
    assert!(wait_for(&mut c, 5, |c| lines(c).iter().any(|l| l.contains("shots: cancelled"))), "{:?}", lines(&c));
    let line = lines(&c).into_iter().find(|l| l.contains("shots: cancelled")).unwrap();
    assert!(line.contains("the 1 frame done is kept in"), "{line}");
    assert!(running(&mut c).is_empty());
    no_stage_left(&dir);
    // Cancelled twice, or nothing running: said, nothing else.
    let e = c.mel_checked("outputRun -cancel shots").unwrap_err().to_string();
    assert!(e.contains("it is not rendering in the background"), "{e}");
    let e = c.mel_checked("outputRun -cancel").unwrap_err().to_string();
    assert!(e.contains("nothing renders in the background"), "{e}");
    // Run again after a cancel: it starts.
    use_stand_in(&dir, "frames");
    c.mel_checked("outputRun -background shots").unwrap();
    assert!(wait_for(&mut c, 10, |c| running(c).is_empty()));
    assert!(lines(&c).iter().any(|l| l.contains("shots: rendered 3 frames")));
}

#[test]
fn a_process_that_finishes_no_frame_in_the_stall_limit_is_ended() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = scene(&mut c, "stall");
    use_stand_in(&dir, "sleep");
    assert_eq!(c.mel_checked("getAttr shots.stallLimit").unwrap(), json!(1800.0));
    c.mel_checked("setAttr shots.stallLimit 1").unwrap();
    let t = Instant::now();
    c.mel_checked("outputRun -background shots").unwrap();
    assert!(wait_for(&mut c, 8, |c| running(c).is_empty()));
    assert!(t.elapsed() >= Duration::from_millis(900), "{:?}", t.elapsed());
    let line = lines(&c).into_iter().find(|l| l.contains("shots: stopped")).unwrap_or_else(|| panic!("{:?}", lines(&c)));
    assert!(line.starts_with("// Error: ") && line.contains("no frame was finished in 1.0 s"), "{line}");
    no_stage_left(&dir);
}

#[test]
fn a_process_that_fails_dies_or_says_nothing_is_a_failed_run_and_the_scene_is_as_it_was() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = scene(&mut c, "fails");
    let before = c.mel_checked("ls").unwrap();
    for (what, said) in [
        ("fail", "the render failed: a frame failed: // Error: frame 2: shotCam is not a camera //; the 1 frame done is kept in"),
        ("die", "the render failed: it was ended from outside (or ran out of memory)"),
        ("quiet", "ended well but said nothing of what it wrote"),
        ("ghost", "the render process named /no/such/folder/shots.0001.png, which is not there"),
    ] {
        use_stand_in(&dir, what);
        let had = c.log.len();
        c.mel_checked("outputRun -background shots").unwrap();
        assert!(wait_for(&mut c, 8, |c| running(c).is_empty()), "{what}");
        let new: Vec<String> = c.log[had..].iter().map(|l| l.text.clone()).collect();
        assert!(new.iter().any(|l| l.contains(said)), "{what}: {new:?}");
        assert_eq!(c.mel_checked("ls").unwrap(), before, "{what}");
        assert_eq!(c.mel_checked("currentTime -q").unwrap(), json!(2), "{what}");
        no_stage_left(&dir);
    }
    // A program that cannot be started: said at once, nothing running.
    std::env::set_var("AZTEK_BIN", dir.join("no-such-program"));
    let e = c.mel_checked("outputRun -background shots").unwrap_err().to_string();
    assert!(e.contains("could not be started to render"), "{e}");
    assert!(running(&mut c).is_empty());
    no_stage_left(&dir);
}

#[test]
fn what_is_wrong_is_said_before_anything_is_started() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = scene(&mut c, "wrong");
    let notes = use_stand_in(&dir, "frames");
    let wrong = |c: &mut Core, mel: &str, said: &str| {
        let e = c.mel_checked(mel).unwrap_err().to_string();
        assert!(e.contains(said), "{mel}: {e}");
        assert!(!notes.join("args").exists(), "{mel}: a process was started");
    };
    c.mel_checked("setAttr -type \"string\" shots.camera box").unwrap();
    wrong(&mut c, "outputRun -background shots", "box is not a camera");
    c.mel_checked("setAttr -type \"string\" shots.camera shotCam; setAttr -type \"string\" shots.renderLayers nobody").unwrap();
    wrong(&mut c, "outputRun -background shots", "nobody");
    c.mel_checked("setAttr -type \"string\" shots.renderLayers \"\"").unwrap();
    // Another kind of output, two at a time, none at all.
    c.mel_checked("createNode -n geo azCacheOut; createNode -n more azRenderOut;").unwrap();
    wrong(&mut c, "outputRun -background geo", "geo is not a render output");
    wrong(&mut c, "outputRun -background shots more", "one render output at a time (2 named)");
    wrong(&mut c, "outputRun -background", "name the output nodes to run");
    wrong(&mut c, "outputRun -imagesFolder \"\" shots", "-imagesFolder names no folder");
    assert!(running(&mut c).is_empty());
}

#[test]
fn a_new_scene_or_the_node_deleted_ends_the_process() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = scene(&mut c, "gone");
    use_stand_in(&dir, "sleep");
    c.mel_checked("outputRun -background shots").unwrap();
    c.mel_checked("delete shots").unwrap();
    assert!(wait_for(&mut c, 5, |c| lines(c).iter().any(|l| l.contains("shots: cancelled: the node is gone"))), "{:?}", lines(&c));
    no_stage_left(&dir);
    // Undone, the node is back and runs again.
    c.mel_checked("undo").unwrap();
    c.mel_checked("outputRun -background shots").unwrap();
    c.mel_checked("file -f -new").unwrap();
    assert!(wait_for(&mut c, 5, |c| lines(c).iter().any(|l| l.contains("shots: cancelled: another scene was opened"))), "{:?}", lines(&c));
    assert!(running(&mut c).is_empty());
    no_stage_left(&dir);
}

#[test]
fn a_batch_process_runs_it_here_into_the_folder_given() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = scene(&mut c, "batch");
    keep_real();
    std::env::set_var("AZTEK_BIN", dir.join("no-such-program"));
    aztek_core::set_batch_mode(true);
    let other = dir.join("elsewhere");
    let files = c.mel_checked(&format!("outputRun -background -frames \"2 2\" -imagesFolder \"{}\" shots", slash(&other)));
    aztek_core::set_batch_mode(false);
    let files = strings(&files.unwrap());
    // A share of three frames is numbered, as a task's.
    assert_eq!(files, vec![slash(&other.join("untitled.0002.png"))]);
    assert!(Path::new(&files[0]).is_file());
    // The folder given was for that call only.
    assert_eq!(c.s.extras.harold.images_folder, None);
}

/// The real program, when one was given.
fn real_program() -> Option<String> {
    std::env::var("AZTEK_REAL_BIN").ok().or_else(|| std::env::var("AZTEK_BIN").ok()).filter(|b| Path::new(b).is_file() && !b.ends_with(".sh"))
}

#[test]
fn the_real_program_renders_in_the_background_what_a_batch_renders() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let Some(bin) = real_program() else {
        eprintln!("the_real_program_renders_in_the_background_what_a_batch_renders: no AZTEK_BIN; not run");
        return;
    };
    std::env::set_var("AZTEK_REAL_BIN", &bin);
    std::env::set_var("AZTEK_BIN", &bin);
    let mut c = Core::new();
    let dir = scene(&mut c, "real");
    // Saved under a name, so the images are named after it; then changed without saving, which the render sees.
    c.mel_checked(&format!("file -rename \"{}\"; file -f -s -type \"mayaAscii\";", slash(&dir.join("night.ma")))).unwrap();
    c.mel_checked("setAttr defaultResolution.width 40").unwrap();
    c.mel_checked("outputRun -background shots").unwrap();
    assert!(wait_for(&mut c, 240, |c| running(c).is_empty()), "{:?}", lines(&c));
    let images = dir.join("images");
    let want: Vec<PathBuf> = (1..=3).map(|f| images.join(format!("night.{f:04}.png"))).collect();
    assert!(lines(&c).iter().any(|l| l.contains("shots: rendered 3 frames")), "{:?}", lines(&c));
    for w in &want {
        let b = std::fs::read(w).unwrap_or_else(|e| panic!("{}: {e}; {:?}", w.display(), lines(&c)));
        assert_eq!(u32::from_be_bytes(b[16..20].try_into().unwrap()), 40, "the unsaved width was not rendered");
    }
    assert_eq!(c.mel_checked("file -q -modified").unwrap(), json!(true));
    no_stage_left(&dir);
    // The same frames as a batch renders them here: the same names.
    for w in &want {
        std::fs::remove_file(w).unwrap();
    }
    aztek_core::set_batch_mode(true);
    let here = c.mel_checked("outputRun shots");
    aztek_core::set_batch_mode(false);
    assert_eq!(strings(&here.unwrap()), want.iter().map(|w| slash(w)).collect::<Vec<_>>());
    // Killed from outside half way: a failed run, the scene goes on.
    c.mel_checked("setAttr shots.endFrame 60; setAttr defaultResolution.width 320; setAttr defaultResolution.height 240; setAttr defaultHaroldRenderOptions.AASamples 6;").unwrap();
    c.mel_checked("outputRun -background shots").unwrap();
    std::thread::sleep(Duration::from_millis(1500));
    let pids = std::process::Command::new("pgrep").args(["-f", "shots.render-"]).output().unwrap();
    for pid in String::from_utf8_lossy(&pids.stdout).split_whitespace() {
        let _ = std::process::Command::new("kill").args(["-9", pid]).status();
    }
    assert!(wait_for(&mut c, 30, |c| running(c).is_empty()));
    assert!(lines(&c).iter().any(|l| l.contains("shots: the render failed")), "{:?}", lines(&c));
    assert_eq!(c.mel_checked("getAttr shots.endFrame").unwrap(), json!(60.0));
}
