//! Collections (Mantis, Lighting 6.1c): a set that gathers objects by name and type pattern, which light links take.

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

fn members(s: &mut Session, c: &str) -> Value {
    run(s, "collection", json!({"args": [c], "query": true}))
}

/// Three lamps, one broken, a table and a light.
fn lamps() -> Session {
    let mut s = session();
    for n in ["lampA", "lampB", "lampBroken"] {
        run(&mut s, "polyCylinder", json!({"name": n}));
    }
    run(&mut s, "polyCube", json!({"name": "table"}));
    run(&mut s, "pointLight", json!({"name": "lampLight"}));
    s
}

#[test]
fn a_pattern_gathers_by_name_and_leaves_out_with_a_minus() {
    let mut s = lamps();
    let c = run(&mut s, "collection", json!({"name": "lamps", "pattern": "lamp*"}));
    assert_eq!(c, json!("lamps"));
    // The light's transform is called lampLight: a name pattern alone takes it.
    assert_eq!(members(&mut s, "lamps"), json!(["lampA", "lampB", "lampBroken", "lampLight"]));
    run(&mut s, "collection", json!({"args": ["lamps"], "edit": true, "pattern": "lamp* -lampBroken", "types": "mesh"}));
    assert_eq!(members(&mut s, "lamps"), json!(["lampA", "lampB"]));
    // Commas split as spaces do, and a shape's name finds its object.
    run(&mut s, "collection", json!({"args": ["lamps"], "edit": true, "pattern": "table,lampAShape", "types": ""}));
    assert_eq!(members(&mut s, "lamps"), json!(["lampA", "table"]));
    assert_eq!(run(&mut s, "collection", json!({"args": ["lamps"], "query": true, "queried": ["pattern"]})), json!("table,lampAShape"));
    assert_eq!(run(&mut s, "collection", json!({"args": ["lamps"], "query": true, "queried": ["count"]})), json!(2));
}

#[test]
fn a_type_filter_gathers_lights_and_leaves_out_types() {
    let mut s = lamps();
    run(&mut s, "collection", json!({"name": "allLights", "pattern": "*", "types": "light"}));
    assert_eq!(members(&mut s, "allLights"), json!(["lampLight"]));
    run(&mut s, "collection", json!({"name": "notLights", "pattern": "*", "types": "-light"}));
    // Every object but the light; the default cameras are never gathered.
    assert_eq!(members(&mut s, "notLights"), json!(["lampA", "lampB", "lampBroken", "table"]));
}

#[test]
fn a_collection_follows_the_scene_as_objects_come_and_go() {
    let mut s = lamps();
    run(&mut s, "collection", json!({"name": "lamps", "pattern": "lamp*", "types": "mesh"}));
    run(&mut s, "polyCylinder", json!({"name": "lampC"}));
    assert_eq!(members(&mut s, "lamps"), json!(["lampA", "lampB", "lampBroken", "lampC"]));
    run(&mut s, "delete", json!({"args": ["lampA"]}));
    run(&mut s, "rename", json!({"args": ["lampB", "bulb"]}));
    assert_eq!(members(&mut s, "lamps"), json!(["lampBroken", "lampC"]));
    run(&mut s, "undo", json!({}));
    run(&mut s, "undo", json!({}));
    assert_eq!(members(&mut s, "lamps"), json!(["lampA", "lampB", "lampBroken", "lampC"]));
}

#[test]
fn members_by_hand_stay_beside_what_is_gathered() {
    let mut s = lamps();
    run(&mut s, "collection", json!({"name": "lamps", "pattern": "lampA"}));
    run(&mut s, "sets", json!({"args": ["table"], "addElement": "lamps"}));
    assert_eq!(members(&mut s, "lamps"), json!(["table", "lampA"]));
    assert_eq!(run(&mut s, "collection", json!({"args": ["lamps"], "query": true, "queried": ["gathered"]})), json!(["lampA"]));
    // sets -q answers with both, as for any set.
    let q = run(&mut s, "sets", json!({"args": ["lamps"], "query": true}));
    assert_eq!(q, json!(["table", "lampA"]));
    // What the pattern gathers is not taken out by sets -remove: it says to change the pattern.
    let e = s.run("sets", json!({"args": ["lampA"], "remove": "lamps"})).unwrap_err().to_string();
    assert!(e.contains("pattern"), "{e}");
    assert_eq!(members(&mut s, "lamps"), json!(["table", "lampA"]));
    run(&mut s, "sets", json!({"args": ["table"], "remove": "lamps"}));
    assert_eq!(members(&mut s, "lamps"), json!(["lampA"]));
}

#[test]
fn from_the_selection_and_the_wrong_ways() {
    let mut s = lamps();
    run(&mut s, "select", json!({"args": ["lampB", "table"]}));
    run(&mut s, "collection", json!({"name": "picked", "fromSelection": true}));
    assert_eq!(run(&mut s, "collection", json!({"args": ["picked"], "query": true, "queried": ["pattern"]})), json!("lampB table"));
    assert_eq!(members(&mut s, "picked"), json!(["lampB", "table"]));
    // The new collection is selected: editing it with nothing named takes it.
    run(&mut s, "collection", json!({"edit": true, "pattern": "lampA"}));
    assert_eq!(members(&mut s, "picked"), json!(["lampA"]));
    // An empty collection, an empty pattern, a name that is no collection, nothing selected.
    run(&mut s, "collection", json!({"name": "empty"}));
    assert_eq!(members(&mut s, "empty"), json!([]));
    run(&mut s, "collection", json!({"args": ["empty"], "edit": true, "pattern": "  ,  - "}));
    assert_eq!(members(&mut s, "empty"), json!([]));
    assert!(s.run("collection", json!({"args": ["table"], "query": true})).unwrap_err().to_string().contains("not a collection"));
    assert!(s.run("collection", json!({"args": ["nothing"], "query": true})).is_err());
    run(&mut s, "select", json!({"clear": true}));
    let e = s.run("collection", json!({"name": "none", "fromSelection": true})).unwrap_err().to_string();
    assert!(e.contains("select"), "{e}");
    assert!(s.graph.find("none").ok().flatten().is_none());
    // The same twice makes a second with its own name.
    run(&mut s, "collection", json!({"name": "twice", "pattern": "table"}));
    let second = run(&mut s, "collection", json!({"name": "twice", "pattern": "table"}));
    assert_ne!(second, json!("twice"));
    // A pattern of every object in a large scene.
    for i in 0..300 {
        run(&mut s, "polyCube", json!({"name": format!("brick{i}")}));
    }
    run(&mut s, "collection", json!({"name": "bricks", "pattern": "brick*", "types": "mesh"}));
    assert_eq!(run(&mut s, "collection", json!({"args": ["bricks"], "query": true, "queried": ["count"]})), json!(300));
}

#[test]
fn a_light_linked_to_a_collection_lights_what_it_gathers_now() {
    let mut s = lamps();
    run(&mut s, "pointLight", json!({"name": "key", "exclusive": true}));
    run(&mut s, "collection", json!({"name": "lamps", "pattern": "lamp* -lampBroken", "types": "mesh"}));
    run(&mut s, "lightlink", json!({"make": true, "light": "key", "object": "lamps"}));
    let lit = |s: &mut Session| run(s, "lightlink", json!({"query": true, "light": "key", "shapes": false, "sets": false}));
    assert_eq!(lit(&mut s), json!(["lampA", "lampB"]));
    // A lamp made later is lit too; one renamed out of the pattern is not.
    run(&mut s, "polyCylinder", json!({"name": "lampC"}));
    run(&mut s, "rename", json!({"args": ["lampA", "vase"]}));
    assert_eq!(lit(&mut s), json!(["lampB", "lampC"]));
    // The collection is named as the set it links to.
    assert_eq!(run(&mut s, "lightlink", json!({"query": true, "light": "key", "shapes": false, "transforms": false})), json!(["lamps"]));
    // A collection of lights is a light end: positional names sort it there.
    run(&mut s, "collection", json!({"name": "keys", "pattern": "key", "types": "light"}));
    run(&mut s, "lightlink", json!({"args": ["keys", "table"]}));
    assert_eq!(lit(&mut s), json!(["lampB", "table", "lampC"]));
    run(&mut s, "lightlink", json!({"b": true, "light": "key", "object": "lamps"}));
    assert_eq!(lit(&mut s), json!(["table"]));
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
fn harold_renders_by_what_a_linked_collection_gathers() {
    let mut s = session();
    run(&mut s, "polyPlane", json!({"name": "floorTile", "width": 40, "height": 40}));
    run(&mut s, "pointLight", json!({"position": [0.0, 2.0, 0.0], "name": "key", "exclusive": true}));
    small(&mut s);
    run(&mut s, "setAttr", json!({"args": ["topShape.orthographicWidth", 0.2]}));
    run(&mut s, "collection", json!({"name": "tiles", "pattern": "floor*", "types": "mesh"}));
    run(&mut s, "lightlink", json!({"make": true, "light": "key", "object": "tiles"}));
    assert!(centre_red(&mut s) > 0.01);
    // The floor renamed out of the pattern: the light no longer lights it.
    run(&mut s, "rename", json!({"args": ["floorTile", "ground"]}));
    assert!(centre_red(&mut s) < 1e-5);
}

#[test]
fn a_collection_round_trips_through_ma_aza_and_azb() {
    let mut s = lamps();
    run(&mut s, "pointLight", json!({"name": "key", "exclusive": true}));
    run(&mut s, "collection", json!({"name": "lamps", "pattern": "lamp* -lampBroken", "types": "mesh"}));
    run(&mut s, "sets", json!({"args": ["table"], "addElement": "lamps"}));
    run(&mut s, "lightlink", json!({"make": true, "light": "key", "object": "lamps"}));
    let (text, warnings) = write_text(&mut s, "x.ma", None);
    assert!(warnings.is_empty(), "{warnings:?}");
    for line in ["createNode azCollection -n \"lamps\";", "setAttr \".pat\" -type \"string\" \"lamp* -lampBroken\";", "setAttr \".typ\" -type \"string\" \"mesh\";", "\"table.iog\" \"lamps.dsm[0]\"", "relationship \"link\" \":lightLinker1\" \"lamps.message\" \"key.message\";"] {
        assert!(text.contains(line), "{line}\n{text}");
    }
    // What the pattern gathers is not written as members: it is gathered again when read.
    assert!(!text.contains("lampA.iog\" \"lamps"), "{text}");
    let mut again = session();
    let warnings = read_text(&mut again, &text, false);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(members(&mut again, "lamps"), json!(["table", "lampA", "lampB"]));
    assert_eq!(run(&mut again, "lightlink", json!({"query": true, "light": "key", "shapes": false, "sets": false})), json!(["lampA", "lampB", "table"]));
    let (second, _) = write_text(&mut again, "x.ma", None);
    assert_eq!(second.matches("createNode azCollection").count(), 1);
    // The scene format's text and binary forms hold it the same.
    let dir = std::env::temp_dir().join(format!("az_collections_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for ext in ["aza", "azb"] {
        let path = dir.join(format!("lamps.{ext}"));
        let p = path.to_string_lossy().replace('\\', "/");
        run(&mut s, "file", json!({"args": [p.clone()], "exportAll": true, "type": if ext == "aza" { "aztekAscii" } else { "aztekBinary" }}));
        let mut back = Session::new();
        let w = aztek_scene::ma_file::open_scene(&mut back, &p).unwrap();
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(members(&mut back, "lamps"), json!(["table", "lampA", "lampB"]), "{ext}");
    }
    let _ = std::fs::remove_dir_all(dir);
}
