//! The rigs in `examples/mantis/rig_and_animation/` move as their comments say. The robot: a foot that is down stays
//! where it was put, each IK ankle reaches its foot control, the knees bend forward to their pole vectors, the body
//! and its skinned legs go down the lane and the arms swing against the legs. The car: the wheels turn by the distance
//! over their radius, the front wheels steer and the body leans, the tyres stay on the road, the swerve clears the
//! crate, and all of it comes back the same from a saved file.

use aztek_host::Core;
use serde_json::Value;
use std::path::PathBuf;
use std::sync::Mutex;

static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

fn open_path(path: &str) -> Core {
    let mut c = Core::new();
    let before = c.log.len();
    c.mel_checked(&format!("file -f -o \"{path}\";")).unwrap_or_else(|e| panic!("{path}: {e}"));
    let said: Vec<String> = c.log[before..].iter().filter(|l| matches!(l.kind as i32, 2 | 4)).map(|l| l.text.clone()).collect();
    assert!(said.is_empty(), "{path}: {said:?}");
    c
}

fn open(name: &str) -> Core {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/mantis/rig_and_animation").join(name);
    open_path(&p.to_string_lossy().replace('\\', "/"))
}

fn at(c: &mut Core, frame: f64) {
    c.mel_checked(&format!("currentTime {frame};")).unwrap();
}

fn nums(c: &mut Core, cmd: &str) -> Vec<f64> {
    match c.mel_checked(cmd).unwrap_or_else(|e| panic!("{cmd}: {e}")) {
        Value::Array(a) => a.iter().map(|x| x.as_f64().unwrap_or(f64::NAN)).collect(),
        v => vec![v.as_f64().unwrap_or(f64::NAN)],
    }
}

fn num(c: &mut Core, cmd: &str) -> f64 {
    nums(c, cmd)[0]
}

fn world(c: &mut Core, node: &str) -> [f64; 3] {
    let v = nums(c, &format!("xform -q -ws -t {node};"));
    [v[0], v[1], v[2]]
}

fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

#[test]
fn the_robot_walks_with_its_feet_planted() {
    let _g = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = open("a_robot_that_walks.ma");
    // Each ankle is where its foot control puts it, half a unit up, all through the walk.
    for f in [1.0, 4.0, 7.0, 10.0, 13.0, 16.0, 19.0, 22.0, 25.0, 31.0, 40.0, 49.0, 55.0, 64.0, 72.0] {
        at(&mut c, f);
        for sd in ["l", "r"] {
            let ankle = world(&mut c, &format!("{sd}Ankle"));
            let ctl = world(&mut c, &format!("{sd}FootCtl"));
            let want = [ctl[0], ctl[1] + 0.5, ctl[2]];
            assert!(dist(ankle, want) < 0.05, "frame {f}: {sd}Ankle at {ankle:?}, its control wants {want:?}");
            // The knee bends forward, towards its pole vector, never back.
            let (hip, knee) = (world(&mut c, &format!("{sd}Hip")), world(&mut c, &format!("{sd}Knee")));
            assert!(knee[2] > (hip[2] + ankle[2]) / 2.0 + 0.05, "frame {f}: {sd}Knee at {knee:?} bends back (hip {hip:?}, ankle {ankle:?})");
        }
    }
    // The left foot is down from 1 to 13 and the right from 13 to 25: neither slides while down.
    for (sd, from, to) in [("l", 1.0, 13.0), ("r", 13.0, 25.0), ("l", 25.0, 37.0)] {
        at(&mut c, from);
        let first = world(&mut c, &format!("{sd}Ankle"));
        let mut f = from;
        while f <= to {
            at(&mut c, f);
            let now = world(&mut c, &format!("{sd}Ankle"));
            assert!(dist(now, first) < 0.02, "frame {f}: {sd}Ankle slid from {first:?} to {now:?} while down");
            f += 1.0;
        }
    }
    // A foot that swings leaves the ground.
    at(&mut c, 19.0);
    assert!(world(&mut c, "lAnkle")[1] > 0.9);
    // The body and the skinned legs go down the lane: three steps of 2.4.
    at(&mut c, 1.0);
    let (hips1, leg1) = (world(&mut c, "hips"), nums(&mut c, "exactWorldBoundingBox lLeg;"));
    at(&mut c, 73.0);
    let (hips73, leg73) = (world(&mut c, "hips"), nums(&mut c, "exactWorldBoundingBox lLeg;"));
    assert!((hips73[2] - hips1[2] - 7.2).abs() < 0.05, "hips from {hips1:?} to {hips73:?}");
    let centre = |b: &[f64]| (b[2] + b[5]) / 2.0;
    assert!(centre(&leg73) - centre(&leg1) > 6.0, "the skinned leg stayed behind: {leg1:?} then {leg73:?}");
    assert!(leg73[1] > -0.05, "the skinned leg went through the ground: {leg73:?}");
    // The arms swing against the legs: the left hand is behind the shoulder at one contact and ahead at the next.
    let mut reach = Vec::new();
    for f in [1.0, 13.0] {
        at(&mut c, f);
        reach.push(world(&mut c, "lWrist")[2] - world(&mut c, "lShoulder")[2]);
    }
    assert!(reach[0] * reach[1] < 0.0 && (reach[0] - reach[1]).abs() > 0.8, "the left arm does not swing: {reach:?}");
    // The pole vectors drive the knees, in the example and saved and opened again: a knee aim moved out to the side
    // takes its knee with it.
    let dir = std::env::temp_dir().join(format!("mantis_robot_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("robot.ma").to_string_lossy().replace('\\', "/");
    c.mel_checked(&format!("file -rename \"{path}\"; file -save -type \"mayaAscii\";")).unwrap();
    let again = open_path(&path);
    for (from, mut c) in [("the example", c), ("saved and opened", again)] {
        at(&mut c, 7.0);
        let before = world(&mut c, "lKnee");
        c.mel_checked("setAttr lKneeAim.tx 6;").unwrap();
        let after = world(&mut c, "lKnee");
        assert!(after[0] - before[0] > 0.3, "{from}: lKnee stayed at {before:?} with its pole moved out ({after:?})");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

fn car_checks(c: &mut Core, from: &str) {
    for f in [1.0, 20.0, 29.0, 35.0, 48.0, 62.0, 80.0, 96.0] {
        at(c, f);
        let tz = num(c, "getAttr carCtl.tz;");
        let steer = num(c, "getAttr carCtl.steer;");
        let spin = tz / 0.6 * 57.29578;
        for w in ["fl", "fr", "rl", "rr"] {
            let rx = num(c, &format!("getAttr {w}Spin.rx;"));
            assert!((rx - spin).abs() < 1e-3, "{from}, frame {f}: {w}Spin.rx is {rx}, the distance gives {spin}");
            // The tyres stay on the road: their lowest point, from the points themselves.
            let p = nums(c, &format!("xform -q -ws -t \"{w}Tyre.vtx[*]\";"));
            let low = p.iter().skip(1).step_by(3).cloned().fold(f64::MAX, f64::min);
            assert!(p.len() > 30 && low.abs() < 0.03, "{from}, frame {f}: {w}Tyre's lowest point is {low}");
        }
        for (w, want) in [("fl", steer), ("fr", steer), ("rl", 0.0), ("rr", 0.0)] {
            let ry = num(c, &format!("getAttr {w}Steer.ry;"));
            assert!((ry - want).abs() < 1e-6, "{from}, frame {f}: {w}Steer.ry is {ry}, wanted {want}");
        }
        let lean = num(c, "getAttr bodyLean.rz;");
        assert!((lean + steer * 0.15).abs() < 1e-6, "{from}, frame {f}: the body leans {lean} at steer {steer}");
    }
    // The front wheels turn: left at 29 and right at 35.
    at(c, 29.0);
    assert!(num(c, "getAttr flSteer.ry;") < -10.0);
    at(c, 35.0);
    assert!(num(c, "getAttr flSteer.ry;") > 10.0);
    // While the car passes the crate it is in the other half of the road.
    let crate_box = nums(c, "exactWorldBoundingBox crate;");
    let mut f = 1.0;
    while f <= 96.0 {
        at(c, f);
        let car = nums(c, "exactWorldBoundingBox chassis;");
        let apart = car[3] < crate_box[0] || crate_box[3] < car[0] || car[5] < crate_box[2] || crate_box[5] < car[2];
        assert!(apart, "{from}, frame {f}: the car {car:?} runs into the crate {crate_box:?}");
        f += 1.0;
    }
}

#[test]
fn the_car_turns_its_wheels_by_the_distance_and_steers() {
    let _g = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = open("a_car_that_drives.ma");
    car_checks(&mut c, "the example");
    // Saved and opened again, the expressions and keys drive it the same.
    let dir = std::env::temp_dir().join(format!("mantis_rigs_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("car.ma").to_string_lossy().replace('\\', "/");
    c.mel_checked(&format!("file -rename \"{path}\"; file -save -type \"mayaAscii\";")).unwrap();
    let mut again = open_path(&path);
    car_checks(&mut again, "saved and opened");
    let _ = std::fs::remove_dir_all(&dir);
}
