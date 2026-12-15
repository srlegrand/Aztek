//! Every scene in `examples/mantis/` opens without a warning and shows something in the context its folder is named
//! for. The Real-Time ones also play.

use aztek_host::context_graph::network;
use aztek_host::Core;
use serde_json::Value;
use std::path::PathBuf;
use std::sync::Mutex;

static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

/// Each folder, the context it shows, and the fewest scenes it holds.
const FOLDERS: &[(&str, &str)] = &[
    ("scene", "scene"),
    ("geometry", "geometry"),
    ("simulation", "simulation"),
    ("rig_and_animation", "rig"),
    ("lighting", "lighting"),
    ("compute", "compute"),
    ("machine_learning", "ml"),
    ("real_time", "realtime"),
];

fn scenes(folder: &str) -> Vec<PathBuf> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/mantis").join(folder);
    let mut all: Vec<PathBuf> = std::fs::read_dir(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())).flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "ma")).collect();
    all.sort();
    all
}

/// The first node or button laid out on top of another node or button, if any: `[x, y, w, h]` of each must be apart.
fn sitting_on_another(net: &serde_json::Value) -> Option<String> {
    use aztek_host::context_graph::{NODE_H, NODE_W};
    let mut all: Vec<(String, [f64; 4])> = Vec::new();
    for n in net["nodes"].as_array().into_iter().flatten() {
        let (id, x, y) = (n["id"].as_str().unwrap_or(""), n["x"].as_f64().unwrap_or(0.0), n["y"].as_f64().unwrap_or(0.0));
        all.push((id.to_string(), [x, y, NODE_W, NODE_H]));
        if let Some(b) = n["button"].as_array() {
            let v: Vec<f64> = b.iter().map(|x| x.as_f64().unwrap_or(0.0)).collect();
            all.push((format!("the button of {id}"), [x + v[0], y + v[1], v[2], v[3]]));
        }
    }
    for (i, (a, p)) in all.iter().enumerate() {
        for (b, q) in &all[i + 1..] {
            if p[0] < q[0] + q[2] && q[0] < p[0] + p[2] && p[1] < q[1] + q[3] && q[1] < p[1] + p[3] {
                return Some(format!("{a} sits on {b}"));
            }
        }
    }
    None
}

#[test]
fn every_mantis_example_opens_into_its_context() {
    let _g = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut problems = Vec::new();
    for (folder, context) in FOLDERS {
        let all = scenes(folder);
        assert!(all.len() >= 2, "{folder}: {} scenes; a context shows what it can do with more than one", all.len());
        for p in all {
            let name = format!("{folder}/{}", p.file_name().unwrap().to_string_lossy());
            let mut c = Core::new();
            let before = c.log.len();
            if let Err(e) = c.mel_checked(&format!("file -f -o \"{}\";", p.to_string_lossy().replace('\\', "/"))) {
                problems.push(format!("{name}: {e}"));
                continue;
            }
            let said: Vec<String> = c.log[before..].iter().filter(|l| matches!(l.kind as i32, 2 | 4)).map(|l| l.text.clone()).collect();
            if !said.is_empty() {
                problems.push(format!("{name}: {said:?}"));
            }
            // The geometry context is of one object: the one named hero.
            let root = if *context == "geometry" { "hero" } else { "" };
            let net = network(&c, &serde_json::json!({"context": context, "root": root}).to_string());
            let nodes = net["nodes"].as_array().map_or(0, Vec::len);
            if nodes < 1 {
                problems.push(format!("{name}: {nodes} nodes in the {context} context"));
            }
            if let Some(on) = sitting_on_another(&net) {
                problems.push(format!("{name}: {on}"));
            }
            if *context == "realtime" {
                // Play and Build stand at the top of the view for every one of them.
                let bar: Vec<&str> = net["bar"].as_array().into_iter().flatten().filter_map(|b| b[0].as_str()).collect();
                if bar != ["Play", "Build..."] {
                    problems.push(format!("{name}: the buttons at the top are {bar:?}"));
                }
                if let Err(e) = c.mel_checked("rtPlay; rtInput -key d -down; rtInput -key space -down; rtStep -dt 0.02 -count 60; rtStop; rtInput -clear;") {
                    problems.push(format!("{name}: {e}"));
                }
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// No example is grey: every mesh has a material of its own (an instance its source's), and every image a file node or a dome names is found
/// from where the scene is (`examples/mantis/sourceimages/`). Each folder has, across its scenes, plain colours,
/// procedural textures and images.
#[test]
fn no_mantis_example_is_grey() {
    let _g = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut problems = Vec::new();
    let strings = |v: Value| -> Vec<String> { v.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(str::to_string)).collect() };
    for (folder, _) in FOLDERS {
        let (mut colours, mut patterns, mut images) = (0, 0, 0);
        for p in scenes(folder) {
            let path = p.to_string_lossy().replace('\\', "/");
            let name = format!("{folder}/{}", p.file_name().unwrap().to_string_lossy());
            let mut c = Core::new();
            if let Err(e) = c.mel_checked(&format!("file -f -o \"{path}\";")) {
                problems.push(format!("{name}: {e}"));
                continue;
            }
            for shape in strings(c.mel("ls -type mesh -noIntermediate;")) {
                // An instance draws what its source draws (its mesh comes from the source's).
                if !strings(c.mel(&format!("listConnections -s 1 -d 0 -type mesh \"{shape}.inMesh\";"))).is_empty() {
                    continue;
                }
                let sgs = strings(c.mel(&format!("listConnections -type shadingEngine \"{shape}\";")));
                if sgs.iter().all(|s| s == "initialShadingGroup") {
                    problems.push(format!("{name}: {shape} is grey"));
                }
            }
            for f in strings(c.mel("ls -type file;")) {
                let written = c.mel(&format!("getAttr \"{f}.fileTextureName\";")).as_str().unwrap_or("").to_string();
                // The Machine Learning examples read pictures a run has not made yet; those are under images/.
                if written.starts_with("sourceimages/") {
                    images += 1;
                    if aztek_scene::shading::resolve_texture_uncached(&written, Some(&path), None).is_none() {
                        problems.push(format!("{name}: {f} reads {written}, which is not found"));
                    }
                }
            }
            colours += strings(c.mel("ls -type standardSurface;")).len();
            for ty in ["checker", "grid", "noise", "fractal", "ramp"] {
                patterns += strings(c.mel(&format!("ls -type {ty};"))).len();
            }
        }
        if colours == 0 || patterns == 0 || images == 0 {
            problems.push(format!("{folder}: {colours} surfaces, {patterns} procedural textures, {images} images across its scenes"));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
