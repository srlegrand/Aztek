//! The Render View by render layer (Mantis, Lighting 6.1d4b): a layer chosen in the view renders without being left
//! current in the scene, interactive rendering follows the layer named, and a render of several layers keeps each
//! image in the view's list under its layer's name. Each also the wrong ways.

use std::time::{Duration, Instant};

use aztek_scene::harold::commands;
use aztek_scene::Session;
use serde_json::{json, Value};

fn run(s: &mut Session, name: &str, call: Value) -> Value {
    s.run(name, call).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn set(s: &mut Session, plug: &str, v: Value) {
    run(s, "setAttr", json!({"args": [plug, v]}));
}

fn get(s: &mut Session, plug: &str) -> Value {
    run(s, "getAttr", json!({"args": [plug]}))
}

fn current(s: &mut Session) -> Value {
    run(s, "editRenderLayerGlobals", json!({"query": true, "queried": ["currentRenderLayer"]}))
}

fn switch(s: &mut Session, layer: &str) {
    run(s, "editRenderLayerGlobals", json!({"currentRenderLayer": layer}));
}

/// A ball and a box on a floor under a light, 24 by 24 at one sample; `ballPass` holds the ball and the light turned
/// up, `boxPass` the box and the light, `offPass` the floor and is not renderable. The default layer is current.
fn stage() -> Session {
    let mut s = Session::new();
    aztek_scene::cameras::make_defaults(&mut s.graph);
    run(&mut s, "polySphere", json!({"name": "ball"}));
    run(&mut s, "polyCube", json!({"name": "box"}));
    run(&mut s, "move", json!({"args": [2.0, 0.0, 0.0, "box"]}));
    run(&mut s, "polyPlane", json!({"name": "floor", "width": 10, "height": 10}));
    run(&mut s, "move", json!({"args": [0.0, -1.0, 0.0, "floor"]}));
    run(&mut s, "pointLight", json!({"name": "key", "position": [0.0, 4.0, 4.0]}));
    set(&mut s, "defaultResolution.width", json!(24));
    set(&mut s, "defaultResolution.height", json!(24));
    set(&mut s, "defaultHaroldRenderOptions.AASamples", json!(1));
    run(&mut s, "createRenderLayer", json!({"args": ["ball", "key"], "name": "ballPass"}));
    run(&mut s, "createRenderLayer", json!({"args": ["box", "key"], "name": "boxPass"}));
    run(&mut s, "createRenderLayer", json!({"args": ["floor"], "name": "offPass"}));
    set(&mut s, "offPass.renderable", json!(0));
    switch(&mut s, "ballPass");
    run(&mut s, "editRenderLayerAdjustment", json!({"args": ["keyShape.intensity"]}));
    set(&mut s, "keyShape.intensity", json!(7.0));
    switch(&mut s, "defaultRenderLayer");
    s
}

fn status(s: &Session) -> Value {
    commands::status(s)
}

/// Waits for the running render, ticking the view's poll so a run of layers goes on. Ends when nothing is running
/// and no layer is left.
fn settle(s: &mut Session) {
    let t = Instant::now();
    loop {
        commands::tick(s);
        let st = status(s);
        if !st["running"].as_bool().unwrap() && st["layersLeft"].as_array().unwrap().is_empty() && !s.extras.harold.keep_by_layer {
            return;
        }
        assert!(t.elapsed() < Duration::from_secs(120), "the render did not end: {st}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The beauty's sum over the image.
fn total(s: &Session) -> f32 {
    let (_, _, px) = commands::image(s, "RGBA", None).expect("an image");
    px.iter().map(|p| p.x + p.y + p.z).sum()
}

fn render_in_view(s: &mut Session, layer: Option<&str>) -> f32 {
    let mut call = json!({"async": true, "camera": "persp"});
    if let Some(l) = layer {
        call["renderLayer"] = json!(l);
    }
    run(s, "hrender", call);
    settle(s);
    total(s)
}

fn snapshot_names(s: &Session) -> Vec<String> {
    s.extras.harold.snapshots.iter().map(|x| x.name.clone()).collect()
}

#[test]
fn a_layer_renders_in_the_view_without_being_left_current() {
    let mut s = stage();
    s.mark_saved();
    let steps = s.graph.undo_stack().undo_count();
    let master = render_in_view(&mut s, None);
    assert_eq!(status(&s)["layer"], json!("masterLayer"));
    let ball = render_in_view(&mut s, Some("ballPass"));
    assert_eq!(status(&s)["layer"], json!("ballPass"));
    // The default layer stays current with its own values, and the scene is not changed by it.
    assert_eq!(current(&mut s), json!("defaultRenderLayer"));
    assert_eq!(get(&mut s, "keyShape.intensity"), json!(1.0));
    assert!(!s.is_modified(), "rendering a layer in the view left the scene modified");
    assert_eq!(s.graph.undo_stack().undo_count(), steps, "rendering a layer in the view left something to undo");
    // What the layer renders is what it renders made current: its members alone, its light turned up.
    assert!((master - ball).abs() > master * 0.05, "the layer rendered as the default layer: {master} {ball}");
    switch(&mut s, "ballPass");
    let made_current = render_in_view(&mut s, None);
    assert!((made_current - ball).abs() <= ball * 0.02, "{made_current} {ball}");
    // Made current, the layer it names renders as it is: nothing switched.
    let again = render_in_view(&mut s, Some("ballPass"));
    assert!((again - ball).abs() <= ball * 0.02);
    // And the default layer by its file name from inside another layer.
    let back = render_in_view(&mut s, Some("masterLayer"));
    assert!((back - master).abs() <= master * 0.02, "{back} {master}");
    assert_eq!(current(&mut s), json!("ballPass"));
    assert_eq!(get(&mut s, "keyShape.intensity"), json!(7.0));
}

#[test]
fn interactive_rendering_follows_the_layer_named() {
    let mut s = stage();
    run(&mut s, "hrender", json!({"ipr": "start", "camera": "persp", "renderLayer": "boxPass"}));
    assert_eq!(status(&s)["layer"], json!("boxPass"));
    // The switch there and back is not a change of the scene: the poll does not start it again on its own.
    for _ in 0..5 {
        assert!(!commands::tick(&mut s), "IPR restarted with nothing changed");
    }
    set(&mut s, "box.translateY", json!(0.5));
    assert!(commands::tick(&mut s), "IPR did not restart after an edit");
    assert_eq!(status(&s)["layer"], json!("boxPass"));
    assert_eq!(current(&mut s), json!("defaultRenderLayer"));
    run(&mut s, "hrender", json!({"ipr": "stop"}));
    // IPR renders one layer: every renderable one, or a name that is no layer, is refused and nothing starts.
    let e = s.run("hrender", json!({"ipr": "start", "renderLayer": "on"})).unwrap_err();
    assert!(e.to_string().contains("one at a time"), "{e}");
    let e = s.run("hrender", json!({"ipr": "start", "renderLayer": "nothingHere"})).unwrap_err();
    assert!(e.to_string().contains("nothingHere is not a render layer"), "{e}");
    assert!(!status(&s)["ipr"].as_bool().unwrap());
}

#[test]
fn every_renderable_layer_renders_in_turn_each_kept_under_its_name() {
    let mut s = stage();
    s.mark_saved();
    run(&mut s, "hrender", json!({"async": true, "camera": "persp", "renderLayer": "on"}));
    assert_eq!(status(&s)["layer"], json!("masterLayer"));
    assert_eq!(status(&s)["layersLeft"], json!(["ballPass", "boxPass"]));
    settle(&mut s);
    assert_eq!(snapshot_names(&s), ["masterLayer", "ballPass", "boxPass"]);
    let layers: Vec<Value> = status(&s)["snapshots"].as_array().unwrap().iter().map(|x| x["layer"].clone()).collect();
    assert_eq!(layers, [json!("masterLayer"), json!("ballPass"), json!("boxPass")]);
    assert!(status(&s)["snapshots"][1]["info"].as_str().unwrap().contains("ballPass"));
    // Each kept image is its layer's: they differ.
    let sums: Vec<f32> = (0..3).map(|k| commands::image(&s, "RGBA", Some(k)).unwrap().2.iter().map(|p| p.x + p.y + p.z).sum()).collect();
    assert!((sums[0] - sums[1]).abs() > 1.0 && (sums[1] - sums[2]).abs() > 1.0, "{sums:?}");
    assert_eq!(current(&mut s), json!("defaultRenderLayer"));
    assert!(!s.is_modified());
    // Named, in the order given; done again, kept again.
    run(&mut s, "hrender", json!({"async": true, "camera": "persp", "renderLayer": "boxPass, ballPass"}));
    settle(&mut s);
    assert_eq!(snapshot_names(&s)[3..], ["boxPass", "ballPass"]);
    // Waited for: the images written, one a layer, each in its layer's folder, and kept.
    let dir = std::env::temp_dir().join(format!("aztek_view_layers_wait_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    set(&mut s, "defaultRenderGlobals.imageFilePrefix", json!(format!("{}/<Scene>", dir.display())));
    let files = run(&mut s, "hrender", json!({"camera": "persp", "renderLayer": "ballPass,masterLayer"}));
    let files: Vec<String> = files.as_array().unwrap().iter().map(|f| f.as_str().unwrap().to_string()).collect();
    assert_eq!(files.len(), 2);
    assert!(files[0].contains("/ballPass/") && files[1].contains("/masterLayer/"), "{files:?}");
    for f in &files {
        assert!(std::path::Path::new(f).exists(), "{f}");
    }
    assert_eq!(snapshot_names(&s)[5..], ["ballPass", "masterLayer"]);
    // One layer waited for gives its file alone and keeps nothing.
    let one = run(&mut s, "hrender", json!({"camera": "persp", "renderLayer": "boxPass"}));
    assert!(one.as_str().unwrap().contains("/boxPass/"), "{one}");
    assert_eq!(snapshot_names(&s).len(), 7);
    assert_eq!(current(&mut s), json!("defaultRenderLayer"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_run_of_layers_the_wrong_ways() {
    let mut s = stage();
    // A name that is no layer starts nothing and leaves the scene as it was.
    let e = s.run("hrender", json!({"async": true, "camera": "persp", "renderLayer": "ballPass,ball"})).unwrap_err();
    assert!(e.to_string().contains("ball is not a render layer"), "{e}");
    assert!(status(&s)["layer"].as_str().unwrap().is_empty());
    assert_eq!(current(&mut s), json!("defaultRenderLayer"));
    // A camera that is not there fails the layer; the current layer and its values are back.
    assert!(s.run("hrender", json!({"async": true, "camera": "noSuchCamera", "renderLayer": "ballPass"})).is_err());
    assert_eq!(current(&mut s), json!("defaultRenderLayer"));
    assert_eq!(get(&mut s, "keyShape.intensity"), json!(1.0));
    // Stopped half way: no layer after the running one, and nothing kept.
    run(&mut s, "hrender", json!({"async": true, "camera": "persp", "renderLayer": "on"}));
    run(&mut s, "hrender", json!({"ipr": "stop"}));
    settle(&mut s);
    assert!(snapshot_names(&s).is_empty(), "{:?}", snapshot_names(&s));
    // A render started over a run ends the run.
    run(&mut s, "hrender", json!({"async": true, "camera": "persp", "renderLayer": "on"}));
    run(&mut s, "hrender", json!({"async": true, "camera": "persp"}));
    settle(&mut s);
    assert!(snapshot_names(&s).is_empty());
    // A layer deleted while it waits its turn ends the run with a line; what was rendered is kept.
    run(&mut s, "hrender", json!({"async": true, "camera": "persp", "renderLayer": "on"}));
    run(&mut s, "delete", json!({"args": ["boxPass"]}));
    settle(&mut s);
    assert_eq!(snapshot_names(&s), ["masterLayer", "ballPass"]);
    let log = status(&s)["warnings"].to_string();
    assert!(log.contains("boxPass") && log.contains("not a render layer"), "{log}");
    assert_eq!(current(&mut s), json!("defaultRenderLayer"));
    // Removing every kept image while nothing runs, and a run with every layer not renderable.
    run(&mut s, "renderWindowEditor", json!({"args": ["renderView"], "edit": true, "removeAllImages": true}));
    set(&mut s, "ballPass.renderable", json!(0));
    set(&mut s, "defaultRenderLayer.renderable", json!(0));
    let e = s.run("hrender", json!({"async": true, "camera": "persp", "renderLayer": "on"})).unwrap_err();
    assert!(e.to_string().contains("no render layer is renderable"), "{e}");
}

#[test]
fn a_scene_without_layers_renders_its_default_layer_by_name() {
    let mut s = Session::new();
    aztek_scene::cameras::make_defaults(&mut s.graph);
    run(&mut s, "polySphere", json!({"name": "ball"}));
    set(&mut s, "defaultResolution.width", json!(16));
    set(&mut s, "defaultResolution.height", json!(16));
    set(&mut s, "defaultHaroldRenderOptions.AASamples", json!(1));
    let plain = render_in_view(&mut s, None);
    let named = render_in_view(&mut s, Some("masterLayer"));
    assert!((plain - named).abs() <= plain.max(1.0) * 0.02);
    assert_eq!(status(&s)["layer"], json!("masterLayer"));
    run(&mut s, "hrender", json!({"async": true, "camera": "persp", "renderLayer": "on"}));
    settle(&mut s);
    assert!(snapshot_names(&s).is_empty(), "one layer is not a run of layers");
}

#[test]
fn a_batch_render_of_every_layer_leaves_nothing_to_undo() {
    let mut s = stage();
    let dir = std::env::temp_dir().join(format!("aztek_view_layers_batch_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    set(&mut s, "defaultHaroldDriver.ai_translator", json!("png"));
    set(&mut s, "defaultRenderGlobals.imageFilePrefix", json!(format!("{}/<Scene>", dir.display())));
    switch(&mut s, "boxPass");
    s.mark_saved();
    let steps = s.graph.undo_stack().undo_count();
    let files = run(&mut s, "hrender", json!({"batch": true, "camera": "persp"}));
    assert_eq!(files.as_array().unwrap().len(), 3);
    assert!(!s.is_modified(), "a batch render left the scene modified");
    assert_eq!(s.graph.undo_stack().undo_count(), steps, "a batch render left something to undo");
    assert_eq!(current(&mut s), json!("boxPass"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_render_setups_layer_renders_in_the_view_by_its_own_name() {
    let mut s = Session::new();
    aztek_scene::cameras::make_defaults(&mut s.graph);
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/unit_scenes/lighting/a_render_setup_of_two_layers.ma");
    aztek_scene::ma_file::open_scene(&mut s, file.to_str().unwrap()).unwrap();
    set(&mut s, "defaultResolution.width", json!(16));
    set(&mut s, "defaultResolution.height", json!(16));
    set(&mut s, "defaultHaroldRenderOptions.AASamples", json!(1));
    let before = current(&mut s);
    s.mark_saved();
    let steps = s.graph.undo_stack().undo_count();
    run(&mut s, "hrender", json!({"async": true, "camera": "shotCam", "renderLayer": "on"}));
    settle(&mut s);
    assert_eq!(snapshot_names(&s), ["masterLayer", "beauty", "shadow"]);
    render_in_view(&mut s, Some("rs_shadow"));
    assert_eq!(status(&s)["layer"], json!("shadow"));
    assert_eq!(current(&mut s), before);
    assert!(!s.is_modified(), "rendering a setup's layers in the view left the scene modified");
    assert_eq!(s.graph.undo_stack().undo_count(), steps);
}
