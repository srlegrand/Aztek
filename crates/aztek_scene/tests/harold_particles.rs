//! Particles in the renderer: each particle a point of its radius, drawn as a disk or a sphere as Render Points As
//! says, shaded by the particle shape's shading group, and nothing when there is nothing to draw.

use std::sync::Arc;

use aztek_render::geom::CurveMode;
use aztek_scene::harold::{self, Request, Translator};
use aztek_scene::Session;
use serde_json::{json, Value};

fn run(s: &mut Session, name: &str, call: Value) -> Value {
    s.run(name, call).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn set(s: &mut Session, plug: &str, v: Value) {
    run(s, "setAttr", json!({ "args": [plug, v] }));
}

fn scene() -> Session {
    let mut s = Session::new();
    aztek_scene::cameras::make_defaults(&mut s.graph);
    set(&mut s, "defaultResolution.width", json!(48));
    set(&mut s, "defaultResolution.height", json!(48));
    set(&mut s, "defaultHaroldRenderOptions.AASamples", json!(3));
    run(&mut s, "directionalLight", json!({"rotation": [0.0, 0.0, 0.0], "intensity": 2.0}));
    s
}

/// Three particles across the front view, made red through a shading group.
fn particles(s: &mut Session) -> String {
    let made = run(s, "nParticle", json!({"position": [[-3, 0, 0], [0, 0, 0], [3, 0, 0]]}));
    let shape = made[1].as_str().unwrap().to_string();
    let mat = run(s, "shadingNode", json!({"args": ["standardSurface"], "asShader": true})).as_str().unwrap().to_string();
    set(s, &format!("{mat}.baseColor"), json!([0.9, 0.1, 0.1]));
    // No highlight: a disk faces the light here, and a white highlight would hide its colour.
    set(s, &format!("{mat}.specular"), json!(0.0));
    let sg = run(s, "sets", json!({"renderable": true, "noSurfaceShader": true, "empty": true, "name": "redSG"})).as_str().unwrap().to_string();
    run(s, "connectAttr", json!({"args": [format!("{mat}.outColor"), format!("{sg}.surfaceShader")]}));
    run(s, "sets", json!({"args": [shape.clone()], "edit": true, "forceElement": sg}));
    run(s, "currentTime", json!({"args": [1]}));
    shape
}

/// The image and the point sets the scene held: (mode, radii) of each.
fn render(s: &mut Session) -> (aztek_render::film::Film, Vec<(CurveMode, Vec<f32>)>) {
    let mut tr = Translator::default();
    let (scene, _) = harold::translate(s, &mut tr, &Request { camera: Some("front".into()), ..Default::default() }).unwrap();
    let keep = scene.geo.meshes.iter().filter_map(|m| m.curves.as_ref().filter(|c| c.mode.is_points()).map(|c| (c.mode, c.radius.clone()))).collect();
    let (film, _) = aztek_render::render::render(Arc::new(scene), 2);
    (film, keep)
}

fn red_and_green(film: &aztek_render::film::Film) -> (f32, f32) {
    let px = film.pixels(0);
    let n = px.len() as f32;
    (px.iter().map(|p| p.x).sum::<f32>() / n, px.iter().map(|p| p.y).sum::<f32>() / n)
}

#[test]
fn particles_render_as_disks_by_default_and_as_spheres_when_asked() {
    let mut s = scene();
    let shape = particles(&mut s);
    let (film, sets) = render(&mut s);
    assert_eq!(sets.len(), 1, "{sets:?}");
    assert_eq!(sets[0].0, CurveMode::Disk);
    // Three points, each held twice, at the shape's radius (0.1 by default).
    assert_eq!(sets[0].1.len(), 6);
    let (r, g) = red_and_green(&film);
    assert!(r > 0.0 && r > g * 3.0, "red from the shading group: {r} {g}");
    set(&mut s, &format!("{shape}.aiRenderPointsAs"), json!(1));
    set(&mut s, &format!("{shape}.aiRadiusMultiplier"), json!(5.0));
    let (film, sets) = render(&mut s);
    assert_eq!(sets[0].0, CurveMode::Sphere);
    assert!(sets[0].1.iter().all(|&r| (r - 0.5).abs() < 1e-5), "{:?}", sets[0].1);
    let (big, _) = red_and_green(&film);
    assert!(big > r * 4.0, "five times the radius covers more: {big} against {r}");
}

#[test]
fn radius_is_kept_between_min_and_max() {
    let mut s = scene();
    let shape = particles(&mut s);
    set(&mut s, &format!("{shape}.aiMinParticleRadius"), json!(0.3));
    let (_, sets) = render(&mut s);
    assert!(sets[0].1.iter().all(|&r| (r - 0.3).abs() < 1e-5));
    set(&mut s, &format!("{shape}.aiMinParticleRadius"), json!(0.0));
    set(&mut s, &format!("{shape}.aiMaxParticleRadius"), json!(0.05));
    let (_, sets) = render(&mut s);
    assert!(sets[0].1.iter().all(|&r| (r - 0.05).abs() < 1e-5));
}

#[test]
fn nothing_to_draw_draws_nothing() {
    let mut s = scene();
    // No particles yet.
    let made = run(&mut s, "nParticle", json!({}));
    let empty = made[1].as_str().unwrap().to_string();
    let (_, sets) = render(&mut s);
    assert!(sets.is_empty());
    // Hidden, or with no radius.
    let shape = particles(&mut s);
    set(&mut s, &format!("{shape}.visibility"), json!(false));
    let (_, sets) = render(&mut s);
    assert!(sets.is_empty(), "hidden: {sets:?}");
    set(&mut s, &format!("{shape}.visibility"), json!(true));
    set(&mut s, &format!("{shape}.aiRadiusMultiplier"), json!(0.0));
    let (film, sets) = render(&mut s);
    assert!(sets.is_empty(), "no radius: {sets:?}");
    assert!(film.pixels(0).iter().all(|p| p.is_finite()));
    let _ = empty;
}

#[test]
fn the_render_attributes_save_and_load() {
    let mut s = scene();
    let shape = particles(&mut s);
    set(&mut s, &format!("{shape}.aiRenderPointsAs"), json!(1));
    set(&mut s, &format!("{shape}.aiRadiusMultiplier"), json!(2.5));
    let dir = std::env::temp_dir().join(format!("harold_particles_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("p.ma");
    run(&mut s, "file", json!({"rename": path.to_str().unwrap()}));
    run(&mut s, "file", json!({"save": true, "type": "mayaAscii"}));
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("connectAttr \"nParticleShape1.iog\" \"redSG.dsm\" -na;"), "{text}");
    // The particles made with positions keep them, as the reference's files do.
    assert!(text.contains("setAttr \".pos0\" -type \"vectorArray\" 3 -3 0 0 0 0 0 3 0 0"), "{text}");
    assert!(text.contains(".aiRenderPointsAs\" 1") || text.contains(".ai_render_points_as\" 1"), "{text}");
    let mut t = Session::new();
    run(&mut t, "file", json!({"args": [path.to_str().unwrap()], "open": true, "force": true}));
    assert_eq!(run(&mut t, "getAttr", json!({"args": [format!("{shape}.aiRenderPointsAs")]})), json!(1));
    assert_eq!(run(&mut t, "getAttr", json!({"args": [format!("{shape}.aiRadiusMultiplier")]})), json!(2.5));
    // Still in its shading group: still red.
    aztek_scene::cameras::make_defaults(&mut t.graph);
    set(&mut t, "defaultResolution.width", json!(48));
    set(&mut t, "defaultResolution.height", json!(48));
    run(&mut t, "currentTime", json!({"args": [1]}));
    assert_eq!(run(&mut t, "particle", json!({"args": [shape.clone()], "query": true, "count": true})), json!(3), "particles made with positions are there after loading");
    // Saved again, the positions are written once.
    run(&mut t, "file", json!({"rename": dir.join("q.ma").to_str().unwrap()}));
    run(&mut t, "file", json!({"save": true, "type": "mayaAscii"}));
    let again = std::fs::read_to_string(dir.join("q.ma")).unwrap();
    assert_eq!(again.matches("pos0").count(), 1, "{again}");
    let (film, sets) = render(&mut t);
    assert_eq!(sets.len(), 1);
    let (r, g) = red_and_green(&film);
    assert!(r > g * 3.0, "red after loading: {r} {g}");
    let _ = std::fs::remove_dir_all(&dir);
}
