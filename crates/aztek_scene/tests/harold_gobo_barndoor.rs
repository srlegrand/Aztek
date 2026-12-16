//! The gobo and the barn doors: a slide and four flaps on a spot light's aiFilters, as Harold renders them and as files
//! keep them.

use std::sync::Arc;

use aztek_scene::harold::{self, Request, Translator};
use aztek_scene::Session;
use glam::Vec3;
use serde_json::{json, Value};

fn run(s: &mut Session, name: &str, call: Value) -> Value {
    s.run(name, call).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn set(s: &mut Session, plug: &str, v: Value) {
    run(s, "setAttr", json!({ "args": [plug, v] }));
}

fn set3(s: &mut Session, plug: &str, v: [f64; 3]) {
    run(s, "setAttr", json!({"args": [plug, v[0], v[1], v[2]], "type": "double3"}));
}

fn connect(s: &mut Session, from: &str, to: &str) {
    run(s, "connectAttr", json!({"args": [from, to], "nextAvailable": true}));
}

/// A wide plane under a spot light 2 above it pointing down, its cone 60 degrees across, seen from above through a view
/// 2 across: the view is inside the cone but for its corners. Seen from above, the slide's S runs right and T up.
fn scene() -> Session {
    let mut s = Session::new();
    aztek_scene::cameras::make_defaults(&mut s.graph);
    run(&mut s, "polyPlane", json!({"width": 40, "height": 40}));
    run(&mut s, "spotLight", json!({"name": "spot", "coneAngle": 60.0}));
    run(&mut s, "move", json!({"args": [0.0, 2.0, 0.0, "spot"], "absolute": true}));
    run(&mut s, "rotate", json!({"args": [-90.0, 0.0, 0.0, "spot"], "absolute": true}));
    set(&mut s, "defaultResolution.width", json!(32));
    set(&mut s, "defaultResolution.height", json!(32));
    set(&mut s, "defaultHaroldRenderOptions.AASamples", json!(1));
    set(&mut s, "defaultHaroldRenderOptions.GIDiffuseDepth", json!(0));
    set(&mut s, "topShape.orthographicWidth", json!(2.0));
    s
}

/// The picture from above and the translation's warnings.
fn picture(s: &mut Session) -> (Vec<Vec3>, usize, Vec<String>) {
    let mut tr = Translator::default();
    let (scene, _) = harold::translate(s, &mut tr, &Request { camera: Some("top".into()), ..Default::default() }).unwrap();
    let w = scene.warnings.clone();
    let (film, _) = aztek_render::render::render(Arc::new(scene), 2);
    let px = film.pixels(0);
    let side = film.width as usize;
    (px.iter().map(|p| p.truncate()).collect(), side, w)
}

/// The mean of a 4 by 4 patch around (x, y), x right and y down from the top left, as parts of the picture.
fn patch(px: &[Vec3], side: usize, x: f32, y: f32) -> Vec3 {
    let (cx, cy) = ((x * side as f32) as usize, (y * side as f32) as usize);
    let mut sum = Vec3::ZERO;
    for j in cy - 2..cy + 2 {
        for i in cx - 2..cx + 2 {
            sum += px[j * side + i];
        }
    }
    sum / 16.0
}

fn gobo(s: &mut Session) -> String {
    let g = run(s, "createNode", json!({"args": ["aiGobo"]})).as_str().unwrap().to_string();
    connect(s, &format!("{g}.message"), "spotShape.aiFilters");
    g
}

#[test]
fn a_gobo_of_one_colour_tints_the_spot() {
    let mut s = scene();
    let (open, side, _) = picture(&mut s);
    let o = patch(&open, side, 0.5, 0.5);
    assert!(o.x > 0.01, "{o}");
    let g = gobo(&mut s);
    // White when made: no change.
    let (same, _, _) = picture(&mut s);
    assert!((patch(&same, side, 0.5, 0.5) - o).length() < 1e-3 * o.x.max(1.0));
    set3(&mut s, &format!("{g}.slidemap"), [1.0, 0.5, 0.0]);
    let (tinted, _, w) = picture(&mut s);
    let t = patch(&tinted, side, 0.5, 0.5);
    assert!((t.x / o.x - 1.0).abs() < 0.01 && (t.y / o.y - 0.5).abs() < 0.01 && t.z < 1e-5, "{t} {o} {w:?}");
    // Density 1: the slide is gone.
    set(&mut s, &format!("{g}.density"), json!(1.0));
    let (clear, _, _) = picture(&mut s);
    assert!((patch(&clear, side, 0.5, 0.5) - o).length() < 1e-3 * o.x.max(1.0));
}

/// A checker scaled so that it is one colour on the left half of the slide and another on the right.
fn halves(s: &mut Session, g: &str) {
    let c = run(s, "shadingNode", json!({"args": ["checker"], "asTexture": true})).as_str().unwrap().to_string();
    let p = run(s, "shadingNode", json!({"args": ["place2dTexture"], "asUtility": true})).as_str().unwrap().to_string();
    connect(s, &format!("{p}.outUV"), &format!("{c}.uvCoord"));
    run(s, "setAttr", json!({"args": [format!("{p}.repeatUV"), 0.5, 0.125], "type": "double2"}));
    set3(s, &format!("{c}.color1"), [1.0, 0.0, 0.0]);
    set3(s, &format!("{c}.color2"), [0.0, 0.0, 1.0]);
    run(s, "connectAttr", json!({"args": [format!("{c}.outColor"), format!("{g}.slidemap")]}));
}

#[test]
fn a_textured_gobo_projects_its_picture_and_turns() {
    let mut s = scene();
    let g = gobo(&mut s);
    halves(&mut s, &g);
    let (px, side, w) = picture(&mut s);
    let (left, right) = (patch(&px, side, 0.25, 0.5), patch(&px, side, 0.75, 0.5));
    assert!(left.x > 0.01 && left.z < left.x * 0.01, "left {left} {w:?}");
    assert!(right.z > 0.01 && right.x < right.z * 0.01, "right {right}");
    // Turned half a turn: the halves swap.
    set(&mut s, &format!("{g}.rotate"), json!(180.0));
    let (px, _, _) = picture(&mut s);
    let (l, r) = (patch(&px, side, 0.25, 0.5), patch(&px, side, 0.75, 0.5));
    assert!(l.z > 0.01 && r.x > 0.01, "turned: {l} {r}");
    // Moved by half: swapped back.
    set(&mut s, &format!("{g}.offsetX"), json!(0.5));
    let (px, _, _) = picture(&mut s);
    assert!(patch(&px, side, 0.25, 0.5).x > 0.01 && patch(&px, side, 0.25, 0.5).z < 1e-4);
}

#[test]
fn barn_doors_cut_the_spot_from_a_side() {
    let mut s = scene();
    let (open, side, _) = picture(&mut s);
    let d = run(&mut s, "createNode", json!({"args": ["aiBarndoor"]})).as_str().unwrap().to_string();
    connect(&mut s, &format!("{d}.message"), "spotShape.aiFilters");
    // Open when made.
    let (same, _, _) = picture(&mut s);
    for (x, y) in [(0.5, 0.5), (0.2, 0.2), (0.8, 0.8)] {
        assert!((patch(&same, side, x, y) - patch(&open, side, x, y)).length() < 1e-4, "{x} {y}");
    }
    // The top flap down to the middle: the top of the picture dark, the bottom lit.
    set(&mut s, &format!("{d}.barndoorTopLeft"), json!(0.5));
    set(&mut s, &format!("{d}.barndoorTopRight"), json!(0.5));
    let (px, _, w) = picture(&mut s);
    assert!(patch(&px, side, 0.5, 0.25).x < 1e-5, "{w:?}");
    assert!((patch(&px, side, 0.5, 0.75) - patch(&open, side, 0.5, 0.75)).length() < 1e-4);
    // The right flap in to the middle too: the bottom right dark, the bottom left lit.
    set(&mut s, &format!("{d}.barndoorRightTop"), json!(0.5));
    set(&mut s, &format!("{d}.barndoorRightBottom"), json!(0.5));
    let (px, _, _) = picture(&mut s);
    assert!(patch(&px, side, 0.75, 0.75).x < 1e-5);
    assert!(patch(&px, side, 0.25, 0.75).x > 0.01);
}

/// On a light that is not a spot, a gobo and barn doors are said and passed over; nothing breaks on a slide whose image
/// is missing or on values out of range.
#[test]
fn the_wrong_light_and_bad_values() {
    let mut s = Session::new();
    aztek_scene::cameras::make_defaults(&mut s.graph);
    run(&mut s, "polyPlane", json!({"width": 40, "height": 40}));
    run(&mut s, "pointLight", json!({"position": [0.0, 2.0, 0.0], "name": "key"}));
    set(&mut s, "defaultResolution.width", json!(32));
    set(&mut s, "defaultResolution.height", json!(32));
    set(&mut s, "defaultHaroldRenderOptions.AASamples", json!(1));
    set(&mut s, "topShape.orthographicWidth", json!(2.0));
    let (open, side, _) = picture(&mut s);
    let g = run(&mut s, "createNode", json!({"args": ["aiGobo"]})).as_str().unwrap().to_string();
    set3(&mut s, &format!("{g}.slidemap"), [0.0, 0.0, 0.0]);
    connect(&mut s, &format!("{g}.message"), "keyShape.aiFilters");
    let d = run(&mut s, "createNode", json!({"args": ["aiBarndoor"]})).as_str().unwrap().to_string();
    set(&mut s, &format!("{d}.barndoorTopLeft"), json!(1.0));
    connect(&mut s, &format!("{d}.message"), "keyShape.aiFilters");
    let (lit, _, w) = picture(&mut s);
    assert!((patch(&lit, side, 0.5, 0.5) - patch(&open, side, 0.5, 0.5)).length() < 1e-4);
    assert!(w.iter().any(|l| l.contains("a gobo") && l.contains("only on a spot light")), "{w:?}");
    assert!(w.iter().any(|l| l.contains("barn doors") && l.contains("only on a spot light")), "{w:?}");

    let mut s = scene();
    let g = gobo(&mut s);
    let f = run(&mut s, "shadingNode", json!({"args": ["file"], "asTexture": true})).as_str().unwrap().to_string();
    set(&mut s, &format!("{f}.fileTextureName"), json!("/no/such/slide.png"));
    run(&mut s, "connectAttr", json!({"args": [format!("{f}.outColor"), format!("{g}.slidemap")]}));
    for (a, v) in [("rotate", 1e30), ("density", -4.0), ("scaleS", 0.0), ("scaleT", -1e9), ("offsetY", 1e20)] {
        set(&mut s, &format!("{g}.{a}"), json!(v));
    }
    for (a, v) in [("filterMode", 4), ("wrapS", 5), ("wrapT", 1)] {
        set(&mut s, &format!("{g}.{a}"), json!(v));
    }
    let d = run(&mut s, "createNode", json!({"args": ["aiBarndoor"]})).as_str().unwrap().to_string();
    connect(&mut s, &format!("{d}.message"), "spotShape.aiFilters");
    for (a, v) in [("barndoorTopLeft", 5.0), ("barndoorTopEdge", -3.0), ("barndoorLeftTop", 0.9), ("barndoorLeftBottom", 0.1), ("barndoorRightEdge", 1e9)] {
        set(&mut s, &format!("{d}.{a}"), json!(v));
    }
    let (px, _, _) = picture(&mut s);
    assert!(px.iter().all(|p| p.is_finite()));
    // A cone of nothing and a spot scaled to nothing.
    set(&mut s, "spotShape.coneAngle", json!(0.0));
    run(&mut s, "scale", json!({"args": [0.0, 0.0, 0.0, "spot"], "absolute": true}));
    let (px, _, _) = picture(&mut s);
    assert!(px.iter().all(|p| p.is_finite()));
}

/// Both filters and their settings survive a save and a load, in .ma and in Aztek's own formats; the slide's texture
/// stays connected; undo takes a filter off again.
#[test]
fn gobo_and_doors_round_trip_through_files_and_undo() {
    let dir = std::env::temp_dir().join(format!("aztek_gobo_doors_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for ext in ["ma", "aza", "azb"] {
        let mut s = scene();
        let g = gobo(&mut s);
        halves(&mut s, &g);
        set(&mut s, &format!("{g}.rotate"), json!(30.0));
        set(&mut s, &format!("{g}.offsetX"), json!(0.25));
        set(&mut s, &format!("{g}.wrapT"), json!(3));
        set(&mut s, &format!("{g}.filterMode"), json!(2));
        let d = run(&mut s, "createNode", json!({"args": ["aiBarndoor"]})).as_str().unwrap().to_string();
        set(&mut s, &format!("{d}.barndoorBottomLeft"), json!(0.7));
        set(&mut s, &format!("{d}.barndoorLeftEdge"), json!(0.1));
        connect(&mut s, &format!("{d}.message"), "spotShape.aiFilters");
        let (before, side, _) = picture(&mut s);
        let path = dir.join(format!("gobo.{ext}"));
        run(&mut s, "file", json!({"rename": path.to_str().unwrap()}));
        run(&mut s, "file", json!({"save": true, "force": true}));
        let mut t = Session::new();
        run(&mut t, "file", json!({"args": [path.to_str().unwrap()], "open": true, "force": true}));
        let src = run(&mut t, "listConnections", json!({"args": ["spotShape.aiFilters"], "source": true}));
        let names: Vec<&str> = src.as_array().unwrap().iter().filter_map(Value::as_str).collect();
        assert_eq!(names, vec![g.as_str(), d.as_str()], "{ext}");
        assert_eq!(run(&mut t, "getAttr", json!({"args": [format!("{g}.rotate")]})), json!(30.0), "{ext}");
        assert_eq!(run(&mut t, "getAttr", json!({"args": [format!("{g}.offsetX")]})), json!(0.25), "{ext}");
        assert_eq!(run(&mut t, "getAttr", json!({"args": [format!("{g}.wrapT")]})), json!(3), "{ext}");
        assert_eq!(run(&mut t, "getAttr", json!({"args": [format!("{g}.filterMode")]})), json!(2), "{ext}");
        assert_eq!(run(&mut t, "getAttr", json!({"args": [format!("{d}.barndoorBottomLeft")]})), json!(0.7), "{ext}");
        assert_eq!(run(&mut t, "objectType", json!({"args": [g.clone()]})), json!("aiGobo"), "{ext}");
        let fed = run(&mut t, "listConnections", json!({"args": [format!("{g}.slidemap")], "source": true}));
        assert_eq!(fed.as_array().map(Vec::len), Some(1), "{ext}: {fed}");
        set(&mut t, "topShape.orthographicWidth", json!(2.0));
        let (after, _, _) = picture(&mut t);
        for (x, y) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
            assert!((patch(&before, side, x, y) - patch(&after, side, x, y)).length() < 1e-3, "{ext} at {x} {y}");
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    let mut s = scene();
    let (open, side, _) = picture(&mut s);
    let d = run(&mut s, "createNode", json!({"args": ["aiBarndoor"]})).as_str().unwrap().to_string();
    set(&mut s, &format!("{d}.barndoorTopLeft"), json!(1.0));
    set(&mut s, &format!("{d}.barndoorTopRight"), json!(1.0));
    connect(&mut s, &format!("{d}.message"), "spotShape.aiFilters");
    let (shut, _, _) = picture(&mut s);
    assert!(patch(&shut, side, 0.5, 0.5).x < 1e-5);
    assert!(s.undo());
    let (back, _, _) = picture(&mut s);
    assert!((patch(&back, side, 0.5, 0.5) - patch(&open, side, 0.5, 0.5)).length() < 1e-4);
}
