//! Render layers (Mantis, Lighting 6.1d1): members, adjustments, switching layers, files and Harold.

use std::sync::Arc;

use aztek_scene::harold::{self, Request, Translator};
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

fn set(s: &mut Session, plug: &str, v: Value) {
    let mut args = vec![json!(plug)];
    match v {
        Value::Array(a) => args.extend(a),
        v => args.push(v),
    }
    run(s, "setAttr", json!({"args": args}));
}

fn current(s: &mut Session) -> Value {
    run(s, "editRenderLayerGlobals", json!({"query": true, "queried": ["currentRenderLayer"]}))
}

fn switch(s: &mut Session, layer: &str) {
    run(s, "editRenderLayerGlobals", json!({"currentRenderLayer": layer}));
}

/// A ball and a box on a floor, under a light.
fn stage() -> Session {
    let mut s = session();
    run(&mut s, "polySphere", json!({"name": "ball"}));
    run(&mut s, "polyCube", json!({"name": "box"}));
    run(&mut s, "polyPlane", json!({"name": "floor", "width": 10, "height": 10}));
    run(&mut s, "pointLight", json!({"name": "key"}));
    s
}

#[test]
fn a_layer_holds_the_objects_named_or_selected() {
    let mut s = stage();
    run(&mut s, "select", json!({"args": ["ball"]}));
    let l = run(&mut s, "createRenderLayer", json!({}));
    assert_eq!(l, json!("layer1"));
    assert_eq!(run(&mut s, "editRenderLayerMembers", json!({"args": ["layer1"], "query": true})), json!(["ball"]));
    let l2 = run(&mut s, "createRenderLayer", json!({"args": ["box", "key"], "name": "boxPass", "makeCurrent": true}));
    assert_eq!(l2, json!("boxPass"));
    assert_eq!(current(&mut s), json!("boxPass"));
    assert_eq!(run(&mut s, "editRenderLayerMembers", json!({"args": ["boxPass"], "query": true})), json!(["box", "key"]));
    // Added and taken out; adding twice adds nothing.
    assert_eq!(run(&mut s, "editRenderLayerMembers", json!({"args": ["boxPass", "floor"]})), json!(1));
    assert_eq!(run(&mut s, "editRenderLayerMembers", json!({"args": ["boxPass", "floor"]})), json!(0));
    assert_eq!(run(&mut s, "editRenderLayerMembers", json!({"args": ["boxPass", "box"], "remove": true})), json!(1));
    assert_eq!(run(&mut s, "editRenderLayerMembers", json!({"args": ["boxPass"], "query": true})), json!(["floor", "key"]));
    // An empty layer, a numbered one, and the default layer holds everything.
    run(&mut s, "createRenderLayer", json!({"empty": true, "name": "nothing", "number": 7}));
    assert_eq!(run(&mut s, "editRenderLayerMembers", json!({"args": ["nothing"], "query": true})), json!([]));
    assert_eq!(get(&mut s, "nothing.identification"), json!(7));
    assert!(s.run("editRenderLayerMembers", json!({"args": ["defaultRenderLayer", "ball"]})).is_err());
    assert!(s.run("editRenderLayerMembers", json!({"args": ["noSuchLayer", "ball"]})).is_err());
    assert!(s.run("editRenderLayerGlobals", json!({"currentRenderLayer": "ball"})).is_err());
}

#[test]
fn switching_layers_sets_and_puts_back_adjusted_values() {
    let mut s = stage();
    run(&mut s, "createRenderLayer", json!({"args": ["ball", "key"], "name": "night"}));
    set(&mut s, "keyShape.intensity", json!(2.0));
    set(&mut s, "ball.translateY", json!(1.0));
    // Adjusted in a layer that is not current: the layer starts with the value outside it.
    run(&mut s, "editRenderLayerAdjustment", json!({"args": ["keyShape.intensity", "ball.ty"], "layer": "night"}));
    assert_eq!(run(&mut s, "editRenderLayerAdjustment", json!({"query": true, "layer": "night"})), json!(["keyShape.intensity", "ball.translateY"]));
    switch(&mut s, "night");
    assert_eq!(get(&mut s, "keyShape.intensity"), json!(2.0));
    // Changed while the layer is current: the layer's value.
    set(&mut s, "keyShape.intensity", json!(0.25));
    set(&mut s, "ball.translateY", json!(3.0));
    // Not adjusted: the same in every layer.
    set(&mut s, "box.translateX", json!(5.0));
    switch(&mut s, "defaultRenderLayer");
    assert_eq!(get(&mut s, "keyShape.intensity"), json!(2.0));
    assert_eq!(get(&mut s, "ball.translateY"), json!(1.0));
    assert_eq!(get(&mut s, "box.translateX"), json!(5.0));
    // Changed outside the layer: the layer keeps its own.
    set(&mut s, "keyShape.intensity", json!(4.0));
    switch(&mut s, "night");
    assert_eq!(get(&mut s, "keyShape.intensity"), json!(0.25));
    assert_eq!(get(&mut s, "ball.translateY"), json!(3.0));
    // Taken off while current: back to the value outside the layer.
    run(&mut s, "editRenderLayerAdjustment", json!({"args": ["keyShape.intensity"], "remove": true}));
    assert_eq!(get(&mut s, "keyShape.intensity"), json!(4.0));
    switch(&mut s, "defaultRenderLayer");
    assert_eq!(get(&mut s, "keyShape.intensity"), json!(4.0));
    assert_eq!(get(&mut s, "ball.translateY"), json!(1.0));
}

#[test]
fn a_colour_an_enum_and_a_bool_are_adjusted_too() {
    let mut s = stage();
    run(&mut s, "createRenderLayer", json!({"args": ["ball"], "name": "red"}));
    let sh = run(&mut s, "shadingNode", json!({"args": ["lambert"], "asShader": true, "name": "paint"}));
    assert_eq!(sh, json!("paint"));
    run(&mut s, "editRenderLayerGlobals", json!({"currentRenderLayer": "red"}));
    run(&mut s, "editRenderLayerAdjustment", json!({"args": ["paint.color", "ballShape.castsShadows", "ballShape.displaySmoothMesh"]}));
    set(&mut s, "paint.color", json!([1.0, 0.0, 0.0]));
    set(&mut s, "ballShape.castsShadows", json!(false));
    set(&mut s, "ballShape.displaySmoothMesh", json!(2));
    switch(&mut s, "defaultRenderLayer");
    assert_eq!(get(&mut s, "paint.color"), json!([0.5, 0.5, 0.5]));
    assert_eq!(get(&mut s, "ballShape.castsShadows"), json!(true));
    assert_eq!(get(&mut s, "ballShape.displaySmoothMesh"), json!(0));
    switch(&mut s, "red");
    assert_eq!(get(&mut s, "paint.color"), json!([1.0, 0.0, 0.0]));
    assert_eq!(get(&mut s, "ballShape.castsShadows"), json!(false));
    assert_eq!(get(&mut s, "ballShape.displaySmoothMesh"), json!(2));
}

#[test]
fn what_cannot_be_adjusted_is_refused() {
    let mut s = stage();
    run(&mut s, "createRenderLayer", json!({"args": ["ball"], "name": "night"}));
    // The default layer takes none, a driven plug takes none, a plug that is not there fails.
    assert!(s.run("editRenderLayerAdjustment", json!({"args": ["ball.tx"], "layer": "defaultRenderLayer"})).is_err());
    run(&mut s, "connectAttr", json!({"args": ["box.tx", "ball.tz"]}));
    assert!(s.run("editRenderLayerAdjustment", json!({"args": ["ball.tz"], "layer": "night"})).is_err());
    assert!(s.run("editRenderLayerAdjustment", json!({"args": ["ball.noSuchAttr"], "layer": "night"})).is_err());
    assert!(s.run("editRenderLayerAdjustment", json!({"args": ["ballShape.outMesh"], "layer": "night"})).is_err());
    // Adjusting twice is one adjustment.
    run(&mut s, "editRenderLayerAdjustment", json!({"args": ["ball.tx"], "layer": "night"}));
    run(&mut s, "editRenderLayerAdjustment", json!({"args": ["ball.tx"], "layer": "night"}));
    assert_eq!(run(&mut s, "editRenderLayerAdjustment", json!({"query": true, "layer": "night"})), json!(["ball.translateX"]));
    // Which layers adjust a plug.
    assert_eq!(run(&mut s, "editRenderLayerAdjustment", json!({"args": ["ball.tx"], "query": true})), json!(["night"]));
}

#[test]
fn undo_takes_a_switch_back() {
    let mut s = stage();
    run(&mut s, "createRenderLayer", json!({"args": ["ball"], "name": "night"}));
    run(&mut s, "editRenderLayerAdjustment", json!({"args": ["ball.tx"], "layer": "night"}));
    switch(&mut s, "night");
    set(&mut s, "ball.tx", json!(9.0));
    switch(&mut s, "defaultRenderLayer");
    assert_eq!(get(&mut s, "ball.tx"), json!(0.0));
    run(&mut s, "undo", json!({}));
    assert_eq!(current(&mut s), json!("night"));
    assert_eq!(get(&mut s, "ball.tx"), json!(9.0));
    run(&mut s, "redo", json!({}));
    assert_eq!(current(&mut s), json!("defaultRenderLayer"));
    assert_eq!(get(&mut s, "ball.tx"), json!(0.0));
}

#[test]
fn a_layer_deleted_while_current_gives_the_values_back_at_the_next_switch() {
    let mut s = stage();
    run(&mut s, "createRenderLayer", json!({"args": ["ball"], "name": "night", "makeCurrent": true}));
    run(&mut s, "editRenderLayerAdjustment", json!({"args": ["ball.tx"]}));
    set(&mut s, "ball.tx", json!(9.0));
    run(&mut s, "delete", json!({"args": ["night"]}));
    // The default layer is current again.
    assert_eq!(current(&mut s), json!("defaultRenderLayer"));
    run(&mut s, "createRenderLayer", json!({"args": ["box"], "name": "other", "makeCurrent": true}));
    assert_eq!(get(&mut s, "ball.tx"), json!(0.0));
    // Switching twice, or to the layer already current, changes nothing.
    switch(&mut s, "other");
    switch(&mut s, "other");
    assert_eq!(get(&mut s, "ball.tx"), json!(0.0));
}

#[test]
fn objects_made_while_in_a_layer_join_it() {
    let mut s = stage();
    run(&mut s, "createRenderLayer", json!({"empty": true, "name": "night", "makeCurrent": true}));
    run(&mut s, "polyTorus", json!({"name": "ring"}));
    assert_eq!(run(&mut s, "editRenderLayerMembers", json!({"args": ["night"], "query": true})), json!(["ring"]));
    switch(&mut s, "defaultRenderLayer");
    run(&mut s, "polyCone", json!({"name": "cone"}));
    assert_eq!(run(&mut s, "editRenderLayerMembers", json!({"args": ["night"], "query": true})), json!(["ring"]));
}

fn small(s: &mut Session) {
    for (p, v) in [("defaultResolution.width", 16), ("defaultResolution.height", 16), ("defaultHaroldRenderOptions.AASamples", 1), ("defaultHaroldRenderOptions.GIDiffuseDepth", 0)] {
        run(s, "setAttr", json!({"args": [p, v]}));
    }
}

fn centre_red(s: &mut Session) -> f32 {
    let mut tr = Translator::default();
    let (scene, _) = harold::translate(s, &mut tr, &Request { camera: Some("top".into()), ..Default::default() }).unwrap();
    let (film, _) = aztek_render::render::render(Arc::new(scene), 2);
    let px = film.pixels(0);
    let (w, h) = (film.width as usize, film.height as usize);
    px[(h / 2) * w + w / 2].x
}

#[test]
fn harold_renders_the_current_layers_members_only() {
    let mut s = session();
    run(&mut s, "polyPlane", json!({"name": "floor", "width": 40, "height": 40}));
    run(&mut s, "pointLight", json!({"position": [0.0, 2.0, 0.0], "name": "key"}));
    small(&mut s);
    run(&mut s, "setAttr", json!({"args": ["topShape.orthographicWidth", 0.2]}));
    assert!(centre_red(&mut s) > 0.01);
    // A layer without the floor: nothing to see.
    run(&mut s, "createRenderLayer", json!({"args": ["key"], "name": "lightOnly", "makeCurrent": true}));
    assert!(centre_red(&mut s) < 1e-5);
    // With the floor and a far light but not the key: the floor is there, and the key does not light it. (With no
    // light at all the default light would.)
    run(&mut s, "pointLight", json!({"position": [500.0, 2.0, 0.0], "name": "far", "intensity": 0.01}));
    run(&mut s, "createRenderLayer", json!({"args": ["floor", "far"], "name": "floorOnly", "makeCurrent": true}));
    assert!(centre_red(&mut s) < 1e-4);
    run(&mut s, "editRenderLayerMembers", json!({"args": ["floorOnly", "key"]}));
    let lit = centre_red(&mut s);
    assert!(lit > 0.01);
    // An adjusted intensity renders in its layer.
    run(&mut s, "editRenderLayerAdjustment", json!({"args": ["keyShape.intensity"]}));
    set(&mut s, "keyShape.intensity", json!(0.5));
    assert!((centre_red(&mut s) - lit * 0.5).abs() < lit * 0.05);
    switch(&mut s, "defaultRenderLayer");
    assert!((centre_red(&mut s) - lit).abs() < lit * 0.05);
}

#[test]
fn layers_round_trip_through_ma_aza_and_azb_saved_in_a_layer() {
    let mut s = stage();
    run(&mut s, "createRenderLayer", json!({"args": ["ball", "key"], "name": "night"}));
    run(&mut s, "createRenderLayer", json!({"args": ["box"], "name": "boxes", "global": false}));
    run(&mut s, "setAttr", json!({"args": ["boxes.renderable", false]}));
    run(&mut s, "editRenderLayerAdjustment", json!({"args": ["keyShape.intensity", "keyShape.color", "ballShape.castsShadows"], "layer": "night"}));
    switch(&mut s, "night");
    set(&mut s, "keyShape.intensity", json!(0.25));
    set(&mut s, "keyShape.color", json!([0.2, 0.3, 0.9]));
    set(&mut s, "ballShape.castsShadows", json!(false));
    let (text, warnings) = write_text(&mut s, "x.ma", None);
    assert!(warnings.is_empty(), "{warnings:?}");
    for line in [
        "createNode renderLayer -n \"night\";",
        "createNode renderLayer -n \"boxes\";",
        "setAttr \".rndr\" no;",
        "setAttr \".crl\" 1;",
        "connectAttr \"renderLayerManager.rlmi[1]\" \"night.rlid\";",
        "connectAttr \"night.ri\" \"ball.rlio[0]\";",
        "connectAttr \"keyShape.intensity\" \"night.adjs[0].plg\";",
        "setAttr \".adjs[1].val\" -type \"float3\" 0.2 0.3 0.9;",
        "setAttr \".adjs[2].val\" no;",
    ] {
        assert!(text.contains(line), "{line}\n{text}");
    }
    assert_eq!(text.matches("createNode renderLayer -n \"defaultRenderLayer\"").count(), 1);
    let check = |back: &mut Session, what: &str| {
        assert_eq!(current(back), json!("night"), "{what}");
        assert_eq!(get(back, "keyShape.intensity"), json!(0.25), "{what}");
        assert_eq!(run(back, "editRenderLayerMembers", json!({"args": ["night"], "query": true})), json!(["ball", "key"]), "{what}");
        assert_eq!(get(back, "boxes.renderable"), json!(false), "{what}");
        switch(back, "defaultRenderLayer");
        assert_eq!(get(back, "keyShape.intensity"), json!(1.0), "{what}");
        assert_eq!(get(back, "keyShape.color"), json!([1.0, 1.0, 1.0]), "{what}");
        assert_eq!(get(back, "ballShape.castsShadows"), json!(true), "{what}");
        switch(back, "night");
        assert_eq!(get(back, "ballShape.castsShadows"), json!(false), "{what}");
        let c = get(back, "keyShape.color");
        assert!((c[2].as_f64().unwrap() - 0.9).abs() < 1e-6, "{what}: {c}");
    };
    let mut again = session();
    let warnings = read_text(&mut again, &text, false);
    assert!(warnings.is_empty(), "{warnings:?}");
    check(&mut again, "ma");
    // Written again, it is the same file.
    let mut third = session();
    read_text(&mut third, &text, false);
    let (second, _) = write_text(&mut third, "x.ma", None);
    assert_eq!(second.lines().filter(|l| l.contains("render") || l.contains("rlio") || l.contains("adjs")).collect::<Vec<_>>(), text.lines().filter(|l| l.contains("render") || l.contains("rlio") || l.contains("adjs")).collect::<Vec<_>>());
    let dir = std::env::temp_dir().join(format!("az_render_layers_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for ext in ["aza", "azb"] {
        let path = dir.join(format!("night.{ext}"));
        let p = path.to_string_lossy().replace('\\', "/");
        run(&mut s, "file", json!({"args": [p.clone()], "exportAll": true, "type": if ext == "aza" { "aztekAscii" } else { "aztekBinary" }}));
        let mut back = Session::new();
        let w = aztek_scene::ma_file::open_scene(&mut back, &p).unwrap();
        assert!(w.is_empty(), "{w:?}");
        check(&mut back, ext);
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn members_written_the_older_way_still_read() {
    // Before 16/12/2026 Aztek wrote a member as the object's rlio into the layer's dsm.
    let mut s = stage();
    run(&mut s, "createRenderLayer", json!({"args": ["ball"], "name": "night"}));
    let (text, _) = write_text(&mut s, "x.ma", None);
    let older = text.replace("connectAttr \"night.ri\" \"ball.rlio[0]\";", "connectAttr \"ball.rlio[0]\" \"night.dsm\" -na;");
    assert_ne!(older, text);
    let mut back = session();
    let warnings = read_text(&mut back, &older, false);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(run(&mut back, "editRenderLayerMembers", json!({"args": ["night"], "query": true})), json!(["ball"]));
}

#[test]
fn a_file_imported_in_a_layer_keeps_the_scenes_current_layer() {
    let mut s = stage();
    run(&mut s, "createRenderLayer", json!({"args": ["ball"], "name": "night", "makeCurrent": true}));
    run(&mut s, "editRenderLayerAdjustment", json!({"args": ["ball.tx"]}));
    set(&mut s, "ball.tx", json!(9.0));
    let (text, _) = write_text(&mut s, "x.ma", None);
    let mut other = session();
    run(&mut other, "createRenderLayer", json!({"empty": true, "name": "night"}));
    let warnings = read_text(&mut other, &text, true);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(current(&mut other), json!("defaultRenderLayer"));
    // Outside the layer, the imported ball stands where it stood outside it; its layer has a name of its own now and
    // keeps its value.
    assert_eq!(get(&mut other, "ball.tx"), json!(0.0));
    // Nothing is left on the scene's default layer to put back.
    assert_eq!(run(&mut other, "editRenderLayerAdjustment", json!({"query": true, "layer": "defaultRenderLayer"})), json!([]));
    let layers: Vec<String> = run(&mut other, "ls", json!({"type": "renderLayer"})).as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect();
    assert_eq!(layers.len(), 3, "{layers:?}");
    switch(&mut other, "night1");
    assert_eq!(get(&mut other, "ball.tx"), json!(9.0));
}

#[test]
fn a_hand_written_file_from_the_reference_reads() {
    // As the reference writes a legacy render layer, by hand: its number from the manager, a member (the layer's ri
    // into the object's rlio, as a file the reference wrote shows), an adjustment.
    let text = r#"//Maya ASCII 2024 scene
requires maya "2024";
createNode transform -n "ball";
createNode mesh -n "ballShape" -p "ball";
createNode polySphere -n "polySphere1";
createNode renderLayerManager -n "renderLayerManager";
	setAttr -s 2 ".rlmi[1]"  1;
createNode renderLayer -n "defaultRenderLayer";
	setAttr ".g" yes;
createNode renderLayer -n "shadowPass";
	setAttr ".adjs[0].val" no;
connectAttr "polySphere1.out" "ballShape.i";
connectAttr "renderLayerManager.rlmi[0]" "defaultRenderLayer.rlid";
connectAttr "renderLayerManager.rlmi[1]" "shadowPass.rlid";
connectAttr "shadowPass.ri" "ball.rlio[0]";
connectAttr "ballShape.vis" "shadowPass.adjs[0].plg";
"#;
    let mut s = session();
    let warnings = read_text(&mut s, text, false);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(get(&mut s, "shadowPass.identification"), json!(1));
    assert_eq!(run(&mut s, "editRenderLayerMembers", json!({"args": ["shadowPass"], "query": true})), json!(["ball"]));
    assert_eq!(get(&mut s, "ballShape.primaryVisibility"), json!(true));
    switch(&mut s, "shadowPass");
    assert_eq!(get(&mut s, "ballShape.primaryVisibility"), json!(false));
}
