//! Motion capture clean-up: the zero pose and the ragdoll collision pass.

use aztek_host::Core;
use aztek_scene::mocap::{closest_on_segments, ease, Ragdoll, Skeleton};
use glam::DVec3;

fn num(v: &serde_json::Value) -> f64 {
    v.as_f64().unwrap_or_else(|| v.as_array().and_then(|a| a.first()).and_then(|x| x.as_f64()).unwrap_or(f64::NAN))
}

fn world_pos(c: &mut Core, node: &str) -> DVec3 {
    let v = c.mel_checked(&format!("xform -q -ws -t {node}")).unwrap();
    let a = v.as_array().unwrap();
    DVec3::new(a[0].as_f64().unwrap(), a[1].as_f64().unwrap(), a[2].as_f64().unwrap())
}

/// Two arms hanging from one shoulder bar: `l` swings across into `r` half way through the take (frame 15 of 29).
fn two_arms(c: &mut Core) {
    c.mel_checked(
        "select -cl; joint -n root -p 0 10 0; joint -n lShoulder -p -2 10 0; joint -n lElbow -p -2 6 0; joint -n lHand -p -2 2 0; \
         select -r root; joint -n rShoulder -p 2 10 0; joint -n rElbow -p 2 6 0; joint -n rHand -p 2 2 0; \
         playbackOptions -min 1 -max 29; \
         setKeyframe -t 1 -v 0 lShoulder.rz; setKeyframe -t 15 -v 60 lShoulder.rz; setKeyframe -t 29 -v 0 lShoulder.rz; \
         setKeyframe -t 1 -v 0 rShoulder.rz; setKeyframe -t 29 -v 0 rShoulder.rz;",
    )
    .unwrap();
}

#[test]
fn segments_find_their_closest_points() {
    let (s, t) = closest_on_segments(DVec3::new(0.0, 0.0, 0.0), DVec3::new(2.0, 0.0, 0.0), DVec3::new(1.0, 1.0, -1.0), DVec3::new(1.0, 1.0, 1.0));
    assert!((s - 0.5).abs() < 1e-9 && (t - 0.5).abs() < 1e-9, "{s} {t}");
    // Parallel, side by side: any pair across is closest; the answer stays on the segments.
    let (s, t) = closest_on_segments(DVec3::ZERO, DVec3::X, DVec3::Y, DVec3::X + DVec3::Y);
    assert!((0.0..=1.0).contains(&s) && (0.0..=1.0).contains(&t));
}

#[test]
fn easing_spreads_a_correction_and_keeps_the_corrected_frame() {
    let mut d = vec![vec![DVec3::ZERO]; 9];
    d[4][0] = DVec3::X;
    ease(&mut d, 3);
    assert_eq!(d[4][0], DVec3::X);
    assert!(d[3][0].x > d[2][0].x && d[2][0].x > d[1][0].x && d[1][0].x > 0.0, "{d:?}");
    assert!((d[3][0].x - d[5][0].x).abs() < 1e-12);
    assert_eq!(d[0][0], DVec3::ZERO);
}

#[test]
fn the_ragdoll_pushes_crossing_bones_apart_and_keeps_their_lengths() {
    let mut c = Core::new();
    two_arms(&mut c);
    let root = c.s.graph.find("root").unwrap().unwrap();
    let sk = Skeleton::under(&c.s.graph, root);
    assert_eq!(sk.joints.len(), 7);
    let rest: Vec<DVec3> = ["root", "lShoulder", "lElbow", "lHand", "rShoulder", "rElbow", "rHand"].iter().map(|n| world_pos(&mut c, n)).collect();
    let order: Vec<String> = sk.joints.iter().map(|&j| c.s.graph.path(j)).collect();
    // The solver's joints come parents first; the list above is by chain. Put the rest pose in the solver's order.
    let names = ["root", "lShoulder", "lElbow", "lHand", "rShoulder", "rElbow", "rHand"];
    let rest: Vec<DVec3> = order.iter().map(|o| rest[names.iter().position(|n| n == o).unwrap()]).collect();
    let doll = Ragdoll::build(&sk, &rest, 0.5, None, 40);
    assert!(doll.deepest(&rest) <= 0.0, "nothing touches at rest");
    // The left forearm laid across the right one.
    let mut crossed = rest.clone();
    let at = |n: &str| order.iter().position(|o| o == n).unwrap();
    crossed[at("lElbow")] = DVec3::new(0.0, 6.5, 0.0);
    crossed[at("lHand")] = DVec3::new(3.9, 5.6, 0.0);
    assert!(doll.deepest(&crossed) > 0.5);
    let solved = doll.solve(&crossed);
    assert!(doll.deepest(&solved) < 0.12, "left {}", doll.deepest(&solved));
    for b in &doll.bones {
        let len = (solved[b.b] - solved[b.a]).length();
        assert!((len - b.length).abs() < 0.02 * b.length, "bone {} to {}: {len} for {}", order[b.a], order[b.b], b.length);
    }
    assert_eq!(solved[0], crossed[0], "the root stays");
}

#[test]
fn the_collision_pass_fixes_the_frames_that_cross_and_leaves_the_rest() {
    let mut c = Core::new();
    two_arms(&mut c);
    // Before: at frame 15 the left hand has swung through the right arm.
    c.mel_checked("currentTime 15;").unwrap();
    let before = world_pos(&mut c, "lHand");
    assert!(before.x > 1.0, "{before:?}");
    let r = c.mel_checked("mocapCollide -radius 0.5 root").unwrap();
    let got = r.as_array().unwrap();
    assert!(got[0].as_i64().unwrap() >= 1, "{r:?}");
    assert_eq!(got[1].as_i64().unwrap(), 0, "{r:?}");
    // The first frame was clear and reads as it did.
    c.mel_checked("currentTime 1;").unwrap();
    assert!((world_pos(&mut c, "lHand") - DVec3::new(-2.0, 2.0, 0.0)).length() < 1e-3);
    assert!(num(&c.mel_checked("getAttr lShoulder.rz").unwrap()).abs() < 1e-3);
    // At frame 15 the bones are their length and no longer cross.
    c.mel_checked("currentTime 15;").unwrap();
    let (e, h, re, rh) = (world_pos(&mut c, "lElbow"), world_pos(&mut c, "lHand"), world_pos(&mut c, "rElbow"), world_pos(&mut c, "rHand"));
    assert!(((h - e).length() - 4.0).abs() < 0.05, "forearm {}", (h - e).length());
    let (s, t) = closest_on_segments(e, h, re, rh);
    let gap = ((e + (h - e) * s) - (re + (rh - re) * t)).length();
    assert!(gap > 0.8, "gap {gap}");
    // One undo takes the whole pass back.
    c.mel_checked("undo;").unwrap();
    assert!((world_pos(&mut c, "lHand") - before).length() < 1e-3);
}

#[test]
fn the_zero_pose_zeroes_rotations_and_centres_the_root() {
    let mut c = Core::new();
    two_arms(&mut c);
    c.mel_checked("currentTime 15; move -r 3 0 4 root; mocapTPose -hipHeight 12 root;").unwrap();
    assert!(num(&c.mel_checked("getAttr lShoulder.rz").unwrap()).abs() < 1e-9);
    assert!((world_pos(&mut c, "root") - DVec3::new(0.0, 12.0, 0.0)).length() < 1e-6);
    assert!(c.mel_checked("mocapTPose pCube1").is_err());
}

/// Found by the compatibility cases (tools/compat).
#[test]
fn what_the_compatibility_cases_found_stays_fixed() {
    let mut c = Core::new();
    c.mel_checked("polyCube -n box; setKeyframe -t 1 -v 0 box.tx; setKeyframe -t 11 -v 10 box.tx; setKeyframe -t 5 -v 2.5 box_translateX;").unwrap();
    assert_eq!(c.mel_checked("keyframe -q -kc box.tx").unwrap().as_i64(), Some(3));
    assert!((num(&c.mel_checked("getAttr -t 5 box.tx").unwrap()) - 2.5).abs() < 1e-9);
    assert_eq!(format!("{:?}", c.mel_checked("about -q -batch").unwrap()), format!("{:?}", c.mel_checked("about -batch").unwrap()));
    // A plug answers nodeType for its node, and undo with nothing left is a warning, not an error.
    assert_eq!(c.mel_checked("nodeType box_translateX.output").unwrap().as_str(), Some("animCurveTL"));
    c.mel_checked("file -f -new; undo;").unwrap();
}
