//! The commands scripts call on a render setup (Mantis, Lighting 6.1d3b2): renderSetup -query -renderLayers,
//! renderSetupLegacyLayer, renderSetupFind, renderSetupSelect and renderLayerMembers, on the setup of
//! render_setup_fixture, right and wrong.

use aztek_scene::ma_file::read_text;
use aztek_scene::Session;
use serde_json::{json, Value};

mod render_setup_fixture;
use render_setup_fixture::SETUP;

fn session() -> Session {
    let mut s = Session::new();
    aztek_scene::cameras::make_defaults(&mut s.graph);
    aztek_scene::render_setup_cmds::register(&mut s.commands);
    s
}

fn read() -> Session {
    let mut s = session();
    let w = read_text(&mut s, SETUP, false);
    assert!(w.is_empty(), "{w:?}");
    s
}

fn run(s: &mut Session, name: &str, call: Value) -> Value {
    s.run(name, call).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn fails(s: &mut Session, name: &str, call: Value) -> String {
    match s.run(name, call) {
        Ok(v) => panic!("{name} should fail, gave {v}"),
        Err(e) => e.to_string(),
    }
}

fn find(s: &mut Session, call: Value) -> Value {
    run(s, "renderSetupFind", call)
}

fn selected(s: &mut Session, what: &str) -> Value {
    run(s, "renderSetupSelect", json!({"query": true, "queried": [what]}))
}

#[test]
fn the_setup_names_its_layers_in_list_order() {
    let mut s = read();
    assert_eq!(run(&mut s, "renderSetup", json!({"query": true, "queried": ["renderLayers"]})), json!(["beauty", "shadow"]));
    assert_eq!(run(&mut s, "renderSetupLegacyLayer", json!({"args": ["beauty"]})), json!("rs_beauty"));
    assert_eq!(run(&mut s, "renderSetupLegacyLayer", json!({"args": ["shadow"]})), json!("rs_shadow"));
    // A layer put first in the list by hand comes first.
    run(&mut s, "disconnectAttr", json!({"args": ["beauty.nxt", "shadow.prv"]}));
    run(&mut s, "connectAttr", json!({"args": ["shadow.nxt", "beauty.prv"]}));
    assert_eq!(run(&mut s, "renderSetup", json!({"query": true, "queried": ["renderLayers"]})), json!(["shadow", "beauty"]));
    // A layer taken out of the list is not the setup's.
    run(&mut s, "disconnectAttr", json!({"args": ["renderSetup.lit", "shadow.pls"]}));
    assert_eq!(run(&mut s, "renderSetup", json!({"query": true, "queried": ["renderLayers"]})), json!(["beauty"]));
}

#[test]
fn no_setup_and_wrong_calls() {
    let mut s = session();
    assert_eq!(run(&mut s, "renderSetup", json!({"query": true, "queried": ["renderLayers"]})), json!([]));
    assert!(fails(&mut s, "renderSetup", json!({})).contains("-query"));
    assert!(fails(&mut s, "renderSetup", json!({"query": true})).contains("-renderLayers"));
    assert!(fails(&mut s, "renderSetupLegacyLayer", json!({})).contains("name a render setup layer"));
    run(&mut s, "polySphere", json!({"name": "ball"}));
    assert!(fails(&mut s, "renderSetupLegacyLayer", json!({"args": ["ball"]})).contains("not a render setup layer"));
    assert!(fails(&mut s, "renderSetupLegacyLayer", json!({"args": ["nothing"]})).contains("no object matches name"));
    assert_eq!(find(&mut s, json!({"args": ["ball"]})), json!([]));
    assert!(fails(&mut s, "renderSetupFind", json!({})).contains("name the objects"));
    assert!(fails(&mut s, "renderSetupFind", json!({"args": ["ball"], "inRenderLayers": ["ball"]})).contains("not a render setup layer"));
    // A setup layer that drives no render layer.
    run(&mut s, "createNode", json!({"args": ["renderSetupLayer"], "name": "lost"}));
    assert!(fails(&mut s, "renderSetupLegacyLayer", json!({"args": ["lost"]})).contains("drives no render layer"));
}

#[test]
fn find_names_the_collections_that_pick_an_object() {
    let mut s = read();
    assert_eq!(find(&mut s, json!({"args": ["ball"]})), json!(["props"]));
    // A shape is in what picks its transform, and in what picks it itself.
    assert_eq!(find(&mut s, json!({"args": ["ballShape"]})), json!(["props", "propShapes"]));
    assert_eq!(find(&mut s, json!({"args": ["ballShape"], "includeLayers": true})), json!(["beauty", "props", "propShapes"]));
    // The collection turned off still picks the box.
    assert_eq!(find(&mut s, json!({"args": ["box"]})), json!(["props", "off"]));
    assert_eq!(find(&mut s, json!({"args": ["box"], "inRenderLayers": ["shadow"], "includeLayers": true})), json!(["shadow", "off"]));
    assert_eq!(find(&mut s, json!({"args": ["floor"], "inRenderLayers": ["beauty"]})), json!([]));
    assert_eq!(find(&mut s, json!({"args": ["|floor"]})), json!(["catcher"]));
    assert_eq!(find(&mut s, json!({"args": ["keyShape", "floor"]})), json!(["keys", "catcher"]));
    assert_eq!(find(&mut s, json!({"args": ["rim"]})), json!([]));
    assert_eq!(find(&mut s, json!({"args": ["defaultResolution"]})), json!(["RenderSettingsCollection"]));
    // As the reference's Outliner menu passes it: further layers after the flag's first, the last with the flag glued on.
    assert_eq!(
        find(&mut s, json!({"args": ["ballShape", "|floor", "shadow-includeLayers"], "inRenderLayers": ["beauty"]})),
        json!(["beauty", "props", "propShapes", "shadow", "catcher"])
    );
    assert_eq!(find(&mut s, json!({"args": ["floor", "beauty", "shadow"], "inRenderLayers": ["beauty"]})), json!(["catcher"]));
    // With one layer the flag is glued to the flag's own value (`-inRenderLayers beauty-includeLayers`).
    assert_eq!(
        find(&mut s, json!({"args": ["ballShape"], "inRenderLayers": ["beauty-includeLayers"]})),
        json!(["beauty", "props", "propShapes"])
    );
    assert!(fails(&mut s, "renderSetupFind", json!({"args": ["noSuch"]})).contains("noSuch"));
}

#[test]
fn select_makes_and_reads_the_selection_with_undo() {
    let mut s = read();
    run(&mut s, "select", json!({"args": ["ball"]}));
    run(&mut s, "renderSetupSelect", json!({"args": ["props", "beauty"]}));
    assert_eq!(selected(&mut s, "renderLayers"), json!(["beauty"]));
    assert_eq!(selected(&mut s, "collections"), json!(["props"]));
    assert_eq!(selected(&mut s, "overrides"), json!([]));
    run(&mut s, "renderSetupSelect", json!({"args": ["castsShadows", "width"], "additive": true}));
    assert_eq!(selected(&mut s, "overrides"), json!(["castsShadows", "width"]));
    run(&mut s, "renderSetupSelect", json!({"args": ["props"], "deselect": true}));
    assert_eq!(selected(&mut s, "collections"), json!([]));
    assert_eq!(selected(&mut s, "renderLayers"), json!(["beauty"]));
    // Undone, the selection is as it was before each call.
    run(&mut s, "undo", json!({}));
    assert_eq!(selected(&mut s, "collections"), json!(["props"]));
    run(&mut s, "undo", json!({}));
    run(&mut s, "undo", json!({}));
    let sel = run(&mut s, "ls", json!({"selection": true}));
    assert_eq!(sel, json!(["ball"]));
    // Selecting nothing clears the selection, as the Outliner's Find in Render Layers does when nothing was found.
    run(&mut s, "renderSetupSelect", json!({}));
    assert_eq!(run(&mut s, "ls", json!({"selection": true})), json!([]));
    // Wrong calls change nothing.
    run(&mut s, "renderSetupSelect", json!({"args": ["shadow"]}));
    assert!(fails(&mut s, "renderSetupSelect", json!({"args": ["ball"]})).contains("not a render setup layer"));
    assert!(fails(&mut s, "renderSetupSelect", json!({"args": ["noSuch"]})).contains("noSuch"));
    assert!(fails(&mut s, "renderSetupSelect", json!({"args": ["props"], "additive": true, "deselect": true})).contains("together"));
    assert!(fails(&mut s, "renderSetupSelect", json!({"query": true})).contains("name a flag"));
    assert_eq!(selected(&mut s, "renderLayers"), json!(["shadow"]));
    // The selectors are a part of their collection, not selected through this.
    assert!(fails(&mut s, "renderSetupSelect", json!({"args": ["propsSelector"]})).contains("not a render setup layer"));
}

#[test]
fn layer_members_by_setup_layer_and_render_layer() {
    let mut s = read();
    let objects = json!(["ball", "ballShape", "floor", "key", "keyShape", "rim"]);
    let ask = |s: &mut Session, layers: Value, not_in: bool| run(s, "renderLayerMembers", json!({"args": objects.clone(), "renderLayers": layers, "notIn": not_in}));
    assert_eq!(ask(&mut s, json!(["beauty"]), false), json!(["ball", "ballShape", "keyShape"]));
    assert_eq!(ask(&mut s, json!(["beauty"]), true), json!(["floor", "key", "rim"]));
    assert_eq!(ask(&mut s, json!(["beauty", "shadow"]), false), json!(["ball", "ballShape", "floor", "keyShape"]));
    // The render layers themselves: the default one holds everything, a driven one what its setup layer put in it.
    assert_eq!(ask(&mut s, json!(["defaultRenderLayer"]), true), json!([]));
    assert_eq!(ask(&mut s, json!(["rs_shadow"]), false), json!(["floor"]));
    // A collection turned off adds nothing, at once, without switching layers.
    run(&mut s, "setAttr", json!({"args": ["keys.selfEnabled", false]}));
    assert_eq!(ask(&mut s, json!(["beauty"]), false), json!(["ball", "ballShape"]));
    // A further layer after the flag's first is a layer.
    assert_eq!(run(&mut s, "renderLayerMembers", json!({"args": ["floor", "shadow"], "renderLayers": ["beauty"]})), json!(["floor"]));
    assert!(fails(&mut s, "renderLayerMembers", json!({"args": ["ball"]})).contains("-renderLayers"));
    assert!(fails(&mut s, "renderLayerMembers", json!({"args": ["ball"], "renderLayers": ["props"]})).contains("not a render layer"));
    assert!(fails(&mut s, "renderLayerMembers", json!({"args": ["noSuch"], "renderLayers": ["beauty"]})).contains("noSuch"));
    assert_eq!(run(&mut s, "renderLayerMembers", json!({"renderLayers": ["beauty"]})), json!([]));
}

#[test]
fn many_objects_and_layers_stay_quick() {
    // Two hundred objects and twenty layers, each with a collection by pattern: every command answers at once.
    let mut s = session();
    let mut text = String::from("createNode renderSetup -n \"renderSetup\";\n");
    for i in 0..200 {
        text += &format!("createNode transform -n \"thing{i}\";\ncreateNode mesh -n \"thing{i}Shape\" -p \"thing{i}\";\n");
    }
    let mut prev: Option<String> = None;
    for l in 0..20 {
        text += &format!(
            "createNode renderSetupLayer -n \"layer{l}\";\ncreateNode renderLayer -n \"rs_layer{l}\";\ncreateNode collection -n \"coll{l}\";\n\
             createNode simpleSelector -n \"coll{l}Selector\";\n\tsetAttr \".pat\" -type \"string\" \"thing{l}*\";\n\
             connectAttr \"rs_layer{l}.msg\" \"layer{l}.lrl\";\nconnectAttr \"renderSetup.lit\" \"layer{l}.pls\";\n\
             connectAttr \"coll{l}Selector.c\" \"coll{l}.sel\";\nconnectAttr \"layer{l}.lit\" \"coll{l}.pls\";\n"
        );
        if let Some(p) = &prev {
            text += &format!("connectAttr \"{p}.nxt\" \"layer{l}.prv\";\n");
        }
        prev = Some(format!("layer{l}"));
    }
    read_text(&mut s, &text, false);
    let started = std::time::Instant::now();
    let layers = run(&mut s, "renderSetup", json!({"query": true, "queried": ["renderLayers"]}));
    assert_eq!(layers.as_array().unwrap().len(), 20);
    assert_eq!(layers[19], json!("layer19"));
    // thing1, thing10 to thing19 and thing100 to thing199 match `thing1*`.
    assert_eq!(find(&mut s, json!({"args": ["thing150Shape"], "includeLayers": true})), json!(["layer1", "coll1", "layer15", "coll15"]));
    let all: Vec<String> = (0..200).map(|i| format!("thing{i}")).collect();
    let inside = run(&mut s, "renderLayerMembers", json!({"args": all, "renderLayers": ["layer0"]}));
    assert_eq!(inside, json!(["thing0"]));
    assert!(started.elapsed().as_secs() < 20, "{:?}", started.elapsed());
}

// ---- the Render Setup window's snapshot and renderSetupHighlight (Lighting 6.1d3b3) ------------------------------

fn window(s: &Session) -> Value {
    aztek_scene::render_setup_cmds::window_state(&s.graph)
}

fn child<'a>(v: &'a Value, name: &str) -> &'a Value {
    v["children"].as_array().unwrap().iter().find(|c| c["name"] == name).unwrap_or_else(|| panic!("no {name} under {}", v["name"]))
}

#[test]
fn the_window_shows_the_setup_as_a_tree_in_list_order() {
    let s = read();
    let w = window(&s);
    assert_eq!(w["hasSetup"], json!(true));
    assert_eq!(w["sceneVisible"], json!(true));
    let layers = w["layers"].as_array().unwrap();
    assert_eq!(layers.iter().map(|l| l["name"].clone()).collect::<Vec<_>>(), vec![json!("beauty"), json!("shadow")]);
    let beauty = &layers[0];
    assert_eq!(beauty["kind"], json!("layer"));
    assert_eq!(beauty["legacy"], json!("rs_beauty"));
    assert_eq!(beauty["visible"], json!(false));
    assert_eq!(beauty["renderable"], json!(true));
    assert_eq!(beauty["children"].as_array().unwrap().iter().map(|c| c["name"].clone()).collect::<Vec<_>>(), vec![json!("props"), json!("keys")]);
    let props = child(beauty, "props");
    assert_eq!(props["selector"]["pattern"], json!("ball, box"));
    assert_eq!(props["selector"]["typeFilter"], json!(0));
    assert_eq!(props["picks"], json!(2));
    let shapes = child(props, "propShapes");
    assert_eq!(shapes["selector"]["typeFilter"], json!(2));
    let cast = child(shapes, "castsShadows");
    assert_eq!(cast["kind"], json!("absOverride"));
    assert_eq!(cast["attribute"], json!("castsShadows"));
    assert_eq!(cast["value"], json!(false));
    let intensity = child(child(beauty, "keys"), "intensity");
    assert_eq!(intensity["value"].as_f64(), Some(3.5));
    assert_eq!(intensity["valueType"], json!("float"));
    assert_eq!(cast["valueType"], json!("bool"));
    let shadow = &layers[1];
    let rsc = child(shadow, "RenderSettingsCollection");
    assert_eq!(rsc["kind"], json!("renderSettingsCollection"));
    assert_eq!(rsc["selector"]["staticSelection"], json!(["defaultRenderGlobals", "defaultResolution"]));
    let width = child(rsc, "width");
    assert_eq!(width["kind"], json!("absUniqueOverride"));
    assert_eq!(width["target"], json!("defaultResolution"));
    assert_eq!(width["value"], json!(320));
    assert_eq!(width["valueType"], json!("int"));
    let off = child(shadow, "off");
    assert_eq!(off["on"], json!(false));
    assert_eq!(off["enabled"], json!(false));
}

#[test]
fn a_number_override_holding_a_whole_number_is_still_a_number() {
    let mut s = read();
    run(&mut s, "setAttr", json!({"args": ["intensity.attrValue", 400.0]}));
    let w = window(&s);
    let intensity = child(child(&w["layers"][0], "keys"), "intensity");
    assert_eq!(intensity["value"].as_f64(), Some(400.0));
    assert_eq!(intensity["valueType"], json!("float"));
}

#[test]
fn the_window_follows_the_visible_layer_and_the_selection() {
    let mut s = read();
    run(&mut s, "editRenderLayerGlobals", json!({"currentRenderLayer": "rs_shadow"}));
    run(&mut s, "renderSetupSelect", json!({"args": ["props", "width"]}));
    let w = window(&s);
    assert_eq!(w["sceneVisible"], json!(false));
    assert_eq!(w["currentRenderLayer"], json!("rs_shadow"));
    assert_eq!(w["layers"][1]["visible"], json!(true));
    assert_eq!(w["layers"][0]["visible"], json!(false));
    assert_eq!(w["selected"], json!(["props", "width"]));
    run(&mut s, "setAttr", json!({"args": ["rs_beauty.renderable", false]}));
    assert_eq!(window(&s)["layers"][0]["renderable"], json!(false));
}

#[test]
fn the_window_reads_wrong_setups_without_hanging() {
    // No setup at all.
    let s = session();
    let w = window(&s);
    assert_eq!(w["hasSetup"], json!(false));
    assert_eq!(w["layers"], json!([]));
    // A collection with no selector, and a list whose items point at each other.
    let mut s = read();
    run(&mut s, "disconnectAttr", json!({"args": ["keysSelector.c", "keys.sel"]}));
    run(&mut s, "connectAttr", json!({"args": ["keys.nxt", "props.prv"], "force": true}));
    let w = window(&s);
    let keys = child(&w["layers"][0], "keys");
    assert_eq!(keys["selector"], Value::Null);
    assert_eq!(keys["picks"], json!(0));
    // Each node is shown once however the list loops.
    let text = w.to_string();
    assert_eq!(text.matches("\"name\":\"props\"").count(), 1, "{text}");
    assert_eq!(text.matches("\"name\":\"keys\"").count(), 1, "{text}");
    // A collection made its own parent's parent (props under propShapes, under props) drops out of its layer; the
    // window still answers.
    run(&mut s, "connectAttr", json!({"args": ["propShapes.lit", "props.pls"], "force": true}));
    let w = window(&s);
    assert!(w["layers"][0]["children"].as_array().unwrap().iter().all(|c| c["name"] != "props"), "{w}");
}

#[test]
fn highlight_marks_the_collections_that_pick_the_objects() {
    let mut s = read();
    run(&mut s, "renderSetupHighlight", json!({"args": ["ballShape"]}));
    let w = window(&s);
    let beauty = &w["layers"][0];
    // props picks ball, which holds ballShape; propShapes picks ballShape itself; keys picks only lights.
    assert_eq!(child(beauty, "props")["highlighted"], json!(true));
    assert_eq!(child(child(beauty, "props"), "propShapes")["highlighted"], json!(true));
    assert_eq!(child(beauty, "keys")["highlighted"], json!(false));
    assert_eq!(w["highlighted"], json!(["ballShape"]));
    // A name not in the scene fails and leaves the marks as they were.
    let e = fails(&mut s, "renderSetupHighlight", json!({"args": ["nothing"]}));
    assert!(e.contains("nothing"), "{e}");
    assert_eq!(child(&window(&s)["layers"][0], "props")["highlighted"], json!(true));
    // Nothing named marks nothing; a deleted object marks nothing.
    run(&mut s, "renderSetupHighlight", json!({}));
    assert_eq!(child(&window(&s)["layers"][0], "props")["highlighted"], json!(false));
    run(&mut s, "renderSetupHighlight", json!({"args": ["box"]}));
    run(&mut s, "delete", json!({"args": ["box"]}));
    assert_eq!(window(&s)["highlighted"], json!([]));
}

#[test]
fn a_collection_names_at_most_two_hundred_of_what_it_picks() {
    let mut s = read();
    for i in 0..250 {
        run(&mut s, "createNode", json!({"args": ["transform"], "name": format!("many{i}")}));
    }
    run(&mut s, "setAttr", json!({"args": ["propsSelector.pattern", "many*"], "type": "string"}));
    let w = window(&s);
    let props = child(&w["layers"][0], "props");
    assert_eq!(props["picks"], json!(250));
    assert_eq!(props["picked"].as_array().unwrap().len(), 200);
}

#[test]
fn the_window_shows_relative_overrides_with_their_multiply_and_offset() {
    let mut s = session();
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/unit_scenes/lighting/a_render_setup_that_dims_and_tints.ma")).unwrap();
    read_text(&mut s, &text, false);
    let w = window(&s);
    let layer = &w["layers"][0];
    assert_eq!(layer["name"], json!("lateNight"));
    let fill = child(child(layer, "fillLight"), "intensity1");
    assert_eq!(fill["kind"], json!("relOverride"));
    assert_eq!(fill["attribute"], json!("intensity"));
    assert_eq!(fill["multiply"].as_f64(), Some(0.5));
    assert_eq!(fill["offset"].as_f64(), Some(0.05));
    assert_eq!(fill["multiplyType"], json!("float"));
    let color = child(child(layer, "candleFlames"), "color");
    assert_eq!(color["multiply"], json!([1.0, 0.75, 0.5]));
    assert_eq!(color["multiplyType"], json!("float3"));
    let unique = w.to_string();
    assert!(unique.contains("\"kind\":\"relUniqueOverride\""), "{unique}");
    assert!(!unique.contains("notApplied"), "{unique}");
}
