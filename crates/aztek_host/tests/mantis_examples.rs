//! Every scene in `examples/mantis/` and in `tests/unit_scenes/` opens without a warning and shows something in the
//! context its folder is named for. The Real-Time ones also play. The examples are few and not grey; the unit scenes
//! are many and small. A folder is named for a context by the context's label (`Rig & Animation` is
//! `rig_and_animation`), so a new folder or scene needs no change here.

use aztek_host::context_graph::{network, CONTEXTS};
use aztek_host::Core;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

/// The folder a context's scenes are in: its label in lower case, `&` as `and`, the rest joined by `_`.
fn folder_of(label: &str) -> String {
    let words: Vec<String> = label.replace('&', " and ").split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_lowercase).collect();
    words.join("_")
}

/// The context a folder's scenes open into, if its name is one.
fn context_of(folder: &str) -> Option<&'static str> {
    CONTEXTS.iter().find(|(_, label)| folder_of(label) == folder).map(|(key, _)| *key)
}

fn repo(sub: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..").join(sub)
}

fn scenes(dir: &Path) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())).flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "ma")).collect();
    all.sort();
    all
}

/// Every folder under `root` that holds scenes, at any depth, with the name it is reported by.
fn folders(root: &Path) -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    let mut todo = vec![root.to_path_buf()];
    while let Some(d) = todo.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        let mut subs: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
        subs.sort();
        todo.extend(subs.into_iter().rev());
        if d != root && !scenes(&d).is_empty() {
            out.push((d.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"), d));
        }
    }
    out.sort();
    out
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

/// Opens a scene and says what is wrong with it: a warning or error on opening, an empty context, a node on another,
/// and for Real-Time the buttons and a play.
fn check_scene(p: &Path, name: &str, context: Option<&str>, problems: &mut Vec<String>) {
    let mut c = Core::new();
    let before = c.log.len();
    if let Err(e) = c.mel_checked(&format!("file -f -o \"{}\";", p.to_string_lossy().replace('\\', "/"))) {
        problems.push(format!("{name}: {e}"));
        return;
    }
    let said: Vec<String> = c.log[before..].iter().filter(|l| matches!(l.kind as i32, 2 | 4)).map(|l| l.text.clone()).collect();
    if !said.is_empty() {
        problems.push(format!("{name}: {said:?}"));
    }
    // Opening says nothing of an image that is not there: every one the scene names from sourceimages is found from
    // where the scene is (a unit scene names the examples' from three folders down).
    let path = p.to_string_lossy().replace('\\', "/");
    for f in c.mel("ls -type file;").as_array().into_iter().flatten().filter_map(|v| v.as_str().map(str::to_string)) {
        let written = c.mel(&format!("getAttr \"{f}.fileTextureName\";")).as_str().unwrap_or("").to_string();
        if written.contains("sourceimages/") && aztek_scene::shading::resolve_texture_uncached(&written, Some(&path), None).is_none() {
            problems.push(format!("{name}: {f} reads {written}, which is not found"));
        }
    }
    let Some(context) = context else { return };
    // The geometry context is of one object: the one named hero.
    let root = if context == "geometry" { "hero" } else { "" };
    let net = network(&c, &serde_json::json!({"context": context, "root": root}).to_string());
    let nodes = net["nodes"].as_array().map_or(0, Vec::len);
    if nodes < 1 {
        problems.push(format!("{name}: {nodes} nodes in the {context} context"));
    }
    if let Some(on) = sitting_on_another(&net) {
        problems.push(format!("{name}: {on}"));
    }
    if context == "realtime" {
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

/// Each context has at least one example, and every example opens into its context.
#[test]
fn every_mantis_example_opens_into_its_context() {
    let _g = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut problems = Vec::new();
    let root = repo("examples/mantis");
    for (_, label) in CONTEXTS {
        let folder = folder_of(label);
        if scenes(&root.join(&folder)).is_empty() {
            problems.push(format!("{folder}: no example for {label}"));
        }
    }
    for (folder, dir) in folders(&root) {
        let context = context_of(&folder);
        if context.is_none() {
            problems.push(format!("examples/mantis/{folder}: not named for a context"));
        }
        for p in scenes(&dir) {
            check_scene(&p, &format!("{folder}/{}", p.file_name().unwrap().to_string_lossy()), context, &mut problems);
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// Every unit scene opens without a warning, and those in a folder named for a context open into it. Each failing
/// scene is reported by name.
#[test]
fn every_unit_scene_opens() {
    let _g = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut problems = Vec::new();
    let mut count = 0;
    for (folder, dir) in folders(&repo("tests/unit_scenes")) {
        // A scene in a folder below a context's (a scene and the files it reads) opens into that context too.
        let context = context_of(folder.split('/').next().unwrap_or(""));
        for p in scenes(&dir) {
            count += 1;
            check_scene(&p, &format!("tests/unit_scenes/{folder}/{}", p.file_name().unwrap().to_string_lossy()), context, &mut problems);
        }
    }
    assert!(count > 0, "no unit scenes found");
    assert!(problems.is_empty(), "{} of {count} unit scenes:\n{}", problems.len(), problems.join("\n"));
}

/// No example is grey: every mesh has a material of its own (an instance its source's), and every image a file node or a dome names is found
/// from where the scene is (`examples/mantis/sourceimages/`). Each folder has, across its scenes, plain colours,
/// procedural textures and images.
#[test]
fn no_mantis_example_is_grey() {
    let _g = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut problems = Vec::new();
    let strings = |v: Value| -> Vec<String> { v.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(str::to_string)).collect() };
    for (folder, dir) in folders(&repo("examples/mantis")) {
        let (mut colours, mut patterns, mut images) = (0, 0, 0);
        for p in scenes(&dir) {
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
