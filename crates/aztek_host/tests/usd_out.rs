//! `azUsdOut`: a USD export of the scene as an output of the Compute context.

use aztek_host::context_graph::{connect_options, network};
use aztek_host::Core;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// The time slider and the project are one per process.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

fn strings(v: &Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().map(|x| x.as_str().unwrap_or("").to_string()).collect()).unwrap_or_default()
}

fn slash(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

fn project(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("aztek-usd-out-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A box moving from 0 to 9 in X over frames 1 to 10 and a ball standing still, in a project of their own, at frame 4.
fn scene(c: &mut Core, name: &str) -> PathBuf {
    let dir = project(name);
    c.mel_checked(&format!(
        "workspace -openWorkspace \"{}\"; polyCube -n box; setKeyframe -t 1 -v 0 box.tx; setKeyframe -t 10 -v 9 box.tx; keyTangent -itt linear -ott linear box.tx; \
         polySphere -n ball; playbackOptions -min 1 -max 10; currentTime 4; createNode -n stage azUsdOut; setAttr stage.defaultUSDFormat 1;",
        slash(&dir)
    ))
    .unwrap();
    dir
}

/// Files left behind by a write that was not moved into place.
fn leftovers(dir: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                todo.push(p);
            } else if p.to_string_lossy().contains(".writing-") {
                found.push(slash(&p));
            }
        }
    }
    found
}

/// Whether the first translate written is (x, 0, 0), to the last places of a double.
fn at_x(text: &str, x: f64) -> bool {
    let Some(i) = text.find("xformOp:translate = (") else { return false };
    let rest = &text[i + "xformOp:translate = (".len()..];
    rest.split(',').next().and_then(|v| v.trim().parse::<f64>().ok()).is_some_and(|v| (v - x).abs() < 1e-9)
}

fn run(c: &mut Core, node: &str) -> String {
    let files = strings(&c.mel_checked(&format!("outputRun {node}")).unwrap());
    assert_eq!(files.len(), 1, "{files:?}");
    std::fs::read_to_string(&files[0]).unwrap()
}

#[test]
fn the_whole_scene_goes_static_to_the_scenes_folder_at_the_current_time() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = scene(&mut c, "static");
    let files = strings(&c.mel_checked("outputRun stage").unwrap());
    // Empty file: <node>.usd in the folder of the project's scene rule, where the export dialog starts.
    assert_eq!(files, vec![format!("{}/scenes/stage.usd", slash(&dir))]);
    let text = std::fs::read_to_string(&files[0]).unwrap();
    assert!(text.starts_with("#usda"), "defaultUSDFormat usda: {}", &text[..40.min(text.len())]);
    assert!(text.contains("\"box\"") && text.contains("\"ball\""), "{text}");
    // One sample, at frame 4: the box is at 3, and nothing is sampled over time.
    assert!(!text.contains("timeSamples"), "{text}");
    assert!(at_x(&text, 3.0), "{text}");
    assert_eq!(c.mel_checked("currentTime -q").unwrap().as_f64(), Some(4.0));
    // Frames given to a static export: one sample at their first, and the time put back.
    let text = std::fs::read_to_string(&strings(&c.mel_checked("outputRun -frames \"7 9\" stage").unwrap())[0]).unwrap();
    assert!(at_x(&text, 6.0) && !text.contains("timeSamples"), "{text}");
    assert_eq!(c.mel_checked("currentTime -q").unwrap().as_f64(), Some(4.0));
    // usdc: the binary encoding.
    c.mel_checked("setAttr stage.defaultUSDFormat 0;").unwrap();
    let bytes = std::fs::read(&files[0]).unwrap();
    let again = strings(&c.mel_checked("outputRun stage").unwrap());
    assert_eq!(again, files);
    let bytes_now = std::fs::read(&files[0]).unwrap();
    assert_ne!(bytes, bytes_now);
    assert!(bytes_now.starts_with(b"PXR-USDC"));
    assert!(leftovers(&dir).is_empty(), "{:?}", leftovers(&dir));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn animation_writes_the_range_into_one_file() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = scene(&mut c, "animated");
    c.mel_checked("setAttr stage.animation 1;").unwrap();
    let text = run(&mut c, "stage");
    assert!(text.contains("timeSamples") && text.contains("startTimeCode = 1") && text.contains("endTimeCode = 10"), "{text}");
    // Its own frames, with the time slider off; and -frames over them.
    c.mel_checked("setAttr stage.useTimeSlider 0; setAttr stage.startFrame 2; setAttr stage.endFrame 6; setAttr stage.byFrame 2;").unwrap();
    let text = run(&mut c, "stage");
    assert!(text.contains("startTimeCode = 2") && text.contains("endTimeCode = 6"), "{text}");
    assert!(text.contains("4: (") && !text.contains("3: (") && !text.contains("5: ("), "a sample every second frame: {text}");
    let text = strings(&c.mel_checked("outputRun -frames \"5 8\" stage").unwrap());
    let text = std::fs::read_to_string(&text[0]).unwrap();
    assert!(text.contains("startTimeCode = 5") && text.contains("endTimeCode = 8"), "{text}");
    assert_eq!(c.mel_checked("currentTime -q").unwrap().as_f64(), Some(4.0));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn objects_wired_or_named_are_what_is_exported() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = scene(&mut c, "objects");
    c.mel_checked("setAttr -type \"string\" stage.objectNames \"ball\";").unwrap();
    let text = run(&mut c, "stage");
    assert!(text.contains("\"ball\"") && !text.contains("\"box\""), "{text}");
    // Wired wins over named.
    c.mel_checked("connectAttr -na box.message stage.objects;").unwrap();
    let text = run(&mut c, "stage");
    assert!(text.contains("\"box\"") && !text.contains("\"ball\""), "{text}");
    // A name that is not in the scene is an error that names it, and the file written before is left as it was.
    c.mel_checked("disconnectAttr box.message stage.objects[0]; setAttr -type \"string\" stage.objectNames \"ball nothing\";").unwrap();
    let file = dir.join("scenes/stage.usd");
    let before = std::fs::read(&file).unwrap();
    let e = c.mel_checked("outputRun stage").unwrap_err();
    assert!(e.contains("stage: No object matches name: nothing"), "{e}");
    assert_eq!(std::fs::read(&file).unwrap(), before);
    assert!(leftovers(&dir).is_empty());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_exporters_options_are_attributes_and_the_options_string_wins() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = scene(&mut c, "options");
    // The exporter's defaults: merged prims, materials under Looks.
    let text = run(&mut c, "stage");
    assert!(!text.contains("\"boxShape\""), "{text}");
    assert!(text.contains("\"Looks\""), "{text}");
    c.mel_checked("setAttr stage.mergeTransformAndShape 0; setAttr -type \"string\" stage.materialsScopeName \"Mtl\"; setAttr -type \"string\" stage.rootPrim \"world\"; setAttr stage.rootPrimType 1;").unwrap();
    let text = run(&mut c, "stage");
    assert!(text.contains("\"boxShape\""), "{text}");
    assert!(text.contains("\"Mtl\"") && !text.contains("\"Looks\""), "{text}");
    assert!(text.contains("def Xform \"world\""), "{text}");
    c.mel_checked("setAttr stage.exportMaterials 0;").unwrap();
    assert!(!run(&mut c, "stage").contains("\"Mtl\""));
    // The options string, in the export dialog's words, over the attributes; short names too.
    c.mel_checked("setAttr -type \"string\" stage.options \"mergeTransformAndShape=1;k=component;upAxis=z\";").unwrap();
    let text = run(&mut c, "stage");
    assert!(!text.contains("\"boxShape\""), "{text}");
    assert!(text.contains("kind = \"component\""), "{text}");
    assert!(text.contains("upAxis = \"Z\""), "{text}");
    // A name the exporter does not take is left out with a warning, and the rest is written.
    c.mel_checked("setAttr -type \"string\" stage.options \"exportBananas=1;kind=assembly\";").unwrap();
    assert!(run(&mut c, "stage").contains("kind = \"assembly\""));
    // The file and what is exported are the node's own.
    c.mel_checked("setAttr -type \"string\" stage.options \"file=/elsewhere.usd\";").unwrap();
    let e = c.mel_checked("outputRun stage").unwrap_err();
    assert!(e.contains("stage: options sets file, which is the node's own"), "{e}");
    c.mel_checked("setAttr -type \"string\" stage.options \"selection=1\";").unwrap();
    assert!(c.mel_checked("outputRun stage").unwrap_err().contains("objectNames"));
    // An option that makes the exporter fail fails the output in the exporter's words, with nothing left behind.
    c.mel_checked("setAttr -type \"string\" stage.options \"exportRoots=[nothing]\";").unwrap();
    let e = c.mel_checked("outputRun stage").unwrap_err();
    assert!(e.starts_with("stage: ") && e.contains("nothing"), "{e}");
    assert!(leftovers(&dir).is_empty(), "{:?}", leftovers(&dir));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_file_that_cannot_be_written_is_an_error_and_the_old_one_stays() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = scene(&mut c, "wrong");
    // A name goes under the scenes folder, made when missing; a full path is used as written.
    c.mel_checked("setAttr -type \"string\" stage.file \"shots/a/set.usda\";").unwrap();
    assert_eq!(strings(&c.mel_checked("outputRun stage").unwrap()), vec![format!("{}/scenes/shots/a/set.usda", slash(&dir))]);
    let full = slash(&dir.join("elsewhere/set.usdc"));
    c.mel_checked(&format!("setAttr -type \"string\" stage.file \"{full}\";")).unwrap();
    assert_eq!(strings(&c.mel_checked("outputRun stage").unwrap()), vec![full.clone()]);
    assert!(std::fs::read(&full).unwrap().starts_with(b"PXR-USDC"), "a .usdc ending is binary whatever defaultUSDFormat says");
    // An ending that is no USD.
    c.mel_checked("setAttr -type \"string\" stage.file \"set.txt\";").unwrap();
    let e = c.mel_checked("outputRun stage").unwrap_err();
    assert!(e.contains("does not end in .usd"), "{e}");
    // A folder that cannot be made: a file stands where it would go.
    std::fs::write(dir.join("blocked"), "x").unwrap();
    c.mel_checked(&format!("setAttr -type \"string\" stage.file \"{}/blocked/set.usd\";", slash(&dir))).unwrap();
    let e = c.mel_checked("outputRun stage").unwrap_err();
    assert!(e.starts_with("stage: "), "{e}");
    // The node failing does not touch the scene: the objects and the time are as they were.
    assert_eq!(c.mel_checked("currentTime -q").unwrap().as_f64(), Some(4.0));
    assert_eq!(c.mel_checked("objExists box").unwrap(), json!(true));
    assert!(leftovers(&dir).is_empty(), "{:?}", leftovers(&dir));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_job_makes_one_task_of_it() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = scene(&mut c, "job");
    c.mel_checked(
        "createNode -n geo azCacheOut; connectAttr -na box.message geo.objects; createNode -n job azJob; setAttr job.chunkSize 4; \
         connectAttr -na geo.message job.outputs; connectAttr -na stage.message job.outputs; connectAttr -na geo.message stage.after;",
    )
    .unwrap();
    let tasks = |c: &mut Core| strings(&c.mel_checked("computePlan -tasks job").unwrap());
    // Static: one task at the current time, after the cache it waits for.
    assert_eq!(tasks(&mut c), vec!["geo 1 4 1", "geo 5 8 1", "geo 9 10 1", "stage 4 4 1"]);
    assert_eq!(strings(&c.mel_checked("computePlan -after job").unwrap()), vec!["", "", "", "0 1 2"]);
    // Animated: one task over its range, whatever the job's chunk.
    c.mel_checked("setAttr stage.animation 1;").unwrap();
    assert_eq!(tasks(&mut c), vec!["geo 1 4 1", "geo 5 8 1", "geo 9 10 1", "stage 1 10 1"]);
    let files = strings(&c.mel_checked("computeTask -index 3 job").unwrap());
    assert_eq!(files, vec![format!("{}/scenes/stage.usd", slash(&dir))]);
    let text = std::fs::read_to_string(&files[0]).unwrap();
    assert!(text.contains("startTimeCode = 1") && text.contains("endTimeCode = 10"), "{text}");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_compute_context_shows_it_and_a_wire_adds_an_object() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    c.mel_checked("polyCube -n box; polySphere -n ball; createNode -n stage azUsdOut; createNode -n job azJob;").unwrap();
    let node = |c: &Core, id: &str| network(c, &json!({"context": "compute"}).to_string())["nodes"].as_array().unwrap().iter().find(|n| n["id"] == id).cloned().unwrap();
    let n = node(&c, "stage");
    assert_eq!(n["type"], "azUsdOut");
    assert_eq!(n["info"], "the scene to stage.usd, static");
    assert_eq!(n["actions"][0], json!(["Run", "outputRun stage"]));
    assert!(n["button"].is_array());
    c.mel_checked("setAttr stage.animation 1; setAttr -type \"string\" stage.file \"/shots/set.usda\";").unwrap();
    assert_eq!(node(&c, "stage")["info"], "the scene to set.usda, the time slider's frames");
    c.mel_checked("setAttr stage.useTimeSlider 0; setAttr stage.startFrame 5; setAttr stage.endFrame 20;").unwrap();
    assert_eq!(node(&c, "stage")["info"], "the scene to set.usda, frames 5 to 20");
    // The Tab menu makes one; an object dropped on it is exported, once; it goes into a job as any output does.
    let net = network(&c, &json!({"context": "compute"}).to_string());
    assert!(net["tools"].as_array().unwrap().iter().any(|t| t[0] == "Outputs" && t[1] == "USD Export" && t[2] == "createNode azUsdOut"), "{}", net["tools"]);
    let opts = connect_options(&c, &json!({"context": "compute", "from": "box", "to": "stage"}).to_string());
    assert_eq!(opts[0], json!(["Export this object", "connectAttr -na box.message stage.objects"]));
    c.mel_checked(opts[0][1].as_str().unwrap()).unwrap();
    assert_eq!(node(&c, "stage")["info"], "1 object to set.usda, frames 5 to 20");
    let again = connect_options(&c, &json!({"context": "compute", "from": "box", "to": "stage"}).to_string());
    assert!(!again.as_array().unwrap().iter().any(|o| o[0] == "Export this object"), "{again}");
    let opts = connect_options(&c, &json!({"context": "compute", "from": "stage", "to": "job"}).to_string());
    assert_eq!(opts[0][1], "connectAttr -na stage.message job.outputs");
}

#[test]
fn the_node_comes_back_from_a_file_as_it_was() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = scene(&mut c, "file");
    c.mel_checked(&format!(
        "connectAttr -na ball.message stage.objects; setAttr stage.animation 1; setAttr stage.exportSkels 1; setAttr stage.exportUVs 0; \
         setAttr -type \"string\" stage.options \"filterTypes=[nurbsCurve];frameSample=[0,0.5]\"; setAttr stage.metersPerUnit 1; \
         file -rename \"{d}/kept.ma\"; file -type \"mayaAscii\"; file -save; file -f -new; file -f -open \"{d}/kept.ma\";",
        d = slash(&dir)
    ))
    .unwrap();
    assert_eq!(c.mel_checked("nodeType stage").unwrap(), json!("azUsdOut"));
    assert_eq!(c.mel_checked("getAttr stage.animation").unwrap(), json!(true));
    assert_eq!(c.mel_checked("getAttr stage.exportSkels").unwrap(), json!(1));
    assert_eq!(c.mel_checked("getAttr stage.exportUVs").unwrap(), json!(false));
    assert_eq!(c.mel_checked("getAttr stage.defaultUSDFormat").unwrap(), json!(1));
    assert_eq!(c.mel_checked("getAttr stage.metersPerUnit").unwrap(), json!(1.0));
    assert_eq!(c.mel_checked("getAttr stage.options").unwrap(), json!("filterTypes=[nurbsCurve];frameSample=[0,0.5]"));
    assert_eq!(strings(&c.mel_checked("listConnections stage.objects").unwrap()), vec!["ball"]);
    let text = run(&mut c, "stage");
    assert!(text.contains("metersPerUnit = 1") && text.contains("\"ball\"") && !text.contains("\"box\""), "{text}");
    let _ = std::fs::remove_dir_all(dir);
}
