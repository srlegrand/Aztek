//! Making and editing a stage's render settings (Lighting 6.1e3b): settings from the scene's own render settings and
//! camera, a product of the scene's AOVs, a settings or product prim's values changed, each one step of undo; and the
//! wrong ways, which change nothing.

use std::path::{Path, PathBuf};

use aztek_scene::session::Session;
use serde_json::{json, Value};

fn dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("aztek_stage_render_settings_edit_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// A red cube and a blue one, a dome, and a camera of the stage's own, with no render prims.
const STAGE: &str = r#"#usda 1.0
def Xform "World"
{
    def Cube "red"
    {
        double size = 2
        double3 xformOp:translate = (-1.5, 0, 0)
        uniform token[] xformOpOrder = ["xformOp:translate"]
        color3f[] primvars:displayColor = [(0.8, 0.05, 0.05)]
    }
    def Cube "blue"
    {
        double size = 2
        double3 xformOp:translate = (1.5, 0, 0)
        uniform token[] xformOpOrder = ["xformOp:translate"]
        color3f[] primvars:displayColor = [(0.05, 0.05, 0.8)]
    }
    def DomeLight "sky"
    {
        float inputs:intensity = 1
    }
    def Camera "shot"
    {
        float focalLength = 35
        float horizontalAperture = 36
        float verticalAperture = 24
        double3 xformOp:translate = (0, 0, 10)
        uniform token[] xformOpOrder = ["xformOp:translate"]
    }
    def Cube "notACamera"
    {
    }
}
"#;

/// A session with the stage, a scene camera `shotCam` 12 units back and 1 up with a 50 mm lens, the scene's render
/// size at 64 x 36 and an albedo AOV turned on.
fn session(d: &Path) -> (Session, String) {
    session_of(d, STAGE)
}

fn session_of(d: &Path, text: &str) -> (Session, String) {
    let mut s = Session::new();
    aztek_scene::cameras::make_defaults(&mut s.graph);
    aztek_usd::install(&mut s);
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let f = d.join(format!("stage{}.usda", N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    std::fs::write(&f, text).unwrap();
    s.run("mayaUsd_createStageFromFile", json!({"args": [f.to_string_lossy()]})).unwrap();
    let cam = s.run("camera", json!({"name": "shotCam"})).unwrap();
    let xf = cam[0].as_str().unwrap().to_string();
    let shape = cam[1].as_str().unwrap().to_string();
    s.run("move", json!({"args": [0.0, 1.0, 12.0, xf], "absolute": true})).unwrap();
    s.run("setAttr", json!({"args": [format!("{shape}.focalLength"), 50.0]})).unwrap();
    s.run("setAttr", json!({"args": ["defaultResolution.width", 64]})).unwrap();
    s.run("setAttr", json!({"args": ["defaultResolution.height", 36]})).unwrap();
    s.run("setAttr", json!({"args": ["defaultHaroldRenderOptions.AASamples", 1]})).unwrap();
    s.run("createNode", json!({"args": ["aiAOV"], "name": "aiAOV_albedo"})).unwrap();
    s.run("setAttr", json!({"args": ["aiAOV_albedo.name", "albedo"], "type": "string"})).unwrap();
    let proxy = s.graph.path(aztek_usd::stages::all_proxies(&s.graph)[0]);
    (s, proxy)
}

fn run(s: &mut Session, args: Value) -> Result<Value, String> {
    s.run("usdRenderSettings", args).map_err(|e| e.to_string())
}

fn list(s: &mut Session, proxy: &str) -> Value {
    run(s, json!({"args": [proxy], "list": true})).unwrap()
}

fn attr(s: &mut Session, name: &str) -> Value {
    s.run("usdAttr", json!({"args": [name], "query": true})).unwrap()
}

/// A prim's name as the commands give it back: the proxy's full path, a comma, the prim's path.
fn named(s: &Session, path: &str) -> Value {
    let shape = aztek_usd::stages::all_proxies(&s.graph)[0];
    json!(aztek_usd::prims::name_of(&s.graph, shape, path))
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-3
}

#[test]
fn settings_from_the_scene_with_its_camera_and_aovs_undo_and_render() {
    let d = dir("create");
    let (mut s, proxy) = session(&d);
    assert_eq!(list(&mut s, &proxy), json!([]));
    let made = run(&mut s, json!({"args": [proxy], "create": true})).unwrap();
    assert_eq!(made, named(&s, "/Render/settings"));
    let q = run(&mut s, json!({"args": [proxy]})).unwrap();
    assert_eq!(q["path"], json!("/Render/settings"));
    assert_eq!(q["default"], json!(true), "the stage's first settings are its default");
    assert_eq!(q["resolution"], json!([64, 36]));
    assert_eq!(q["camera"], json!("/Render/Cameras/shotCam"));
    assert_eq!(q["disableMotionBlur"], json!(true), "the scene's motion blur is off");
    assert_eq!(q["disableDepthOfField"], json!(true));
    // The scene's film fit (horizontal) as the conform policy that keeps the width.
    assert_eq!(q["aspectRatioConformPolicy"], json!("adjustApertureHeight"));
    let p = &q["products"][0];
    assert_eq!(p["path"], json!("/Render/Products/settings"));
    assert_eq!(p["productName"], json!("settings.exr"));
    let aovs: Vec<Value> = p["vars"].as_array().unwrap().iter().map(|v| v["aov"].clone()).collect();
    assert_eq!(aovs, vec![json!("RGBA"), json!("albedo")]);
    // The camera stands where the scene's does, with its lens in millimetres.
    let cam = format!("{proxy},/Render/Cameras/shotCam");
    let t = attr(&mut s, &format!("{cam}.xformOp:translate"));
    assert!(near(t[0].as_f64().unwrap(), 0.0) && near(t[1].as_f64().unwrap(), 1.0) && near(t[2].as_f64().unwrap(), 12.0), "{t}");
    assert!(near(attr(&mut s, &format!("{cam}.focalLength")).as_f64().unwrap(), 50.0));
    assert!(near(attr(&mut s, &format!("{cam}.horizontalAperture")).as_f64().unwrap(), 1.41732 * 25.4));

    // One undo takes it all away, and redo brings it back.
    s.undo();
    assert_eq!(list(&mut s, &proxy), json!([]));
    assert!(s.run("usdPrim", json!({"args": [format!("{proxy},/Render")], "query": true, "exists": true})).unwrap() == json!(false));
    s.redo();
    assert_eq!(list(&mut s, &proxy), json!(["/Render/settings"]));

    // It renders: the product at the scene's size with the albedo as a layer. Its file named in the test's folder.
    let out = d.join("out").join("settings.exr");
    run(&mut s, json!({"args": [format!("{proxy},/Render/Products/settings")], "edit": true, "setting": ["productName", out.to_string_lossy()]})).unwrap();
    let files = run(&mut s, json!({"args": [proxy], "render": true})).unwrap();
    let f = PathBuf::from(files[0].as_str().unwrap());
    assert_eq!(f, out);
    let img = exr::prelude::read_all_flat_layers_from_file(&f).unwrap();
    assert_eq!((img.layer_data[0].size.0, img.layer_data[0].size.1), (64, 36));
    let names: Vec<String> = img.layer_data.iter().flat_map(|l| l.channel_data.list.iter().map(move |c| format!("{}{}", l.attributes.layer_name.as_ref().map_or(String::new(), |n| format!("{n}.")), c.name))).collect();
    assert!(names.iter().any(|n| n.contains("albedo")), "{names:?}");

    // A second: a name of its own, the default left as it was, a camera of the stage's own.
    let second = run(&mut s, json!({"args": [proxy], "create": true, "camera": "/World/shot"})).unwrap();
    assert_eq!(second, named(&s, "/Render/settings1"));
    let q2 = run(&mut s, json!({"args": [format!("{proxy},/Render/settings1")]})).unwrap();
    assert_eq!(q2["default"], json!(false));
    assert_eq!(q2["camera"], json!("/World/shot"));
    assert_eq!(q2["products"][0]["path"], json!("/Render/Products/settings1"));
    // Both products share the vars.
    assert_eq!(q2["products"][0]["vars"][1]["path"], json!("/Render/Vars/albedo"));
    std::fs::remove_dir_all(&d).ok();
}

#[test]
fn a_selected_camera_and_another_parent_and_more_products() {
    let d = dir("selected");
    let (mut s, proxy) = session(&d);
    let made = run(&mut s, json!({"args": [proxy], "create": true, "sceneCamera": "persp", "name": "wide shot", "parent": "Lookdev"})).unwrap();
    assert_eq!(made, named(&s, "/Lookdev/wide_shot"));
    let q = run(&mut s, json!({"args": [made]})).unwrap();
    assert_eq!(q["camera"], json!("/Lookdev/Cameras/persp"));
    // A product more, and one taken out again; the prim stays.
    let more = run(&mut s, json!({"args": [made], "addProduct": true})).unwrap();
    assert_eq!(more, named(&s, "/Lookdev/Products/wide_shot1"));
    assert_eq!(run(&mut s, json!({"args": [made]})).unwrap()["products"].as_array().unwrap().len(), 2);
    run(&mut s, json!({"args": [made], "removeProduct": "/Lookdev/Products/wide_shot"})).unwrap();
    let q = run(&mut s, json!({"args": [made]})).unwrap();
    assert_eq!(q["products"].as_array().unwrap().len(), 1);
    assert_eq!(q["products"][0]["path"], json!("/Lookdev/Products/wide_shot1"));
    assert_eq!(s.run("usdPrim", json!({"args": [format!("{proxy},/Lookdev/Products/wide_shot")], "query": true, "exists": true})).unwrap(), json!(true));
    // The stage found from the selection.
    s.run("select", json!({"args": [proxy], "replace": true})).unwrap();
    assert_eq!(run(&mut s, json!({"create": true})).unwrap(), named(&s, "/Render/settings"));
    std::fs::remove_dir_all(&d).ok();
}

#[test]
fn settings_and_products_edited_in_place_each_one_undo() {
    let d = dir("edit");
    let (mut s, proxy) = session(&d);
    let made = run(&mut s, json!({"args": [proxy], "create": true})).unwrap().as_str().unwrap().to_string();
    let second = run(&mut s, json!({"args": [proxy], "create": true})).unwrap().as_str().unwrap().to_string();
    // The settings: as MEL gives the pairs, flat.
    run(&mut s, json!({"args": [made], "edit": true, "setting": ["resolution", "48 24", "aspectRatioConformPolicy", "cropAperture", "camera", "/World/shot", "disableMotionBlur", "0", "pixelAspectRatio", "2"]})).unwrap();
    let q = run(&mut s, json!({"args": [made]})).unwrap();
    assert_eq!(q["resolution"], json!([48, 24]));
    assert_eq!(q["aspectRatioConformPolicy"], json!("cropAperture"));
    assert_eq!(q["camera"], json!("/World/shot"));
    assert_eq!(q["disableMotionBlur"], json!(false));
    assert!(near(q["pixelAspectRatio"].as_f64().unwrap(), 2.0));
    s.undo();
    let q = run(&mut s, json!({"args": [made]})).unwrap();
    assert_eq!(q["resolution"], json!([64, 36]), "one undo takes the whole edit back");
    assert_eq!(q["camera"], json!("/Render/Cameras/shotCam"));
    // The default moved, as Python gives the pairs.
    run(&mut s, json!({"args": [second], "edit": true, "setting": [["default", true]]})).unwrap();
    assert_eq!(list(&mut s, &proxy)[0], json!("/Render/settings1"));
    assert_eq!(run(&mut s, json!({"args": [proxy]})).unwrap()["path"], json!("/Render/settings1"));
    run(&mut s, json!({"args": [second], "edit": true, "setting": ["default", "0"]})).unwrap();
    assert!(run(&mut s, json!({"args": [proxy]})).unwrap_err().contains("names none"), "two settings and no default");

    // A product: its file, its own size, its vars by name; an empty size is the settings' again.
    let product = format!("{proxy},/Render/Products/settings");
    run(&mut s, json!({"args": [product], "edit": true, "product": made, "setting": ["productName", "shot/beauty.$F4.exr", "resolution", "32 16", "orderedVars", "color depth N albedo", "camera", "/World/shot"]})).unwrap();
    let p = run(&mut s, json!({"args": [made]})).unwrap()["products"][0].clone();
    assert_eq!(p["productName"], json!("shot/beauty.$F4.exr"));
    assert_eq!(p["resolution"], json!([32, 16]));
    assert_eq!(p["camera"], json!("/World/shot"));
    let aovs: Vec<Value> = p["vars"].as_array().unwrap().iter().map(|v| v["aov"].clone()).collect();
    assert_eq!(aovs, vec![json!("RGBA"), json!("Z"), json!("N"), json!("albedo")]);
    assert_eq!(p["vars"][1]["path"], json!("/Render/Vars/depth"));
    assert_eq!(attr(&mut s, &format!("{proxy},/Render/Vars/N.dataType")), json!("normal3f"));
    run(&mut s, json!({"args": [product], "edit": true, "setting": ["resolution", "", "camera", ""]})).unwrap();
    let p = run(&mut s, json!({"args": [made]})).unwrap()["products"][0].clone();
    assert_eq!(p["resolution"], json!([64, 36]));
    assert_eq!(p["camera"], json!("/Render/Cameras/shotCam"));
    // The rows' edit fields read back what is set.
    let shape = aztek_usd::stages::all_proxies(&s.graph)[0];
    let all = aztek_usd::render_settings::of_proxy(&mut s.graph, shape);
    let fields = aztek_usd::render_settings_edit::settings_fields(&all[0]);
    assert!(fields.contains(&json!(["resolution", "text", "64 36"])), "{fields:?}");
    let pf = aztek_usd::render_settings_edit::product_fields(&all[0].products[0]);
    assert!(pf.contains(&json!(["orderedVars", "text", "color depth N albedo"])), "{pf:?}");
    std::fs::remove_dir_all(&d).ok();
}

#[test]
fn the_wrong_ways_say_why_and_change_nothing() {
    let d = dir("wrong");
    let (mut s, proxy) = session(&d);
    // No stage named, none selected, one in the scene: it is the one. With none at all, refused.
    let mut bare = Session::new();
    aztek_scene::cameras::make_defaults(&mut bare.graph);
    aztek_usd::install(&mut bare);
    assert!(bare.run("usdRenderSettings", json!({"create": true})).unwrap_err().to_string().contains("no USD stage"));
    assert!(run(&mut s, json!({"args": ["nothing"], "create": true})).unwrap_err().contains("no proxy shape"));
    assert!(run(&mut s, json!({"args": [proxy], "create": true, "camera": "/World/notACamera"})).unwrap_err().contains("not a Camera prim"));
    assert!(run(&mut s, json!({"args": [proxy], "create": true, "sceneCamera": "noSuchCam"})).unwrap_err().contains("no camera named"));
    assert!(run(&mut s, json!({"args": [proxy], "create": true, "parent": "/"})).unwrap_err().contains("not a prim path"));
    assert_eq!(list(&mut s, &proxy), json!([]), "nothing made");

    let made = run(&mut s, json!({"args": [proxy], "create": true})).unwrap().as_str().unwrap().to_string();
    let before = run(&mut s, json!({"args": [made]})).unwrap();
    let depth = s.graph.undo_stack().newest_id();
    let bad: &[(&[&str], &str)] = &[
        (&["resolution", "0 10"], "1 to 16384"),
        (&["resolution", "20000 10"], "1 to 16384"),
        (&["resolution", "wide"], "width and a height"),
        (&["pixelAspectRatio", "-1"], "above 0"),
        (&["aspectRatioConformPolicy", "squash"], "one of"),
        (&["camera", "/World/notACamera"], "not a Camera prim"),
        (&["camera", "/World/nothing"], "not a Camera prim"),
        (&["disableMotionBlur", "maybe"], "1 or 0"),
        (&["sparkle", "1"], "not a setting of render settings"),
        // A good value and a bad one together: neither is written.
        (&["resolution", "10 10", "aspectRatioConformPolicy", "squash"], "one of"),
    ];
    for (pairs, why) in bad {
        let e = run(&mut s, json!({"args": [made], "edit": true, "setting": pairs})).unwrap_err();
        assert!(e.contains(why), "{pairs:?}: {e}");
    }
    let product = format!("{proxy},/Render/Products/settings");
    for (pairs, why) in [(["orderedVars", "color glitter"], "not an AOV Harold makes"), (["orderedVars", ""], "one or more"), (["productName", " "], "a file name"), (["colour", "red"], "not a setting of a render product")] {
        let e = run(&mut s, json!({"args": [product], "edit": true, "setting": pairs})).unwrap_err();
        assert!(e.contains(why), "{pairs:?}: {e}");
    }
    assert!(run(&mut s, json!({"args": [made], "edit": true})).unwrap_err().contains("-setting"));
    assert!(run(&mut s, json!({"args": [made], "edit": true, "setting": ["resolution"]})).unwrap_err().contains("a name and a value"));
    assert!(run(&mut s, json!({"args": [format!("{proxy},/World/red")], "edit": true, "setting": ["resolution", "1 1"]})).unwrap_err().contains("not a RenderSettings or RenderProduct"));
    assert!(run(&mut s, json!({"args": [format!("{proxy},/World/gone")], "edit": true, "setting": ["resolution", "1 1"]})).unwrap_err().contains("no prim"));
    assert!(run(&mut s, json!({"args": [made], "removeProduct": "/Render/Products/nope"})).unwrap_err().contains("not one of"));
    assert_eq!(run(&mut s, json!({"args": [made]})).unwrap(), before, "nothing changed");
    assert_eq!(s.graph.undo_stack().newest_id(), depth, "and nothing to undo");

    // A locked layer refuses, and the stage is as it was.
    let root = s.run("mayaUsdEditTarget", json!({"args": [proxy], "query": true, "editTarget": true})).unwrap();
    s.run("mayaUsdLayerEditor", json!({"args": [root], "lockLayer": [1, proxy]})).unwrap();
    assert!(run(&mut s, json!({"args": [made], "edit": true, "setting": ["resolution", "8 8"]})).unwrap_err().contains("locked"));
    assert!(run(&mut s, json!({"args": [proxy], "create": true})).unwrap_err().contains("locked"));
    assert_eq!(run(&mut s, json!({"args": [made]})).unwrap(), before);
    std::fs::remove_dir_all(&d).ok();
}

#[test]
fn the_camera_lands_where_the_scenes_is_when_the_stage_is_moved() {
    let d = dir("moved");
    let (mut s, proxy) = session(&d);
    let xf = s.graph.path(s.graph.parent(aztek_usd::stages::all_proxies(&s.graph)[0]));
    s.run("move", json!({"args": [5.0, 0.0, -2.0, xf], "absolute": true})).unwrap();
    run(&mut s, json!({"args": [proxy], "create": true})).unwrap();
    let cam = format!("{proxy},/Render/Cameras/shotCam");
    let t = attr(&mut s, &format!("{cam}.xformOp:translate"));
    assert!(near(t[0].as_f64().unwrap(), -5.0) && near(t[1].as_f64().unwrap(), 1.0) && near(t[2].as_f64().unwrap(), 14.0), "{t}");
    // Harold through the stage's camera sees what it sees through the scene's.
    let shape = aztek_usd::stages::all_proxies(&s.graph)[0];
    let c = aztek_usd::render_settings::camera(&mut s.graph, shape, "/Render/Cameras/shotCam", "expandAperture", false).unwrap();
    let w = c.xforms[0].w_axis;
    assert!(near(w.x as f64, 0.0) && near(w.y as f64, 1.0) && near(w.z as f64, 12.0), "{w}");
    // Running it twice makes a second settings but writes the same camera again.
    run(&mut s, json!({"args": [proxy], "create": true})).unwrap();
    assert_eq!(run(&mut s, json!({"args": [format!("{proxy},/Render/settings1")]})).unwrap()["camera"], json!("/Render/Cameras/shotCam"));
    std::fs::remove_dir_all(&d).ok();
}

#[test]
fn vars_the_stage_has_are_shared_whatever_their_names() {
    let d = dir("shared");
    // The beauty as a light path expression under another name, and a depth var: both stand for what Harold makes.
    let text = format!(
        "{STAGE}\ndef Scope \"Render\"\n{{\n    def Scope \"Vars\"\n    {{\n        def RenderVar \"beauty\"\n        {{\n            uniform string sourceName = \"C.*\"\n            uniform token sourceType = \"lpe\"\n        }}\n        def RenderVar \"z\"\n        {{\n            uniform string sourceName = \"depth\"\n        }}\n    }}\n}}\n"
    );
    let (mut s, proxy) = session_of(&d, &text);
    let made = run(&mut s, json!({"args": [proxy], "create": true})).unwrap().as_str().unwrap().to_string();
    run(&mut s, json!({"args": [made], "addProduct": true})).unwrap();
    let q = run(&mut s, json!({"args": [made]})).unwrap();
    for p in q["products"].as_array().unwrap() {
        let paths: Vec<&str> = p["vars"].as_array().unwrap().iter().map(|v| v["path"].as_str().unwrap()).collect();
        assert_eq!(paths, vec!["/Render/Vars/beauty", "/Render/Vars/albedo"], "{p}");
    }
    let product = format!("{proxy},/Render/Products/settings");
    run(&mut s, json!({"args": [product], "edit": true, "setting": ["orderedVars", "color Z"]})).unwrap();
    let p = run(&mut s, json!({"args": [made]})).unwrap()["products"][0].clone();
    let paths: Vec<&str> = p["vars"].as_array().unwrap().iter().map(|v| v["path"].as_str().unwrap()).collect();
    assert_eq!(paths, vec!["/Render/Vars/beauty", "/Render/Vars/z"]);
    std::fs::remove_dir_all(&d).ok();
}
