//! The reference's relative overrides in a render setup (Mantis, Lighting 6.1d3c1): `relOverride` and
//! `relUniqueOverride` read from files, applied through the render layers they drive (the value outside the layer, or
//! the one an override before them set, times `multiply` plus `offset`), and written back.

use aztek_scene::ma_file::{read_text, write_text};
use aztek_scene::Session;
use serde_json::{json, Value};

mod render_setup_fixture;
use render_setup_fixture::SETUP;

fn run(s: &mut Session, name: &str, call: Value) -> Value {
    s.run(name, call).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn get(s: &mut Session, plug: &str) -> Value {
    run(s, "getAttr", json!({"args": [plug]}))
}

fn num(s: &mut Session, plug: &str) -> f64 {
    get(s, plug).as_f64().unwrap_or_else(|| panic!("{plug} is no number"))
}

fn colour(s: &mut Session, plug: &str) -> [f64; 3] {
    let v = get(s, plug);
    let a = v.as_array().and_then(|a| a.first()).and_then(|t| t.as_array()).cloned().unwrap_or_else(|| v.as_array().cloned().unwrap());
    [a[0].as_f64().unwrap(), a[1].as_f64().unwrap(), a[2].as_f64().unwrap()]
}

fn switch(s: &mut Session, layer: &str) {
    run(s, "editRenderLayerGlobals", json!({"currentRenderLayer": layer}));
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-5
}

/// The shared setup, and in it, written as the reference writes relative overrides:
/// - beauty's `keys`, after its absolute intensity of 3.5: `doubled`, intensity times 2 plus 0.5.
/// - shadow: `rims` takes the lights named like rim, `dim` sets their intensity to times 0.5 plus 0.25 and `warm`
///   their colour to times (1, 0.5, 0.25); the render settings collection's `halfHeight` halves the picture's height.
fn relative_setup() -> String {
    let nodes = r#"createNode relOverride -n "doubled";
	addAttr -ci true -k true -sn "multiply" -ln "multiply" -dv 1 -at "float";
	addAttr -ci true -k true -sn "offset" -ln "offset" -at "float";
	setAttr ".atr" -type "string" "intensity";
	setAttr -k on ".multiply" 2;
	setAttr -k on ".offset" 0.5;
createNode collection -n "rims";
createNode simpleSelector -n "rimsSelector";
	setAttr ".pat" -type "string" "*rim*";
	setAttr ".tf" 4;
createNode relOverride -n "dim";
	addAttr -ci true -k true -sn "multiply" -ln "multiply" -dv 1 -at "float";
	addAttr -ci true -k true -sn "offset" -ln "offset" -at "float";
	setAttr ".atr" -type "string" "intensity";
	setAttr -k on ".multiply" 0.5;
	setAttr -k on ".offset" 0.25;
createNode relOverride -n "warm";
	addAttr -ci true -sn "multiply" -ln "multiply" -at "float3" -uac -nc 3;
	addAttr -ci true -sn "multiplyR" -ln "multiplyR" -dv 1 -at "float" -p "multiply";
	addAttr -ci true -sn "multiplyG" -ln "multiplyG" -dv 1 -at "float" -p "multiply";
	addAttr -ci true -sn "multiplyB" -ln "multiplyB" -dv 1 -at "float" -p "multiply";
	addAttr -ci true -sn "offset" -ln "offset" -at "float3" -uac -nc 3;
	addAttr -ci true -sn "offsetR" -ln "offsetR" -at "float" -p "offset";
	addAttr -ci true -sn "offsetG" -ln "offsetG" -at "float" -p "offset";
	addAttr -ci true -sn "offsetB" -ln "offsetB" -at "float" -p "offset";
	setAttr ".atr" -type "string" "color";
	setAttr ".multiply" -type "float3" 1 0.5 0.25 ;
createNode relUniqueOverride -n "halfHeight";
	addAttr -ci true -sn "multiply" -ln "multiply" -dv 1 -at "float";
	addAttr -ci true -sn "offset" -ln "offset" -at "float";
	setAttr ".atr" -type "string" "height";
	setAttr ".tgName" -type "string" "defaultResolution";
	setAttr ".multiply" 0.5;
"#;
    let links = r#"connectAttr "intensity.nxt" "doubled.prv";
connectAttr "keys.lit" "doubled.pls";
connectAttr "keys.en" "doubled.pen";
connectAttr "rimsSelector.c" "rims.sel";
connectAttr "off.nxt" "rims.prv";
connectAttr "shadow.lit" "rims.pls";
connectAttr "dim.msg" "rims.cl";
connectAttr "warm.msg" "rims.ch";
connectAttr "rims.lit" "dim.pls";
connectAttr "rims.en" "dim.pen";
connectAttr "dim.nxt" "warm.prv";
connectAttr "rims.lit" "warm.pls";
connectAttr "rims.en" "warm.pen";
connectAttr "width.nxt" "halfHeight.prv";
connectAttr "RenderSettingsCollection.lit" "halfHeight.pls";
connectAttr "RenderSettingsCollection.en" "halfHeight.pen";
"#;
    let marker = "connectAttr \"polySphere1.out\"";
    SETUP
        .replace("\"absUniqueOverride\" \"renderSetup.py\"", "\"absUniqueOverride\" -nodeType \"relOverride\" -nodeType \"relUniqueOverride\" \"renderSetup.py\"")
        .replace(marker, &format!("{nodes}{links}{marker}"))
        .replace("createNode pointLight -n \"rimShape\" -p \"rim\";", "createNode pointLight -n \"rimShape\" -p \"rim\";\n\tsetAttr \".cl\" -type \"float3\" 0.8 0.8 0.8 ;\n\tsetAttr \".in\" 2;")
}

fn read(text: &str) -> (Session, Vec<String>) {
    let mut s = Session::new();
    aztek_scene::cameras::make_defaults(&mut s.graph);
    let w = read_text(&mut s, text, false);
    (s, w)
}

/// What the relative overrides do, checked from the default layer, which is left current.
fn check(s: &mut Session, height: f64, what: &str) {
    assert!(close(num(s, "keyShape.intensity"), 1.0), "{what}");
    assert!(close(num(s, "rimShape.intensity"), 2.0), "{what}");
    switch(s, "rs_beauty");
    // After the absolute 3.5: 3.5 * 2 + 0.5.
    assert!(close(num(s, "keyShape.intensity"), 7.5), "{what}: {}", num(s, "keyShape.intensity"));
    assert!(close(num(s, "rimShape.intensity"), 2.0), "{what}");
    switch(s, "rs_shadow");
    assert!(close(num(s, "rimShape.intensity"), 1.25), "{what}: {}", num(s, "rimShape.intensity"));
    let c = colour(s, "rimShape.color");
    assert!(close(c[0], 0.8) && close(c[1], 0.4) && close(c[2], 0.2), "{what}: {c:?}");
    assert!(close(num(s, "keyShape.intensity"), 1.0), "{what}");
    assert!(close(num(s, "defaultResolution.height"), (height * 0.5).round()), "{what}: {}", num(s, "defaultResolution.height"));
    // Made current again it does not scale twice.
    switch(s, "rs_shadow");
    assert!(close(num(s, "rimShape.intensity"), 1.25), "{what}");
    assert!(close(num(s, "defaultResolution.height"), (height * 0.5).round()), "{what}");
    switch(s, "defaultRenderLayer");
    assert!(close(num(s, "rimShape.intensity"), 2.0), "{what}");
    assert!(close(colour(s, "rimShape.color")[1], 0.8), "{what}");
    assert!(close(num(s, "defaultResolution.height"), height), "{what}");
}

#[test]
fn relative_overrides_from_a_file_scale_and_shift() {
    let (mut s, warnings) = read(&relative_setup());
    assert!(warnings.is_empty(), "{warnings:?}");
    let height = num(&mut s, "defaultResolution.height");
    check(&mut s, height, "read");
}

#[test]
fn relative_overrides_round_trip_through_ma_aza_and_azb() {
    let (mut s, _) = read(&relative_setup());
    let height = num(&mut s, "defaultResolution.height");
    let (text, warnings) = write_text(&mut s, "x.ma", None);
    assert!(warnings.is_empty(), "{warnings:?}");
    for line in [
        "createNode relOverride -n \"doubled\";",
        "createNode relUniqueOverride -n \"halfHeight\";",
        "setAttr \".tgName\" -type \"string\" \"defaultResolution\";",
        "connectAttr \"dim.nxt\" \"warm.prv\";",
    ] {
        assert!(text.contains(line), "{line}\n{text}");
    }
    assert!(text.lines().any(|l| l.contains("addAttr") && l.contains("\"multiply\"")), "{text}");
    assert!(!text.contains("rs_shadow.adjs"), "{text}");
    let (mut again, warnings) = read(&text);
    assert!(warnings.is_empty(), "{warnings:?}");
    check(&mut again, height, "ma");
    let dir = std::env::temp_dir().join(format!("az_render_setup_rel_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for (ext, ty) in [("aza", "aztekAscii"), ("azb", "aztekBinary")] {
        let p = dir.join(format!("setup.{ext}")).to_string_lossy().replace('\\', "/");
        run(&mut s, "file", json!({"args": [p.clone()], "exportAll": true, "type": ty}));
        let mut back = Session::new();
        let w = aztek_scene::ma_file::open_scene(&mut back, &p).unwrap();
        assert!(w.is_empty(), "{ext}: {w:?}");
        check(&mut back, height, ext);
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn saved_in_a_layer_with_relative_overrides_it_opens_there_unscaled_twice() {
    let (mut s, _) = read(&relative_setup());
    let height = num(&mut s, "defaultResolution.height");
    switch(&mut s, "rs_shadow");
    let (text, _) = write_text(&mut s, "x.ma", None);
    let (mut back, warnings) = read(&text);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(close(num(&mut back, "rimShape.intensity"), 1.25));
    // Saved and read again in the layer: still the value outside times 0.5 plus 0.25, not that applied twice.
    let (second, _) = write_text(&mut back, "x.ma", None);
    let (mut third, _) = read(&second);
    assert!(close(num(&mut third, "rimShape.intensity"), 1.25), "{}", num(&mut third, "rimShape.intensity"));
    switch(&mut third, "defaultRenderLayer");
    check(&mut third, height, "twice");
}

#[test]
fn a_changed_multiply_or_base_takes_at_the_next_switch() {
    let (mut s, _) = read(&relative_setup());
    run(&mut s, "setAttr", json!({"args": ["dim.multiply", 3.0]}));
    run(&mut s, "setAttr", json!({"args": ["rimShape.intensity", 4.0]}));
    switch(&mut s, "rs_shadow");
    assert!(close(num(&mut s, "rimShape.intensity"), 12.25));
    // Turned off: the light keeps its own value in the layer.
    run(&mut s, "setAttr", json!({"args": ["dim.selfEnabled", false]}));
    switch(&mut s, "rs_shadow");
    assert!(close(num(&mut s, "rimShape.intensity"), 4.0), "{}", num(&mut s, "rimShape.intensity"));
    switch(&mut s, "defaultRenderLayer");
    assert!(close(num(&mut s, "rimShape.intensity"), 4.0));
}

#[test]
fn relative_overrides_the_wrong_way_warn_and_change_nothing() {
    // A relative override of a bool and of a string, one with no multiply, one naming no node, one whose colour
    // multiply meets a single number: each a warning, the rest of the setup still applied.
    let broken = relative_setup()
        .replace("setAttr \".atr\" -type \"string\" \"intensity\";\n\tsetAttr -k on \".multiply\" 2;", "setAttr \".atr\" -type \"string\" \"emitDiffuse\";\n\tsetAttr -k on \".multiply\" 2;")
        .replace("addAttr -ci true -k true -sn \"multiply\" -ln \"multiply\" -dv 1 -at \"float\";\n\taddAttr -ci true -k true -sn \"offset\" -ln \"offset\" -at \"float\";\n\tsetAttr \".atr\" -type \"string\" \"intensity\";\n\tsetAttr -k on \".multiply\" 0.5;", "setAttr \".atr\" -type \"string\" \"intensity\";\n\tsetAttr -k on \".multiply\" 0.5;")
        .replace("setAttr \".tgName\" -type \"string\" \"defaultResolution\";\n\tsetAttr \".multiply\" 0.5;", "setAttr \".tgName\" -type \"string\" \"noSuchNode\";\n\tsetAttr \".multiply\" 0.5;")
        .replace("setAttr \".atr\" -type \"string\" \"color\";", "setAttr \".atr\" -type \"string\" \"intensity\";");
    let (mut s, warnings) = read(&broken);
    let all = warnings.join("\n");
    assert!(all.contains("dim: no multiply and offset"), "{all}");
    assert!(all.contains("halfHeight: no plug noSuchNode.height"), "{all}");
    let height = num(&mut s, "defaultResolution.height");
    switch(&mut s, "rs_beauty");
    // `doubled` now names emitDiffuse, a bool: the key keeps the absolute 3.5.
    assert!(close(num(&mut s, "keyShape.intensity"), 3.5));
    switch(&mut s, "rs_shadow");
    // `warm`'s colour multiply on a single number: the rim keeps its value.
    assert!(close(num(&mut s, "rimShape.intensity"), 2.0), "{}", num(&mut s, "rimShape.intensity"));
    assert!(close(num(&mut s, "defaultResolution.height"), height));
    assert!(close(num(&mut s, "defaultResolution.width"), 320.0));
    switch(&mut s, "defaultRenderLayer");
    // The warnings for a bool and for a colour factor on a number were given when the layers were worked out.
    let mut w = Vec::new();
    let legacy = s.graph.find("rs_beauty").unwrap().unwrap();
    w.extend(aztek_scene::render_setup::sync(&mut s.graph, legacy));
    let legacy = s.graph.find("rs_shadow").unwrap().unwrap();
    w.extend(aztek_scene::render_setup::sync(&mut s.graph, legacy));
    let all = w.join("\n");
    assert!(all.contains("doubled:") && all.contains("emitDiffuse"), "{all}");
    assert!(all.contains("warm:") && all.contains("rimShape.intensity"), "{all}");
}

#[test]
fn the_relative_formula() {
    use aztek_scene::plug::PlugValue as V;
    use aztek_scene::render_setup::relative;
    let v3 = |x, y, z| V::Vec3(glam::DVec3::new(x, y, z));
    assert!(matches!(relative(&V::Float(2.0), &V::Float(3.0), &V::Float(1.0)), Some(V::Float(f)) if close(f, 7.0)));
    assert!(matches!(relative(&V::Int(5), &V::Float(0.5), &V::Float(0.0)), Some(V::Float(f)) if close(f, 2.5)));
    assert!(matches!(relative(&v3(1.0, 2.0, 3.0), &V::Float(2.0), &V::Float(1.0)), Some(V::Vec3(v)) if v == glam::DVec3::new(3.0, 5.0, 7.0)));
    assert!(matches!(relative(&v3(1.0, 1.0, 1.0), &v3(1.0, 0.5, 0.0), &v3(0.0, 0.0, 1.0)), Some(V::Vec3(v)) if v == glam::DVec3::new(1.0, 0.5, 1.0)));
    assert!(relative(&V::Float(1.0), &v3(1.0, 1.0, 1.0), &V::Float(0.0)).is_none());
    assert!(relative(&V::Bool(true), &V::Float(1.0), &V::Float(0.0)).is_none());
    assert!(relative(&V::String("a".into()), &V::Float(1.0), &V::Float(0.0)).is_none());
    // Huge and not-a-number factors give a value, never a panic.
    assert!(relative(&V::Float(f64::MAX), &V::Float(f64::MAX), &V::Float(0.0)).is_some());
    assert!(relative(&V::Float(1.0), &V::Float(f64::NAN), &V::Float(0.0)).is_some());
}
