//! The light and AOV collections of a render setup (Mantis, Lighting 6.1d3c2): a layer's `lightsCollection` picks the
//! lights, each `lightsChildCollection` under it one light and the overrides on it; a layer's `aovCollection` holds an
//! `aovChildCollection` for each AOV it changes, whose `arnoldAOVChildSelector` names the `aiAOV` node. Read from
//! files, applied through the render layer, written back, and the wrong ways.

use aztek_scene::ma_file::{read_text, write_text};
use aztek_scene::Session;
use serde_json::{json, Value};

mod render_setup_fixture;
use render_setup_fixture::SETUP;

fn run(s: &mut Session, name: &str, call: Value) -> Value {
    s.run(name, call).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn num(s: &mut Session, plug: &str) -> f64 {
    let v = run(s, "getAttr", json!({"args": [plug]}));
    v.as_f64().or_else(|| v.as_bool().map(|b| b as i64 as f64)).unwrap_or_else(|| panic!("{plug} is no number: {v}"))
}

fn switch(s: &mut Session, layer: &str) {
    run(s, "editRenderLayerGlobals", json!({"currentRenderLayer": layer}));
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-5
}

/// The shared setup with, in the shadow layer, as remembered of the reference's files:
/// - `shadowLights`, its lights collection (every light), and under it `rimLight`, which names the rim's transform and
///   turns the rim's intensity to 0;
/// - `shadowAovs`, its AOV collection, and under it `diffuseAov`, whose selector names `aiAOV_diffuse` and whose
///   override turns it off. `aiAOV_specular` is left as it is.
fn lights_and_aovs() -> String {
    let nodes = r#"createNode aiAOV -n "aiAOV_diffuse";
	setAttr ".name" -type "string" "diffuse";
createNode aiAOV -n "aiAOV_specular";
	setAttr ".name" -type "string" "specular";
createNode lightsCollection -n "shadowLights";
createNode simpleSelector -n "shadowLightsSelector";
	setAttr ".pat" -type "string" "*";
	setAttr ".tf" 4;
createNode lightsChildCollection -n "rimLight";
createNode simpleSelector -n "rimLightSelector";
	setAttr ".ssl" -type "string" "rim";
	setAttr ".tf" 4;
createNode absOverride -n "rimOut";
	addAttr -ci true -k true -sn "atv" -ln "attrValue" -smn 0 -smx 10 -at "float";
	setAttr ".atr" -type "string" "intensity";
	setAttr -k on ".atv" 0;
createNode aovCollection -n "shadowAovs";
createNode simpleSelector -n "shadowAovsSelector";
createNode aovChildCollection -n "diffuseAov";
createNode arnoldAOVChildSelector -n "diffuseAovSelector";
	setAttr ".ann" -type "string" "aiAOV_diffuse";
createNode absOverride -n "diffuseOff";
	addAttr -ci true -sn "atv" -ln "attrValue" -min 0 -max 1 -at "bool";
	setAttr ".atr" -type "string" "enabled";
	setAttr ".atv" no;
"#;
    let links = r#"connectAttr "shadowLightsSelector.c" "shadowLights.sel";
connectAttr "off.nxt" "shadowLights.prv";
connectAttr "shadow.lit" "shadowLights.pls";
connectAttr "rimLight.msg" "shadowLights.cl";
connectAttr "rimLight.msg" "shadowLights.ch";
connectAttr "rimLightSelector.c" "rimLight.sel";
connectAttr "shadowLights.lit" "rimLight.pls";
connectAttr "shadowLights.en" "rimLight.pen";
connectAttr "rimOut.msg" "rimLight.cl";
connectAttr "rimOut.msg" "rimLight.ch";
connectAttr "rimLight.lit" "rimOut.pls";
connectAttr "rimLight.en" "rimOut.pen";
connectAttr "shadowAovsSelector.c" "shadowAovs.sel";
connectAttr "shadowLights.nxt" "shadowAovs.prv";
connectAttr "shadow.lit" "shadowAovs.pls";
connectAttr "diffuseAov.msg" "shadowAovs.cl";
connectAttr "diffuseAov.msg" "shadowAovs.ch";
connectAttr "diffuseAovSelector.c" "diffuseAov.sel";
connectAttr "shadowAovs.lit" "diffuseAov.pls";
connectAttr "shadowAovs.en" "diffuseAov.pen";
connectAttr "diffuseOff.msg" "diffuseAov.cl";
connectAttr "diffuseOff.msg" "diffuseAov.ch";
connectAttr "diffuseAov.lit" "diffuseOff.pls";
connectAttr "diffuseAov.en" "diffuseOff.pen";
"#;
    let marker = "connectAttr \"polySphere1.out\"";
    SETUP
        .replace("\"absUniqueOverride\" \"renderSetup.py\"", "\"absUniqueOverride\" -nodeType \"lightsCollection\" -nodeType \"lightsChildCollection\" -nodeType \"aovCollection\" -nodeType \"aovChildCollection\" \"renderSetup.py\"")
        .replace("connectAttr \"off.msg\" \"shadow.ch\";", "connectAttr \"shadowAovs.msg\" \"shadow.ch\";")
        .replace(marker, &format!("{nodes}{links}{marker}"))
}

fn read(text: &str) -> (Session, Vec<String>) {
    let mut s = Session::new();
    aztek_scene::cameras::make_defaults(&mut s.graph);
    let w = read_text(&mut s, text, false);
    (s, w)
}

fn members(s: &Session, layer: &str) -> Vec<String> {
    let id = s.graph.find(layer).unwrap().unwrap();
    let mut out: Vec<String> = aztek_scene::render_layers::members(&s.graph, id).into_iter().map(|m| s.graph.node(m).unwrap().name().to_string()).collect();
    out.sort();
    out
}

fn harold_aovs(s: &mut Session) -> Vec<String> {
    let mut w = Vec::new();
    aztek_scene::harold::settings::read(&mut s.graph, &mut w).0.aovs
}

/// What the collections do, checked from the default layer, which is left current.
fn check(s: &mut Session, what: &str) {
    assert!(close(num(s, "rimShape.intensity"), 1.0), "{what}");
    assert!(close(num(s, "aiAOV_diffuse.enabled"), 1.0), "{what}");
    assert!(harold_aovs(s).contains(&"diffuse".to_string()), "{what}");
    let m = members(s, "rs_shadow");
    assert!(m.contains(&"keyShape".to_string()) && m.contains(&"rimShape".to_string()) && m.contains(&"floor".to_string()), "{what}: {m:?}");
    // The AOV nodes are no members.
    assert!(!m.iter().any(|n| n.starts_with("aiAOV")), "{what}: {m:?}");
    switch(s, "rs_shadow");
    assert!(close(num(s, "rimShape.intensity"), 0.0), "{what}: {}", num(s, "rimShape.intensity"));
    assert!(close(num(s, "keyShape.intensity"), 1.0), "{what}");
    assert!(close(num(s, "aiAOV_diffuse.enabled"), 0.0), "{what}");
    assert!(close(num(s, "aiAOV_specular.enabled"), 1.0), "{what}");
    let aovs = harold_aovs(s);
    assert!(!aovs.contains(&"diffuse".to_string()) && aovs.contains(&"specular".to_string()), "{what}: {aovs:?}");
    // Made current again it is the same.
    switch(s, "rs_shadow");
    assert!(close(num(s, "aiAOV_diffuse.enabled"), 0.0), "{what}");
    switch(s, "rs_beauty");
    assert!(close(num(s, "rimShape.intensity"), 1.0), "{what}");
    assert!(close(num(s, "aiAOV_diffuse.enabled"), 1.0), "{what}");
    switch(s, "defaultRenderLayer");
    assert!(close(num(s, "rimShape.intensity"), 1.0), "{what}");
    assert!(close(num(s, "aiAOV_diffuse.enabled"), 1.0), "{what}");
}

#[test]
fn light_and_aov_collections_from_a_file_apply() {
    let (mut s, warnings) = read(&lights_and_aovs());
    assert!(warnings.is_empty(), "{warnings:?}");
    check(&mut s, "read");
}

#[test]
fn what_each_collection_picks() {
    use aztek_scene::render_setup as rs;
    let (s, _) = read(&lights_and_aovs());
    let g = &s.graph;
    let id = |n: &str| g.find(n).unwrap().unwrap();
    let names = |v: Vec<aztek_scene::plug::NodeId>| v.into_iter().map(|n| g.node(n).unwrap().name().to_string()).collect::<Vec<_>>();
    assert_eq!(names(rs::picks(g, id("shadowLights"))), vec!["keyShape", "rimShape"]);
    // The rim's transform stands for its light.
    assert_eq!(names(rs::picks(g, id("rimLight"))), vec!["rimShape"]);
    assert_eq!(names(rs::picks(g, id("diffuseAov"))), vec!["aiAOV_diffuse"]);
    // The AOV collection picks nothing itself and does not narrow its children.
    assert!(rs::picks(g, id("shadowAovs")).is_empty());
    for c in ["shadowLights", "rimLight", "shadowAovs", "diffuseAov"] {
        assert!(rs::is_collection(g, id(c)) && rs::is_shown(g, id(c)), "{c}");
    }
    assert!(!rs::is_shown(g, id("diffuseAovSelector")));
    assert_eq!(rs::selector_words(g, id("diffuseAovSelector")), vec!["AOV aiAOV_diffuse"]);
}

#[test]
fn light_and_aov_collections_round_trip_through_ma_aza_and_azb() {
    let (mut s, _) = read(&lights_and_aovs());
    let (text, warnings) = write_text(&mut s, "x.ma", None);
    assert!(warnings.is_empty(), "{warnings:?}");
    for line in [
        "createNode lightsCollection -n \"shadowLights\";",
        "createNode lightsChildCollection -n \"rimLight\";",
        "createNode aovCollection -n \"shadowAovs\";",
        "createNode aovChildCollection -n \"diffuseAov\";",
        "createNode arnoldAOVChildSelector -n \"diffuseAovSelector\";",
        "setAttr \".ann\" -type \"string\" \"aiAOV_diffuse\";",
        "connectAttr \"diffuseAovSelector.c\" \"diffuseAov.sel\";",
        "connectAttr \"rimLight.lit\" \"rimOut.pls\";",
    ] {
        assert!(text.contains(line), "{line}\n{text}");
    }
    // The render setup's plug-in, and the reference renderer's for its AOV selector and AOV nodes.
    assert!(text.contains("requires \"renderSetup.py\"") && text.contains("requires \"mtoa\""), "{text}");
    assert_eq!(aztek_scene::plugin_names::reference_plugin_of_type("arnoldAOVChildSelector"), Some("mtoa"));
    assert_eq!(aztek_scene::plugin_names::reference_plugin_of_type("aovChildCollection"), Some("renderSetup.py"));
    assert!(text.contains("createNode aiAOV -n \"aiAOV_diffuse\";"), "{text}");
    assert!(!text.contains("rs_shadow.adjs"), "{text}");
    let (mut again, warnings) = read(&text);
    assert!(warnings.is_empty(), "{warnings:?}");
    check(&mut again, "ma");
    let dir = std::env::temp_dir().join(format!("az_render_setup_lights_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for (ext, ty) in [("aza", "aztekAscii"), ("azb", "aztekBinary")] {
        let p = dir.join(format!("setup.{ext}")).to_string_lossy().replace('\\', "/");
        run(&mut s, "file", json!({"args": [p.clone()], "exportAll": true, "type": ty}));
        let mut back = Session::new();
        let w = aztek_scene::ma_file::open_scene(&mut back, &p).unwrap();
        assert!(w.is_empty(), "{ext}: {w:?}");
        check(&mut back, ext);
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn saved_in_the_layer_it_opens_there() {
    let (mut s, _) = read(&lights_and_aovs());
    switch(&mut s, "rs_shadow");
    let (text, _) = write_text(&mut s, "x.ma", None);
    let (mut back, warnings) = read(&text);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(close(num(&mut back, "rimShape.intensity"), 0.0));
    assert!(close(num(&mut back, "aiAOV_diffuse.enabled"), 0.0));
    switch(&mut back, "defaultRenderLayer");
    check(&mut back, "saved in the layer");
}

#[test]
fn turned_off_they_change_nothing() {
    // The AOV child off: the AOV stays on in the layer. The lights collection off: the rim keeps its intensity, and
    // nothing else in the layer picks the key, so it is no member.
    let (mut s, _) = read(&lights_and_aovs());
    run(&mut s, "setAttr", json!({"args": ["diffuseAov.selfEnabled", false]}));
    run(&mut s, "setAttr", json!({"args": ["shadowLights.selfEnabled", false]}));
    switch(&mut s, "rs_shadow");
    assert!(close(num(&mut s, "aiAOV_diffuse.enabled"), 1.0));
    assert!(close(num(&mut s, "rimShape.intensity"), 1.0));
    let m = members(&s, "rs_shadow");
    assert!(!m.contains(&"keyShape".to_string()), "{m:?}");
    // Back on while current: in line at the next switch.
    run(&mut s, "setAttr", json!({"args": ["diffuseAov.selfEnabled", true]}));
    switch(&mut s, "rs_shadow");
    assert!(close(num(&mut s, "aiAOV_diffuse.enabled"), 0.0));
    switch(&mut s, "defaultRenderLayer");
    assert!(close(num(&mut s, "aiAOV_diffuse.enabled"), 1.0));
}

#[test]
fn the_wrong_ways_warn_and_change_nothing_else() {
    // The AOV selector names a node not there, then a mesh, then nothing; the light child names a mesh. Each picks
    // nothing; the first two say why, and the rest of the setup is still applied.
    for (name, warning) in [("aiAOV_gone", Some("aiAOV_gone is not in the scene")), ("ballShape", Some("ballShape is no AOV")), ("", None)] {
        let text = lights_and_aovs()
            .replace("setAttr \".ann\" -type \"string\" \"aiAOV_diffuse\";", &format!("setAttr \".ann\" -type \"string\" \"{name}\";"))
            .replace("setAttr \".ssl\" -type \"string\" \"rim\";", "setAttr \".ssl\" -type \"string\" \"ball\";");
        let (mut s, warnings) = read(&text);
        let all = warnings.join("\n");
        match warning {
            Some(w) => assert!(all.contains(w), "{name}: {all}"),
            None => assert!(warnings.is_empty(), "{name}: {all}"),
        }
        switch(&mut s, "rs_shadow");
        assert!(close(num(&mut s, "aiAOV_diffuse.enabled"), 1.0), "{name}");
        assert!(close(num(&mut s, "rimShape.intensity"), 1.0), "{name}");
        // Still: the floor and the width.
        assert!(close(num(&mut s, "defaultResolution.width"), 320.0), "{name}");
        assert!(members(&s, "rs_shadow").contains(&"floor".to_string()), "{name}");
        switch(&mut s, "defaultRenderLayer");
    }
    // An AOV child with no selector, a light child in a loop with its parent: nothing hangs, nothing is set.
    let text = lights_and_aovs().replace("connectAttr \"diffuseAovSelector.c\" \"diffuseAov.sel\";\n", "").replace(
        "connectAttr \"shadowLights.lit\" \"rimLight.pls\";",
        "connectAttr \"shadowLights.lit\" \"rimLight.pls\";\nconnectAttr \"rimLight.lit\" \"shadowLights.pls\";",
    );
    let (mut s, _) = read(&text);
    switch(&mut s, "rs_shadow");
    assert!(close(num(&mut s, "aiAOV_diffuse.enabled"), 1.0));
    switch(&mut s, "defaultRenderLayer");
}

#[test]
fn the_aov_node_deleted_while_the_layer_is_current() {
    let (mut s, _) = read(&lights_and_aovs());
    switch(&mut s, "rs_shadow");
    run(&mut s, "delete", json!({"args": ["aiAOV_diffuse"]}));
    switch(&mut s, "defaultRenderLayer");
    switch(&mut s, "rs_shadow");
    assert!(close(num(&mut s, "rimShape.intensity"), 0.0));
    assert!(!harold_aovs(&mut s).contains(&"diffuse".to_string()));
}

#[test]
fn the_render_setup_window_shows_them_as_collections() {
    let (s, _) = read(&lights_and_aovs());
    let w = aztek_scene::render_setup_cmds::window_state(&s.graph);
    let shadow = w["layers"].as_array().unwrap().iter().find(|l| l["name"] == "shadow").unwrap().clone();
    let child = |v: &Value, name: &str| v["children"].as_array().unwrap().iter().find(|c| c["name"] == name).cloned().unwrap_or_else(|| panic!("no {name} under {}", v["name"]));
    let lights = child(&shadow, "shadowLights");
    assert_eq!(lights["kind"], json!("lightsCollection"));
    assert_eq!(lights["selector"]["pattern"], json!("*"));
    assert_eq!(lights["picks"], json!(2));
    let rim = child(&lights, "rimLight");
    assert_eq!(rim["kind"], json!("lightsChildCollection"));
    assert_eq!(rim["picked"], json!(["rimShape"]));
    assert_eq!(child(&rim, "rimOut")["kind"], json!("absOverride"));
    let aovs = child(&shadow, "shadowAovs");
    assert_eq!(aovs["kind"], json!("aovCollection"));
    let diffuse = child(&aovs, "diffuseAov");
    assert_eq!(diffuse["kind"], json!("aovChildCollection"));
    assert_eq!(diffuse["selector"]["aov"], json!("aiAOV_diffuse"));
    assert_eq!(diffuse["picks"], json!(1));
    assert_eq!(child(&diffuse, "diffuseOff")["value"], json!(false));
}

/// While `shadow` is current it follows the scene (6.1d3c3): a light made joins through the lights collection, the
/// AOV child's selector pointed at another AOV moves the override to it, and the rim's own override changed takes
/// effect, each undone.
#[test]
fn the_light_and_aov_collections_follow_the_scene_while_current() {
    let (mut s, w) = read(&lights_and_aovs());
    assert!(w.is_empty(), "{w:?}");
    switch(&mut s, "rs_shadow");
    run(&mut s, "createNode", json!({"args": ["transform"], "name": "lamp"}));
    run(&mut s, "createNode", json!({"args": ["pointLight"], "name": "lampShape", "parent": "lamp"}));
    assert!(members(&s, "rs_shadow").contains(&"lampShape".to_string()));
    run(&mut s, "setAttr", json!({"args": ["diffuseAovSelector.arnoldAOVNodeName", "aiAOV_specular"], "type": "string"}));
    assert!(close(num(&mut s, "aiAOV_diffuse.enabled"), 1.0));
    assert!(close(num(&mut s, "aiAOV_specular.enabled"), 0.0));
    run(&mut s, "undo", json!({}));
    assert!(close(num(&mut s, "aiAOV_diffuse.enabled"), 0.0));
    assert!(close(num(&mut s, "aiAOV_specular.enabled"), 1.0));
    run(&mut s, "setAttr", json!({"args": ["rimOut.attrValue", 0.5]}));
    assert!(close(num(&mut s, "rimShape.intensity"), 0.5));
    run(&mut s, "undo", json!({}));
    assert!(close(num(&mut s, "rimShape.intensity"), 0.0));
    switch(&mut s, "defaultRenderLayer");
    assert!(close(num(&mut s, "rimShape.intensity"), 1.0));
    assert!(close(num(&mut s, "aiAOV_specular.enabled"), 1.0));
    assert!(close(num(&mut s, "aiAOV_diffuse.enabled"), 1.0));
}
