//! The reference's render setup in files (Mantis, Lighting 6.1d3a): render setup layers, collections, selectors and
//! overrides read, applied through the render layers they drive, and written back.

use aztek_scene::ma_file::{read_text, write_text};
use aztek_scene::Session;
use serde_json::{json, Value};

fn run(s: &mut Session, name: &str, call: Value) -> Value {
    s.run(name, call).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn session() -> Session {
    let mut s = Session::new();
    aztek_scene::cameras::make_defaults(&mut s.graph);
    s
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

fn members(s: &mut Session, layer: &str) -> Vec<String> {
    let v = run(s, "editRenderLayerMembers", json!({"args": [layer], "query": true}));
    let mut out: Vec<String> = v.as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect();
    out.sort();
    out
}

fn shown(s: &Session, name: &str) -> bool {
    let id = s.graph.find(name).unwrap().unwrap();
    aztek_scene::render_layers::in_current(&s.graph, id)
}

/// A ball, a box and a floor under a key and a rim light, with a render setup of two layers, written by hand the way
/// the reference writes one (the layout of a file it saved; the scene is our own).
/// - beauty: `props` picks ball and box by name and sets nothing itself; under it `propShapes` takes the shapes among
///   them and turns their shadows off. `keys` takes the lights named like key and brightens them.
/// - shadow: `catcher` holds the floor by path; `off` is turned off and adds nothing; the render settings collection
///   sets the picture's width.
const SETUP: &str = r#"//Maya ASCII 2024 scene
requires maya "2024";
requires -nodeType "simpleSelector" -nodeType "renderSetupLayer" -nodeType "renderSetup"
		 -nodeType "collection" -nodeType "renderSettingsCollection" -nodeType "absOverride"
		 -nodeType "absUniqueOverride" "renderSetup.py" "1.0";
createNode transform -n "ball";
createNode mesh -n "ballShape" -p "ball";
createNode transform -n "box";
	setAttr ".t" -type "double3" 3 0 0 ;
createNode mesh -n "boxShape" -p "box";
createNode transform -n "floor";
createNode mesh -n "floorShape" -p "floor";
createNode transform -n "key";
createNode pointLight -n "keyShape" -p "key";
createNode transform -n "rim";
createNode pointLight -n "rimShape" -p "rim";
createNode polySphere -n "polySphere1";
createNode polyCube -n "polyCube1";
createNode polyPlane -n "polyPlane1";
createNode renderLayerManager -n "renderLayerManager";
	setAttr -s 3 ".rlmi[1:2]"  1 2;
	setAttr -s 3 ".rlmi";
createNode renderLayer -n "defaultRenderLayer";
	setAttr ".g" yes;
createNode renderSetup -n "renderSetup";
createNode renderSetupLayer -n "beauty";
	addAttr -ci true -sn "expandedState" -ln "expandedState" -min 0 -max 1 -at "bool";
	setAttr ".expandedState" yes;
createNode renderLayer -n "rs_beauty";
	setAttr ".do" 1;
createNode renderSetupLayer -n "shadow";
createNode renderLayer -n "rs_shadow";
	setAttr ".do" 2;
createNode collection -n "props";
createNode simpleSelector -n "propsSelector";
	setAttr ".pat" -type "string" "ball, box";
	setAttr ".tf" 0;
createNode collection -n "propShapes";
createNode simpleSelector -n "propShapesSelector";
	setAttr ".pat" -type "string" "*";
	setAttr ".tf" 2;
createNode absOverride -n "castsShadows";
	addAttr -ci true -sn "atv" -ln "attrValue" -min 0 -max 1 -at "bool";
	setAttr ".atr" -type "string" "castsShadows";
	setAttr ".atv" no;
createNode collection -n "keys";
createNode simpleSelector -n "keysSelector";
	setAttr ".pat" -type "string" "::*key*";
	setAttr ".tf" 4;
createNode absOverride -n "intensity";
	addAttr -ci true -k true -sn "atv" -ln "attrValue" -smn 0 -smx 10 -at "float";
	setAttr ".atr" -type "string" "intensity";
	setAttr -k on ".atv" 3.5;
createNode collection -n "catcher";
createNode simpleSelector -n "catcherSelector";
	setAttr ".ssl" -type "string" "|floor";
createNode collection -n "off";
	setAttr ".selfEnabled" no;
createNode simpleSelector -n "offSelector";
	setAttr ".pat" -type "string" "box";
createNode renderSettingsCollection -n "RenderSettingsCollection";
createNode simpleSelector -n "RenderSettingsCollectionSelector";
	setAttr ".ssl" -type "string" "defaultRenderGlobals\ndefaultResolution";
createNode absUniqueOverride -n "width";
	addAttr -ci true -sn "atv" -ln "attrValue" -at "long";
	setAttr ".atr" -type "string" "width";
	setAttr ".tgName" -type "string" "defaultResolution";
	setAttr ".atv" 320;
connectAttr "polySphere1.out" "ballShape.i";
connectAttr "polyCube1.out" "boxShape.i";
connectAttr "polyPlane1.out" "floorShape.i";
connectAttr "renderLayerManager.rlmi[0]" "defaultRenderLayer.rlid";
connectAttr "renderLayerManager.rlmi[1]" "rs_beauty.rlid";
connectAttr "renderLayerManager.rlmi[2]" "rs_shadow.rlid";
connectAttr "beauty.msg" "renderSetup.frl";
connectAttr "shadow.msg" "renderSetup.lrl";
connectAttr "rs_beauty.msg" "beauty.lrl";
connectAttr "renderSetup.lit" "beauty.pls";
connectAttr "props.msg" "beauty.cl";
connectAttr "keys.msg" "beauty.ch";
connectAttr "rs_shadow.msg" "shadow.lrl";
connectAttr "beauty.nxt" "shadow.prv";
connectAttr "renderSetup.lit" "shadow.pls";
connectAttr "RenderSettingsCollection.msg" "shadow.cl";
connectAttr "off.msg" "shadow.ch";
connectAttr "propsSelector.c" "props.sel";
connectAttr "beauty.lit" "props.pls";
connectAttr "beauty.nic" "props.pic";
connectAttr "propShapes.msg" "props.cl";
connectAttr "propShapes.msg" "props.ch";
connectAttr "propShapesSelector.c" "propShapes.sel";
connectAttr "propsSelector.out" "propShapesSelector.in";
connectAttr "props.lit" "propShapes.pls";
connectAttr "props.en" "propShapes.pen";
connectAttr "castsShadows.msg" "propShapes.cl";
connectAttr "castsShadows.msg" "propShapes.ch";
connectAttr "propShapes.lit" "castsShadows.pls";
connectAttr "propShapes.en" "castsShadows.pen";
connectAttr "keysSelector.c" "keys.sel";
connectAttr "props.nxt" "keys.prv";
connectAttr "beauty.lit" "keys.pls";
connectAttr "beauty.nic" "keys.pic";
connectAttr "intensity.msg" "keys.cl";
connectAttr "intensity.msg" "keys.ch";
connectAttr "keys.lit" "intensity.pls";
connectAttr "keys.en" "intensity.pen";
connectAttr "RenderSettingsCollectionSelector.c" "RenderSettingsCollection.sel";
connectAttr "shadow.lit" "RenderSettingsCollection.pls";
connectAttr "width.msg" "RenderSettingsCollection.cl";
connectAttr "width.msg" "RenderSettingsCollection.ch";
connectAttr "RenderSettingsCollection.lit" "width.pls";
connectAttr "RenderSettingsCollection.en" "width.pen";
connectAttr "catcherSelector.c" "catcher.sel";
connectAttr "RenderSettingsCollection.nxt" "catcher.prv";
connectAttr "shadow.lit" "catcher.pls";
connectAttr "offSelector.c" "off.sel";
connectAttr "catcher.nxt" "off.prv";
connectAttr "shadow.lit" "off.pls";
connectAttr "rs_shadow.ri" "floor.rlio[0]";
"#;

fn read(text: &str) -> (Session, Vec<String>) {
    let mut s = session();
    let w = read_text(&mut s, text, false);
    (s, w)
}

/// What both layers do, checked from the default layer.
fn check(s: &mut Session, what: &str) {
    assert_eq!(current(s), json!("defaultRenderLayer"), "{what}");
    assert_eq!(members(s, "rs_beauty"), ["ball", "ballShape", "box", "boxShape", "keyShape"], "{what}");
    assert_eq!(members(s, "rs_shadow"), ["floor"], "{what}");
    // Outside the layers nothing is overridden.
    assert_eq!(get(s, "keyShape.intensity"), json!(1.0), "{what}");
    assert_eq!(get(s, "ballShape.castsShadows"), json!(true), "{what}");
    let width = get(s, "defaultResolution.width");
    assert_ne!(width, json!(320), "{what}");
    switch(s, "rs_beauty");
    assert_eq!(get(s, "keyShape.intensity"), json!(3.5), "{what}");
    assert_eq!(get(s, "rimShape.intensity"), json!(1.0), "{what}");
    assert_eq!(get(s, "ballShape.castsShadows"), json!(false), "{what}");
    assert_eq!(get(s, "boxShape.castsShadows"), json!(false), "{what}");
    assert_eq!(get(s, "floorShape.castsShadows"), json!(true), "{what}");
    assert!(shown(s, "ball") && shown(s, "boxShape") && !shown(s, "floor") && !shown(s, "rim"), "{what}");
    switch(s, "rs_shadow");
    assert_eq!(get(s, "keyShape.intensity"), json!(1.0), "{what}");
    assert_eq!(get(s, "ballShape.castsShadows"), json!(true), "{what}");
    assert_eq!(get(s, "defaultResolution.width"), json!(320), "{what}");
    assert!(shown(s, "floor") && !shown(s, "box"), "{what}");
    switch(s, "defaultRenderLayer");
    assert_eq!(get(s, "defaultResolution.width"), width, "{what}");
    assert_eq!(get(s, "keyShape.intensity"), json!(1.0), "{what}");
}

#[test]
fn a_render_setup_from_a_file_drives_its_layers() {
    let (mut s, warnings) = read(SETUP);
    assert!(warnings.is_empty(), "{warnings:?}");
    check(&mut s, "read");
    // The nodes are there as the file made them.
    assert_eq!(get(&mut s, "propsSelector.pattern"), json!("ball, box"));
    assert_eq!(get(&mut s, "keysSelector.typeFilter"), json!(4));
    assert_eq!(get(&mut s, "width.targetNodeName"), json!("defaultResolution"));
    assert_eq!(get(&mut s, "off.selfEnabled"), json!(false));
}

#[test]
fn a_render_setup_round_trips_through_ma_aza_and_azb() {
    let (mut s, _) = read(SETUP);
    let (text, warnings) = write_text(&mut s, "x.ma", None);
    assert!(warnings.is_empty(), "{warnings:?}");
    for line in [
        "createNode renderSetup -n \"renderSetup\";",
        "createNode renderSetupLayer -n \"beauty\";",
        "createNode collection -n \"propShapes\";",
        "createNode simpleSelector -n \"keysSelector\";",
        "createNode absUniqueOverride -n \"width\";",
        "setAttr \".pat\" -type \"string\" \"::*key*\";",
        "setAttr \".tf\" 4;",
        "setAttr \".atr\" -type \"string\" \"intensity\";",
        "setAttr \".tgName\" -type \"string\" \"defaultResolution\";",
        "connectAttr \"rs_beauty.msg\" \"beauty.lrl\";",
        "connectAttr \"beauty.lit\" \"props.pls\";",
        "connectAttr \"props.nxt\" \"keys.prv\";",
        "connectAttr \"propsSelector.c\" \"props.sel\";",
        "connectAttr \"rs_shadow.ri\" \"floor.rlio[0]\";",
        "requires \"renderSetup.py\" \"1.0\";",
    ] {
        assert!(text.contains(line), "{line}\n{text}");
    }
    // The overrides' values are the render setup's, not the driven layers' adjustments.
    assert!(!text.contains("rs_beauty.adjs"), "{text}");
    assert!(text.lines().any(|l| l.contains("addAttr") && l.contains("\"atv\"")), "{text}");
    let (mut again, warnings) = read(&text);
    assert!(warnings.is_empty(), "{warnings:?}");
    check(&mut again, "ma");
    let dir = std::env::temp_dir().join(format!("az_render_setup_{}", std::process::id()));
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
fn saved_in_a_render_setup_layer_it_opens_there() {
    let (mut s, _) = read(SETUP);
    switch(&mut s, "rs_beauty");
    let (text, warnings) = write_text(&mut s, "x.ma", None);
    assert!(warnings.is_empty(), "{warnings:?}");
    let (mut back, warnings) = read(&text);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(current(&mut back), json!("rs_beauty"));
    assert_eq!(get(&mut back, "keyShape.intensity"), json!(3.5));
    assert_eq!(get(&mut back, "ballShape.castsShadows"), json!(false));
    switch(&mut back, "defaultRenderLayer");
    assert_eq!(get(&mut back, "keyShape.intensity"), json!(1.0));
    assert_eq!(get(&mut back, "ballShape.castsShadows"), json!(true));
    // Saved and read twice more, it stays the same.
    switch(&mut back, "rs_beauty");
    let (second, _) = write_text(&mut back, "x.ma", None);
    let (mut third, _) = read(&second);
    switch(&mut third, "defaultRenderLayer");
    check(&mut third, "twice");
}

#[test]
fn an_override_changed_takes_at_the_next_switch() {
    let (mut s, _) = read(SETUP);
    run(&mut s, "setAttr", json!({"args": ["intensity.attrValue", 2.0]}));
    run(&mut s, "setAttr", json!({"args": ["keys.selfEnabled", true]}));
    switch(&mut s, "rs_beauty");
    assert_eq!(get(&mut s, "keyShape.intensity"), json!(2.0));
    switch(&mut s, "defaultRenderLayer");
    // A collection turned off: its lights leave the layer and keep their own value there.
    run(&mut s, "setAttr", json!({"args": ["keys.selfEnabled", false]}));
    switch(&mut s, "rs_beauty");
    assert_eq!(get(&mut s, "keyShape.intensity"), json!(1.0));
    assert!(!members(&mut s, "rs_beauty").contains(&"keyShape".to_string()));
    switch(&mut s, "defaultRenderLayer");
    // A collection turned on again under a layer turned off adds nothing either.
    run(&mut s, "setAttr", json!({"args": ["keys.selfEnabled", true]}));
    run(&mut s, "setAttr", json!({"args": ["beauty.selfEnabled", false]}));
    switch(&mut s, "rs_beauty");
    assert_eq!(members(&mut s, "rs_beauty"), Vec::<String>::new());
    assert_eq!(get(&mut s, "keyShape.intensity"), json!(1.0));
}

#[test]
fn a_broken_render_setup_reads_with_warnings_and_no_hang() {
    // A selector naming what is not there, a type filter not known, an override with no value, a layer driving
    // nothing, and a list whose items point at each other in a ring.
    let broken = SETUP
        .replace("\"|floor\"", "\"|floor\\n|noSuchThing\"")
        .replace("setAttr \".tf\" 2;", "setAttr \".tf\" 9;")
        .replace("\tsetAttr \".atv\" 320;\n", "")
        .replace("addAttr -ci true -sn \"atv\" -ln \"attrValue\" -at \"long\";", "")
        + "createNode renderSetupLayer -n \"stray\";\nconnectAttr \"renderSetup.lit\" \"stray.pls\";\nconnectAttr \"keys.nxt\" \"props.prv\";\n";
    let (mut s, warnings) = read(&broken);
    let all = warnings.join("\n");
    assert!(all.contains("noSuchThing"), "{all}");
    assert!(all.contains("type filter 9"), "{all}");
    assert!(all.contains("width: no value"), "{all}");
    assert!(all.contains("stray: drives no render layer"), "{all}");
    // What could be read still works.
    assert_eq!(members(&mut s, "rs_shadow"), ["floor"]);
    switch(&mut s, "rs_beauty");
    assert_eq!(get(&mut s, "keyShape.intensity"), json!(3.5));
    let width = get(&mut s, "defaultResolution.width");
    switch(&mut s, "rs_shadow");
    assert_eq!(get(&mut s, "defaultResolution.width"), width);
    // Read twice into one scene by import: no hang, no panic, the first scene's layers stay.
    let mut both = session();
    read_text(&mut both, SETUP, false);
    read_text(&mut both, SETUP, true);
    switch(&mut both, "rs_beauty");
    assert_eq!(get(&mut both, "|key|keyShape.intensity"), json!(3.5));
    // The imported setup drives its own imported layer, which picks the imported key by its pattern too.
    let imported: Vec<String> = run(&mut both, "ls", json!({"type": "renderSetupLayer"})).as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect();
    assert_eq!(imported.len(), 4, "{imported:?}");
}

#[test]
fn a_file_with_no_render_setup_reads_as_before() {
    let mut s = session();
    run(&mut s, "polySphere", json!({"name": "ball"}));
    run(&mut s, "createRenderLayer", json!({"args": ["ball"], "name": "night"}));
    let (text, _) = write_text(&mut s, "x.ma", None);
    assert!(!text.contains("renderSetup"), "{text}");
    let (mut back, warnings) = read(&text);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(members(&mut back, "night"), ["ball"]);
}
