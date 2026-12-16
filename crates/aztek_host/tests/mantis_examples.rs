//! Every scene in `examples/mantis/` and in `tests/unit_scenes/` opens without a warning and shows something in the
//! context its folder is named for. The Real-Time ones also play. The examples are few and not grey; the unit scenes
//! are many and small. A folder is named for a context by the context's label (`Rig & Animation` is
//! `rig_and_animation`), so a new folder or scene needs no change here. A scene is `.ma` or Aztek's own `.aza` or `.azb`.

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
    let mut all: Vec<PathBuf> = std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())).flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "ma" || e == "aza" || e == "azb")).collect();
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
    // What the file reader warns of comes through the log, as in the application.
    aztek_host::install_logger();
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
/// scene is reported by name. A unit scene kept in three forms is opened here as its `.ma`.
#[test]
fn every_unit_scene_opens() {
    let _g = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut problems = Vec::new();
    let mut count = 0;
    for (folder, dir) in folders(&repo("tests/unit_scenes")) {
        // A scene in a folder below a context's (a scene and the files it reads) opens into that context too.
        let context = context_of(folder.split('/').next().unwrap_or(""));
        // A unit scene's .aza and .azb kept beside its .ma are the same scene: scene_format.rs opens and compares them.
        for p in scenes(&dir).into_iter().filter(|p| !(p.extension().is_some_and(|e| e != "ma") && p.with_extension("ma").exists())) {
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

/// Simulation's example plays out as its story says: the sheets blow out from their pegs, the crates land on the tarp
/// over the cart, rain falls, the lantern swings clear of its post. Played twice, and saved half way and opened again,
/// it comes out the same; a jump straight to the end steps once and does not fail.
#[test]
fn washing_day_in_a_gale_plays_out() {
    let _g = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let path = repo("examples/mantis/simulation/washing_day_in_a_gale.ma").to_string_lossy().replace('\\', "/");
    let num = |c: &mut Core, mel: &str| -> Vec<f64> {
        let v = c.mel(mel);
        match v.as_array() {
            Some(a) => a.iter().filter_map(Value::as_f64).collect(),
            None => v.as_f64().into_iter().collect(),
        }
    };
    let play = |c: &mut Core| -> (Vec<f64>, f64) {
        let mut lantern_x = f64::MAX;
        for t in 1..=120 {
            c.mel_checked(&format!("currentTime {t};")).unwrap();
            lantern_x = lantern_x.min(num(c, "xform -q -ws -t lantern;")[0]);
        }
        let mut crates = Vec::new();
        for k in 1..=4 {
            crates.push(num(c, &format!("xform -q -ws -t crate{k};"))[1]);
        }
        (crates, lantern_x)
    };
    let mut c = Core::new();
    c.mel_checked(&format!("file -f -o \"{path}\";")).unwrap();
    // The wrong way first: straight to the last frame and back.
    c.mel_checked("currentTime 120; currentTime 1;").unwrap();
    let (crates, lantern_x) = play(&mut c);
    for (k, y) in crates.iter().enumerate() {
        // On the tarp, which lies on the cart's board (its top at 98): not in the air, not through the floor.
        assert!((100.0..200.0).contains(y), "crate{} ends at height {y}", k + 1);
    }
    for s in ["sheetStriped", "sheetChecked", "sheetYellow"] {
        let peg = num(&mut c, &format!("pointPosition -w {s}.vtx[157];"));
        let hem = num(&mut c, &format!("pointPosition -w {s}.vtx[7];"));
        assert!((peg[1] - 350.0).abs() < 1.0 && (peg[2] + 250.0).abs() < 1.0, "{s} keeps its peg: {peg:?}");
        assert!(hem[2] > -230.0, "{s} is blown out by the gale: {hem:?}");
    }
    assert!(num(&mut c, "getAttr rainShape.count;")[0] > 100.0, "it rains");
    // The lantern's post stands at x 470 with a radius of 7; the lantern (radius 14) swings clear of it.
    assert!(lantern_x > 470.0 + 7.0 + 14.0, "the lantern swings into its post: x {lantern_x}");
    // Twice the same.
    c.mel_checked("currentTime 1;").unwrap();
    let (again, _) = play(&mut c);
    for (a, b) in crates.iter().zip(&again) {
        assert!((a - b).abs() < 1.0, "played twice: {crates:?} then {again:?}");
    }
    // Saved half way, with a field deleted and the delete undone, then opened again and played.
    let dir = std::env::temp_dir().join(format!("aztek_washing_day_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let saved = dir.join("half_way.ma").to_string_lossy().replace('\\', "/");
    c.mel_checked("currentTime 1;").unwrap();
    for t in 1..=60 {
        c.mel_checked(&format!("currentTime {t};")).unwrap();
    }
    c.mel_checked(&format!("delete gale; currentTime 61; undo; file -rename \"{saved}\"; file -f -s -type \"mayaAscii\";")).unwrap();
    let mut d = Core::new();
    d.mel_checked(&format!("file -f -o \"{saved}\";")).unwrap();
    d.mel_checked("currentTime 1;").unwrap();
    let (reopened, _) = play(&mut d);
    for (a, b) in crates.iter().zip(&reopened) {
        assert!((a - b).abs() < 1.0, "saved and opened again: {crates:?} then {reopened:?}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Machine Learning's example plays out as its story says: the master's hammer arm swells and tightens through its
/// clusters, the apprentice's plain skin with the learned deformer follows it closely, much closer than the plain
/// skin alone does, and both hammers come down on their anvils and not through them. Played twice, after a jump to
/// the end, and saved half way and opened again, it comes out the same. The two questions it holds are not run (no
/// model comes with Aztek): asked to run, the sign's picture fails with a reason and the scene is as it was.
#[test]
fn the_smith_and_the_apprentice_strikes() {
    let _g = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let path = repo("examples/mantis/machine_learning/the_smith_and_the_apprentice.ma").to_string_lossy().replace('\\', "/");
    let num = |c: &mut Core, mel: &str| -> Vec<f64> {
        let v = c.mel(mel);
        match v.as_array() {
            Some(a) => a.iter().filter_map(Value::as_f64).collect(),
            None => v.as_f64().into_iter().collect(),
        }
    };
    // The apprentice stands where the master would be, moved along x by the two chest joints' difference.
    let apart = |c: &mut Core| num(c, "xform -q -ws -t apprenticeChest;")[0] - num(c, "xform -q -ws -t masterChest;")[0];
    // How far the apprentice's arm is from the master's at a frame, on average over its points.
    let off = |c: &mut Core, t: i32, dx: f64| -> f64 {
        c.mel_checked(&format!("currentTime {t};")).unwrap();
        let a = num(c, "xform -q -ws -t \"apprenticeArm.vtx[*]\";");
        let m = num(c, "xform -q -ws -t \"masterArm.vtx[*]\";");
        assert_eq!(a.len(), m.len());
        assert_eq!(a.len(), 2306 * 3, "the arm is a cylinder of 48 sides and 40 spans with capped ends");
        let mut sum = 0.0;
        for (p, q) in a.chunks(3).zip(m.chunks(3)) {
            sum += ((p[0] - dx - q[0]).powi(2) + (p[1] - q[1]).powi(2) + (p[2] - q[2]).powi(2)).sqrt();
        }
        sum / (a.len() / 3) as f64
    };
    // The hammer heads against the anvils' faces at every frame: the lowest the head comes over its face's top, and
    // the head's middle over the face at each blow.
    let strikes = |c: &mut Core| -> Vec<f64> {
        let mut gaps = Vec::new();
        for p in ["master", "apprentice"] {
            let face = num(c, &format!("xform -q -ws -bb {p}AnvilFace;"));
            let mut lowest = f64::MAX;
            for t in 1..=96 {
                c.mel_checked(&format!("currentTime {t};")).unwrap();
                let h = num(c, &format!("xform -q -ws -bb {p}HammerHead;"));
                let (x, z) = ((h[0] + h[3]) / 2.0, (h[2] + h[5]) / 2.0);
                let over = x > face[0] && x < face[3] && z > face[2] && z < face[5];
                if over {
                    lowest = lowest.min(h[1] - face[4]);
                }
                if [12, 36, 60, 84].contains(&t) {
                    assert!(over, "{p}'s hammer misses its anvil at frame {t}: head {h:?}, face {face:?}");
                    assert!((h[1] - face[4]).abs() < 0.05, "{p}'s hammer does not meet its anvil at frame {t}: {} over", h[1] - face[4]);
                }
            }
            assert!(lowest > -0.05, "{p}'s hammer goes {lowest} into its anvil");
            gaps.push(lowest);
        }
        gaps
    };
    let frames = [1, 6, 12, 16, 25, 30, 36, 48, 60, 72, 84, 90];
    let mut c = Core::new();
    let before = c.log.len();
    c.mel_checked(&format!("file -f -o \"{path}\";")).unwrap();
    // The wrong way first: straight to the last frame and back.
    c.mel_checked("currentTime 96; currentTime 1;").unwrap();
    let dx = apart(&mut c);
    assert!(dx > 4.0, "the smiths stand {dx} apart");
    let learned: Vec<f64> = frames.iter().map(|&t| off(&mut c, t, dx)).collect();
    c.mel_checked("setAttr learnedSwing.envelope 0;").unwrap();
    let plain: Vec<f64> = frames.iter().map(|&t| off(&mut c, t, dx)).collect();
    c.mel_checked("setAttr learnedSwing.envelope 1;").unwrap();
    let (l, p) = (learned.iter().sum::<f64>() / learned.len() as f64, plain.iter().sum::<f64>() / plain.len() as f64);
    // The master's muscles move his arm's points by about 0.02 on average (the arm is 0.56 thick), more at the bulge.
    assert!(p > 0.01, "the master's muscles hardly show: plain skin off by {p}");
    assert!(l < p * 0.1, "the learned deformer does not follow the master: off by {l} against {p} for the plain skin");
    strikes(&mut c);
    // Twice the same.
    let again: Vec<f64> = frames.iter().map(|&t| off(&mut c, t, dx)).collect();
    for (a, b) in learned.iter().zip(&again) {
        assert!((a - b).abs() < 1e-6, "played twice: {learned:?} then {again:?}");
    }
    // The questions are not run: the sign's picture needs a model that is not here, and asking says so and changes
    // nothing in the scene.
    let nodes = c.mel("ls;").as_array().map_or(0, Vec::len);
    let models = std::env::temp_dir().join(format!("aztek_smith_models_{}", std::process::id()));
    std::env::set_var("AZTEK_MODELS", &models);
    assert!(c.mel_checked("mlRun -wait signPainting;").is_err(), "a picture ran with no model");
    assert_eq!(c.mel("ls;").as_array().map_or(0, Vec::len), nodes, "a failed run changed the scene");
    assert_eq!(c.mel("getAttr signPicture.fileTextureName;").as_str(), Some("images/smithy_sign.png"));
    // Saved half way, with the deformer's envelope set and undone, then opened again and played.
    let dir = std::env::temp_dir().join(format!("aztek_smith_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let saved = dir.join("half_way.ma").to_string_lossy().replace('\\', "/");
    c.mel_checked("currentTime 48; setAttr learnedSwing.envelope 0.2; undo;").unwrap();
    c.mel_checked(&format!("file -rename \"{saved}\"; file -f -s -type \"mayaAscii\";")).unwrap();
    let mut d = Core::new();
    d.mel_checked(&format!("file -f -o \"{saved}\";")).unwrap();
    let reopened: Vec<f64> = frames.iter().map(|&t| off(&mut d, t, dx)).collect();
    for (a, b) in learned.iter().zip(&reopened) {
        assert!((a - b).abs() < 1e-4, "saved and opened again: {learned:?} then {reopened:?}");
    }
    strikes(&mut d);
    let said: Vec<String> = c.log[before..].iter().filter(|l| l.kind as i32 == 4).map(|l| l.text.clone()).collect();
    assert!(said.iter().all(|l| l.contains("mlRun")), "errors other than the run's: {said:?}");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&models);
}

/// Compute's example is planned as its story says and what runs here writes what it should. `tonight` (this machine)
/// caches the sails and the cart in four tasks, writes the set to USD, playblasts the shot once the cache is written,
/// writes notes after all three and publishes the playblast and the notes last; `finals` sends the two renders to four
/// machines over ssh, waits for an approval, then delivers. The cache, the set and the notes run here twice and write
/// the same; a render whose camera was deleted fails and says so; the scene is as it was after all of it. With the
/// built program (`AZTEK_BIN`) and `xvfb-run`, the whole of `tonight` runs for real, each task a process of its own.
#[test]
fn the_mill_overnight_plans_and_runs() {
    let _g = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let path = repo("examples/mantis/compute/the_mill_overnight.ma").to_string_lossy().replace('\\', "/");
    let strings = |v: Value| -> Vec<String> { v.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(str::to_string)).collect() };
    let mut c = Core::new();
    c.mel_checked(&format!("file -f -o \"{path}\";")).unwrap();
    // The network: every output, both jobs and both dispatchers, and nothing laid on anything else.
    let net = network(&c, &serde_json::json!({"context": "compute"}).to_string());
    let ids: Vec<&str> = net["nodes"].as_array().unwrap().iter().filter_map(|n| n["id"].as_str()).collect();
    for want in ["millCache", "setToUsd", "dailies", "notes", "toEditorial", "tonight", "thisMachine", "beauty", "sailsClose", "approved", "delivery", "finals", "renderMachines", "shotCam", "sailCam"] {
        assert!(ids.contains(&want), "{want} is not in the Compute context: {ids:?}");
    }
    assert_eq!(sitting_on_another(&net), None);
    // tonight, in the order the wires say.
    let tasks = strings(c.mel_checked("computePlan -tasks tonight").unwrap());
    assert_eq!(tasks, TONIGHT_TASKS, "{tasks:?}");
    let after = strings(c.mel_checked("computePlan -after tonight").unwrap());
    assert_eq!(after, TONIGHT_AFTER, "{after:?}");
    // finals: the shot in tasks of 8, the close look every fourth frame, then the wait and the delivery; over ssh.
    // A task is 8 frames written, so the close look's tasks are 8 frames of every fourth.
    let mut want: Vec<String> = (0..12).map(|k| format!("beauty {} {} 1", k * 8 + 1, k * 8 + 8)).collect();
    want.extend(["sailsClose 1 29 4", "sailsClose 33 61 4", "sailsClose 65 93 4", "approved 0 0 1", "delivery 0 0 1"].map(String::from));
    assert_eq!(strings(c.mel_checked("computePlan -tasks finals").unwrap()), want);
    let plan = c.mel_checked("computePlan finals").unwrap().to_string();
    for host in ["render01", "render02", "render03", "render04"] {
        assert!(plan.contains(&format!("ssh {host}")), "{host} is not in the plan: {plan}");
    }
    let changed = c.mel_checked("file -q -modified").unwrap();

    // Run here in a project of its own: the cache, the set and the notes. Twice, and the second writes the same.
    let dir = std::env::temp_dir().join(format!("aztek_mill_overnight_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let project = dir.to_string_lossy().replace('\\', "/");
    c.mel_checked(&format!("workspace -openWorkspace \"{project}\";")).unwrap();
    let mut first = Vec::new();
    for round in 0..2 {
        let written = strings(c.mel_checked("outputRun millCache setToUsd notes").unwrap());
        let names: Vec<String> = written.iter().map(|w| w.rsplit('/').next().unwrap_or("").to_string()).collect();
        assert_eq!(names, ["millCache.abc", "mill_set.usda", "notes.txt"], "round {round}: {written:?}");
        for w in &written {
            assert!(Path::new(w).is_file() && std::fs::metadata(w).unwrap().len() > 0, "round {round}: {w} is not written");
        }
        let usd = std::fs::read_to_string(&written[1]).unwrap();
        for part in ["millTower", "sailCanvas1", "barnWall", "fencePost10", "treeLeaves", "laneFloor"] {
            assert!(usd.contains(part), "the set's USD has no {part}");
        }
        assert!(!usd.contains("cartBoard"), "the cart is cached, not in the set");
        let notes = std::fs::read_to_string(&written[2]).unwrap();
        assert!(notes.starts_with("the mill, frames 1 to 96\n") && notes.contains("cache/millCache.abc") && notes.contains("scenes/mill_set.usda"), "{notes}");
        if round == 0 {
            first = written;
        } else {
            assert_eq!(written, first, "the second run writes where the first did");
        }
    }
    // The wrong ways: the close look's camera gone, the publish with nothing of its outputs written yet, the job of
    // the playblast with no display and no program to draw it. Each says why; none takes anything else down.
    c.mel_checked("delete sailCam;").unwrap();
    assert!(c.mel_checked("outputRun sailsClose").is_err(), "a render through a camera that is gone runs");
    c.mel_checked("undo;").unwrap();
    assert_eq!(c.mel_checked("objExists sailCam").unwrap(), serde_json::json!(true));
    // The scene is as it was: the runs changed nothing in it, and the cart still rolls.
    assert_eq!(c.mel_checked("file -q -modified").unwrap(), changed);
    c.mel_checked("currentTime 96;").unwrap();
    let x = c.mel_checked("getAttr cart.tx").unwrap().as_f64().unwrap();
    assert!((x - 14.0).abs() < 1e-6, "the cart ends at {x}");
    // The whole of tonight for real: eight tasks, the playblast drawn by a process of its own, the publish last.
    let bin = std::env::var("AZTEK_BIN").ok().filter(|b| Path::new(b).is_file() && !b.ends_with(".sh"));
    let xvfb = std::process::Command::new("xvfb-run").arg("--help").output().is_ok();
    if let (Some(bin), true) = (bin, xvfb) {
        c.mel_checked(&format!("setAttr -type \"string\" thisMachine.program \"{}\";", bin.replace('\\', "/"))).unwrap();
        let run = c.mel_checked("computeRun tonight").unwrap().as_str().unwrap().to_string();
        let record: Value = serde_json::from_str(&std::fs::read_to_string(Path::new(&run).join("run.json")).unwrap()).unwrap();
        assert_eq!(record["exitCodes"], serde_json::json!([0, 0, 0, 0, 0, 0, 0, 0]), "{record}");
        let v1 = dir.join("publish/dailies/v001");
        let frames = std::fs::read_dir(&v1).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().ends_with(".png")).count();
        assert_eq!(frames, 24, "every fourth frame of 96 is published");
        let notes = std::fs::read_to_string(v1.join("notes.txt")).unwrap();
        assert!(notes.contains("cache/millCache.73-96.abc") && notes.contains("movies/dailies/mill.0093.png"), "{notes}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// `tonight`'s tasks: the cache in four of 24 frames, then one each for the set, the playblast, the notes and the publish.
const TONIGHT_TASKS: [&str; 8] = ["millCache 1 24 1", "millCache 25 48 1", "millCache 49 72 1", "millCache 73 96 1", "setToUsd 1 1 1", "dailies 1 96 4", "notes 1 96 1", "toEditorial 0 0 1"];
/// What each of them waits for: the playblast for the cache, the notes for all before them, the publish for those two.
const TONIGHT_AFTER: [&str; 8] = ["", "", "", "", "", "0 1 2 3", "0 1 2 3 4 5", "5 6"];

/// The scenes File > Examples > Browse shows: every `.ma` under `examples/` but those a reference reads (`ref_`) and
/// the folders of tools and scripts.
fn gallery_scenes() -> Vec<PathBuf> {
    let root = repo("examples");
    let mut out = scenes(&root);
    for (folder, dir) in folders(&root) {
        let first = folder.split('/').next().unwrap_or("");
        if ["tools", "scripts", "textures"].contains(&first) {
            continue;
        }
        out.extend(scenes(&dir));
    }
    out.retain(|p| !p.file_name().unwrap().to_string_lossy().starts_with("ref_"));
    out
}

/// What `name.txt` beside a scene says: `key: value` lines, as examples.h in the app reads them.
fn about(p: &Path) -> Option<Vec<(String, String)>> {
    let text = std::fs::read_to_string(p.with_extension("txt")).ok()?;
    Some(text.lines().filter_map(|l| l.split_once(':')).map(|(k, v)| (k.trim().to_lowercase(), v.trim().to_string())).collect())
}

/// Every example in the gallery has its picture (`name.thumb.png`, made from the scene by
/// `examples/tools/make_example_thumbnails.sh`) and its words (`name.txt`: a title and a line or two of text). A
/// picture is 16 by 9, at least the size the gallery shows, and shows something: not one flat tone. An example with
/// no picture fails here by name (srlegrand, 15/12/2026).
#[test]
fn every_example_has_a_picture_and_words() {
    let mut problems = Vec::new();
    let mut orders = std::collections::HashMap::new();
    let all = gallery_scenes();
    assert!(all.len() > 10, "the gallery found {} examples", all.len());
    for p in &all {
        let name = p.strip_prefix(repo("examples")).unwrap_or(p).to_string_lossy().replace('\\', "/");
        let thumb = p.with_extension("thumb.png");
        match image::open(&thumb) {
            Err(e) => problems.push(format!("{name}: no picture ({}: {e})", thumb.file_name().unwrap().to_string_lossy())),
            Ok(img) => {
                let (w, h) = (img.width(), img.height());
                if w < 320 || h < 180 || (w * 9).abs_diff(h * 16) > w / 20 {
                    problems.push(format!("{name}: its picture is {w} by {h}, not 16 by 9 at 320 by 180 or more"));
                }
                let grey = img.to_luma8();
                let n = grey.pixels().len() as f64;
                let mean = grey.pixels().map(|q| q[0] as f64).sum::<f64>() / n;
                let spread = (grey.pixels().map(|q| (q[0] as f64 - mean).powi(2)).sum::<f64>() / n).sqrt();
                if spread < 5.0 {
                    problems.push(format!("{name}: its picture is one flat tone (spread {spread:.1})"));
                }
            }
        }
        match about(p) {
            None => problems.push(format!("{name}: no {}", p.with_extension("txt").file_name().unwrap().to_string_lossy())),
            Some(keys) => {
                let get = |k: &str| keys.iter().filter(|(key, _)| key == k).map(|(_, v)| v.clone()).collect::<Vec<_>>().join(" ");
                if get("title").is_empty() {
                    problems.push(format!("{name}: its words have no title"));
                }
                let text = get("text");
                if text.is_empty() || text.len() > 170 {
                    problems.push(format!("{name}: its text is {} characters, not a line or two", text.len()));
                }
                if let Some(o) = keys.iter().find(|(k, _)| k == "order").map(|(_, v)| v.clone()) {
                    match o.parse::<u32>() {
                        Err(_) => problems.push(format!("{name}: order {o} is not a number")),
                        Ok(o) => {
                            if let Some(other) = orders.insert(o, name.clone()) {
                                problems.push(format!("{name}: order {o} is {other}'s too"));
                            }
                        }
                    }
                }
            }
        }
    }
    // Nothing beside the scenes that no scene is for: a picture or words left behind by a renamed example.
    let mut todo = vec![repo("examples")];
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                todo.push(p);
                continue;
            }
            let s = p.to_string_lossy().to_string();
            let scene = if let Some(stem) = s.strip_suffix(".thumb.png") { PathBuf::from(format!("{stem}.ma")) } else { continue };
            if !all.contains(&scene) {
                problems.push(format!("{s}: no example is named for it"));
            }
        }
    }
    assert!(problems.is_empty(), "{} of {} examples:\n{}", problems.len(), all.len(), problems.join("\n"));
}

/// The gallery and the Welcome screen open a Mantis example into the context its folder is named for. They read
/// that from `example_context` in `app/src/examples.cpp`, which has to name every folder under `examples/mantis/`
/// with the context's key and name nothing else, or an example would open into the wrong context or none.
#[test]
fn the_interface_opens_each_mantis_folder_into_its_context() {
    let source = std::fs::read_to_string(repo("app/src/examples.cpp")).expect("app/src/examples.cpp");
    let start = source.find("QString example_context(").expect("example_context in examples.cpp");
    let body = &source[start..start + source[start..].find("\n}").expect("the end of example_context")];
    // Its table: {"mantis/<folder>", "<key>"} pairs.
    let mut table = std::collections::BTreeMap::new();
    let mut rest = body;
    while let Some(at) = rest.find("{\"mantis/") {
        rest = &rest[at + 2..];
        let folder = rest[..rest.find('"').unwrap()].trim_start_matches("mantis/").to_string();
        let after = &rest[rest.find(',').unwrap()..];
        let q = after.find('"').unwrap() + 1;
        let key = after[q..q + after[q..].find('"').unwrap()].to_string();
        table.insert(folder, key);
    }
    let mut problems = Vec::new();
    let root = repo("examples/mantis");
    let mut on_disk = Vec::new();
    for e in std::fs::read_dir(&root).unwrap().flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if !e.path().is_dir() || scenes(&e.path()).is_empty() {
            continue;
        }
        on_disk.push(name.clone());
        match (context_of(&name), table.get(&name)) {
            (Some(want), Some(got)) if want == got => {}
            (want, got) => problems.push(format!("examples/mantis/{name}: the interface opens it into {got:?}, its context is {want:?}")),
        }
    }
    for folder in table.keys() {
        if !on_disk.contains(folder) {
            problems.push(format!("examples.cpp names mantis/{folder}, which holds no example"));
        }
    }
    assert!(!on_disk.is_empty(), "no folder of examples under {}", root.display());
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// `the_last_act`: each light lights its own part of the stage, the follow spot follows the king, and the links come
/// back from a save as they went in.
#[test]
fn the_last_act_lights_each_part() {
    let _g = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let path = repo("examples/mantis/lighting/the_last_act.ma").to_string_lossy().replace('\\', "/");
    let mut c = Core::new();
    c.mel_checked(&format!("file -f -o \"{path}\";")).unwrap();
    let lit = |c: &mut Core, light: &str| -> Vec<String> {
        let mut v: Vec<String> = c.mel_checked(&format!("lightlink -q -light {light} -shapes 0 -sets 0;")).unwrap().as_array().unwrap().iter().map(|x| x.as_str().unwrap().rsplit('|').next().unwrap().to_string()).collect();
        v.sort();
        v
    };
    let n = lit(&mut c, "followSpot");
    assert_eq!(n, vec!["kingCrown", "kingHead", "kingRobe"]);
    let all = c.mel_checked("ls -type mesh -noIntermediate;").unwrap().as_array().unwrap().len();
    let v = network(&c, r#"{"context": "lighting"}"#);
    let info = |v: &Value, id: &str| v["nodes"].as_array().unwrap().iter().find(|n| n["id"] == id).unwrap_or_else(|| panic!("no {id}"))["info"].as_str().unwrap().to_string();
    assert!(info(&v, "followSpot").ends_with(&format!("lights 3 of {all}")), "{}", info(&v, "followSpot"));
    assert!(info(&v, "moonLight").ends_with(&format!("lights 2 of {all}")), "{}", info(&v, "moonLight"));
    assert!(info(&v, "houseLights").ends_with(&format!("lights 18 of {all}")), "{}", info(&v, "houseLights"));
    // Each light's own part, and the footlights kept from the backdrop, the moon and the house.
    assert_eq!(lit(&mut c, "moonLight"), vec!["backdropCloth", "paintedMoon"]);
    assert_eq!(lit(&mut c, "candleFlame").len(), 6);
    let foot = lit(&mut c, "footlights");
    assert!(!foot.iter().any(|o| o == "backdropCloth" || o == "paintedMoon" || o.starts_with("seat")), "{foot:?}");
    assert!(foot.iter().any(|o| o == "stageFloor") && foot.iter().any(|o| o == "kingRobe"), "{foot:?}");
    // The follow spot turns after the king as he walks.
    let ry = |c: &mut Core, t: i32| -> f64 {
        c.mel_checked(&format!("currentTime {t};")).unwrap();
        c.mel_checked("getAttr followSpot.rotateY;").unwrap().as_f64().unwrap()
    };
    let (a, b) = (ry(&mut c, 1), ry(&mut c, 96));
    assert!(a > 5.0 && b < -5.0, "the spot turns from the wings to the throne: {a} to {b}");
    // Saved and opened again, the links are the same.
    let dir = std::env::temp_dir().join(format!("aztek_last_act_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let saved = dir.join("the_last_act.ma").to_string_lossy().replace('\\', "/");
    c.mel_checked(&format!("file -rename \"{saved}\"; file -f -s -type \"mayaAscii\";")).unwrap();
    let mut d = Core::new();
    d.mel_checked(&format!("file -f -o \"{saved}\";")).unwrap();
    let v2 = network(&d, r#"{"context": "lighting"}"#);
    for l in ["followSpot", "moonLight", "footlights", "candleFlame", "houseLights", "sun"] {
        if v["nodes"].as_array().unwrap().iter().any(|n| n["id"] == l) {
            assert_eq!(info(&v, l), info(&v2, l), "{l}");
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}
