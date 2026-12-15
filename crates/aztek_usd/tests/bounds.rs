//! A proxy shape's bounds come from its stage: `boundingBoxMin` and `boundingBoxMax`, `exactWorldBoundingBox` and
//! `xform -boundingBox` take in what the stage draws, at the proxy's time, under its prim path and purposes.

use aztek_scene::session::Session;
use serde_json::{json, Value};

fn session() -> Session {
    let mut s = Session::new();
    aztek_scene::cameras::make_defaults(&mut s.graph);
    aztek_usd::install(&mut s);
    s
}

fn temp(name: &str) -> String {
    let dir = std::env::temp_dir().join(format!("aztek_usd_bounds_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name).to_string_lossy().into_owned()
}

/// A box from -1 to 1 moved to x = 10, a second from 0 to 2 at z = -5, a render-purpose triangle far away, a hidden one,
/// and a triangle that rises from y = 0 to y = 20 between time codes 1 and 11. Kept as a unit scene.
const LAYER: &str = include_str!("../../../tests/unit_scenes/usd/a_stage_and_its_box.usda");

fn nums(v: &Value) -> Vec<f64> {
    v.as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect()
}

fn close(got: &[f64], want: &[f64]) {
    assert_eq!(got.len(), want.len(), "{got:?} against {want:?}");
    for (g, w) in got.iter().zip(want) {
        assert!((g - w).abs() < 1e-4, "{got:?} against {want:?}");
    }
}

fn stage(s: &mut Session, file: &str) -> String {
    let shape = s.run("mayaUsd_createStageFromFile", json!({"args": [file]})).unwrap();
    shape.as_str().unwrap().to_string()
}

fn bbox(s: &mut Session, of: &str) -> Vec<f64> {
    nums(&s.run("exactWorldBoundingBox", json!({"args": [of]})).unwrap())
}

#[test]
fn a_stage_has_the_box_of_what_it_draws() {
    let mut s = session();
    let f = temp("box.usda");
    std::fs::write(&f, LAYER).unwrap();
    let shape = stage(&mut s, &f);
    let tr = s.run("listRelatives", json!({"args": [shape], "parent": true})).unwrap()[0].as_str().unwrap().to_string();
    s.run("currentTime", json!({"args": [1]})).unwrap();
    // x from the moved box at 9..11 down to the group's at 0; y up to 2; z from -5 to 1. Render purpose and hidden prims
    // are not drawn, so not counted.
    let want = [0.0, -1.0, -5.0, 11.0, 2.0, 1.0];
    close(&bbox(&mut s, &shape), &want);
    close(&bbox(&mut s, &tr), &want);
    close(&nums(&s.run("getAttr", json!({"args": [format!("{shape}.boundingBoxMin")]})).unwrap()), &want[..3]);
    close(&nums(&s.run("getAttr", json!({"args": [format!("{shape}.boundingBoxMax")]})).unwrap()), &want[3..]);
    close(&nums(&s.run("getAttr", json!({"args": [format!("{shape}.boundingBoxSize")]})).unwrap()), &[11.0, 3.0, 6.0]);
    close(&nums(&s.run("getAttr", json!({"args": [format!("{shape}.center")]})).unwrap()), &[5.5, 0.5, -2.0]);
    // Asked twice, the same.
    close(&bbox(&mut s, &shape), &want);

    // The proxy's transform moves and scales the box.
    s.run("setAttr", json!({"args": [format!("{tr}.translate"), 1, 2, 3], "type": "double3"})).unwrap();
    s.run("setAttr", json!({"args": [format!("{tr}.scale"), 2, 2, 2], "type": "double3"})).unwrap();
    close(&bbox(&mut s, &tr), &[1.0, 0.0, -7.0, 23.0, 6.0, 5.0]);
    // The shape's own box stays in its own space; the transform's is in its parent's.
    close(&nums(&s.run("getAttr", json!({"args": [format!("{shape}.boundingBoxMin")]})).unwrap()), &want[..3]);
    close(&nums(&s.run("getAttr", json!({"args": [format!("{tr}.boundingBoxMin")]})).unwrap()), &[1.0, 0.0, -7.0]);
    let xb = nums(&s.run("xform", json!({"args": [tr], "query": true, "boundingBox": true, "worldSpace": true})).unwrap());
    close(&xb, &[1.0, 0.0, -7.0, 23.0, 6.0, 5.0]);
}

#[test]
fn prim_path_exclusions_purposes_and_time_change_the_box() {
    let mut s = session();
    let f = temp("filters.usda");
    std::fs::write(&f, LAYER).unwrap();
    let shape = stage(&mut s, &f);
    s.run("currentTime", json!({"args": [1]})).unwrap();
    s.run("setAttr", json!({"args": [format!("{shape}.primPath"), "/World/group"], "type": "string"})).unwrap();
    close(&bbox(&mut s, &shape), &[0.0, 0.0, -5.0, 2.0, 2.0, -3.0]);
    s.run("setAttr", json!({"args": [format!("{shape}.primPath"), ""], "type": "string"})).unwrap();
    s.run("setAttr", json!({"args": [format!("{shape}.excludePrimPaths"), "/World/a, /World/group"], "type": "string"})).unwrap();
    // Only the lifting triangle is left: 0..1 at time 1.
    close(&bbox(&mut s, &shape), &[0.0, 0.0, 0.0, 1.0, 1.0, 0.0]);
    s.run("currentTime", json!({"args": [11]})).unwrap();
    close(&bbox(&mut s, &shape), &[0.0, 20.0, 0.0, 1.0, 21.0, 0.0]);
    s.run("currentTime", json!({"args": [6]})).unwrap();
    close(&bbox(&mut s, &shape), &[0.0, 10.0, 0.0, 1.0, 11.0, 0.0]);
    // Render purpose drawn: the far triangle joins.
    s.run("setAttr", json!({"args": [format!("{shape}.drawRenderPurpose"), true]})).unwrap();
    let b = bbox(&mut s, &shape);
    assert!((b[3] - 101.0).abs() < 1e-4, "{b:?}");
}

#[test]
fn stages_that_are_not_there_or_empty_have_no_box_and_do_not_stop_anything() {
    let mut s = session();
    // A file that is not there.
    let missing = temp("not_there.usda");
    let _ = std::fs::remove_file(&missing);
    let r = s.run("mayaUsd_createStageFromFile", json!({"args": [missing.clone()]}));
    let shape = match r {
        Ok(v) => v.as_str().unwrap().to_string(),
        Err(_) => {
            let n = s.run("createNode", json!({"args": ["mayaUsdProxyShape"]})).unwrap().as_str().unwrap().to_string();
            s.run("setAttr", json!({"args": [format!("{n}.filePath"), missing], "type": "string"})).unwrap();
            n
        }
    };
    close(&bbox(&mut s, &shape), &[0.0; 6]);
    close(&nums(&s.run("getAttr", json!({"args": [format!("{shape}.boundingBoxMax")]})).unwrap()), &[0.0; 3]);
    // A file that is not USD.
    let junk = temp("junk.usda");
    std::fs::write(&junk, "this is not a layer {{{").unwrap();
    s.run("setAttr", json!({"args": [format!("{shape}.filePath"), junk], "type": "string"})).unwrap();
    close(&bbox(&mut s, &shape), &[0.0; 6]);
    // An empty file, and a new anonymous stage with nothing in it.
    let empty = temp("empty.usda");
    std::fs::write(&empty, "#usda 1.0\n").unwrap();
    s.run("setAttr", json!({"args": [format!("{shape}.filePath"), empty], "type": "string"})).unwrap();
    close(&bbox(&mut s, &shape), &[0.0; 6]);
    let anon = s.run("mayaUsd_createStageWithNewLayer", json!({})).unwrap().as_str().unwrap().to_string();
    close(&bbox(&mut s, &anon), &[0.0; 6]);
    // The same node pointed at a real file then has its box; a file changed on the node starts over.
    let good = temp("good.usda");
    std::fs::write(&good, LAYER).unwrap();
    s.run("currentTime", json!({"args": [1]})).unwrap();
    s.run("setAttr", json!({"args": [format!("{shape}.filePath"), good], "type": "string"})).unwrap();
    close(&bbox(&mut s, &shape), &[0.0, -1.0, -5.0, 11.0, 2.0, 1.0]);
    // With other objects: a stage that draws nothing adds nothing to their box.
    s.run("polyCube", json!({"name": "c"})).unwrap();
    close(&nums(&s.run("exactWorldBoundingBox", json!({"args": ["c", anon]})).unwrap()), &[-0.5, -0.5, -0.5, 0.5, 0.5, 0.5]);
    // A hidden stage is left out with -ignoreInvisible.
    s.run("setAttr", json!({"args": [format!("{shape}.visibility"), false]})).unwrap();
    close(&nums(&s.run("exactWorldBoundingBox", json!({"args": ["c", shape.clone()], "ignoreInvisible": true})).unwrap()), &[-0.5, -0.5, -0.5, 0.5, 0.5, 0.5]);
    close(&nums(&s.run("exactWorldBoundingBox", json!({"args": ["c", shape]})).unwrap()), &[-0.5, -1.0, -5.0, 11.0, 2.0, 1.0]);
    // A new scene forgets the stages; asking again after it does not find old ones.
    s.run("file", json!({"new": true, "force": true})).unwrap();
    assert!(s.run("exactWorldBoundingBox", json!({"args": ["boxShape1"]})).is_err());
}
