//! `azPlayblastOut`: a playblast as an output of the Compute context, drawn by a process of its own.
//!
//! Most tests here start a stand-in for that process (a shell script set as `AZTEK_BIN`) that does one thing: writes
//! the frames, fails, hangs, dies or writes some of them. The last one starts the real program when `AZTEK_BIN` names
//! it (`build/Aztek/AppRun`) and `xvfb-run` is there (or `AZTEK_TEST_DISPLAY` names a display), and says so and passes
//! when not.

#![cfg(unix)]

use aztek_host::context_graph::{connect_options, network};
use aztek_host::Core;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Instant;

/// The time slider, the project and the environment are one per process.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

fn strings(v: &Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().map(|x| x.as_str().unwrap_or("").to_string()).collect()).unwrap_or_default()
}

fn slash(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

fn project(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("aztek-playblast-out-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A box moving from 0 to 9 in X over frames 1 to 10, a camera looking at it, in a project of their own, at frame 4.
fn scene(c: &mut Core, name: &str) -> PathBuf {
    let dir = project(name);
    c.mel_checked(&format!(
        "workspace -openWorkspace \"{}\"; polyCube -n box; setKeyframe -t 1 -v 0 box.tx; setKeyframe -t 10 -v 9 box.tx; keyTangent -itt linear -ott linear box.tx; \
         camera -n shot; move 4 3 18 shot; playbackOptions -min 1 -max 3; currentTime 4; createNode -n blast azPlayblastOut; setAttr blast.width 160; setAttr blast.height 120;",
        slash(&dir)
    ))
    .unwrap();
    dir
}

/// The stand-in for the drawing process: a shell script that notes how it was called and what it was handed, then
/// does what `AZTEK_STANDIN` says.
fn stand_in(dir: &Path) -> PathBuf {
    let path = dir.join("stand-in.sh");
    std::fs::write(
        &path,
        r#"#!/bin/sh
# Called as: --view-only WxH --script <stage>/playblast.py
script="$4"
stage=$(dirname "$script")
echo "$@" > "$AZTEK_STANDIN_NOTES/args"
cp "$script" "$AZTEK_STANDIN_NOTES/playblast.py"
cp "$stage/scene.ma" "$AZTEK_STANDIN_NOTES/scene.ma"
case "$AZTEK_STANDIN" in
  write)
    for f in $AZTEK_STANDIN_FRAMES; do printf 'frame' > "$stage/frames/$f"; done
    exit 0 ;;
  some)
    set -- $AZTEK_STANDIN_FRAMES
    printf 'frame' > "$stage/frames/$1"
    exit 0 ;;
  fail)
    echo "starting"
    echo "// Error: playblast: the view would not draw //"
    exit 3 ;;
  hang)
    sleep 60 ;;
  die)
    kill -9 $$ ;;
esac
"#,
    )
    .unwrap();
    std::process::Command::new("chmod").arg("+x").arg(&path).status().unwrap();
    path
}

/// Sets the stand-in up for one run: what it does and the frames it writes.
fn use_stand_in(dir: &Path, what: &str, frames: &str) -> PathBuf {
    let notes = dir.join("notes");
    let _ = std::fs::remove_dir_all(&notes);
    std::fs::create_dir_all(&notes).unwrap();
    // The real program, when one was given, is kept for the test that starts it.
    if let Some(real) = std::env::var("AZTEK_BIN").ok().filter(|b| !b.ends_with(".sh")) {
        if std::env::var_os("AZTEK_REAL_BIN").is_none() {
            std::env::set_var("AZTEK_REAL_BIN", real);
        }
    }
    std::env::set_var("AZTEK_BIN", stand_in(dir));
    std::env::set_var("AZTEK_STANDIN", what);
    std::env::set_var("AZTEK_STANDIN_FRAMES", frames);
    std::env::set_var("AZTEK_STANDIN_NOTES", &notes);
    // The stand-in is started directly: a display is said to be there.
    std::env::set_var("DISPLAY", ":99");
    notes
}

/// What is in a folder, hidden names included.
fn listing(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    v.sort();
    v
}

fn error(c: &mut Core, mel: &str) -> String {
    c.mel_checked(mel).expect_err(mel).to_string()
}

/// A node as the Context View's Compute network has it.
fn node(c: &Core, name: &str) -> Value {
    let net = network(c, &json!({"context": "compute"}).to_string());
    net["nodes"].as_array().unwrap().iter().find(|n| n["id"] == name).cloned().unwrap_or_else(|| panic!("{name} is not in Compute"))
}

#[test]
fn the_node_is_an_output_with_the_playblasts_options_and_a_line_under_it() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = scene(&mut c, "node");
    // The reference's playblast's defaults where it has them.
    assert_eq!(c.mel_checked("getAttr blast.format").unwrap(), json!(0));
    assert_eq!(c.mel_checked("getAttr blast.compression").unwrap(), json!(0));
    assert_eq!(c.mel_checked("getAttr blast.percent").unwrap(), json!(100.0));
    assert_eq!(c.mel_checked("getAttr blast.quality").unwrap(), json!(90));
    assert_eq!(c.mel_checked("getAttr blast.showOrnaments").unwrap(), json!(true));
    assert_eq!(c.mel_checked("getAttr blast.framePadding").unwrap(), json!(4));
    assert_eq!(c.mel_checked("getAttr blast.stallTimeout").unwrap(), json!(300.0));
    let n = node(&c, "blast");
    assert_eq!(n["type"], "azPlayblastOut");
    assert_eq!(n["actions"][0], json!(["Run", "outputRun blast"]));
    assert_eq!(n["info"], "blast.#.png through the scene's camera, 160x120, the time slider's frames");
    c.mel_checked("setAttr blast.format 1; setAttr blast.useTimeSlider 0; setAttr blast.startFrame 5; setAttr blast.endFrame 20;").unwrap();
    assert_eq!(node(&c, "blast")["info"], "blast.mov movie through the scene's camera, 160x120, frames 5 to 20");
    c.mel_checked("setAttr blast.format 0;").unwrap();
    // The Tab menu makes one; a camera dropped on it is looked through; an object that is not a camera is not offered.
    let net = network(&c, &json!({"context": "compute"}).to_string());
    assert!(net["tools"].as_array().unwrap().iter().any(|t| t[0] == "Outputs" && t[1] == "Playblast" && t[2] == "createNode azPlayblastOut"), "{}", net["tools"]);
    let opts = connect_options(&c, &json!({"context": "compute", "from": "shot", "to": "blast"}).to_string());
    let entry = opts.as_array().unwrap().iter().find(|o| o[0] == "Playblast through this camera").cloned().unwrap_or_else(|| panic!("{opts}"));
    c.mel_checked(entry[1].as_str().unwrap()).unwrap();
    assert_eq!(c.mel_checked("getAttr blast.camera").unwrap(), json!("shot"));
    // The camera it names shows above it, wired in, as a render's does.
    let net = network(&c, &json!({"context": "compute"}).to_string());
    let wired = net["wires"].to_string();
    assert!(net["nodes"].as_array().unwrap().iter().any(|n| n["id"] == "shot"), "the camera is in the network");
    assert!(wired.contains("\"shot\"") && wired.contains("\"blast\""), "{wired}");
    let opts = connect_options(&c, &json!({"context": "compute", "from": "box", "to": "blast"}).to_string());
    assert!(!opts.as_array().unwrap().iter().any(|o| o[0] == "Playblast through this camera"), "{opts}");
    // Saved and opened again as it was.
    c.mel_checked(&format!(
        "setAttr blast.compression 1; setAttr blast.quality 70; file -rename \"{d}/kept.ma\"; file -type \"mayaAscii\"; file -save; file -f -new; file -f -open \"{d}/kept.ma\";",
        d = slash(&dir)
    ))
    .unwrap();
    assert_eq!(c.mel_checked("nodeType blast").unwrap(), json!("azPlayblastOut"));
    assert_eq!(c.mel_checked("getAttr blast.camera").unwrap(), json!("shot"));
    assert_eq!(c.mel_checked("getAttr blast.compression").unwrap(), json!(1));
    assert_eq!(c.mel_checked("getAttr blast.quality").unwrap(), json!(70));
    assert_eq!(c.mel_checked("getAttr blast.width").unwrap(), json!(160));
}

#[test]
fn what_is_wrong_is_said_before_anything_is_started_or_written() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = scene(&mut c, "wrong");
    let notes = use_stand_in(&dir, "write", "blast.0001.png");
    let cases = [
        ("setAttr -type \"string\" blast.camera nobody;", "there is no camera nobody"),
        ("setAttr -type \"string\" blast.camera box;", "box is not a camera"),
        ("setAttr blast.width 9000;", "the view is 9000 by 120; each side is 1 to 8192 pixels"),
        ("setAttr blast.height 8193;", "the view is 160 by 8193"),
    ];
    for (set, said) in cases {
        let mut c = Core::new();
        scene(&mut c, "wrong-case");
        c.mel_checked(set).unwrap();
        let e = error(&mut c, "outputRun blast");
        assert!(e.contains(said), "{set}: {e}");
    }
    // Nothing was started, and nothing was written in the project's movies folder.
    assert!(!notes.join("args").exists(), "the drawing process was started");
    assert!(listing(&dir.join("movies")).is_empty(), "{:?}", listing(&dir.join("movies")));
    // A movie with no ffmpeg on the PATH.
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::set_var("PATH", dir.join("no-programs-here"));
    c.mel_checked("setAttr blast.format 1;").unwrap();
    let e = error(&mut c, "outputRun blast");
    std::env::set_var("PATH", &path);
    assert!(e.contains("a movie needs ffmpeg"), "{e}");
    assert!(!notes.join("args").exists());
}

#[test]
fn with_no_display_and_no_xvfb_run_it_says_so_and_leaves_nothing() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = scene(&mut c, "no-display");
    let notes = use_stand_in(&dir, "write", "blast.0001.png");
    std::env::remove_var("DISPLAY");
    std::env::remove_var("WAYLAND_DISPLAY");
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::set_var("PATH", dir.join("no-programs-here"));
    let e = error(&mut c, "outputRun blast");
    std::env::set_var("PATH", &path);
    std::env::set_var("DISPLAY", ":99");
    assert!(e.contains("there is no display here") && e.contains("xvfb-run"), "{e}");
    assert!(!notes.join("args").exists());
    assert!(listing(&dir.join("movies")).is_empty(), "{:?}", listing(&dir.join("movies")));
}

#[test]
fn the_frames_are_drawn_by_a_process_of_its_own_from_a_copy_of_the_scene_as_it_is() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = scene(&mut c, "writes");
    let notes = use_stand_in(&dir, "write", "blast.0001.png blast.0002.png blast.0003.png");
    // Unsaved: the copy has it.
    c.mel_checked("polySphere -n notSavedYet; setAttr -type \"string\" blast.camera shot;").unwrap();
    let modified = c.mel_checked("file -q -modified").unwrap();
    let files = strings(&c.mel_checked("outputRun blast").unwrap());
    let movies = slash(&dir.join("movies"));
    assert_eq!(files, vec![format!("{movies}/blast.0001.png"), format!("{movies}/blast.0002.png"), format!("{movies}/blast.0003.png")]);
    // Only the frames are left: the hidden folder the process worked in is gone.
    assert_eq!(listing(&dir.join("movies")), vec!["blast.0001.png", "blast.0002.png", "blast.0003.png"]);
    // How it was started, and what it was handed.
    let args = std::fs::read_to_string(notes.join("args")).unwrap();
    assert!(args.starts_with("--view-only 160x120 --script "), "{args}");
    let script = std::fs::read_to_string(notes.join("playblast.py")).unwrap();
    assert!(script.contains("cmds.lookThru(\"|shot\")") || script.contains("cmds.lookThru(\"shot\")"), "{script}");
    assert!(script.contains("startTime=1, endTime=3") && script.contains("widthHeight=[160, 120]") && script.contains("throwOnError=True"), "{script}");
    assert!(script.contains("workspace -openWorkspace"), "{script}");
    let copy = std::fs::read_to_string(notes.join("scene.ma")).unwrap();
    assert!(copy.contains("notSavedYet"), "the copy has the unsaved sphere");
    // The scene here is as it was.
    assert_eq!(c.mel_checked("file -q -modified").unwrap(), modified);
    assert_eq!(c.mel_checked("currentTime -q").unwrap(), json!(4));
    // Run twice: the frames are replaced.
    let again = strings(&c.mel_checked("outputRun blast").unwrap());
    assert_eq!(again, files);
    // Frames by 2: the frames are listed, and a name with the picture's ending loses it.
    c.mel_checked("setAttr blast.useTimeSlider 0; setAttr blast.startFrame 1; setAttr blast.endFrame 5; setAttr blast.byFrame 2; setAttr -type \"string\" blast.file \"shots/take.jpg\"; setAttr blast.compression 1;").unwrap();
    use_stand_in(&dir, "write", "take.0001.jpg take.0003.jpg take.0005.jpg");
    let files = strings(&c.mel_checked("outputRun blast").unwrap());
    assert_eq!(files.len(), 3, "{files:?}");
    assert!(files[2].ends_with("/movies/shots/take.0005.jpg"), "{files:?}");
    let script = std::fs::read_to_string(notes.join("playblast.py")).unwrap();
    assert!(script.contains("frame=[1, 3, 5]") && script.contains("compression=\"jpg\""), "{script}");
}

#[test]
fn a_process_that_fails_dies_hangs_or_writes_some_frames_is_a_failed_run_and_the_old_frames_stay() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = scene(&mut c, "fails");
    let movies = dir.join("movies");
    std::fs::create_dir_all(&movies).unwrap();
    std::fs::write(movies.join("blast.0001.png"), "old").unwrap();
    let time = c.mel_checked("currentTime -q").unwrap();
    use_stand_in(&dir, "fail", "");
    let e = error(&mut c, "outputRun blast");
    assert!(e.contains("the playblast failed") && e.contains("// Error: playblast: the view would not draw //"), "{e}");
    use_stand_in(&dir, "die", "");
    let e = error(&mut c, "outputRun blast");
    assert!(e.contains("ended from outside"), "{e}");
    use_stand_in(&dir, "some", "blast.0001.png blast.0002.png blast.0003.png");
    let e = error(&mut c, "outputRun blast");
    assert!(e.contains("wrote 1 of 3 frames; nothing was put in place"), "{e}");
    use_stand_in(&dir, "hang", "");
    c.mel_checked("setAttr blast.stallTimeout 1").unwrap();
    let started = Instant::now();
    let e = error(&mut c, "outputRun blast");
    assert!(started.elapsed().as_secs_f64() < 10.0, "ended in {:?}", started.elapsed());
    assert!(e.contains("wrote no frame in 1 seconds and was ended (0 of 3 written)"), "{e}");
    // The old frame is as it was, and nothing else is there.
    assert_eq!(listing(&movies), vec!["blast.0001.png"]);
    assert_eq!(std::fs::read_to_string(movies.join("blast.0001.png")).unwrap(), "old");
    assert_eq!(c.mel_checked("currentTime -q").unwrap(), time);
    // A program that is not there.
    std::env::set_var("AZTEK_BIN", dir.join("no-such-program"));
    let e = error(&mut c, "outputRun blast");
    assert!(e.contains("could not be started to draw the frames"), "{e}");
    assert_eq!(listing(&movies), vec!["blast.0001.png"]);
}

#[test]
fn in_a_job_it_is_one_task_over_its_range() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    scene(&mut c, "job");
    c.mel_checked("playbackOptions -min 1 -max 30; createNode -n job azJob; setAttr job.chunkSize 5; connectAttr blast.message job.outputs[0];").unwrap();
    assert_eq!(strings(&c.mel_checked("computePlan -tasks job").unwrap()), vec!["blast 1 30 1"]);
    // Another output beside it is cut into chunks as before.
    c.mel_checked("createNode -n geo azCacheOut; connectAttr geo.message job.outputs[1];").unwrap();
    assert_eq!(strings(&c.mel_checked("computePlan -tasks job").unwrap()), vec!["blast 1 30 1", "geo 1 5 1", "geo 6 10 1", "geo 11 15 1", "geo 16 20 1", "geo 21 25 1", "geo 26 30 1"]);
}

/// The real program, when there is one to start and somewhere for its window.
fn real_program() -> Option<String> {
    let bin = std::env::var("AZTEK_REAL_BIN").ok().or_else(|| std::env::var("AZTEK_BIN").ok()).filter(|b| Path::new(b).is_file() && !b.ends_with(".sh"))?;
    // The stand-ins say a display is there; the real program needs one that is, or xvfb-run.
    std::env::remove_var("DISPLAY");
    let display = std::env::var_os("AZTEK_TEST_DISPLAY").is_some() || aztek_host::panel_cmds::find_program("xvfb-run").is_some();
    if let Some(d) = std::env::var_os("AZTEK_TEST_DISPLAY") {
        std::env::set_var("DISPLAY", d);
    }
    display.then_some(bin)
}

/// The size of a PNG, from its header.
fn png_size(path: &str) -> (u32, u32) {
    let b = std::fs::read(path).unwrap();
    assert_eq!(&b[1..4], b"PNG", "{path}");
    (u32::from_be_bytes(b[16..20].try_into().unwrap()), u32::from_be_bytes(b[20..24].try_into().unwrap()))
}

#[test]
fn the_real_program_draws_the_frames_through_the_camera() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let Some(bin) = real_program() else {
        eprintln!("the_real_program_draws_the_frames_through_the_camera: no AZTEK_BIN with a display or xvfb-run; not run");
        return;
    };
    std::env::set_var("AZTEK_REAL_BIN", &bin);
    std::env::set_var("AZTEK_BIN", &bin);
    let mut c = Core::new();
    let dir = scene(&mut c, "real");
    c.mel_checked("setAttr -type \"string\" blast.camera shot; setAttr blast.showOrnaments 0;").unwrap();
    let files = strings(&c.mel_checked("outputRun blast").unwrap());
    assert_eq!(files.len(), 3, "{files:?}");
    for f in &files {
        assert_eq!(png_size(f), (160, 120), "{f}");
    }
    // The box moves: the frames differ.
    assert_ne!(std::fs::read(&files[0]).unwrap(), std::fs::read(&files[2]).unwrap());
    assert_eq!(listing(&dir.join("movies")), vec!["blast.0001.png", "blast.0002.png", "blast.0003.png"]);
}

#[test]
fn the_real_program_writes_a_movie_as_a_task_of_a_job_with_no_display() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let Some(bin) = real_program() else {
        eprintln!("the_real_program_writes_a_movie_as_a_task_of_a_job_with_no_display: no AZTEK_BIN with a display or xvfb-run; not run");
        return;
    };
    if aztek_host::panel_cmds::find_program("ffmpeg").is_none() {
        eprintln!("the_real_program_writes_a_movie_as_a_task_of_a_job_with_no_display: no ffmpeg; not run");
        return;
    }
    std::env::set_var("AZTEK_BIN", &bin);
    let mut c = Core::new();
    let dir = scene(&mut c, "real-job");
    // The task's aztek --batch has no display: its drawing process is started under xvfb-run.
    std::env::remove_var("DISPLAY");
    c.mel_checked(
        "setAttr -type \"string\" blast.camera shot; setAttr blast.format 1; setAttr -type \"string\" blast.file \"review\"; \
         createNode -n job azJob; connectAttr blast.message job.outputs[0]; polySphere -n notSavedYet;",
    )
    .unwrap();
    let run = c.mel_checked("computeRun job").unwrap().as_str().unwrap().to_string();
    let record: Value = serde_json::from_str(&std::fs::read_to_string(Path::new(&run).join("run.json")).unwrap()).unwrap();
    assert_eq!(record["exitCodes"], json!([0]), "{run}: {record}");
    let movie = dir.join("movies/review.mov");
    let bytes = std::fs::read(&movie).unwrap_or_else(|e| panic!("{}: {e}", movie.display()));
    assert!(bytes.len() > 1000 && &bytes[4..8] == b"ftyp", "a QuickTime movie: {} bytes", bytes.len());
    assert_eq!(listing(&dir.join("movies")), vec!["review.mov"]);
}
