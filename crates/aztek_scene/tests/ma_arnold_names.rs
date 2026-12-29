//! The reference's attribute names in its scene files: they are Harold's before anything looks them up, scoped to the node type.

use aztek_scene::Session;
use serde_json::{json, Value};

fn run(s: &mut Session, name: &str, call: Value) -> Value {
    s.run(name, call).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn scene() -> Session {
    let mut s = Session::new();
    aztek_scene::cameras::make_defaults(&mut s.graph);
    s
}

fn open(s: &mut Session, name: &str, text: &str) {
    let dir = std::env::temp_dir().join(format!("aztek_ma_arnold_names_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, text).unwrap();
    aztek_scene::ma_file::open_scene(s, path.to_str().unwrap()).unwrap();
}

fn number(s: &mut Session, plug: &str) -> f64 {
    run(s, "getAttr", json!({"args": [plug]})).as_f64().unwrap_or_else(|| panic!("{plug}"))
}

fn sources(s: &mut Session, plug: &str) -> Vec<String> {
    let v = run(s, "listConnections", json!({"args": [plug], "source": true, "destination": false}));
    v.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default()
}

fn file(application: &str, sc: &str) -> String {
    format!(
        "//Maya ASCII 2024 scene\nrequires maya \"2024\";\nfileInfo \"application\" \"{application}\";\n\
         createNode transform -n \"skyT\";\n\
         createNode aiSkyDomeLight -n \"skyShape\" -p \"skyT\";\n\
         \tsetAttr \".sc\" -type \"float3\" {sc};\n\
         createNode aiFlat -n \"aiFlat1\";\n\
         createNode aiSky -n \"aiSky1\";\n\
         connectAttr \"aiFlat1.oc\" \"skyShape.sc\";\n"
    )
}

#[test]
fn a_reference_files_sc_on_a_sky_dome_is_its_colour() {
    let mut s = scene();
    open(&mut s, "ref.ma", &file("maya", "0.5 0.25 1"));
    // The connection reaches the colour, not the shadow colour.
    assert_eq!(sources(&mut s, "skyShape.color"), vec!["aiFlat1".to_string()]);
    assert!(sources(&mut s, "skyShape.shadowColor").is_empty());
}

#[test]
fn a_reference_files_value_for_sc_sets_the_colour_not_the_shadow_colour() {
    let mut s = scene();
    // No connection this time: the value is what is read.
    let text = file("maya", "0.5 0.25 1").replace("connectAttr \"aiFlat1.oc\" \"skyShape.sc\";\n", "");
    open(&mut s, "ref_value.ma", &text);
    assert!((number(&mut s, "skyShape.colorR") - 0.5).abs() < 1e-9);
    assert!((number(&mut s, "skyShape.colorB") - 1.0).abs() < 1e-9);
    assert!(number(&mut s, "skyShape.shadowColorR").abs() < 1e-9);
}

#[test]
fn a_file_aztek_wrote_keeps_its_own_names() {
    let mut s = scene();
    let text = file("aztek", "1 0 0").replace("connectAttr \"aiFlat1.oc\" \"skyShape.sc\";\n", "");
    open(&mut s, "own.ma", &text);
    // Its sc is the shadow colour, as Aztek writes it.
    assert!((number(&mut s, "skyShape.shadowColorR") - 1.0).abs() < 1e-9);
}

#[test]
fn the_background_plug_takes_a_node_and_keeps_the_colour() {
    let mut s = scene();
    let text = "//Maya ASCII 2024 scene\nrequires maya \"2024\";\nfileInfo \"application\" \"maya\";\n\
                createNode aiSky -n \"aiSky1\";\n\
                connectAttr \"aiSky1.message\" \":defaultArnoldRenderOptions.background\";\n";
    open(&mut s, "background.ma", text);
    assert_eq!(sources(&mut s, "defaultHaroldRenderOptions.aiBackground[0]"), vec!["aiSky1".to_string()]);
    // Harold's own background colour is a colour still.
    assert!(number(&mut s, "defaultHaroldRenderOptions.backgroundR").abs() < 1e-9);
}
