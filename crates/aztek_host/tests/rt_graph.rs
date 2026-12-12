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
