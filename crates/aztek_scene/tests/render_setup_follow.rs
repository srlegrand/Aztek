//! A render setup layer that follows the scene while it is current (Mantis, Lighting 6.1d3c3): objects made, renamed
//! or deleted join and leave it as its collections pick, and its overrides, selectors and collections changed by any
//! command take effect at once, inside the command's undo step.

use aztek_scene::ma_file::read_text;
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

fn set(s: &mut Session, plug: &str, v: Value) {
    run(s, "setAttr", json!({"args": [plug, v]}));
}

fn set_text(s: &mut Session, plug: &str, v: &str) {
    run(s, "setAttr", json!({"args": [plug, v], "type": "string"}));
}

fn switch(s: &mut Session, layer: &str) {
    run(s, "editRenderLayerGlobals", json!({"currentRenderLayer": layer}));
}

fn members(s: &mut Session, layer: &str) -> Vec<String> {
    let v = run(s, "editRenderLayerMembers", json!({"args": [layer], "query": true}));
    let mut out: Vec<String> = v.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(|t| t.rsplit('|').next().unwrap().to_string())).collect()).unwrap_or_default();
    out.sort();
    out
}

fn undo(s: &mut Session) {
    run(s, "undo", json!({}));
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-5
}

fn setup() -> Session {
    let mut s = Session::new();
    aztek_scene::cameras::make_defaults(&mut s.graph);
    let w = read_text(&mut s, SETUP, false);
    assert!(w.is_empty(), "{w:?}");
    s
}

fn light(s: &mut Session, name: &str) {
    run(s, "createNode", json!({"args": ["transform"], "name": name}));
    run(s, "createNode", json!({"args": ["pointLight"], "name": format!("{name}Shape"), "parent": name}));
}

#[test]
fn a_light_made_in_the_layer_takes_its_override_at_once() {
    let mut s = setup();
    switch(&mut s, "rs_beauty");
    assert!(close(num(&mut s, "keyShape.intensity"), 3.5));
    light(&mut s, "fillkey");
    // Picked by `keys` ("::*key*", lights) the moment it is made, without switching again.
    assert!(close(num(&mut s, "fillkeyShape.intensity"), 3.5), "{}", num(&mut s, "fillkeyShape.intensity"));
    assert!(members(&mut s, "rs_beauty").contains(&"fillkeyShape".to_string()));
    // A light the collections do not pick does not join, as it would join a layer no setup drives.
    light(&mut s, "lamp");
    assert!(close(num(&mut s, "lampShape.intensity"), 1.0));
    let m = members(&mut s, "rs_beauty");
    assert!(!m.iter().any(|n| n.starts_with("lamp")), "{m:?}");
    // Outside the layer the new light has the value it was made with.
    switch(&mut s, "defaultRenderLayer");
    assert!(close(num(&mut s, "fillkeyShape.intensity"), 1.0));
    assert!(close(num(&mut s, "keyShape.intensity"), 1.0));
}

#[test]
fn an_override_changed_by_set_attr_takes_effect_and_undoes() {
    let mut s = setup();
    switch(&mut s, "rs_beauty");
    set(&mut s, "intensity.attrValue", json!(5.0));
    assert!(close(num(&mut s, "keyShape.intensity"), 5.0), "{}", num(&mut s, "keyShape.intensity"));
    undo(&mut s);
    assert!(close(num(&mut s, "intensity.attrValue"), 3.5));
    assert!(close(num(&mut s, "keyShape.intensity"), 3.5), "{}", num(&mut s, "keyShape.intensity"));
    run(&mut s, "redo", json!({}));
    assert!(close(num(&mut s, "keyShape.intensity"), 5.0));
    // Leaving the layer puts back the value outside it.
    switch(&mut s, "defaultRenderLayer");
    assert!(close(num(&mut s, "keyShape.intensity"), 1.0));
}

#[test]
fn an_override_changed_outside_its_layer_waits_for_it() {
    let mut s = setup();
    set(&mut s, "intensity.attrValue", json!(6.0));
    assert!(close(num(&mut s, "keyShape.intensity"), 1.0));
    switch(&mut s, "rs_beauty");
    assert!(close(num(&mut s, "keyShape.intensity"), 6.0));
    // The other setup layer's overrides leave this one alone.
    set(&mut s, "width.attrValue", json!(200));
    let width = num(&mut s, "defaultResolution.width");
    assert!(!close(width, 200.0), "{width}");
}

#[test]
fn turning_a_collection_off_and_on_in_the_layer() {
    let mut s = setup();
    switch(&mut s, "rs_beauty");
    set(&mut s, "keys.selfEnabled", json!(false));
    assert!(close(num(&mut s, "keyShape.intensity"), 1.0));
    assert!(!members(&mut s, "rs_beauty").contains(&"keyShape".to_string()));
    set(&mut s, "keys.selfEnabled", json!(true));
    assert!(close(num(&mut s, "keyShape.intensity"), 3.5));
    // The override alone.
    set(&mut s, "castsShadows.selfEnabled", json!(false));
    assert!(close(num(&mut s, "ballShape.castsShadows"), 1.0));
    set(&mut s, "castsShadows.selfEnabled", json!(true));
    assert!(close(num(&mut s, "ballShape.castsShadows"), 0.0));
}

#[test]
fn a_selector_changed_in_the_layer_picks_again() {
    let mut s = setup();
    switch(&mut s, "rs_beauty");
    assert!(close(num(&mut s, "boxShape.castsShadows"), 0.0));
    set_text(&mut s, "propsSelector.pattern", "ball");
    assert!(close(num(&mut s, "boxShape.castsShadows"), 1.0));
    assert!(close(num(&mut s, "ballShape.castsShadows"), 0.0));
    let m = members(&mut s, "rs_beauty");
    assert!(!m.iter().any(|n| n.starts_with("box")), "{m:?}");
    undo(&mut s);
    assert!(close(num(&mut s, "boxShape.castsShadows"), 0.0));
    assert!(members(&mut s, "rs_beauty").contains(&"box".to_string()));
}

#[test]
fn renaming_into_and_out_of_a_pattern() {
    let mut s = setup();
    switch(&mut s, "rs_beauty");
    assert!(close(num(&mut s, "rimShape.intensity"), 1.0));
    run(&mut s, "rename", json!({"args": ["rimShape", "rimkeyShape"]}));
    assert!(close(num(&mut s, "rimkeyShape.intensity"), 3.5));
    run(&mut s, "rename", json!({"args": ["rimkeyShape", "rimShape"]}));
    assert!(close(num(&mut s, "rimShape.intensity"), 1.0), "{}", num(&mut s, "rimShape.intensity"));
    switch(&mut s, "defaultRenderLayer");
    assert!(close(num(&mut s, "rimShape.intensity"), 1.0));
}

#[test]
fn deleting_a_picked_object_and_undoing() {
    let mut s = setup();
    switch(&mut s, "rs_beauty");
    run(&mut s, "delete", json!({"args": ["key"]}));
    assert!(!members(&mut s, "rs_beauty").iter().any(|n| n.starts_with("key")));
    undo(&mut s);
    assert!(close(num(&mut s, "keyShape.intensity"), 3.5));
    switch(&mut s, "defaultRenderLayer");
    assert!(close(num(&mut s, "keyShape.intensity"), 1.0));
    // The same twice over does not drift.
    switch(&mut s, "rs_beauty");
    run(&mut s, "delete", json!({"args": ["key"]}));
    undo(&mut s);
    switch(&mut s, "defaultRenderLayer");
    assert!(close(num(&mut s, "keyShape.intensity"), 1.0));
}

#[test]
fn a_value_set_by_hand_in_the_layer_is_kept_while_it_follows() {
    let mut s = setup();
    switch(&mut s, "rs_beauty");
    set(&mut s, "keyShape.intensity", json!(9.0));
    // Something the layer follows happens; the key's own override did not change.
    light(&mut s, "backkey");
    assert!(close(num(&mut s, "backkeyShape.intensity"), 3.5));
    assert!(close(num(&mut s, "keyShape.intensity"), 9.0), "{}", num(&mut s, "keyShape.intensity"));
    // Its override changing does set it.
    set(&mut s, "intensity.attrValue", json!(4.0));
    assert!(close(num(&mut s, "keyShape.intensity"), 4.0));
    switch(&mut s, "defaultRenderLayer");
    assert!(close(num(&mut s, "keyShape.intensity"), 1.0));
}

#[test]
fn a_layer_no_setup_drives_still_takes_new_objects() {
    let mut s = setup();
    run(&mut s, "createRenderLayer", json!({"name": "plain", "empty": true, "makeCurrent": true}));
    run(&mut s, "createNode", json!({"args": ["transform"], "name": "newcomer"}));
    assert!(members(&mut s, "plain").contains(&"newcomer".to_string()));
}

#[test]
fn wrong_ways_do_not_break_it() {
    let mut s = setup();
    switch(&mut s, "rs_beauty");
    // A selector naming nothing there, a pattern of nothing, an override with an attribute no picked node has.
    set_text(&mut s, "propsSelector.staticSelection", "nowhere\n|not|there");
    set_text(&mut s, "propsSelector.pattern", "");
    set_text(&mut s, "castsShadows.attribute", "noSuchAttr");
    set_text(&mut s, "castsShadows.attribute", "");
    // The setup layer's own nodes deleted while it is current.
    run(&mut s, "delete", json!({"args": ["keys"]}));
    assert!(close(num(&mut s, "keyShape.intensity"), 1.0), "{}", num(&mut s, "keyShape.intensity"));
    run(&mut s, "delete", json!({"args": ["beauty"]}));
    light(&mut s, "lateKey");
    assert!(close(num(&mut s, "lateKeyShape.intensity"), 1.0));
    switch(&mut s, "defaultRenderLayer");
    assert!(close(num(&mut s, "keyShape.intensity"), 1.0));
    // A new scene while a setup layer is current.
    let mut s = setup();
    switch(&mut s, "rs_shadow");
    run(&mut s, "file", json!({"new": true, "force": true}));
    run(&mut s, "createNode", json!({"args": ["transform"]}));
}

#[test]
fn many_objects_made_in_a_layer_that_picks_everything() {
    // The same made outside the layer, to compare.
    let mut s = setup();
    let t = std::time::Instant::now();
    for i in 0..300 {
        light(&mut s, &format!("crowd{i}"));
    }
    eprintln!("300 lights made outside any layer: {:?}", t.elapsed());
    let mut s = setup();
    switch(&mut s, "rs_beauty");
    set_text(&mut s, "keysSelector.pattern", "*");
    let t = std::time::Instant::now();
    for i in 0..300 {
        light(&mut s, &format!("crowd{i}"));
    }
    let took = t.elapsed();
    eprintln!("300 lights made in a setup layer that picks every light: {took:?}");
    assert!(close(num(&mut s, "crowd299Shape.intensity"), 3.5));
    assert!(close(num(&mut s, "crowd0Shape.intensity"), 3.5));
    switch(&mut s, "defaultRenderLayer");
    assert!(close(num(&mut s, "crowd150Shape.intensity"), 1.0));
}

/// The setup with a colour override under `keys` as a file holds one: `tint`, its value a float3 of three parts.
fn tinted() -> Session {
    let nodes = r#"createNode absOverride -n "tint";
	addAttr -ci true -sn "atv" -ln "attrValue" -at "float3" -nc 3;
	addAttr -ci true -sn "atvr" -ln "attrValueR" -at "float" -p "attrValue";
	addAttr -ci true -sn "atvg" -ln "attrValueG" -at "float" -p "attrValue";
	addAttr -ci true -sn "atvb" -ln "attrValueB" -at "float" -p "attrValue";
	setAttr ".atr" -type "string" "color";
	setAttr ".atv" -type "float3" 1 0.5 0.25 ;
"#;
    let links = r#"connectAttr "intensity.nxt" "tint.prv";
connectAttr "keys.lit" "tint.pls";
connectAttr "keys.en" "tint.pen";
"#;
    let marker = "connectAttr \"polySphere1.out\"";
    let text = SETUP.replace(marker, &format!("{nodes}{links}{marker}"));
    let mut s = Session::new();
    aztek_scene::cameras::make_defaults(&mut s.graph);
    let w = read_text(&mut s, &text, false);
    assert!(w.is_empty(), "{w:?}");
    s
}

fn colour(s: &mut Session, plug: &str) -> Vec<f64> {
    let v = run(s, "getAttr", json!({"args": [plug]}));
    let a = v.as_array().and_then(|a| a.first()).and_then(|t| t.as_array()).cloned().unwrap_or_else(|| v.as_array().cloned().unwrap());
    a.iter().map(|x| x.as_f64().unwrap()).collect()
}

#[test]
fn a_part_of_a_colour_override_set_in_the_layer() {
    let mut s = tinted();
    switch(&mut s, "rs_beauty");
    let c = colour(&mut s, "keyShape.color");
    assert!(close(c[0], 1.0) && close(c[1], 0.5) && close(c[2], 0.25), "{c:?}");
    set(&mut s, "tint.attrValueG", json!(0.9));
    let c = colour(&mut s, "keyShape.color");
    assert!(close(c[1], 0.9), "{c:?}");
    run(&mut s, "setAttr", json!({"args": ["tint.attrValue", 0.1, 0.2, 0.3], "type": "float3"}));
    let c = colour(&mut s, "keyShape.color");
    assert!(close(c[0], 0.1) && close(c[1], 0.2) && close(c[2], 0.3), "{c:?}");
    undo(&mut s);
    undo(&mut s);
    let c = colour(&mut s, "keyShape.color");
    assert!(close(c[1], 0.5), "{c:?}");
    switch(&mut s, "defaultRenderLayer");
    let c = colour(&mut s, "keyShape.color");
    assert!(close(c[0], 1.0) && close(c[1], 1.0) && close(c[2], 1.0), "{c:?}");
}
