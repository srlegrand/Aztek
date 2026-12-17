//! Harold's picture in a viewport made by a process of its own (Mantis, plan item 7.1c2): the view's worker is fed
//! what the view looks at, hands back pictures, and whatever happens to it is a message and nothing more.
//!
//! Most tests start a stand-in for the worker (a shell script set as `AZTEK_BIN`) that does one wrong thing: ends at
//! once, says nothing, hands over a broken picture, or is not there at all. The last tests start the real program
//! when `AZTEK_BIN` names it (`build/Aztek/AppRun`), and say so and pass when it does not.

#![cfg(unix)]

use aztek_host::view_worker::ViewWorker;
use aztek_host::Core;
use aztek_scene::harold::view_render::ViewCamera;
use glam::DMat4;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// The environment is one per process.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

/// `AZTEK_BIN` as the tests were started with it, before a stand-in took its place.
static GIVEN_BIN: OnceLock<Option<String>> = OnceLock::new();

/// Takes the turn, and notes `AZTEK_BIN` as given the first time.
fn turn() -> std::sync::MutexGuard<'static, ()> {
    let g = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    GIVEN_BIN.get_or_init(|| std::env::var("AZTEK_BIN").ok());
    g
}

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("aztek-view-worker-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A small coloured scene: a red box and a blue ball on a green floor under a sun, one sample a pixel.
fn scene(c: &mut Core) {
    c.mel_checked(
        "polyCube -n box; move -1 0.5 0; polySphere -n ball -r 0.6; move 1 0.6 0; polyPlane -n floor -w 6 -h 6; \
         shadingNode -asShader lambert -n red; setAttr red.color -type double3 0.8 0.1 0.1; select box; hyperShade -assign red; \
         shadingNode -asShader lambert -n blue; setAttr blue.color -type double3 0.1 0.2 0.8; select ball; hyperShade -assign blue; \
         shadingNode -asShader lambert -n green; setAttr green.color -type double3 0.2 0.6 0.2; select floor; hyperShade -assign green; \
         directionalLight -n sun; rotate -45 30 0 sun; setAttr defaultHaroldRenderOptions.AASamples 1; select -clear;",
    )
    .unwrap();
}

/// A view's eye: at `at`, turned `yaw` degrees about y, looking down its -z.
fn eye(at: [f64; 3], yaw: f64) -> ViewCamera {
    let to_world = DMat4::from_translation(at.into()) * DMat4::from_rotation_y(yaw.to_radians()) * DMat4::from_rotation_x(-0.25);
    ViewCamera { to_world, hfov: 50.0, orthographic: false, ortho_width: 30.0 }
}

fn alive(pid: u32) -> bool {
    unsafe { libc::kill(pid as i32, 0) == 0 }
}

/// A stand-in for the worker that does what `$AZTEK_STANDIN` says, its notes in `$AZTEK_STANDIN_NOTES`.
fn stand_in(dir: &Path) -> PathBuf {
    let path = dir.join("stand-in.sh");
    std::fs::write(
        &path,
        r#"#!/bin/sh
# Called as: --batch --script <stage>/view.py
script="$3"
stage=$(dirname "$script")
echo "$@" > "$AZTEK_STANDIN_NOTES/args"
case "$AZTEK_STANDIN" in
  dies)
    echo "// Error: something went wrong in the stand-in //"
    exit 3 ;;
  silent)
    # Reads what it is given and never answers.
    cat > /dev/null ;;
  broken)
    # Answers every line with a picture that is no picture.
    while read -r line; do
      seq=$(echo "$line" | sed -n 's/.*"seq":\([0-9]*\).*/\1/p')
      printf 'not a picture' > "$stage/picture-$seq.pam"
      echo "AZVIEW {\"seq\": $seq, \"status\": \"rendering\", \"pass\": 1, \"passes\": 4, \"file\": \"$stage/picture-$seq.pam\"}"
    done ;;
  fails)
    while read -r line; do
      seq=$(echo "$line" | sed -n 's/.*"seq":\([0-9]*\).*/\1/p')
      echo "AZVIEW {\"seq\": $seq, \"status\": \"failed\", \"message\": \"Harold needs 99999 MB and 12 MB is free\"}"
    done ;;
  noise)
    # Lines that are not its own, and lines of its own that are broken.
    echo "hello"; echo "AZVIEW {not json"; echo "AZVIEW {\"seq\": 99, \"status\": \"done\"}"
    cat > /dev/null ;;
esac
"#,
    )
    .unwrap();
    std::fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    path
}

fn with_stand_in(name: &str, what: &str) -> PathBuf {
    let dir = folder(name);
    let notes = dir.join("notes");
    std::fs::create_dir_all(&notes).unwrap();
    std::env::set_var("AZTEK_BIN", stand_in(&dir));
    std::env::set_var("AZTEK_STANDIN", what);
    std::env::set_var("AZTEK_STANDIN_NOTES", &notes);
    notes
}

/// Asks until `done` says so or the time is up; the errors said on the way.
fn until(w: &mut ViewWorker, c: &mut Core, cam: &ViewCamera, secs: u64, mut done: impl FnMut(&mut ViewWorker, &[String]) -> bool) -> Vec<String> {
    let t = Instant::now();
    let mut said = Vec::new();
    loop {
        if let Err(e) = w.update(&mut c.s, "persp", cam, 48, 32) {
            said.push(e);
        }
        if done(w, &said) {
            return said;
        }
        assert!(t.elapsed() < Duration::from_secs(secs), "nothing came in {secs} s; said {said:?}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn a_worker_that_ends_is_a_message_and_three_in_a_row_stop_the_view_trying() {
    let _one = turn();
    let notes = with_stand_in("dies", "dies");
    let mut c = Core::new();
    scene(&mut c);
    let nodes = c.s.graph.nodes().len();
    let mut w = ViewWorker::default();
    let said = until(&mut w, &mut c, &eye([0.0, 2.0, 8.0], 0.0), 20, |_, s| !s.is_empty());
    assert!(said[0].contains("ended with code 3") && said[0].contains("something went wrong in the stand-in"), "{said:?}");
    assert!(said[0].contains("another starts when"), "{said:?}");
    assert!(notes.join("args").is_file(), "the stand-in was started");
    assert!(w.failure().is_some() && !w.running());
    // Nothing changed: nothing is tried again, and nothing more is said.
    for _ in 0..5 {
        assert_eq!(w.update(&mut c.s, "persp", &eye([0.0, 2.0, 8.0], 0.0), 48, 32), Ok(false));
    }
    // The camera moves at once: the next waits a little, then starts and ends too; the third ends the trying.
    let mut all = said;
    for n in 1..3 {
        let cam = eye([n as f64, 2.0, 8.0], 0.0);
        all.extend(until(&mut w, &mut c, &cam, 20, |_, s| !s.is_empty()));
    }
    assert_eq!(all.len(), 3, "{all:?}");
    assert!(all[2].contains("3 times in a row") && all[2].contains("chosen again"), "{all:?}");
    // Given up: no more workers, nothing said, the view not kept drawing.
    let _ = std::fs::remove_file(notes.join("args"));
    std::thread::sleep(Duration::from_secs(4));
    for n in 0..5 {
        assert_eq!(w.update(&mut c.s, "persp", &eye([10.0 + n as f64, 2.0, 8.0], 0.0), 48, 32), Ok(false));
    }
    assert!(!notes.join("args").exists(), "no worker after giving up");
    assert!(!w.busy());
    // The scene is as it was.
    assert_eq!(c.s.graph.nodes().len(), nodes);
    // A new one (Harold chosen again) tries again.
    let mut w = ViewWorker::default();
    let said = until(&mut w, &mut c, &eye([0.0, 2.0, 8.0], 0.0), 20, |_, s| !s.is_empty());
    assert!(said[0].contains("ended with code 3"), "{said:?}");
}

#[test]
fn a_worker_that_says_nothing_is_ended_after_the_stall_limit() {
    let _one = turn();
    with_stand_in("silent", "silent");
    std::env::set_var("AZTEK_VIEW_RENDER_STALL", "1");
    let mut c = Core::new();
    scene(&mut c);
    let mut w = ViewWorker::default();
    let cam = eye([0.0, 2.0, 8.0], 0.0);
    assert_eq!(w.update(&mut c.s, "persp", &cam, 48, 32), Ok(true));
    let pid = w.pid().expect("a worker");
    assert!(w.busy());
    let said = until(&mut w, &mut c, &cam, 20, |_, s| !s.is_empty());
    std::env::remove_var("AZTEK_VIEW_RENDER_STALL");
    assert!(said[0].contains("said nothing for 1 s and was ended"), "{said:?}");
    assert!(!alive(pid) || std::fs::read_to_string(format!("/proc/{pid}/stat")).is_ok_and(|s| s.contains(") Z ")), "the silent worker is gone");
}

#[test]
fn a_broken_picture_a_failed_render_and_lines_that_are_not_its_own_end_nothing() {
    let _one = turn();
    let mut c = Core::new();
    scene(&mut c);
    // A picture that is no picture: let go, no panic, the worker goes on.
    with_stand_in("broken", "broken");
    let mut w = ViewWorker::default();
    let cam = eye([0.0, 2.0, 8.0], 0.0);
    let mut tries = 0;
    until(&mut w, &mut c, &cam, 20, |w, _| {
        tries += 1;
        w.picture(1).is_none() && w.status().is_some_and(|s| s.pass == 1)
    });
    assert!(w.running() && w.failure().is_none());
    assert!(w.picture(1).is_none());
    // A render that fails (here, for memory): said once, the same request not tried again, the next one is.
    with_stand_in("fails", "fails");
    let mut w = ViewWorker::default();
    let said = until(&mut w, &mut c, &cam, 20, |_, s| !s.is_empty());
    assert!(said[0].contains("99999 MB"), "{said:?}");
    for _ in 0..10 {
        assert_eq!(w.update(&mut c.s, "persp", &cam, 48, 32), Ok(false));
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(!w.busy() && w.running());
    let said = until(&mut w, &mut c, &eye([1.0, 2.0, 8.0], 0.0), 20, |_, s| !s.is_empty());
    assert!(said[0].contains("99999 MB"), "{said:?}");
    // Lines that are not its own, broken ones, and ones about a request it was never given.
    with_stand_in("noise", "noise");
    let mut w = ViewWorker::default();
    for _ in 0..20 {
        assert!(w.update(&mut c.s, "persp", &cam, 48, 32).is_ok());
        assert!(w.picture(1).is_none());
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(w.running() && w.busy(), "still waiting for its picture");
    let pid = w.pid().unwrap();
    w.stop();
    std::thread::sleep(Duration::from_millis(100));
    assert!(!alive(pid), "stopped is ended");
    // Stopped twice, or dropped after: nothing.
    w.stop();
    drop(w);
}

#[test]
fn a_program_that_is_not_there_is_a_message() {
    let _one = turn();
    let dir = folder("missing");
    std::env::set_var("AZTEK_BIN", dir.join("no-such-program"));
    let mut c = Core::new();
    scene(&mut c);
    let mut w = ViewWorker::default();
    let e = w.update(&mut c.s, "persp", &eye([0.0, 2.0, 8.0], 0.0), 48, 32).unwrap_err();
    assert!(e.contains("could not be started to render"), "{e}");
    assert!(w.failure().is_some() && !w.running() && !w.busy());
    assert_eq!(w.update(&mut c.s, "persp", &eye([0.0, 2.0, 8.0], 0.0), 48, 32), Ok(false));
}

/// The real program, when `AZTEK_BIN` names it.
fn real_program() -> Option<String> {
    let p = GIVEN_BIN.get().cloned().flatten().filter(|p| Path::new(p).is_file());
    if p.is_none() {
        eprintln!("AZTEK_BIN does not name the program: the real worker is not tried");
    }
    p
}

/// How much a picture's colours vary: a flat one is near 0.
fn spread(rgba: &[u8]) -> f64 {
    let v: Vec<f64> = rgba.chunks(4).map(|p| (p[0] as f64 + p[1] as f64 + p[2] as f64) / 765.0).collect();
    let mean = v.iter().sum::<f64>() / v.len().max(1) as f64;
    (v.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / v.len().max(1) as f64).sqrt()
}

/// The last picture of the render through `cam`, once it is done.
fn picture_of(w: &mut ViewWorker, c: &mut Core, cam: &ViewCamera, secs: u64) -> (u32, u32, Vec<u8>) {
    let mut got = None;
    let said = until(w, c, cam, secs, |w, said| {
        assert!(said.is_empty(), "{said:?}");
        if let Some(p) = w.picture(7) {
            got = Some((p.width, p.height, p.rgba));
        }
        got.is_some() && w.status().is_some_and(|s| s.done) && !w.busy()
    });
    assert!(said.is_empty(), "{said:?}");
    got.unwrap()
}

#[test]
fn the_real_worker_renders_the_view_follows_it_and_is_started_again_after_a_kill() {
    let _one = turn();
    let Some(program) = real_program() else { return };
    std::env::set_var("AZTEK_BIN", &program);
    let mut c = Core::new();
    scene(&mut c);
    let mut w = ViewWorker::default();
    let cam = eye([0.0, 2.0, 8.0], 0.0);
    let (wd, ht, rgba) = picture_of(&mut w, &mut c, &cam, 180);
    assert_eq!((wd, ht), (48, 32));
    if std::env::var_os("AZTEK_VIEW_WORKER_KEEP").is_some() {
        let mut b = format!("P7\nWIDTH {wd}\nHEIGHT {ht}\nDEPTH 4\nMAXVAL 255\nTUPLTYPE RGB_ALPHA\nENDHDR\n").into_bytes();
        b.extend_from_slice(&rgba);
        std::fs::write(std::env::temp_dir().join("view_worker_first.pam"), b).unwrap();
    }
    assert!(spread(&rgba) > 0.02, "the picture is not flat: {}", spread(&rgba));
    // Red and blue are both there: the scene's colours came through the copy.
    let reds = rgba.chunks(4).filter(|p| p[0] > p[1] + 40 && p[0] > p[2] + 40).count();
    let blues = rgba.chunks(4).filter(|p| p[2] > p[0] + 30 && p[2] > p[1]).count();
    assert!(reds > 0 && blues > 0, "reds {reds}, blues {blues}");
    // An edit in the scene here reaches the worker: the box turned blue, no red is left.
    c.mel_checked("setAttr red.color -type double3 0.1 0.2 0.8;").unwrap();
    let mut last = Vec::new();
    let t = Instant::now();
    loop {
        let (_, _, px) = picture_of(&mut w, &mut c, &cam, 120);
        last = px;
        if last.chunks(4).filter(|p| p[0] > p[1] + 40 && p[0] > p[2] + 40).count() == 0 {
            break;
        }
        assert!(t.elapsed() < Duration::from_secs(120), "the edit never reached the worker");
    }
    assert!(!last.is_empty());
    // The camera moved: a new picture without a new copy of the scene.
    let (_, _, moved) = picture_of(&mut w, &mut c, &eye([3.0, 2.0, 8.0], 20.0), 120);
    assert!(spread(&moved) > 0.02);
    // Killed from outside while it waits, found as the view changes: the change is kept, and a new worker takes it
    // once the wait after a death is over, with nothing more changed.
    let pid = w.pid().unwrap();
    unsafe { libc::kill(pid as i32, libc::SIGKILL) };
    std::thread::sleep(Duration::from_millis(300));
    let changed = eye([0.5, 2.0, 8.0], 0.0);
    let said = until(&mut w, &mut c, &changed, 20, |_, s| !s.is_empty());
    assert!(said[0].contains("was killed"), "{said:?}");
    assert!(w.busy(), "the change waits for the next worker");
    let (_, _, back) = picture_of(&mut w, &mut c, &changed, 180);
    assert!(spread(&back) > 0.02);
    assert_ne!(w.pid(), Some(pid));
    // Killed from outside half way: a message, the scene untouched, and a new worker once the view changes.
    let nodes = c.s.graph.nodes().len();
    let pid = w.pid().unwrap();
    assert_eq!(w.update(&mut c.s, "persp", &eye([0.0, 3.0, 9.0], 0.0), 48, 32), Ok(true));
    unsafe { libc::kill(pid as i32, libc::SIGKILL) };
    let said = until(&mut w, &mut c, &eye([0.0, 3.0, 9.0], 0.0), 20, |_, s| !s.is_empty());
    assert!(said[0].contains("was killed"), "{said:?}");
    assert_eq!(c.s.graph.nodes().len(), nodes);
    std::thread::sleep(Duration::from_secs(3));
    let (_, _, again) = picture_of(&mut w, &mut c, &eye([0.0, 2.5, 9.0], 0.0), 180);
    assert!(spread(&again) > 0.02);
    assert_ne!(w.pid(), Some(pid));
    // Stopped: the worker is gone.
    let pid = w.pid().unwrap();
    w.stop();
    std::thread::sleep(Duration::from_millis(200));
    assert!(!alive(pid));
}

#[test]
fn the_real_worker_with_a_new_scene_a_huge_view_and_two_views_at_once() {
    let _one = turn();
    let Some(program) = real_program() else { return };
    std::env::set_var("AZTEK_BIN", &program);
    let mut c = Core::new();
    scene(&mut c);
    let mut a = ViewWorker::default();
    let mut b = ViewWorker::default();
    let cam = eye([0.0, 2.0, 8.0], 0.0);
    picture_of(&mut a, &mut c, &cam, 180);
    picture_of(&mut b, &mut c, &eye([2.0, 2.0, 8.0], 10.0), 180);
    assert_ne!(a.pid(), b.pid());
    // A new, empty scene: a picture of nothing, no failure.
    c.mel_checked("file -new -force;").unwrap();
    let (_, _, empty) = picture_of(&mut a, &mut c, &cam, 120);
    assert!(empty.chunks(4).all(|p| p[3] == 0), "nothing in a new scene");
    // A view larger than a picture may be is cut to the largest, not refused, and nothing ends.
    let t = Instant::now();
    loop {
        match a.update(&mut c.s, "persp", &cam, 20000, 10) {
            Ok(_) => {}
            Err(e) => panic!("{e}"),
        }
        if let Some(p) = a.picture(1) {
            assert_eq!((p.width, p.height), (4096, 10));
            break;
        }
        assert!(t.elapsed() < Duration::from_secs(120));
        std::thread::sleep(Duration::from_millis(50));
    }
    drop(a);
    drop(b);
}
