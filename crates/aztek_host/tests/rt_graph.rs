//! The Real-Time context: the graph that runs every step and drives the scene. One test program, one test at a time:
//! what plays is the program's, not a scene's.

use aztek_host::context_graph::network;
use aztek_host::Core;
use serde_json::{json, Value};
use std::sync::Mutex;

static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

fn num(c: &mut Core, src: &str) -> f64 {
    let v = c.mel_checked(src).unwrap();
    v.as_f64().unwrap_or_else(|| v.as_array().and_then(|a| a.first()).and_then(Value::as_f64).unwrap_or(f64::NAN))
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().map(|x| x.as_str().unwrap_or("").to_string()).collect()).unwrap_or_default()
}

fn fresh() -> Core {
    let mut c = Core::new();
    c.mel_checked("rtStop; rtInput -clear;").unwrap();
    c
}

#[test]
fn a_wave_bobs_what_it_is_wired_into_and_stop_puts_it_back() {
    let _g = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = fresh();
    c.mel_checked("polyCube -n box; setAttr box.ty 3; createNode -n bob azRtWave; setAttr bob.frequency 0.25; setAttr bob.amplitude 2; connectAttr bob.out box.ty;").unwrap();
    assert!(c.mel_checked("rtStep").is_err(), "nothing plays yet");
    c.mel_checked("rtPlay;").unwrap();
    assert_eq!(c.mel_checked("rtPlaying").unwrap(), true);
    assert!(num(&mut c, "getAttr box.ty").abs() < 1e-9, "a sine starts at 0");
    // A quarter of a cycle on: the top of the wave.
    let t = num(&mut c, "rtStep -dt 0.1 -count 10");
    assert!((t - 1.0).abs() < 1e-9);
    assert!((num(&mut c, "getAttr box.ty") - 2.0).abs() < 1e-6, "{}", num(&mut c, "getAttr box.ty"));
    c.mel_checked("rtStop;").unwrap();
    assert_eq!(c.mel_checked("rtPlaying").unwrap(), false);
    assert!(num(&mut c, "getAttr bob.out").abs() < 1e-9, "the wave's value is as it was before play");
}

#[test]
fn two_keys_steer_an_object() {
    let _g = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = fresh();
    c.mel_checked(
        "polyCube -n player; createNode -n steer azRtAxis; setAttr -type \"string\" steer.negative \"a\"; setAttr -type \"string\" steer.positive \"d\"; \
         createNode -n speed azRtMath; setAttr speed.operation 2; setAttr speed.b 4; connectAttr steer.out speed.a; \
         createNode -n place azRtIntegrate; setAttr place.limit 1; setAttr place.min -3; setAttr place.max 3; connectAttr speed.out place.rate; connectAttr place.out player.tx;",
    )
    .unwrap();
    c.mel_checked("rtPlay; rtStep -count 30;").unwrap();
    assert!(num(&mut c, "getAttr player.tx").abs() < 1e-9, "no key, no move");
    c.mel_checked("rtInput -key d -down; rtStep -dt 0.01 -count 50;").unwrap();
    assert!((num(&mut c, "getAttr player.tx") - 2.0).abs() < 1e-6, "half a second at 4 a second");
    // Held on, it stops at the limit.
    c.mel_checked("rtStep -dt 0.01 -count 100;").unwrap();
    assert!((num(&mut c, "getAttr player.tx") - 3.0).abs() < 1e-9);
    // The other key the other way; both together, nowhere.
    c.mel_checked("rtInput -key d -up; rtInput -key A; rtStep -dt 0.01 -count 25;").unwrap();
    assert!((num(&mut c, "getAttr player.tx") - 2.0).abs() < 1e-6);
    c.mel_checked("rtInput -key d; rtStep -dt 0.01 -count 25;").unwrap();
    assert!((num(&mut c, "getAttr player.tx") - 2.0).abs() < 1e-6);
    c.mel_checked("rtStop; rtInput -clear;").unwrap();
}

#[test]
fn reaching_a_coin_takes_it_and_counts_it() {
    let _g = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = fresh();
    c.mel_checked(
        "polyCube -n player; polySphere -n coin -r 0.3; move 3 0 0 coin; \
         createNode -n run azRtIntegrate; setAttr run.rate 2; connectAttr run.out player.tx; \
         createNode -n gap azRtDistance; connectAttr player.message gap.from[0]; connectAttr coin.message gap.to[0]; \
         createNode -n near azRtCompare; setAttr near.b 0.5; connectAttr gap.out near.a; \
         createNode -n taken azRtLatch; connectAttr near.out taken.set; \
         createNode -n score azRtCounter; setAttr score.step 10; connectAttr taken.out score.input; \
         createNode -n shown azRtMath; setAttr shown.operation 1; setAttr shown.a 1; connectAttr taken.out shown.b; connectAttr shown.out coin.v;",
    )
    .unwrap();
    c.mel_checked("rtPlay; rtStep -dt 0.05 -count 20;").unwrap();
    assert!((num(&mut c, "getAttr player.tx") - 2.0).abs() < 1e-6);
    assert_eq!(c.mel_checked("getAttr coin.v").unwrap(), true);
    assert!(num(&mut c, "getAttr score.out").abs() < 1e-9);
    // Another second on, the player is past the coin: it is gone, counted once, and stays gone.
    c.mel_checked("rtStep -dt 0.05 -count 20;").unwrap();
    assert_eq!(c.mel_checked("getAttr coin.v").unwrap(), false);
    assert!((num(&mut c, "getAttr score.out") - 10.0).abs() < 1e-9);
    c.mel_checked("rtStep -dt 0.05 -count 40;").unwrap();
    assert!(num(&mut c, "getAttr gap.out") > 2.0);
    assert_eq!(c.mel_checked("getAttr coin.v").unwrap(), false);
    assert!((num(&mut c, "getAttr score.out") - 10.0).abs() < 1e-9);
    c.mel_checked("rtStop;").unwrap();
    assert_eq!(c.mel_checked("getAttr coin.v").unwrap(), true, "stop puts the coin back");
}

#[test]
fn copies_are_made_for_the_play_and_gone_after() {
    let _g = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = fresh();
    c.mel_checked("polyCube -n brick; createNode -n ring azRtClone; setAttr ring.count 8; setAttr ring.layout 2; setAttr ring.spacing 5; setAttr ring.amplitude 2; setAttr ring.phaseStep 0.125; connectAttr brick.message ring.source[0]; createNode -n clock azRtTime; connectAttr clock.out ring.phase;").unwrap();
    let before = strings(&c.mel_checked("ls -type transform").unwrap()).len();
    let undo_before = c.mel_checked("undoInfo -q -undoName").unwrap();
    c.mel_checked("rtPlay;").unwrap();
    assert_eq!(strings(&c.mel_checked("ls -type transform").unwrap()).len(), before + 9, "eight copies and their group");
    assert!((num(&mut c, "getAttr ring.out") - 8.0).abs() < 1e-9);
    let copies = strings(&c.mel_checked("listRelatives -c ring_copies").unwrap());
    assert_eq!(copies.len(), 8);
    // On a circle of radius 5, each a step further along the wave.
    let at = |c: &mut Core, name: &str| -> Vec<f64> { c.mel_checked(&format!("getAttr {name}.t")).unwrap().as_array().unwrap().iter().flat_map(|v| v.as_array().cloned().unwrap_or_else(|| vec![v.clone()])).filter_map(|x| x.as_f64()).collect() };
    let first = at(&mut c, &copies[0]);
    assert!((first[0] - 5.0).abs() < 1e-6 && first[1].abs() < 1e-6, "{first:?}");
    let third = at(&mut c, &copies[2]);
    assert!((third[1] - 2.0).abs() < 1e-6, "a quarter of a cycle on, at the top: {third:?}");
    c.mel_checked("rtStep -dt 0.25;").unwrap();
    assert!((at(&mut c, &copies[0])[1] - 2.0).abs() < 1e-6, "a quarter of a second on, the first is at the top");
    c.mel_checked("rtStop;").unwrap();
    assert_eq!(strings(&c.mel_checked("ls -type transform").unwrap()).len(), before);
    assert_eq!(c.mel_checked("undoInfo -q -undoName").unwrap(), undo_before, "play leaves the undo queue alone");
}

#[test]
fn a_build_is_a_folder_that_runs_the_scene() {
    let _g = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = fresh();
    c.mel_checked("polyCube -n box; createNode -n bob azRtWave; setAttr bob.amplitude 2; connectAttr bob.out box.ty; createNode -n key azRtKey; setAttr -type \"string\" key.key \"w\";").unwrap();
    let out = std::env::temp_dir().join(format!("aztek-rt-build-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&out);
    let path = out.to_string_lossy().replace('\\', "/");
    assert!(c.mel_checked("rtBuild").is_err());
    let made = strings(&c.mel_checked(&format!("rtBuild -noRuntime -name \"Bob Game!\" -output \"{path}\"")).unwrap());
    assert!(made[0].replace('\\', "/").contains("/BobGame/BobGame"), "{made:?}");
    let launcher = std::fs::read_to_string(&made[0]).unwrap();
    assert!(launcher.contains("--play") && launcher.contains("scene.ma"), "{launcher}");
    // The scene beside it holds the graph: opened afresh, it plays the same.
    let mut c = fresh();
    c.mel_checked(&format!("file -f -o \"{}\"; rtPlay; rtStep -dt 0.25;", made[1].replace('\\', "/"))).unwrap();
    assert!((num(&mut c, "getAttr box.ty") - 2.0).abs() < 1e-6);
    assert_eq!(c.mel_checked("getAttr key.key").unwrap(), "w");
    c.mel_checked("rtStop;").unwrap();
    let _ = std::fs::remove_dir_all(out);
}

#[test]
fn the_graph_shows_in_its_context_with_what_it_drives() {
    let _g = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = fresh();
    c.mel_checked("polyCube -n box; createNode -n clock azRtTime; createNode -n bob azRtWave; connectAttr clock.out bob.phase; connectAttr bob.out box.ty;").unwrap();
    let v = network(&c, &json!({"context": "realtime"}).to_string());
    let wired = |a: &str, b: &str| v["wires"].as_array().unwrap().iter().any(|w| w[0] == a && w[1] == b);
    assert!(wired("clock", "bob") && wired("bob", "box"), "{}", v["wires"]);
    assert_eq!(v["nodes"].as_array().unwrap().iter().find(|n| n["id"] == "box").unwrap()["edge"], true);
    let tools = v["tools"].as_array().unwrap();
    assert!(tools.iter().any(|t| t[1] == "Play" && t[2] == "rtPlay"));
    assert_eq!(tools.iter().filter(|t| t[2].as_str().unwrap().starts_with("createNode azRt")).count(), aztek_host::rt_graph::TYPES.len());
    // Every node type is made and plays without complaint, wired to nothing.
    for (t, _) in aztek_host::rt_graph::TYPES {
        c.mel_checked(&format!("createNode {t};")).unwrap();
    }
    c.mel_checked("rtPlay; rtStep -count 5; rtStop;").unwrap();
    // A wire dragged from a node to an object offers the channels to drive.
    let opts = aztek_host::context_graph::connect_options(&c, &json!({"context": "realtime", "from": "bob", "to": "box"}).to_string());
    assert!(opts.as_array().unwrap().iter().any(|o| o[1] == "connectAttr -f bob.out box.ty"));
}

#[test]
fn a_beat_swells_an_envelope_and_a_spring_overshoots() {
    let _g = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = fresh();
    c.mel_checked(
        "createNode -n beat azRtPulse; setAttr beat.bpm 60; setAttr beat.width 0.5; \
         createNode -n swell azRtEnvelope; setAttr swell.attack 0.2; setAttr swell.release 0.4; connectAttr beat.out swell.trigger; \
         createNode -n target azRtKey; setAttr -type \"string\" target.key \"w\"; \
         createNode -n bounce azRtSpring; setAttr bounce.stiffness 100; setAttr bounce.damping 4; connectAttr target.out bounce.input;",
    )
    .unwrap();
    c.mel_checked("rtPlay; rtStep -dt 0.01 -count 10;").unwrap();
    assert_eq!(num(&mut c, "getAttr beat.out"), 1.0, "the first half of a beat is on");
    assert!((num(&mut c, "getAttr swell.out") - 0.5).abs() < 0.06, "halfway up after half the attack: {}", num(&mut c, "getAttr swell.out"));
    c.mel_checked("rtStep -dt 0.01 -count 30;").unwrap();
    assert!((num(&mut c, "getAttr swell.out") - 1.0).abs() < 1e-9, "risen");
    c.mel_checked("rtStep -dt 0.01 -count 30;").unwrap();
    assert_eq!(num(&mut c, "getAttr beat.out"), 0.0, "the second half is off");
    let falling = num(&mut c, "getAttr swell.out");
    assert!(falling > 0.3 && falling < 0.7, "falling: {falling}");
    // The spring: at rest on 0, the key takes its target to 1, and it passes 1 before it settles there.
    assert!(num(&mut c, "getAttr bounce.out").abs() < 1e-9);
    c.mel_checked("rtInput -key w -down;").unwrap();
    let mut top: f64 = 0.0;
    for _ in 0..60 {
        c.mel_checked("rtStep -dt 0.016;").unwrap();
        top = top.max(num(&mut c, "getAttr bounce.out"));
    }
    assert!(top > 1.1, "it overshoots: {top}");
    c.mel_checked("rtStep -dt 0.016 -count 600;").unwrap();
    assert!((num(&mut c, "getAttr bounce.out") - 1.0).abs() < 1e-3, "and settles");
    c.mel_checked("rtStop; rtInput -clear;").unwrap();
}

#[test]
fn a_trigger_picks_a_random_number_and_starts_a_countdown() {
    let _g = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = fresh();
    c.mel_checked(
        "createNode -n fire azRtKey; setAttr -type \"string\" fire.key \"space\"; \
         createNode -n pick azRtRandom; setAttr pick.min 2; setAttr pick.max 5; connectAttr fire.out pick.trigger; \
         createNode -n left azRtTimer; setAttr left.duration 3; connectAttr fire.out left.trigger;",
    )
    .unwrap();
    c.mel_checked("rtPlay; rtStep;").unwrap();
    let first = num(&mut c, "getAttr pick.out");
    assert!((2.0..=5.0).contains(&first));
    assert_eq!(num(&mut c, "getAttr left.out"), 0.0, "no countdown until the trigger");
    c.mel_checked("rtStep -count 5;").unwrap();
    assert_eq!(num(&mut c, "getAttr pick.out"), first, "held until the trigger");
    let mut seen = vec![first];
    for _ in 0..4 {
        c.mel_checked("rtInput -key space -down; rtStep -dt 0.01; rtInput -key space -up; rtStep -dt 0.01;").unwrap();
        let v = num(&mut c, "getAttr pick.out");
        assert!((2.0..=5.0).contains(&v));
        seen.push(v);
    }
    seen.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    assert!(seen.len() >= 4, "new numbers on the trigger: {seen:?}");
    assert!((num(&mut c, "getAttr left.out") - 2.99).abs() < 1e-6, "counting down from the last trigger");
    c.mel_checked("rtStep -dt 0.1 -count 40;").unwrap();
    assert_eq!(num(&mut c, "getAttr left.out"), 0.0, "and it stops at 0");
    // The same seed gives the same numbers on a second play.
    c.mel_checked("rtStop; rtPlay; rtStep;").unwrap();
    assert_eq!(num(&mut c, "getAttr pick.out"), first);
    c.mel_checked("rtStop; rtInput -clear;").unwrap();
}

#[test]
fn time_drives_a_deformer_so_the_surface_moves() {
    let _g = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = fresh();
    c.mel_checked("polyPlane -n sheet -w 10 -h 10 -sx 20 -sy 20; nonLinear -type wave -n ripple sheet; setAttr ripple.amplitude 0.5; createNode -n clock azRtTime; connectAttr clock.out ripple.offset;").unwrap();
    let point = |c: &mut Core| c.mel_checked("pointPosition -w sheet.vtx[100]").unwrap().as_array().map(|a| a[1].as_f64().unwrap()).unwrap();
    c.mel_checked("rtPlay;").unwrap();
    let a = point(&mut c);
    c.mel_checked("rtStep -dt 0.2;").unwrap();
    let b = point(&mut c);
    c.mel_checked("rtStep -dt 0.2;").unwrap();
    let d = point(&mut c);
    assert!((a - b).abs() > 1e-4 && (b - d).abs() > 1e-4, "the surface moves with the clock: {a} {b} {d}");
    c.mel_checked("rtStop;").unwrap();
    assert!((point(&mut c) - a).abs() < 1e-9, "and is as it was after");
}

static WARNED: Mutex<Vec<String>> = Mutex::new(Vec::new());

struct Warnings;

impl log::Log for Warnings {
    fn enabled(&self, m: &log::Metadata) -> bool {
        m.level() <= log::Level::Warn
    }
    fn log(&self, r: &log::Record) {
        if self.enabled(r.metadata()) {
            WARNED.lock().unwrap().push(r.args().to_string());
        }
    }
    fn flush(&self) {}
}

static WARNINGS: Warnings = Warnings;

#[test]
fn a_build_carries_the_pictures_its_scene_reads() {
    let _g = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let root = std::env::temp_dir().join(format!("aztek-rt-textures-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    // Two pictures of one name in two folders, a tiled set, and one that is not there.
    for (folder, file) in [("a", "wood.png"), ("b", "wood.png"), ("tiles", "rock.1001.png"), ("tiles", "rock.1002.png")] {
        std::fs::create_dir_all(root.join("scene").join(folder)).unwrap();
        std::fs::write(root.join("scene").join(folder).join(file), format!("{folder}/{file}")).unwrap();
    }
    let scene = root.join("scene/game.ma").to_string_lossy().replace('\\', "/");
    let mut c = fresh();
    c.mel_checked(&format!(
        "polyCube -n box; createNode -n bob azRtWave; connectAttr bob.out box.ty; \
         shadingNode -asTexture file -n one; setAttr -type \"string\" one.fileTextureName \"a/wood.png\"; \
         shadingNode -asTexture file -n two; setAttr -type \"string\" two.fileTextureName \"b/wood.png\"; \
         shadingNode -asTexture file -n again; setAttr -type \"string\" again.fileTextureName \"a/wood.png\"; \
         shadingNode -asTexture file -n tiled; setAttr -type \"string\" tiled.fileTextureName \"tiles/rock.<UDIM>.png\"; \
         shadingNode -asTexture file -n gone; setAttr -type \"string\" gone.fileTextureName \"nowhere/lost.png\"; \
         file -rename \"{scene}\"; file -f -s -type \"mayaAscii\";"
    ))
    .unwrap();
    let out = root.join("builds").to_string_lossy().replace('\\', "/");
    // The application turns what is logged as a warning into a Script Editor line; here it is caught as it is logged.
    let _ = log::set_logger(&WARNINGS);
    log::set_max_level(log::LevelFilter::Warn);
    WARNED.lock().unwrap().clear();
    let made = strings(&c.mel_checked(&format!("rtBuild -noRuntime -name game -output \"{out}\"")).unwrap());
    let warned: Vec<String> = WARNED.lock().unwrap().clone();
    assert!(warned.iter().any(|w| w.contains("gone") && w.contains("nowhere/lost.png")), "{warned:?}");
    let build = root.join("builds/game");
    assert!(made.iter().any(|m| m.replace('\\', "/").ends_with("game/textures")), "{made:?}");
    assert_eq!(std::fs::read_to_string(build.join("textures/wood.png")).unwrap(), "a/wood.png");
    assert_eq!(std::fs::read_to_string(build.join("textures/two/wood.png")).unwrap(), "b/wood.png");
    assert!(build.join("textures/rock.1001.png").is_file() && build.join("textures/rock.1002.png").is_file());
    // The scene's own nodes keep their paths; the build's scene names the copies.
    assert_eq!(c.mel_checked("getAttr one.fileTextureName").unwrap(), "a/wood.png");
    assert_eq!(c.mel_checked("getAttr tiled.fileTextureName").unwrap(), "tiles/rock.<UDIM>.png");
    let mut b = fresh();
    b.mel_checked(&format!("file -f -o \"{}\";", build.join("scene.ma").to_string_lossy().replace('\\', "/"))).unwrap();
    for (node, path) in [("one", "textures/wood.png"), ("two", "textures/two/wood.png"), ("again", "textures/wood.png"), ("tiled", "textures/rock.<UDIM>.png"), ("gone", "nowhere/lost.png")] {
        assert_eq!(b.mel_checked(&format!("getAttr {node}.fileTextureName")).unwrap(), path, "{node}");
    }
    // Built twice into the same folder: the same files, no error.
    c.mel_checked(&format!("rtBuild -noRuntime -name game -output \"{out}\"")).unwrap();
    assert_eq!(std::fs::read_to_string(build.join("textures/wood.png")).unwrap(), "a/wood.png");
    let _ = std::fs::remove_dir_all(root);
}

/// The fruit game's crate follows the lowest fruit, as a player would.
fn chase(c: &mut Core, seconds: f64) {
    let steps = (seconds / 0.02) as usize;
    for _ in 0..steps {
        let crate_x = num(c, "getAttr crate.tx");
        let mut target = (f64::INFINITY, crate_x);
        for f in ["apple", "orange", "pear"] {
            let (x, y) = (num(c, &format!("getAttr {f}.tx")), num(c, &format!("getAttr {f}.ty")));
            if y > 0.3 && y < target.0 {
                target = (y, x);
            }
        }
        let dx = target.1 - crate_x;
        let keys = if dx > 0.2 { "rtInput -key a -up; rtInput -key d -down;" } else if dx < -0.2 { "rtInput -key d -up; rtInput -key a -down;" } else { "rtInput -key a -up; rtInput -key d -up;" };
        c.mel_checked(&format!("{keys} rtStep -dt 0.02;")).unwrap();
    }
    c.mel_checked("rtInput -clear;").unwrap();
}

#[test]
fn the_fruit_game_scores_ends_and_starts_again() {
    let _g = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let scene = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/mantis/real_time/catch_the_falling_fruit.ma");
    let mut c = fresh();
    let before = c.log.len();
    c.mel_checked(&format!("file -f -o \"{}\";", scene.to_string_lossy().replace('\\', "/"))).unwrap();
    let warned: Vec<String> = c.log[before..].iter().map(|l| l.text.clone()).filter(|t| t.contains("Warning") || t.contains("Error")).collect();
    assert!(warned.is_empty(), "{warned:?}");
    // Every picture it reads is in the repository, in the examples' shared sourceimages.
    for f in ["grassImage", "trunk1Image", "crateImage", "orchardSkyImage"] {
        let p = c.mel_checked(&format!("getAttr {f}.fileTextureName")).unwrap();
        assert!(scene.parent().unwrap().parent().unwrap().join(p.as_str().unwrap()).is_file(), "{f}: {p}");
    }
    c.mel_checked("rtPlay;").unwrap();
    // Played well, fruit is caught and the bar grows.
    chase(&mut c, 20.0);
    let caught = num(&mut c, "getAttr scoreAll.out");
    assert!(caught >= 5.0, "caught {caught}");
    assert!(num(&mut c, "getAttr scoreBar.sy") > 1.0);
    // Left alone, three land and it is over: the hearts go, the flag comes up, the fruit stops.
    c.mel_checked("rtStep -dt 0.02 -count 1500;").unwrap();
    assert_eq!(num(&mut c, "getAttr gameOver.out"), 1.0);
    assert!(num(&mut c, "getAttr missesAll.out") >= 3.0);
    for h in ["heart1", "heart2", "heart3"] {
        assert_eq!(c.mel_checked(&format!("getAttr {h}.v")).unwrap(), false, "{h}");
    }
    assert!(num(&mut c, "getAttr endFlag.ty").abs() < 0.3, "{}", num(&mut c, "getAttr endFlag.ty"));
    let (y, x) = (num(&mut c, "getAttr apple.ty"), num(&mut c, "getAttr crate.tx"));
    c.mel_checked("rtInput -key d -down; rtStep -dt 0.02 -count 50; rtInput -clear;").unwrap();
    assert_eq!(num(&mut c, "getAttr apple.ty"), y, "the fruit stands still");
    assert_eq!(num(&mut c, "getAttr crate.tx"), x, "the crate does not move");
    // R starts it again: no misses, no score, three hearts, the fruit falling.
    c.mel_checked("rtInput -key r -down; rtStep -dt 0.02; rtInput -key r -up; rtStep -dt 0.02 -count 100;").unwrap();
    assert_eq!(num(&mut c, "getAttr gameOver.out"), 0.0);
    assert_eq!(num(&mut c, "getAttr scoreAll.out"), 0.0);
    for h in ["heart1", "heart2", "heart3"] {
        assert_eq!(c.mel_checked(&format!("getAttr {h}.v")).unwrap(), true, "{h}");
    }
    assert!(num(&mut c, "getAttr apple.ty") < 8.0);
    // Stop puts the scene back as it was saved.
    c.mel_checked("rtStop;").unwrap();
    assert_eq!(num(&mut c, "getAttr crate.tx"), 0.0);
    assert_eq!(c.mel_checked("getAttr heart1.v").unwrap(), true);
}

#[test]
fn opening_or_making_a_scene_while_the_graph_plays_stops_it_first() {
    let _g = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let dir = std::env::temp_dir().join(format!("aztek-rt-replace-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let first = dir.join("first.ma").to_string_lossy().replace('\\', "/");
    let mut c = fresh();
    c.mel_checked(&format!(
        "polyCube -n box; setAttr box.ty 3; createNode -n bob azRtWave; setAttr bob.frequency 0.25; setAttr bob.amplitude 2; connectAttr bob.out box.ty; \
         polySphere -n ball; createNode -n many azRtClone; setAttr many.count 4; connectAttr ball.message many.source[0]; \
         file -rename \"{first}\"; file -f -s -type \"mayaAscii\";"
    ))
    .unwrap();
    let saved = std::fs::read_to_string(&first).unwrap();
    for replace in [format!("file -f -o \"{first}\";"), "file -f -new;".to_string()] {
        c.mel_checked(&format!("file -f -o \"{first}\"; rtPlay; rtStep -dt 0.1 -count 10;")).unwrap();
        assert!((num(&mut c, "getAttr box.ty") - 2.0).abs() < 1e-6);
        c.mel_checked(&replace).unwrap();
        assert_eq!(c.mel_checked("rtPlaying").unwrap(), false, "{replace}");
        assert!(c.mel_checked("rtStep").is_err(), "{replace}: nothing plays");
        // Nothing of the play is in the scene now, and undo works in it.
        assert!(strings(&c.mel_checked("ls -type transform").unwrap()).iter().all(|n| !n.contains("copies")), "{replace}");
        c.mel_checked("polyCube -n afterwards; undo;").unwrap();
        assert!(c.mel_checked("objExists afterwards").unwrap() == false, "{replace}: undo is on again");
    }
    // The file on disk is as it was saved: the play wrote nothing into it.
    assert_eq!(std::fs::read_to_string(&first).unwrap(), saved);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn saving_while_the_graph_plays_saves_the_scene_as_it_rests() {
    let _g = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let dir = std::env::temp_dir().join(format!("aztek-rt-save-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("played.ma").to_string_lossy().replace('\\', "/");
    let mut c = fresh();
    c.mel_checked(
        "polyCube -n box; createNode -n bob azRtWave; setAttr bob.frequency 0.25; setAttr bob.amplitude 2; connectAttr bob.out box.ty; \
         polySphere -n ball; createNode -n many azRtClone; setAttr many.count 4; connectAttr ball.message many.source[0];",
    )
    .unwrap();
    c.mel_checked(&format!("file -rename \"{path}\"; rtPlay; rtStep -dt 0.1 -count 10; file -f -s -type \"mayaAscii\";")).unwrap();
    assert_eq!(c.mel_checked("rtPlaying").unwrap(), false);
    assert!(c.log.iter().any(|l| l.text.contains("stopped so that the scene is saved as it rests")));
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(!text.contains("many_copies"), "no copies in the file");
    // Opened again it plays as the first time did, with copies made afresh and none left over.
    let mut d = fresh();
    d.mel_checked(&format!("file -f -o \"{path}\"; rtPlay; rtStep -dt 0.1 -count 10;")).unwrap();
    assert!((num(&mut d, "getAttr box.ty") - 2.0).abs() < 1e-6);
    let copies = strings(&d.mel_checked("listRelatives -children many_copies").unwrap()).len();
    assert_eq!(copies, 4);
    d.mel_checked("rtStop;").unwrap();
    // Exported too.
    c.mel_checked(&format!("rtPlay; rtStep -count 3; file -f -exportAll -type \"mayaAscii\" \"{}/all.ma\";", dir.to_string_lossy().replace('\\', "/"))).unwrap();
    assert!(!std::fs::read_to_string(dir.join("all.ma")).unwrap().contains("many_copies"));
    let _ = std::fs::remove_dir_all(dir);
}

/// The breakout's cart goes under the ball, as a player would.
fn follow_the_ball(c: &mut Core, seconds: f64) {
    let steps = (seconds / 0.02) as usize;
    for _ in 0..steps {
        let dx = num(c, "getAttr ball.tx") - num(c, "getAttr cart.tx");
        let keys = if dx > 0.3 { "rtInput -key a -up; rtInput -key d -down;" } else if dx < -0.3 { "rtInput -key d -up; rtInput -key a -down;" } else { "rtInput -key a -up; rtInput -key d -up;" };
        c.mel_checked(&format!("{keys} rtStep -dt 0.02;")).unwrap();
    }
    c.mel_checked("rtInput -clear;").unwrap();
}

fn bricks_standing(c: &mut Core) -> usize {
    let mut n = 0;
    for row in 1..=3 {
        for col in 1..=7 {
            if c.mel_checked(&format!("getAttr brick{row}_{col}.v")).unwrap() == true {
                n += 1;
            }
        }
    }
    n
}

fn ball_in_the_court(c: &mut Core) {
    let (x, z) = (num(c, "getAttr ball.tx"), num(c, "getAttr ball.tz"));
    assert!(x.abs() <= 5.65 + 1e-9 && (-6.65 - 1e-9..=4.4 + 1e-9).contains(&z), "the ball left the court: {x} {z}");
}

#[test]
fn the_breakout_knocks_bricks_down_is_lost_and_won_and_starts_again() {
    let _g = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let scene = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/mantis/real_time/knock_down_the_wall.ma");
    let mut c = fresh();
    let before = c.log.len();
    c.mel_checked(&format!("file -f -o \"{}\";", scene.to_string_lossy().replace('\\', "/"))).unwrap();
    let warned: Vec<String> = c.log[before..].iter().map(|l| l.text.clone()).filter(|t| t.contains("Warning") || t.contains("Error")).collect();
    assert!(warned.is_empty(), "{warned:?}");
    for f in ["courtyardImage", "backWallImage", "brick1_1Image", "cartBedImage", "ballImage", "clearSkyImage"] {
        let p = c.mel_checked(&format!("getAttr {f}.fileTextureName")).unwrap();
        assert!(scene.parent().unwrap().parent().unwrap().join(p.as_str().unwrap()).is_file(), "{f}: {p}");
    }
    // It opens at rest: every brick up, the ball on the cart, the banners out of sight.
    assert_eq!(bricks_standing(&mut c), 21);
    assert!((num(&mut c, "getAttr ball.tz") - 4.3).abs() < 1e-6);
    assert!(num(&mut c, "getAttr winBanner.ty") < -4.0 && num(&mut c, "getAttr loseBanner.ty") < -4.0);
    c.mel_checked("rtPlay;").unwrap();
    // Played well, the ball never gets past the cart and the wall comes down: the score is the bricks down.
    follow_the_ball(&mut c, 30.0);
    let score = num(&mut c, "getAttr score.out");
    assert!(score >= 8.0, "knocked down {score}");
    assert_eq!(num(&mut c, "getAttr misses.out"), 0.0);
    assert_eq!(21 - bricks_standing(&mut c), score as usize);
    assert!(num(&mut c, "getAttr scoreBar.sy") > 1.0);
    ball_in_the_court(&mut c);
    let mut seconds = 30.0;
    while num(&mut c, "getAttr gameWon.out") == 0.0 && seconds < 300.0 {
        follow_the_ball(&mut c, 10.0);
        ball_in_the_court(&mut c);
        seconds += 10.0;
    }
    assert_eq!(num(&mut c, "getAttr gameWon.out"), 1.0, "not won in {seconds} seconds: {} standing", bricks_standing(&mut c));
    assert_eq!(bricks_standing(&mut c), 0);
    c.mel_checked("rtStep -dt 0.02 -count 150;").unwrap();
    assert!(num(&mut c, "getAttr winBanner.ty").abs() < 0.3);
    let (x, z) = (num(&mut c, "getAttr ball.tx"), num(&mut c, "getAttr ball.tz"));
    c.mel_checked("rtStep -dt 0.02 -count 20;").unwrap();
    assert_eq!((num(&mut c, "getAttr ball.tx"), num(&mut c, "getAttr ball.tz")), (x, z), "won, the ball stands still");
    // R starts it again: the wall is back, no score.
    c.mel_checked("rtInput -key r -down; rtStep -dt 0.02; rtInput -key r -up; rtStep -dt 0.02 -count 5;").unwrap();
    assert_eq!(num(&mut c, "getAttr gameWon.out"), 0.0);
    assert_eq!(num(&mut c, "getAttr score.out"), 0.0);
    assert_eq!(bricks_standing(&mut c), 21);
    // Left alone, the ball is missed three times and it is over: the lives go, the dark banner comes up, nothing moves.
    c.mel_checked("rtStep -dt 0.02 -count 3000;").unwrap();
    assert_eq!(num(&mut c, "getAttr gameOver.out"), 1.0);
    assert!(num(&mut c, "getAttr misses.out") >= 3.0);
    for l in ["life1", "life2", "life3"] {
        assert_eq!(c.mel_checked(&format!("getAttr {l}.v")).unwrap(), false, "{l}");
    }
    assert!(num(&mut c, "getAttr loseBanner.ty").abs() < 0.3);
    let (x, z, cart) = (num(&mut c, "getAttr ball.tx"), num(&mut c, "getAttr ball.tz"), num(&mut c, "getAttr cart.tx"));
    c.mel_checked("rtInput -key d -down; rtStep -dt 0.02 -count 50; rtInput -clear;").unwrap();
    assert_eq!((num(&mut c, "getAttr ball.tx"), num(&mut c, "getAttr ball.tz"), num(&mut c, "getAttr cart.tx")), (x, z, cart), "over, nothing moves");
    // The wrong ways: R held down for a while, steps far too long, a step of no time. The ball stays in the court.
    c.mel_checked("rtInput -key r -down; rtStep -dt 0.02 -count 30; rtInput -key r -up;").unwrap();
    assert_eq!(num(&mut c, "getAttr gameOver.out"), 0.0);
    assert_eq!(bricks_standing(&mut c), 21);
    for dt in ["0", "0.5", "5", "1000"] {
        c.mel_checked(&format!("rtStep -dt {dt} -count 3;")).unwrap();
        ball_in_the_court(&mut c);
    }
    // Stop puts the scene back as it was saved.
    c.mel_checked("rtStop;").unwrap();
    assert_eq!(bricks_standing(&mut c), 21);
    assert!((num(&mut c, "getAttr ball.tz") - 4.3).abs() < 1e-6);
    assert_eq!(num(&mut c, "getAttr cart.tx"), 0.0);
    assert_eq!(c.mel_checked("getAttr life3.v").unwrap(), true);
}

/// The race's car driven as a player would: W held, steered at a point a little ahead on the middle of the track.
/// Returns once the race is over or the time is up.
fn drive_the_line(c: &mut Core, seconds: f64) {
    use std::f64::consts::TAU;
    let steps = (seconds / 0.02) as usize;
    c.mel_checked("rtInput -key w -down;").unwrap();
    for _ in 0..steps {
        if num(c, "getAttr stopped.out") > 0.5 {
            break;
        }
        let (x, z, h) = (num(c, "getAttr car.tx"), num(c, "getAttr car.tz"), num(c, "getAttr heading.out"));
        let ahead = (-z).atan2(x) + 0.3;
        let (tx, tz) = (12.0 * ahead.cos(), -12.0 * ahead.sin());
        let want = (-(tz - z)).atan2(tx - x) / TAU;
        let off = (want - h) - (want - h).round();
        let keys = if off > 0.008 { "rtInput -key d -up; rtInput -key a -down;" } else if off < -0.008 { "rtInput -key a -up; rtInput -key d -down;" } else { "rtInput -key a -up; rtInput -key d -up;" };
        c.mel_checked(&format!("{keys} rtStep -dt 0.02;")).unwrap();
    }
    c.mel_checked("rtInput -clear;").unwrap();
}

fn shown(c: &mut Core, node: &str) -> bool {
    c.mel_checked(&format!("getAttr {node}.v")).unwrap() == true
}

fn restart(c: &mut Core) {
    c.mel_checked("rtInput -clear; rtInput -key r -down; rtStep -dt 0.02; rtInput -key r -up; rtStep -dt 0.02;").unwrap();
}

fn on_the_grid(c: &mut Core) {
    let (x, z, ry) = (num(c, "getAttr car.tx"), num(c, "getAttr car.tz"), num(c, "getAttr car.ry"));
    assert!((x - 13.0).abs() < 1e-6 && (z - 1.6).abs() < 1e-6 && (ry - 90.0).abs() < 1e-6, "the car is not on the grid: {x} {z} {ry}");
}

fn in_the_field(c: &mut Core) {
    let (x, z) = (num(c, "getAttr car.tx"), num(c, "getAttr car.tz"));
    assert!(x.abs() <= 20.5 + 1e-9 && z.abs() <= 20.5 + 1e-9, "the car went through the fence: {x} {z}");
    let (rx, rz) = (num(c, "getAttr rival.tx"), num(c, "getAttr rival.tz"));
    assert!(((rx * rx + rz * rz).sqrt() - 11.0).abs() < 1e-6, "the rival left its lane: {rx} {rz}");
}

#[test]
fn the_race_starts_on_the_lights_is_won_and_lost_and_starts_again() {
    let _g = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let scene = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/mantis/real_time/three_laps_round_the_lake.ma");
    let mut c = fresh();
    let before = c.log.len();
    c.mel_checked(&format!("file -f -o \"{}\";", scene.to_string_lossy().replace('\\', "/"))).unwrap();
    let warned: Vec<String> = c.log[before..].iter().map(|l| l.text.clone()).filter(|t| t.contains("Warning") || t.contains("Error")).collect();
    assert!(warned.is_empty(), "{warned:?}");
    for f in ["fieldImage", "trackImage", "jettyImage", "fence1Image", "trunk1Image", "standStep1Image", "standRoofImage", "gantryPost1Image", "lapBoardImage", "carWheel1Image", "clearSkyImage"] {
        let p = c.mel_checked(&format!("getAttr {f}.fileTextureName")).unwrap();
        assert!(scene.parent().unwrap().parent().unwrap().join(p.as_str().unwrap()).is_file(), "{f}: {p}");
    }
    // It opens on the grid: the cars behind the line, no lap lit, the flags out of sight.
    on_the_grid(&mut c);
    for lamp in ["myLap1", "myLap2", "myLap3", "rivalLap1", "rivalLap2", "rivalLap3"] {
        assert!(!shown(&mut c, lamp), "{lamp}");
    }
    assert!(num(&mut c, "getAttr winFlag.ty") < -4.0 && num(&mut c, "getAttr loseFlag.ty") < -4.0);
    c.mel_checked("rtPlay;").unwrap();
    // The lights: none at first, one by one, and nothing moves until they go out, W held or not.
    c.mel_checked("rtInput -key w -down; rtStep -dt 0.02 -count 10;").unwrap();
    assert!(!shown(&mut c, "startLamp1"));
    c.mel_checked("rtStep -dt 0.02 -count 40;").unwrap();
    assert!(shown(&mut c, "startLamp1") && !shown(&mut c, "startLamp2"));
    c.mel_checked("rtStep -dt 0.02 -count 100;").unwrap();
    assert!(shown(&mut c, "startLamp1") && shown(&mut c, "startLamp2") && shown(&mut c, "startLamp3"));
    on_the_grid(&mut c);
    assert!((num(&mut c, "getAttr rivalTurns.out") + 0.0174).abs() < 1e-9, "the rival waits for the lights");
    assert_eq!(num(&mut c, "getAttr raceTime.out"), 0.0);
    c.mel_checked("rtStep -dt 0.02 -count 40;").unwrap();
    assert!(!shown(&mut c, "startLamp1") && !shown(&mut c, "startLamp2") && !shown(&mut c, "startLamp3"), "the lights go out");
    assert!(num(&mut c, "getAttr car.tz") < 1.6, "the car is away");
    // Driven well, three laps come before the rival's three and it is won.
    drive_the_line(&mut c, 40.0);
    assert_eq!(num(&mut c, "getAttr gameWon.out"), 1.0, "not won: {} laps, the rival at {}", num(&mut c, "getAttr laps.out"), num(&mut c, "getAttr rivalTurns.out"));
    assert_eq!(num(&mut c, "getAttr gameOver.out"), 0.0);
    assert_eq!(num(&mut c, "getAttr laps.out"), 3.0);
    let rival = num(&mut c, "getAttr rivalTurns.out");
    assert!(rival < 2.9, "the rival was close: {rival}");
    let race = num(&mut c, "getAttr raceTime.out");
    assert!(race > 10.0 && race < 19.0, "three laps in {race} seconds");
    for lamp in ["myLap1", "myLap2", "myLap3"] {
        assert!(shown(&mut c, lamp), "{lamp}");
    }
    assert!(!shown(&mut c, "rivalLap3"));
    assert!((num(&mut c, "getAttr clockHand.rz") + 6.0 * race).abs() < 1e-6, "the clock's hand shows the race's seconds");
    c.mel_checked("rtStep -dt 0.02 -count 150;").unwrap();
    assert!(num(&mut c, "getAttr winFlag.ty").abs() < 0.3);
    assert!(num(&mut c, "getAttr loseFlag.ty") < -4.0);
    // Won, nothing moves: not the car with W held, not the rival.
    let (x, z, r) = (num(&mut c, "getAttr car.tx"), num(&mut c, "getAttr car.tz"), num(&mut c, "getAttr rivalTurns.out"));
    c.mel_checked("rtInput -key w -down; rtInput -key a -down; rtStep -dt 0.02 -count 50; rtInput -clear;").unwrap();
    assert_eq!((num(&mut c, "getAttr car.tx"), num(&mut c, "getAttr car.tz"), num(&mut c, "getAttr rivalTurns.out")), (x, z, r), "won, nothing moves");
    in_the_field(&mut c);
    // R starts again from the grid, behind the lights.
    restart(&mut c);
    on_the_grid(&mut c);
    assert_eq!(num(&mut c, "getAttr gameWon.out"), 0.0);
    assert_eq!(num(&mut c, "getAttr laps.out"), 0.0);
    assert!(!shown(&mut c, "myLap1"));
    // Off the asphalt the car slows: W alone, straight on, leaves the track for the grass and stops at the fence.
    c.mel_checked("rtStep -dt 0.02 -count 190; rtInput -key w -down; rtStep -dt 0.02 -count 150;").unwrap();
    assert_eq!(num(&mut c, "getAttr onTrack.out"), 0.0, "on the grass at {}", num(&mut c, "getAttr car.tz"));
    let grass = num(&mut c, "getAttr speed.out");
    assert!(grass > 7.0 && grass < 8.5, "the speed on the grass: {grass}");
    c.mel_checked("rtStep -dt 0.02 -count 200;").unwrap();
    assert!((num(&mut c, "getAttr car.tz") + 20.5).abs() < 1e-6, "at the fence");
    in_the_field(&mut c);
    // In the lake it all but stops: W and A held from the grid turn the car into the water.
    restart(&mut c);
    c.mel_checked("rtStep -dt 0.02 -count 190; rtInput -key w -down; rtInput -key a -down;").unwrap();
    let mut wet = 0;
    for _ in 0..800 {
        c.mel_checked("rtStep -dt 0.02;").unwrap();
        wet = if num(&mut c, "getAttr inLake.out") > 0.5 { wet + 1 } else { 0 };
        if wet == 75 {
            break;
        }
    }
    assert_eq!(wet, 75, "the car never stayed a second and a half in the lake");
    let water = num(&mut c, "getAttr speed.out");
    assert!(water < 3.0, "the speed in the lake: {water}");
    c.mel_checked("rtInput -clear;").unwrap();
    // Left on the grid, the rival does its three laps and it is lost: its lamps lit, the dark flag up, nothing moves.
    restart(&mut c);
    c.mel_checked("rtStep -dt 0.02 -count 1250;").unwrap();
    assert_eq!(num(&mut c, "getAttr gameOver.out"), 1.0, "the rival at {}", num(&mut c, "getAttr rivalTurns.out"));
    assert_eq!(num(&mut c, "getAttr gameWon.out"), 0.0);
    for lamp in ["rivalLap1", "rivalLap2", "rivalLap3"] {
        assert!(shown(&mut c, lamp), "{lamp}");
    }
    on_the_grid(&mut c);
    c.mel_checked("rtStep -dt 0.02 -count 150;").unwrap();
    assert!(num(&mut c, "getAttr loseFlag.ty").abs() < 0.3);
    let r = num(&mut c, "getAttr rivalTurns.out");
    c.mel_checked("rtInput -key w -down; rtStep -dt 0.02 -count 50; rtInput -clear;").unwrap();
    on_the_grid(&mut c);
    assert_eq!(num(&mut c, "getAttr rivalTurns.out"), r, "over, the rival stops");
    // The wrong ways: R held down a while, steps of no time and far too long. The cars stay in the field and lane.
    c.mel_checked("rtInput -key r -down; rtStep -dt 0.02 -count 30; rtInput -key r -up;").unwrap();
    assert_eq!(num(&mut c, "getAttr gameOver.out"), 0.0);
    on_the_grid(&mut c);
    c.mel_checked("rtInput -key w -down; rtInput -key d -down;").unwrap();
    for dt in ["0", "0.5", "5", "1000"] {
        c.mel_checked(&format!("rtStep -dt {dt} -count 3;")).unwrap();
        in_the_field(&mut c);
    }
    c.mel_checked("rtInput -clear;").unwrap();
    // Stop puts the scene back as it was saved.
    c.mel_checked("rtStop;").unwrap();
    on_the_grid(&mut c);
    assert!(!shown(&mut c, "rivalLap1"));
    assert!(num(&mut c, "getAttr loseFlag.ty") < -4.0);
}

/// The hedge maze's ways, as the example's script holds them: a 1 where the way east of a cell is open (four a row),
/// and where the way south is open (five a row). Cell centres are at -8 + 4 * index; row 0 is the north.
const MAZE_EAST: [&str; 5] = ["1011", "1001", "0010", "0101", "1110"];
const MAZE_SOUTH: [&str; 4] = ["10110", "11101", "11101", "00011"];

fn open(rows: &[&str], row: usize, col: usize) -> bool {
    rows[row].as_bytes()[col] == b'1'
}

/// Where the gardener stands is on a path: on the line between the centres of two cells with a way between them, or
/// north of the gate's cell once the gate is open. Never in a hedge.
fn on_a_path(c: &mut Core) {
    let (x, z) = (num(c, "getAttr gardener.tx"), num(c, "getAttr gardener.tz"));
    let centre = |i: usize| -8.0 + 4.0 * i as f64;
    let near = 0.26;
    let mut fine = false;
    for row in 0..5 {
        for col in 0..5 {
            let (cx, cz) = (centre(col), centre(row));
            if (z - cz).abs() <= near {
                let west = if col > 0 && open(&MAZE_EAST, row, col - 1) { cx - 4.0 } else { cx };
                let east = if col < 4 && open(&MAZE_EAST, row, col) { cx + 4.0 } else { cx };
                fine |= x >= west - 1e-9 && x <= east + 1e-9;
            }
            if (x - cx).abs() <= near {
                let north = if row > 0 && open(&MAZE_SOUTH, row - 1, col) { cz - 4.0 } else if row == 0 && col == 0 && num(c, "getAttr allKeys.out") > 0.5 { -13.0 } else { cz };
                let south = if row < 4 && open(&MAZE_SOUTH, row, col) { cz + 4.0 } else { cz };
                fine |= z >= north - 1e-9 && z <= south + 1e-9;
            }
        }
    }
    assert!(fine, "the gardener is in a hedge at {x} {z}");
}

/// Walks the gardener to the centre of a cell in the same row or column, one key held. Panics if it stops short.
fn walk_to(c: &mut Core, row: usize, col: usize) {
    let (tx, tz) = (-8.0 + 4.0 * col as f64, -8.0 + 4.0 * row as f64);
    let (x, z) = (num(c, "getAttr gardener.tx"), num(c, "getAttr gardener.tz"));
    let (key, along_x, target) = if (tx - x).abs() > 0.3 { (if tx > x { "d" } else { "a" }, true, tx) } else { (if tz > z { "s" } else { "w" }, false, tz) };
    c.mel_checked(&format!("rtInput -key {key} -down;")).unwrap();
    for _ in 0..400 {
        let at = num(c, if along_x { "getAttr gardener.tx" } else { "getAttr gardener.tz" });
        if (target - at).abs() < 0.05 {
            break;
        }
        c.mel_checked("rtStep -dt 0.02;").unwrap();
        on_a_path(c);
    }
    c.mel_checked(&format!("rtInput -key {key} -up;")).unwrap();
    let at = num(c, if along_x { "getAttr gardener.tx" } else { "getAttr gardener.tz" });
    assert!((target - at).abs() < 0.1, "walking to cell {row} {col} stopped at {} {}", num(c, "getAttr gardener.tx"), num(c, "getAttr gardener.tz"));
}

fn walk(c: &mut Core, cells: &[(usize, usize)]) {
    for &(row, col) in cells {
        walk_to(c, row, col);
    }
}

/// Steps until the ghost crosses a point going the given way (1 south, -1 north).
fn wait_for_ghost(c: &mut Core, past: f64, way: f64) {
    let mut was = num(c, "getAttr ghost.tz");
    for _ in 0..1000 {
        c.mel_checked("rtStep -dt 0.02;").unwrap();
        let z = num(c, "getAttr ghost.tz");
        if (was - past) * way <= 0.0 && (z - past) * way > 0.0 {
            return;
        }
        was = z;
    }
    panic!("the ghost never came past {past}");
}

fn at_the_start(c: &mut Core) {
    let (x, z) = (num(c, "getAttr gardener.tx"), num(c, "getAttr gardener.tz"));
    assert!((x + 8.0).abs() < 1e-9 && (z - 8.0).abs() < 1e-9, "the gardener is not at the start: {x} {z}");
}

/// From the start to the corner by the ghost's path: east along the south row, up, round by the east side.
const TO_THE_GHOST: [(usize, usize); 7] = [(4, 3), (3, 3), (3, 4), (2, 4), (1, 4), (1, 3), (0, 3)];

#[test]
fn the_maze_holds_the_gardener_is_won_with_three_keys_and_lost_to_the_ghost_or_the_dark() {
    let _g = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let scene = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/mantis/real_time/out_of_the_hedge_maze.ma");
    let mut c = fresh();
    let before = c.log.len();
    c.mel_checked(&format!("file -f -o \"{}\";", scene.to_string_lossy().replace('\\', "/"))).unwrap();
    let warned: Vec<String> = c.log[before..].iter().map(|l| l.text.clone()).filter(|t| t.contains("Warning") || t.contains("Error")).collect();
    assert!(warned.is_empty(), "{warned:?}");
    for f in ["lawnImage", "pathsImage", "fence1Image", "gatePillar1Image", "gateDoorWImage", "gateBeamImage", "fountainYardImage", "trunk1Image", "benchSeatImage", "clearSkyImage"] {
        let p = c.mel_checked(&format!("getAttr {f}.fileTextureName")).unwrap();
        assert!(scene.parent().unwrap().parent().unwrap().join(p.as_str().unwrap()).is_file(), "{f}: {p}");
    }
    // It opens at the start: the keys in place, no key lamp lit, three lanterns, the flags out of sight.
    at_the_start(&mut c);
    for k in 1..=3 {
        assert!(shown(&mut c, &format!("key{k}")) && !shown(&mut c, &format!("keyLamp{k}")) && shown(&mut c, &format!("life{k}")));
    }
    assert!(num(&mut c, "getAttr winFlag.ty") < -4.0 && num(&mut c, "getAttr loseFlag.ty") < -4.0);
    let sun = num(&mut c, "getAttr sunShape.intensity");
    c.mel_checked("rtPlay;").unwrap();
    // The hedges hold: north and west of the start are hedges; W with D held is W alone, so nothing moves.
    for keys in ["w", "a", "w -down; rtInput -key d"] {
        c.mel_checked(&format!("rtInput -key {keys} -down; rtStep -dt 0.02 -count 30; rtInput -clear;")).unwrap();
        at_the_start(&mut c);
    }
    // Steps far too long (a step is a second at most) end at the end of the path, not through the hedge.
    c.mel_checked("rtInput -key d -down; rtStep -dt 1000 -count 5; rtInput -clear;").unwrap();
    assert_eq!((num(&mut c, "getAttr gardener.tx"), num(&mut c, "getAttr gardener.tz")), (4.0, 8.0));
    restart(&mut c);
    walk_to(&mut c, 4, 3);
    c.mel_checked("rtInput -key w -down; rtStep -dt 1000 -count 5; rtInput -clear;").unwrap();
    assert_eq!((num(&mut c, "getAttr gardener.tx"), num(&mut c, "getAttr gardener.tz")), (4.0, 4.0));
    on_a_path(&mut c);
    // Half way along a path, the other way is held to the path's middle line: S then D leaves x where it was.
    restart(&mut c);
    c.mel_checked("rtInput -key d -down; rtStep -dt 0.02 -count 25; rtInput -clear; rtInput -key s -down; rtStep -dt 0.02 -count 10; rtInput -clear;").unwrap();
    assert!((num(&mut c, "getAttr gardener.tz") - 8.0).abs() < 1e-9);
    on_a_path(&mut c);
    // The way out: the first key in the south-east dead end, past the ghost into the pocket for the second, the third
    // in the west, and up through the gate. The ghost is let by before going in and waited out in the pocket.
    restart(&mut c);
    walk(&mut c, &[(4, 3), (3, 3), (3, 4), (4, 4)]);
    assert!(!shown(&mut c, "key1") && shown(&mut c, "keyLamp1"), "the first key is taken");
    walk(&mut c, &[(3, 4), (2, 4), (1, 4), (1, 3), (0, 3)]);
    wait_for_ghost(&mut c, -4.0, 1.0);
    walk(&mut c, &[(0, 2), (2, 2), (2, 3)]);
    assert!(!shown(&mut c, "key2") && shown(&mut c, "keyLamp2"), "the second key is taken");
    assert_eq!(num(&mut c, "getAttr touches.out"), 0.0, "the ghost was let by");
    wait_for_ghost(&mut c, -6.0, -1.0);
    walk(&mut c, &[(2, 2), (3, 2), (3, 1), (1, 1), (1, 0)]);
    // The gate is shut with two keys.
    walk(&mut c, &[(0, 0)]);
    c.mel_checked("rtInput -key w -down; rtStep -dt 0.02 -count 40; rtInput -clear;").unwrap();
    assert!((num(&mut c, "getAttr gardener.tz") + 8.0).abs() < 1e-9, "through a shut gate");
    assert_eq!(num(&mut c, "getAttr gameWon.out"), 0.0);
    walk(&mut c, &[(3, 0)]);
    assert!(!shown(&mut c, "key3") && shown(&mut c, "keyLamp3"), "the third key is taken");
    assert_eq!(num(&mut c, "getAttr allKeys.out"), 1.0);
    walk(&mut c, &[(0, 0)]);
    c.mel_checked("rtStep -dt 0.02 -count 100;").unwrap();
    assert!(num(&mut c, "getAttr gateHingeW.ry") > 80.0 && num(&mut c, "getAttr gateHingeE.ry") < -80.0, "the gate swings open");
    c.mel_checked("rtInput -key w -down; rtStep -dt 0.02 -count 60; rtInput -clear;").unwrap();
    assert_eq!(num(&mut c, "getAttr gameWon.out"), 1.0, "out at {}", num(&mut c, "getAttr gardener.tz"));
    assert_eq!(num(&mut c, "getAttr gameOver.out"), 0.0);
    on_a_path(&mut c);
    let day = num(&mut c, "getAttr dayTime.out");
    assert!(day > 30.0 && day < 120.0, "out in {day} seconds");
    assert_eq!(num(&mut c, "getAttr touches.out"), 0.0);
    c.mel_checked("rtStep -dt 0.02 -count 150;").unwrap();
    assert!(num(&mut c, "getAttr winFlag.ty").abs() < 0.3 && num(&mut c, "getAttr loseFlag.ty") < -4.0);
    // Won, nothing moves and the day stands still.
    let z = num(&mut c, "getAttr gardener.tz");
    c.mel_checked("rtInput -key s -down; rtStep -dt 0.02 -count 50; rtInput -clear;").unwrap();
    assert_eq!(num(&mut c, "getAttr gardener.tz"), z, "won, nothing moves");
    assert_eq!(num(&mut c, "getAttr dayTime.out"), day);
    // R starts again: at the start, the keys back, the gate shut, the day new.
    restart(&mut c);
    at_the_start(&mut c);
    assert_eq!(num(&mut c, "getAttr gameWon.out"), 0.0);
    for k in 1..=3 {
        assert!(shown(&mut c, &format!("key{k}")) && !shown(&mut c, &format!("keyLamp{k}")));
    }
    assert!(num(&mut c, "getAttr dayTime.out") < 0.05);
    // The ghost: walked into, the gardener is back at the start and a lantern goes out. Three and it is lost.
    for touch in 1..=3 {
        walk(&mut c, &TO_THE_GHOST);
        wait_for_ghost(&mut c, -6.0, -1.0);
        c.mel_checked("rtInput -key a -down;").unwrap();
        for _ in 0..200 {
            c.mel_checked("rtStep -dt 0.02;").unwrap();
            if num(&mut c, "getAttr touches.out") >= touch as f64 {
                break;
            }
        }
        c.mel_checked("rtInput -clear; rtStep -dt 0.02;").unwrap();
        assert_eq!(num(&mut c, "getAttr touches.out"), touch as f64);
        at_the_start(&mut c);
        assert!(!shown(&mut c, &format!("life{}", 4 - touch)), "a lantern out at touch {touch}");
    }
    assert_eq!(num(&mut c, "getAttr gameOver.out"), 1.0);
    c.mel_checked("rtInput -key d -down; rtStep -dt 0.02 -count 50; rtInput -clear;").unwrap();
    at_the_start(&mut c);
    // Night: left at the start for two minutes, it is lost; the sun is down and the candle burnt.
    restart(&mut c);
    c.mel_checked("rtStep -dt 0.5 -count 239;").unwrap();
    assert_eq!(num(&mut c, "getAttr gameOver.out"), 0.0, "lost before dark");
    c.mel_checked("rtStep -dt 0.5 -count 3;").unwrap();
    assert_eq!(num(&mut c, "getAttr gameOver.out"), 1.0, "night falls");
    assert!(num(&mut c, "getAttr sunShape.intensity") < 0.2 && num(&mut c, "getAttr candle.sy") < 0.1);
    // The wrong ways: R held, steps of no time and far too long with every key down. The gardener stays on a path.
    c.mel_checked("rtInput -key r -down; rtStep -dt 0.02 -count 30; rtInput -key r -up;").unwrap();
    assert_eq!(num(&mut c, "getAttr gameOver.out"), 0.0);
    at_the_start(&mut c);
    for keys in ["d", "w", "a", "s"] {
        c.mel_checked(&format!("rtInput -key {keys} -down;")).unwrap();
        for dt in ["0", "0.5", "5", "1000"] {
            c.mel_checked(&format!("rtStep -dt {dt} -count 3;")).unwrap();
            on_a_path(&mut c);
        }
    }
    c.mel_checked("rtInput -clear;").unwrap();
    // Stop puts the scene back as it was saved.
    c.mel_checked("rtStop;").unwrap();
    at_the_start(&mut c);
    assert!(shown(&mut c, "key1") && !shown(&mut c, "keyLamp1") && shown(&mut c, "life3"));
    assert_eq!(num(&mut c, "getAttr sunShape.intensity"), sun);
    assert!(num(&mut c, "getAttr loseFlag.ty") < -4.0);
}
