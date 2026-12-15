//! Open production USD scenes from the USD Assets Working Group, fetched by `tools/mantis_usd_scenes.py` into
//! `tests/production/usd/` (git ignores it). Each is opened as a stage and drawn, its variants switched through
//! `usdPrim`, imported into nodes, exported and imported again. A scene that was not fetched is skipped.
//!
//! The time and the memory each step took are printed: `cargo test --release -p aztek_usd --test production_scenes
//! -- --nocapture --test-threads 1` gives the figures docs/MANTIS.md notes.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use aztek_scene::session::Session;
use aztek_usd::draw::{Filter, Scene};
use serde_json::{json, Value};

fn scene_file(rel: &str) -> Option<String> {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/production/usd").join(rel);
    if p.is_file() {
        Some(p.canonicalize().unwrap().to_string_lossy().into_owned())
    } else {
        eprintln!("skipped: {} is absent (python3 tools/mantis_usd_scenes.py fetches it)", p.display());
        None
    }
}

fn session() -> Session {
    let mut s = Session::new();
    aztek_scene::cameras::make_defaults(&mut s.graph);
    aztek_usd::install(&mut s);
    s
}

fn temp(tag: &str, name: &str) -> String {
    let dir = std::env::temp_dir().join(format!("aztek_usd_production_{}_{tag}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name).to_string_lossy().into_owned()
}

/// The resident memory now and at its peak, in MB, from the kernel's own count.
fn memory() -> (u64, u64) {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let field = |name: &str| {
        status
            .lines()
            .find(|l| l.starts_with(name))
            .and_then(|l| l.split_whitespace().nth(1))
            .and_then(|v| v.parse::<u64>().ok())
            .map_or(0, |kb| kb / 1024)
    };
    (field("VmRSS:"), field("VmHWM:"))
}

fn note(scene: &str, step: &str, t: Instant) {
    let (rss, peak) = memory();
    println!("{scene}: {step} in {:.2} s, {rss} MB resident, peak {peak} MB", t.elapsed().as_secs_f64());
}

/// Reads the whole stage for drawing, as the viewport does, and returns (items, triangles drawn, looks, textured looks).
fn draw_all(e: &aztek_usd::stages::Entry) -> (usize, usize, usize, usize) {
    let mut scene = Scene::default();
    let filter = Filter::default();
    let start = Instant::now();
    while !scene.update(&e.stage, e.version.get(), &e.changes.borrow(), &filter, 1.0, Duration::from_millis(50)) {
        assert!(start.elapsed() < Duration::from_secs(600), "drawing the stage did not finish in ten minutes");
    }
    let tris = scene.items.iter().map(|i| scene.geoms[i.geom].indices.len() / 3).sum();
    let textured = scene.looks.iter().filter(|l| l.texture.is_some()).count();
    (scene.items.len(), tris, scene.looks.len(), textured)
}

fn stage_of(s: &mut Session, shape: &str) -> std::rc::Rc<aztek_usd::stages::Entry> {
    let id = s.graph.find(shape).unwrap().unwrap();
    aztek_usd::stages::entry_of(&mut s.graph, id).unwrap()
}

fn meshes(s: &mut Session) -> Vec<String> {
    let v = s.run("ls", json!({"type": "mesh", "noIntermediate": true})).unwrap();
    v.as_array().unwrap().iter().map(|m| m.as_str().unwrap().to_string()).collect()
}

fn faces(s: &mut Session, meshes: &[String]) -> i64 {
    meshes.iter().map(|m| s.run("polyEvaluate", json!({"args": [m], "face": true})).unwrap().as_i64().unwrap_or(0)).sum()
}

/// Imports `file` into a new scene, exports it to `.usdc` and `.usda`, and imports each back: the meshes and their
/// faces come back as they went out. Returns (meshes, faces) of the first import.
fn round_trip(name: &str, file: &str) -> (usize, i64) {
    let mut a = session();
    let t = Instant::now();
    a.run("mayaUSDImport", json!({"file": file})).unwrap();
    note(name, "imported into nodes", t);
    let m = meshes(&mut a);
    let f = faces(&mut a, &m);
    assert!(!m.is_empty(), "{name}: the import made no meshes");
    assert!(f > 0, "{name}: the import's meshes have no faces");
    let materials = a.run("ls", json!({"materials": true})).unwrap_or(Value::Null).as_array().map_or(0, |v| v.len());
    println!("{name}: {} meshes, {f} faces, {materials} materials", m.len());
    for ext in ["usdc", "usda"] {
        let out = temp(name, &format!("{name}.{ext}"));
        let t = Instant::now();
        a.run("mayaUSDExport", json!({"file": out, "exportUVs": true, "exportMaterials": true})).unwrap();
        note(name, &format!("exported to .{ext} ({} KB)", std::fs::metadata(&out).unwrap().len() / 1024), t);
        let mut b = session();
        let t = Instant::now();
        b.run("mayaUSDImport", json!({"file": out})).unwrap();
        note(name, &format!("imported back from .{ext}"), t);
        let m2 = meshes(&mut b);
        assert_eq!(m2.len(), m.len(), "{name}: .{ext} brought back another number of meshes");
        assert_eq!(faces(&mut b, &m2), f, "{name}: .{ext} brought back another number of faces");
    }
    (m.len(), f)
}

fn query(s: &mut Session, prim: &str) -> Value {
    s.run("usdPrim", json!({"args": [prim], "query": true})).unwrap()
}

fn selection(info: &Value, set: &str) -> String {
    info["variantSets"]
        .as_array()
        .and_then(|sets| sets.iter().find(|v| v["name"] == json!(set)))
        .map(|v| v["selection"].as_str().unwrap_or("").to_string())
        .unwrap_or_default()
}

#[test]
fn open_chess_set() {
    let Some(file) = scene_file("OpenChessSet/chess_set.usda") else { return };
    let name = "OpenChessSet";
    let mut s = session();
    let t = Instant::now();
    let shape = s.run("mayaUsd_createStageFromFile", json!({"args": [file]})).unwrap().as_str().unwrap().to_string();
    note(name, "proxy made", t);
    let e = stage_of(&mut s, &shape);
    let t = Instant::now();
    let (items, tris, looks, textured) = draw_all(&e);
    note(name, &format!("drawn: {items} items, {tris} triangles, {looks} looks ({textured} textured)"), t);
    // A board and 32 pieces, each a mesh at least. Their materials are MaterialX documents referenced as layers
    // (`King_mat.mtlx`): every piece draws with its colour image, black and white apart, and the board with its own.
    assert!(items >= 33, "{name}: {items} items drawn");
    assert!(tris > 1_000_000, "{name}: {tris} triangles drawn");
    assert!(textured >= 13, "{name}: {textured} of {looks} looks textured");

    // The pieces are references with a shading variant: switching one goes through usdPrim and undoes.
    let king = format!("{shape},/ChessSet/Black/King");
    let info = query(&mut s, &king);
    assert_eq!(selection(&info, "shadingVariant"), "Black", "{info}");
    s.run("usdPrim", json!({"args": [king], "setVariant": ["shadingVariant", "White"]})).unwrap();
    assert_eq!(selection(&query(&mut s, &king), "shadingVariant"), "White");
    s.undo();
    assert_eq!(selection(&query(&mut s, &king), "shadingVariant"), "Black");

    let (m, f) = round_trip(name, &file);
    assert!(m >= 33 && f > 5_000, "{name}: {m} meshes, {f} faces");

    // Imported, each piece is a standardSurface reading its colour image in sRGB, with its normal map on a bump2d;
    // the pawns' glass tops are a colour and a transmission.
    let mut a = session();
    a.run("mayaUSDImport", json!({"file": file})).unwrap();
    let shaders = a.run("ls", json!({"type": "standardSurface"})).unwrap();
    let shaders: Vec<String> = shaders.as_array().unwrap().iter().filter_map(|v| v.as_str().map(str::to_string)).collect();
    assert!(shaders.iter().any(|n| n.starts_with("King_B")), "{name}: {shaders:?}");
    let mut textured = 0;
    for sh in &shaders {
        if sh == "standardSurface1" {
            continue;
        }
        let n = a.run("listConnections", json!({"args": [format!("{sh}.normalCamera")], "source": true, "destination": false, "type": "bump2d"})).unwrap();
        assert!(n.as_array().is_some_and(|v| !v.is_empty()), "{name}: {sh} has no normal map");
        let up = a.run("listConnections", json!({"args": [format!("{sh}.baseColor")], "source": true, "destination": false})).unwrap();
        let Some(file) = up.as_array().and_then(|v| v.first()).and_then(|v| v.as_str()).map(str::to_string) else {
            let t = a.run("getAttr", json!({"args": [format!("{sh}.transmission")]})).unwrap();
            assert_eq!(t.as_f64(), Some(1.0), "{name}: {sh}.baseColor is not fed and it is not glass");
            continue;
        };
        textured += 1;
        let path = a.run("getAttr", json!({"args": [format!("{file}.fileTextureName")]})).unwrap();
        let path = path.as_str().unwrap();
        assert!(std::path::Path::new(path).is_file(), "{name}: {sh} reads {path}, which is not there");
        assert_eq!(a.run("getAttr", json!({"args": [format!("{file}.colorSpace")]})).unwrap(), json!("sRGB"), "{name}: {file}");
    }
    assert!(textured >= 13, "{name}: {textured} textured of {shaders:?}");
    println!("{name}: {} standardSurface networks from MaterialX, {textured} textured", shaders.len());
}

#[test]
fn standard_shader_ball() {
    let Some(file) = scene_file("StandardShaderBall/standard_shader_ball_scene.usda") else { return };
    let name = "StandardShaderBall";
    let mut s = session();
    let t = Instant::now();
    let shape = s.run("mayaUsd_createStageFromFile", json!({"args": [file]})).unwrap().as_str().unwrap().to_string();
    note(name, "proxy made", t);
    let e = stage_of(&mut s, &shape);
    let t = Instant::now();
    let (items, tris, looks, textured) = draw_all(&e);
    note(name, &format!("drawn: {items} items, {tris} triangles, {looks} looks ({textured} textured)"), t);
    assert!(items >= 3 && tris > 10_000, "{name}: {items} items, {tris} triangles");
    round_trip(name, &file);
}

#[test]
fn teapot() {
    let Some(file) = scene_file("Teapot/Teapot.usd") else { return };
    let name = "Teapot";
    let mut s = session();
    let t = Instant::now();
    let shape = s.run("mayaUsd_createStageFromFile", json!({"args": [file]})).unwrap().as_str().unwrap().to_string();
    note(name, "proxy made", t);
    let e = stage_of(&mut s, &shape);
    let t = Instant::now();
    let (items, tris, looks, textured) = draw_all(&e);
    note(name, &format!("drawn: {items} items, {tris} triangles, {looks} looks ({textured} textured)"), t);
    assert!(items >= 1 && tris > 1_000, "{name}: {items} items, {tris} triangles");
    assert_eq!(textured, 0, "{name}: the Utah teapot, shown first, has no texture");
    // The Fancy teapot's material reads its colour from a picture, through a node graph between it and the shader.
    let teapot = format!("{shape},/Teapot");
    assert_eq!(selection(&query(&mut s, &teapot), "modelVariant"), "Utah");
    s.run("usdPrim", json!({"args": [teapot.clone()], "setVariant": ["modelVariant", "Fancy"]})).unwrap();
    let (items, tris, looks, textured) = draw_all(&e);
    println!("{name}: Fancy drawn: {items} items, {tris} triangles, {looks} looks ({textured} textured)");
    assert!(textured >= 1, "{name}: the Fancy teapot's look is not textured");
    s.undo();
    assert_eq!(selection(&query(&mut s, &teapot), "modelVariant"), "Utah");
    round_trip(name, &file);
}

#[test]
fn vehicles() {
    let Some(file) = scene_file("Vehicles/USD_Mini_Car_Kit/assets/vehicles/vehicleVariants.usda") else { return };
    let name = "Vehicles";
    let mut s = session();
    let t = Instant::now();
    let shape = s.run("mayaUsd_createStageFromFile", json!({"args": [file]})).unwrap().as_str().unwrap().to_string();
    note(name, "proxy made", t);
    let e = stage_of(&mut s, &shape);
    let (items, tris, _, _) = draw_all(&e);
    assert!(items >= 1 && tris > 100, "{name}: {items} items, {tris} triangles");

    // Every option of the vehicle's variant set draws something, and the set comes back to where it was on undo.
    let top = s.run("usdPrim", json!({"args": [format!("{shape},/")], "query": true, "children": true})).unwrap();
    let root = format!("{shape},{}", top[0]["path"].as_str().expect("a root prim"));
    let info = query(&mut s, &root);
    let sets = info["variantSets"].as_array().cloned().unwrap_or_default();
    assert!(!sets.is_empty(), "{name}: no variant set on {root}: {info}");
    let set = sets[0]["name"].as_str().unwrap().to_string();
    let first = sets[0]["selection"].as_str().unwrap().to_string();
    let options: Vec<String> = sets[0]["options"].as_array().unwrap().iter().map(|o| o.as_str().unwrap().to_string()).collect();
    assert!(options.len() >= 2, "{name}: {options:?}");
    let mut drawn = Vec::new();
    for o in &options {
        s.run("usdPrim", json!({"args": [root.clone()], "setVariant": [set.clone(), o.clone()]})).unwrap();
        let (items, tris, _, _) = draw_all(&e);
        assert!(items >= 1 && tris > 100, "{name}: {set}={o} draws {items} items, {tris} triangles");
        drawn.push(format!("{o} {tris}"));
    }
    println!("{name}: {set} = {}", drawn.join(", "));
    for _ in &options {
        s.undo();
    }
    assert_eq!(selection(&query(&mut s, &root), &set), first);
    round_trip(name, &file);
}

/// The box of a stage, from what it draws, against the box of the same file imported into nodes: they agree to a
/// hundredth of the scene's size. Each scene's box and the time it took are printed.
#[test]
fn a_stage_has_the_box_of_its_import() {
    let files = [
        ("OpenChessSet", "OpenChessSet/chess_set.usda"),
        ("StandardShaderBall", "StandardShaderBall/standard_shader_ball_scene.usda"),
        ("Teapot", "Teapot/Teapot.usd"),
        ("Vehicles", "Vehicles/USD_Mini_Car_Kit/assets/vehicles/vehicleVariants.usda"),
    ];
    for (name, rel) in files {
        let Some(file) = scene_file(rel) else { continue };
        let mut a = session();
        let shape = a.run("mayaUsd_createStageFromFile", json!({"args": [file.clone()]})).unwrap().as_str().unwrap().to_string();
        let t = Instant::now();
        let stage: Vec<f64> = a.run("exactWorldBoundingBox", json!({"args": [shape.clone()]})).unwrap().as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect();
        note(name, "stage's box", t);
        // A second ask reads nothing again.
        let t = Instant::now();
        let again: Vec<f64> = a.run("exactWorldBoundingBox", json!({"args": [shape]})).unwrap().as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect();
        assert_eq!(stage, again, "{name}: asked twice, two boxes");
        assert!(t.elapsed() < Duration::from_secs(2), "{name}: the second ask read the stage again ({:?})", t.elapsed());
        let mut b = session();
        b.run("mayaUSDImport", json!({"file": file})).unwrap();
        let m = meshes(&mut b);
        let nodes: Vec<f64> = b.run("exactWorldBoundingBox", json!({"args": m})).unwrap().as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect();
        // The import turns the stage's units into the scene's centimetres (a stage in metres comes in a hundred times
        // larger); the proxy draws the stage in its own units, as the reference's does. So the boxes agree but for that.
        let size = (0..3).map(|i| nodes[i + 3] - nodes[i]).fold(0.0f64, f64::max);
        let stage_size = (0..3).map(|i| stage[i + 3] - stage[i]).fold(0.0f64, f64::max);
        assert!(size > 0.0 && stage_size > 0.0, "{name}: no size: stage {stage:?}, import {nodes:?}");
        let k = size / stage_size;
        println!("{name}: stage {stage:.3?}, import {nodes:.3?}, import / stage {k:.3}");
        assert!((k - 1.0).abs() < 0.01 || (k - 100.0).abs() < 1.0, "{name}: the import is {k} times the stage");
        for i in 0..6 {
            assert!((stage[i] * k - nodes[i]).abs() <= size * 0.01, "{name}: the stage's box {stage:?} is not the import's {nodes:?}");
        }
    }
}

/// Pixar's Kitchen Set, fetched into `tests/production/pixar/` (srlegrand, 15/12/2026). Its licence allows testing USD
/// on the machine that fetched it, nothing more: no file of it is kept and no picture of it is taken.
#[test]
fn kitchen_set() {
    let Some(plain) = scene_file("../pixar/Kitchen_set/Kitchen_set.usd") else { return };
    let Some(instanced) = scene_file("../pixar/Kitchen_set/Kitchen_set_instanced.usd") else { return };
    let name = "Kitchen_set";
    let mut s = session();
    let shape = s.run("mayaUsd_createStageFromFile", json!({"args": [plain]})).unwrap().as_str().unwrap().to_string();
    let e = stage_of(&mut s, &shape);
    let t = Instant::now();
    let (items, tris, looks, _) = draw_all(&e);
    note(name, &format!("drawn: {items} items, {tris} triangles, {looks} looks"), t);
    assert!(items >= 1_000 && tris > 300_000, "{name}: {items} items, {tris} triangles");

    // Every prop is a reference to an asset whose geometry is a payload: unloading one draws less, loading it back
    // draws the whole again, and undo puts back what was loaded.
    let spoon = format!("{shape},/Kitchen_set/Props_grp/North_grp/NorthWall_grp/MeasuringSpoon_1");
    let info = query(&mut s, &spoon);
    assert!(info["hasPayload"].as_bool().unwrap_or(false), "{info}");
    s.run("usdPrim", json!({"args": [spoon.clone()], "unload": true})).unwrap();
    let (_, fewer, _, _) = draw_all(&e);
    assert!(fewer < tris, "{name}: unloading the spoon drew {fewer} of {tris} triangles");
    s.undo();
    assert_eq!(query(&mut s, &spoon)["loaded"], json!(true));
    assert_eq!(draw_all(&e).1, tris);

    // The instanced version draws the same kitchen.
    let mut b = session();
    let other = b.run("mayaUsd_createStageFromFile", json!({"args": [instanced.clone()]})).unwrap().as_str().unwrap().to_string();
    let ei = stage_of(&mut b, &other);
    let (_, tris_instanced, _, _) = draw_all(&ei);
    assert_eq!(tris_instanced, tris, "{name}: the instanced kitchen draws another number of triangles");

    let (m, f) = round_trip(name, &plain);
    assert!(m >= 1_000 && f > 100_000, "{name}: {m} meshes, {f} faces");
    let (mi, fi) = round_trip("Kitchen_set_instanced", &instanced);
    assert_eq!((mi, fi), (m, f), "{name}: the instanced kitchen imports another scene");
}
