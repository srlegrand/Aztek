//! Light filters: the blocker and decay nodes on a light's aiFilters, as Harold renders them and as files keep them.

use std::sync::Arc;

use aztek_scene::harold::{self, Request, Translator};
use aztek_scene::Session;
use serde_json::{json, Value};

fn run(s: &mut Session, name: &str, call: Value) -> Value {
    s.run(name, call).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn set(s: &mut Session, plug: &str, v: Value) {
    run(s, "setAttr", json!({ "args": [plug, v] }));
}

fn connect(s: &mut Session, from: &str, to: &str) {
    run(s, "connectAttr", json!({"args": [from, to], "nextAvailable": true}));
}

/// A wide plane lit from 2 over its middle by a point light with no decay, seen from above through a narrow view.
fn scene() -> Session {
    let mut s = Session::new();
    aztek_scene::cameras::make_defaults(&mut s.graph);
    run(&mut s, "polyPlane", json!({"width": 40, "height": 40}));
    run(&mut s, "pointLight", json!({"position": [0.0, 2.0, 0.0], "name": "key"}));
    set(&mut s, "defaultResolution.width", json!(32));
    set(&mut s, "defaultResolution.height", json!(32));
    set(&mut s, "defaultHaroldRenderOptions.AASamples", json!(1));
    set(&mut s, "defaultHaroldRenderOptions.GIDiffuseDepth", json!(0));
    set(&mut s, "topShape.orthographicWidth", json!(0.2));
    s
}

fn centre(s: &mut Session) -> (f32, Vec<String>) {
    let mut tr = Translator::default();
    let (scene, _) = harold::translate(s, &mut tr, &Request { camera: Some("top".into()), ..Default::default() }).unwrap();
    let w = scene.warnings.clone();
    let (film, _) = aztek_render::render::render(Arc::new(scene), 2);
    let px = film.pixels(0);
    let (w_, h) = (film.width as usize, film.height as usize);
    let mut sum = 0.0;
    for y in h / 2 - 2..h / 2 + 2 {
        for x in w_ / 2 - 2..w_ / 2 + 2 {
            sum += px[y * w_ + x].x;
        }
    }
    (sum / 16.0, w)
}

fn blocker(s: &mut Session) -> String {
    let shape = run(s, "createNode", json!({"args": ["aiLightBlocker"]})).as_str().unwrap().to_string();
    let tr = run(s, "listRelatives", json!({"args": [shape.clone()], "parent": true}))[0].as_str().unwrap().to_string();
    run(s, "move", json!({"args": [0.0, 1.0, 0.0, tr.clone()], "absolute": true}));
    set(s, &format!("{shape}.density"), json!(1.0));
    shape
}

#[test]
fn a_blocker_on_the_light_stops_it() {
    let mut s = scene();
    let (open, _) = centre(&mut s);
    assert!(open > 0.01, "{open}");
    let b = blocker(&mut s);
    // Not on the light yet: no change.
    let (still, _) = centre(&mut s);
    assert!((still - open).abs() < 1e-4 * open.max(1.0), "{still} {open}");
    connect(&mut s, &format!("{b}.message"), "keyShape.aiFilters");
    let (dark, w) = centre(&mut s);
    assert!(dark < 1e-5, "{dark} {w:?}");
    // Half density: half the light.
    set(&mut s, &format!("{b}.density"), json!(0.5));
    let (half, _) = centre(&mut s);
    assert!((half / open - 0.5).abs() < 0.02, "{half} {open}");
    // A blocker's colour tints what it lets by.
    set(&mut s, &format!("{b}.density"), json!(1.0));
    run(&mut s, "setAttr", json!({"args": [format!("{b}.shader"), 0.25, 0.25, 0.25], "type": "double3"}));
    let (tinted, _) = centre(&mut s);
    assert!((tinted / open - 0.25).abs() < 0.02, "{tinted} {open}");
    // Moved out of the way: open again.
    let tr = run(&mut s, "listRelatives", json!({"args": [b.clone()], "parent": true}))[0].as_str().unwrap().to_string();
    run(&mut s, "move", json!({"args": [10.0, 1.0, 0.0, tr], "absolute": true}));
    let (again, _) = centre(&mut s);
    assert!((again - open).abs() < 1e-3 * open.max(1.0), "{again} {open}");
}

#[test]
fn every_blocker_shape_blocks() {
    for kind in 0..4 {
        let mut s = scene();
        let b = blocker(&mut s);
        set(&mut s, &format!("{b}.geometryType"), json!(kind));
        if kind == 2 {
            // The plane is in X and Y: turned flat over the plane.
            let tr = run(&mut s, "listRelatives", json!({"args": [b.clone()], "parent": true}))[0].as_str().unwrap().to_string();
            run(&mut s, "rotate", json!({"args": [90.0, 0.0, 0.0, tr], "absolute": true}));
        }
        connect(&mut s, &format!("{b}.message"), "keyShape.aiFilters");
        let (dark, _) = centre(&mut s);
        assert!(dark < 1e-5, "kind {kind}: {dark}");
    }
}

#[test]
fn a_decay_filter_fades_the_light_by_distance() {
    let mut s = scene();
    let (open, _) = centre(&mut s);
    let d = run(&mut s, "createNode", json!({"args": ["aiLightDecay"]})).as_str().unwrap().to_string();
    connect(&mut s, &format!("{d}.message"), "keyShape.aiFilters");
    // Nothing asked for: nothing changes.
    let (same, _) = centre(&mut s);
    assert!((same - open).abs() < 1e-4 * open.max(1.0));
    // The plane is 2 from the light: past the far end, dark.
    set(&mut s, &format!("{d}.useFarAtten"), json!(true));
    set(&mut s, &format!("{d}.farStart"), json!(1.0));
    set(&mut s, &format!("{d}.farEnd"), json!(1.5));
    let (dark, _) = centre(&mut s);
    assert!(dark < 1e-5, "{dark}");
    // Fading in from 3: dark too; from 0.5 to 1: lit.
    set(&mut s, &format!("{d}.useFarAtten"), json!(false));
    set(&mut s, &format!("{d}.useNearAtten"), json!(true));
    set(&mut s, &format!("{d}.nearStart"), json!(3.0));
    set(&mut s, &format!("{d}.nearEnd"), json!(4.0));
    assert!(centre(&mut s).0 < 1e-5);
    set(&mut s, &format!("{d}.nearStart"), json!(0.5));
    set(&mut s, &format!("{d}.nearEnd"), json!(1.0));
    assert!((centre(&mut s).0 - open).abs() < 1e-3 * open.max(1.0));
}

/// Something that is not a filter on aiFilters is said once and passed over; a blocker scaled to nothing too.
#[test]
fn what_is_not_a_filter_is_said_and_passed_over() {
    let mut s = scene();
    let (open, _) = centre(&mut s);
    run(&mut s, "createNode", json!({"args": ["checker"], "name": "notAFilter"}));
    connect(&mut s, "notAFilter.message", "keyShape.aiFilters");
    let (lit, w) = centre(&mut s);
    assert!((lit - open).abs() < 1e-3 * open.max(1.0));
    assert!(w.iter().any(|l| l.contains("checker") && l.contains("not honoured")), "{w:?}");
    let b = blocker(&mut s);
    let tr = run(&mut s, "listRelatives", json!({"args": [b.clone()], "parent": true}))[0].as_str().unwrap().to_string();
    run(&mut s, "scale", json!({"args": [0.0, 0.0, 0.0, tr], "absolute": true}));
    connect(&mut s, &format!("{b}.message"), "keyShape.aiFilters");
    let (lit, w) = centre(&mut s);
    assert!(lit > 0.0);
    assert!(w.iter().any(|l| l.contains("scaled to nothing")), "{w:?}");
}

/// The filters and their connections survive a save and a load, in .ma and in Aztek's own formats; undo takes a
/// connection off again.
#[test]
fn filters_round_trip_through_files_and_undo() {
    let dir = std::env::temp_dir().join(format!("aztek_light_filters_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for ext in ["ma", "aza", "azb"] {
        let mut s = scene();
        let b = blocker(&mut s);
        set(&mut s, &format!("{b}.geometryType"), json!(1));
        let d = run(&mut s, "createNode", json!({"args": ["aiLightDecay"]})).as_str().unwrap().to_string();
        set(&mut s, &format!("{d}.useFarAtten"), json!(true));
        set(&mut s, &format!("{d}.farEnd"), json!(7.5));
        connect(&mut s, &format!("{b}.message"), "keyShape.aiFilters");
        connect(&mut s, &format!("{d}.message"), "keyShape.aiFilters");
        let path = dir.join(format!("filters.{ext}"));
        run(&mut s, "file", json!({"rename": path.to_str().unwrap()}));
        run(&mut s, "file", json!({"save": true, "force": true}));
        let mut t = Session::new();
        run(&mut t, "file", json!({"args": [path.to_str().unwrap()], "open": true, "force": true}));
        let src = run(&mut t, "listConnections", json!({"args": ["keyShape.aiFilters"], "source": true}));
        let names: Vec<&str> = src.as_array().unwrap().iter().filter_map(Value::as_str).collect();
        assert_eq!(names.len(), 2, "{ext}: {names:?}");
        assert_eq!(run(&mut t, "getAttr", json!({"args": [format!("{b}.geometryType")]})), json!(1), "{ext}");
        assert_eq!(run(&mut t, "getAttr", json!({"args": [format!("{d}.farEnd")]})), json!(7.5), "{ext}");
        assert_eq!(run(&mut t, "objectType", json!({"args": [b.clone()]})), json!("aiLightBlocker"), "{ext}");
    }
    let _ = std::fs::remove_dir_all(&dir);
    let mut s = scene();
    let d = run(&mut s, "createNode", json!({"args": ["aiLightDecay"]})).as_str().unwrap().to_string();
    connect(&mut s, &format!("{d}.message"), "keyShape.aiFilters");
    assert!(s.undo());
    let src = run(&mut s, "listConnections", json!({"args": ["keyShape.aiFilters"], "source": true}));
    assert!(src.as_array().is_none_or(|a| a.is_empty()), "{src}");
}
