//! The modelling node (Mantis, Geometry 1a): `polyEdits -fold` puts a run of per-edit nodes into one azPolyEdits node
//! that makes the same mesh, `-unfold` gives them back, undo puts things as they were, and files keep it.

use aztek_scene::ma_file::{read_text, write_text};
use aztek_scene::Session;
use serde_json::{json, Value};

fn run(s: &mut Session, name: &str, call: Value) -> Value {
    s.run(name, call).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn temp(name: &str) -> String {
    let dir = std::env::temp_dir().join(format!("aztek_poly_edits_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name).to_str().unwrap().to_string()
}

fn history_types(s: &mut Session, m: &str) -> Vec<String> {
    let h = run(s, "listHistory", json!({"args": [m]}));
    h.as_array().unwrap().iter().skip(1).map(|n| run(s, "nodeType", json!({"args": [n]})).as_str().unwrap().to_string()).collect()
}

fn shape(s: &mut Session, m: &str) -> (Value, Vec<Value>) {
    let info = run(s, "meshInfo", json!({"args": [m]}));
    let data = run(s, "meshData", json!({"args": [m]}));
    (json!([info["points"], info["edges"], info["faces"]]), data["points"].as_array().unwrap().clone())
}

fn same_points(a: &[Value], b: &[Value]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(p, q)| (0..3).all(|k| (p[k].as_f64().unwrap() - q[k].as_f64().unwrap()).abs() < 1e-6))
}

/// A cube with a bevel, an extrude, a point move and a deleted face: four nodes of history.
fn modelled(s: &mut Session) {
    run(s, "polyCube", json!({"w": 2, "h": 2, "d": 2, "n": "box"}));
    run(s, "polyBevel3", json!({"args": ["box.e[0]"], "o": 0.25, "sg": 3}));
    run(s, "polyExtrudeFacet", json!({"args": ["box.f[1]"], "ltz": 1.5}));
    run(s, "move", json!({"args": ["box.vtx[2]", 0.0, 0.4, 0.0], "r": true}));
    run(s, "delete", json!({"args": ["box.f[3]"]}));
}

#[test]
fn a_fold_makes_the_same_mesh_and_unfolds_back() {
    let mut s = Session::new();
    modelled(&mut s);
    let before = history_types(&mut s, "box");
    assert!(before.len() >= 4, "{before:?}");
    let (counts, points) = shape(&mut s, "box");

    let made = run(&mut s, "polyEdits", json!({"args": ["box"], "fold": true}));
    let node = made[0].as_str().unwrap().to_string();
    assert_eq!(run(&mut s, "nodeType", json!({"args": [node]})), json!("azPolyEdits"));
    let after = history_types(&mut s, "box");
    assert_eq!(after, vec!["azPolyEdits".to_string(), "polyCube".to_string()], "the run is one node now");
    let (c2, p2) = shape(&mut s, "box");
    assert_eq!(c2, counts);
    assert!(same_points(&points, &p2), "the same mesh");
    let listed = run(&mut s, "polyEdits", json!({"args": ["box"], "query": true}));
    assert_eq!(listed.as_array().unwrap().len(), before.len() - 1, "{listed}");
    assert_eq!(run(&mut s, "polyEdits", json!({"args": [node], "query": true, "count": true})), json!(before.len() - 1));

    // Still live upstream: the cube's settings change the mesh through the node.
    run(&mut s, "setAttr", json!({"args": ["polyCube1.width", 3.0]}));
    let (_, p3) = shape(&mut s, "box");
    assert!(!same_points(&points, &p3));
    run(&mut s, "setAttr", json!({"args": ["polyCube1.width", 2.0]}));

    let back = run(&mut s, "polyEdits", json!({"args": ["box"], "unfold": true}));
    assert_eq!(back.as_array().unwrap().len(), before.len() - 1);
    assert_eq!(history_types(&mut s, "box"), before, "per-edit nodes again, in the same order");
    // A second unfold has no fold to unfold, and changes nothing.
    assert!(s.run("polyEdits", json!({"args": ["box"], "unfold": true})).is_err());
    assert_eq!(history_types(&mut s, "box"), before);
    let (c4, p4) = shape(&mut s, "box");
    assert_eq!(c4, counts);
    assert!(same_points(&points, &p4));
}

#[test]
fn undo_puts_the_nodes_back() {
    let mut s = Session::new();
    modelled(&mut s);
    let before = history_types(&mut s, "box");
    let (counts, points) = shape(&mut s, "box");
    run(&mut s, "polyEdits", json!({"args": ["box"], "fold": true}));
    run(&mut s, "undo", json!({}));
    assert_eq!(history_types(&mut s, "box"), before);
    let (c, p) = shape(&mut s, "box");
    assert_eq!(c, counts);
    assert!(same_points(&points, &p));
    run(&mut s, "redo", json!({}));
    assert_eq!(history_types(&mut s, "box"), vec!["azPolyEdits".to_string(), "polyCube".to_string()]);
    let (c, p) = shape(&mut s, "box");
    assert_eq!(c, counts);
    assert!(same_points(&points, &p));
}

#[test]
fn an_edit_turned_off_stays_off_through_a_fold() {
    let mut s = Session::new();
    modelled(&mut s);
    run(&mut s, "setAttr", json!({"args": ["polyExtrudeFace1.nodeState", 1]}));
    let (counts, points) = shape(&mut s, "box");
    run(&mut s, "polyEdits", json!({"args": ["box"], "fold": true, "name": "boxEdits"}));
    let (c, p) = shape(&mut s, "box");
    assert_eq!(c, counts);
    assert!(same_points(&points, &p));
    run(&mut s, "polyEdits", json!({"args": ["boxEdits"], "unfold": true}));
    assert_eq!(run(&mut s, "getAttr", json!({"args": ["polyExtrudeFace1.nodeState"]})), json!(1));
    let (c, _) = shape(&mut s, "box");
    assert_eq!(c, counts);
}

#[test]
fn folding_twice_puts_both_folds_in_one() {
    let mut s = Session::new();
    modelled(&mut s);
    run(&mut s, "polyEdits", json!({"args": ["box"], "fold": true}));
    run(&mut s, "polyExtrudeFacet", json!({"args": ["box.f[0]"], "ltz": 0.5}));
    let (counts, points) = shape(&mut s, "box");
    let n = run(&mut s, "polyEdits", json!({"args": ["box"], "fold": true}));
    assert_eq!(history_types(&mut s, "box"), vec!["azPolyEdits".to_string(), "polyCube".to_string()]);
    let (c, p) = shape(&mut s, "box");
    assert_eq!(c, counts);
    assert!(same_points(&points, &p));
    assert_eq!(run(&mut s, "polyEdits", json!({"args": [n[0]], "query": true, "count": true})), json!(5));
}

#[test]
fn what_cannot_be_folded_is_an_error_and_changes_nothing() {
    let mut s = Session::new();
    // No history at all.
    run(&mut s, "polyCube", json!({"n": "plain"}));
    run(&mut s, "delete", json!({"args": ["plain"], "constructionHistory": true}));
    assert!(s.run("polyEdits", json!({"args": ["plain"], "fold": true})).is_err());
    // A creator alone: nothing to fold.
    run(&mut s, "polyCube", json!({"n": "fresh"}));
    assert!(s.run("polyEdits", json!({"args": ["fresh"], "fold": true})).is_err());
    assert_eq!(history_types(&mut s, "fresh"), vec!["polyCube".to_string()]);
    // Not a mesh, no such object, neither flag, both flags.
    run(&mut s, "spaceLocator", json!({"n": "loc"}));
    assert!(s.run("polyEdits", json!({"args": ["loc"], "fold": true})).is_err());
    assert!(s.run("polyEdits", json!({"args": ["nothingHere"], "fold": true})).is_err());
    assert!(s.run("polyEdits", json!({"args": ["fresh"]})).is_err());
    assert!(s.run("polyEdits", json!({"args": ["fresh"], "fold": true, "unfold": true})).is_err());
    // Nothing named and nothing selected.
    run(&mut s, "select", json!({"clear": true}));
    assert!(s.run("polyEdits", json!({"fold": true})).is_err());
    // Unfold of what is not a fold.
    assert!(s.run("polyEdits", json!({"args": ["polyCube2"], "unfold": true})).is_err());
    assert!(s.run("polyEdits", json!({"args": ["fresh"], "unfold": true})).is_err());
    // An edit whose setting is driven by a connection stays where it is.
    run(&mut s, "polyCube", json!({"n": "driven"}));
    run(&mut s, "polyExtrudeFacet", json!({"args": ["driven.f[1]"], "ltz": 1.0}));
    let ext = run(&mut s, "listHistory", json!({"args": ["driven"], "type": "polyExtrudeFace"}))[0].as_str().unwrap().to_string();
    run(&mut s, "connectAttr", json!({"args": ["loc.translateY", format!("{ext}.localTranslateZ")]}));
    let before = history_types(&mut s, "driven");
    assert!(s.run("polyEdits", json!({"args": ["driven"], "fold": true})).is_err());
    assert_eq!(history_types(&mut s, "driven"), before);
}

#[test]
fn a_broken_list_passes_the_mesh_through() {
    let mut s = Session::new();
    modelled(&mut s);
    let n = run(&mut s, "polyEdits", json!({"args": ["box"], "fold": true}))[0].as_str().unwrap().to_string();
    for bad in ["not json", "{}", "[{\"type\": \"noSuchEdit\"}]", "[{\"type\": \"polyExtrudeFace\", \"components\": \"f[9999]\", \"settings\": {\"localTranslateZ\": 1}}]", "[{\"type\": \"polyTweak\", \"points\": [[99999, 1, 1, 1]]}]", "[]"] {
        run(&mut s, "setAttr", json!({"args": [format!("{n}.edits"), bad], "type": "string"}));
        let info = run(&mut s, "meshInfo", json!({"args": ["box"]}));
        assert_eq!(info["faces"], json!(6), "{bad}: the cube as it came in");
    }
    // An unknown edit cannot be unfolded, and nothing changes.
    run(&mut s, "setAttr", json!({"args": [format!("{n}.edits"), "[{\"type\": \"noSuchEdit\"}]"], "type": "string"}));
    assert!(s.run("polyEdits", json!({"args": [n.clone()], "unfold": true})).is_err());
    assert_eq!(history_types(&mut s, "box"), vec!["azPolyEdits".to_string(), "polyCube".to_string()]);
}

#[test]
fn a_fold_goes_through_ma_and_mb_files() {
    for ext in ["ma", "mb"] {
        let mut s = Session::new();
        modelled(&mut s);
        run(&mut s, "polyEdits", json!({"args": ["box"], "fold": true, "name": "boxEdits"}));
        let (counts, points) = shape(&mut s, "box");
        let path = temp(&format!("folded.{ext}"));
        run(&mut s, "file", json!({"rename": path}));
        run(&mut s, "file", json!({"save": true, "type": if ext == "ma" { "mayaAscii" } else { "mayaBinary" }}));
        let mut back = Session::new();
        run(&mut back, "file", json!({"args": [path], "open": true, "force": true}));
        assert_eq!(history_types(&mut back, "box"), vec!["azPolyEdits".to_string(), "polyCube".to_string()], "{ext}");
        let (c, p) = shape(&mut back, "box");
        assert_eq!(c, counts, "{ext}");
        assert!(same_points(&points, &p), "{ext}");
        run(&mut back, "polyEdits", json!({"args": ["boxEdits"], "unfold": true}));
        let (c, p) = shape(&mut back, "box");
        assert_eq!(c, counts, "{ext}: unfolded after reading");
        assert!(same_points(&points, &p), "{ext}");
    }
}

#[test]
fn the_ma_text_holds_the_node_once() {
    let mut s = Session::new();
    modelled(&mut s);
    run(&mut s, "polyEdits", json!({"args": ["box"], "fold": true, "name": "boxEdits"}));
    let (text, warnings) = write_text(&mut s, "folded.ma", None);
    assert_eq!(text.matches("createNode azPolyEdits").count(), 1, "{text}");
    assert!(text.contains("connectAttr \"polyCube1.out\" \"boxEdits.ip\""), "{text}");
    assert!(text.contains("connectAttr \"boxEdits.out\""), "{text}");
    assert!(!warnings.iter().any(|w| w.contains("azPolyEdits") || w.contains("baked")), "{warnings:?}");
    // Read back with nothing to say about it: the chain wires the node's mesh, not the file's connections.
    let mut back = Session::new();
    let read = read_text(&mut back, &text, false);
    assert!(!read.iter().any(|w| w.contains("boxEdits") || w.contains("polyCube1")), "{read:?}");
}

// ---------------------------------------------------------------------------------------------------------------------
// Geometry 1b: new edits join a fold that asks for them, one behind.

fn edits_count(s: &mut Session, m: &str) -> i64 {
    run(s, "polyEdits", json!({"args": [m], "query": true, "count": true})).as_i64().unwrap()
}

/// More edits after the modelled cube: an extrude, a point move, a bevel, another move and a deleted face.
fn more(s: &mut Session) {
    run(s, "polyExtrudeFacet", json!({"args": ["box.f[0]"], "ltz": 0.5}));
    run(s, "move", json!({"args": ["box.vtx[0]", 0.1, 0.0, 0.0], "r": true}));
    run(s, "move", json!({"args": ["box.vtx[1]", 0.0, 0.2, 0.0], "r": true}));
    run(s, "polyBevel3", json!({"args": ["box.e[4]"], "o": 0.1}));
    run(s, "move", json!({"args": ["box.vtx[3]", 0.0, 0.0, -0.3], "r": true}));
    run(s, "delete", json!({"args": ["box.f[2]"]}));
}

#[test]
fn new_edits_join_a_fold_that_takes_them_one_behind() {
    // The same edits with the reference's history, to compare with.
    let mut plain = Session::new();
    modelled(&mut plain);
    more(&mut plain);
    let (counts, points) = shape(&mut plain, "box");

    let mut s = Session::new();
    modelled(&mut s);
    let n = run(&mut s, "polyEdits", json!({"args": ["box"], "fold": true, "joinNew": true, "name": "boxEdits"}));
    assert_eq!(n, json!(["boxEdits"]));
    assert_eq!(run(&mut s, "polyEdits", json!({"args": ["box"], "query": true, "joinNew": true})), json!(true));
    assert_eq!(run(&mut s, "getAttr", json!({"args": ["boxEdits.joinNewEdits"]})), json!(true));
    let folded = edits_count(&mut s, "boxEdits");

    // The newest edit stays its own node, and the command returns it as the reference's does.
    let made = run(&mut s, "polyExtrudeFacet", json!({"args": ["box.f[0]"], "ltz": 0.5}));
    assert_eq!(run(&mut s, "nodeType", json!({"args": [made[0].clone()]})), json!("polyExtrudeFace"));
    assert_eq!(history_types(&mut s, "box"), vec!["polyExtrudeFace", "azPolyEdits", "polyCube"]);
    // Its settings can still be changed while it is the newest.
    run(&mut s, "setAttr", json!({"args": [format!("{}.localTranslateZ", made[0].as_str().unwrap()), 0.5]}));
    assert_eq!(edits_count(&mut s, "boxEdits"), folded);

    // A point move: the extrude joins, the move is its own polyTweak, and a second move goes into that same one.
    run(&mut s, "move", json!({"args": ["box.vtx[0]", 0.1, 0.0, 0.0], "r": true}));
    assert_eq!(history_types(&mut s, "box"), vec!["polyTweak", "azPolyEdits", "polyCube"]);
    assert_eq!(edits_count(&mut s, "boxEdits"), folded + 1);
    run(&mut s, "move", json!({"args": ["box.vtx[1]", 0.0, 0.2, 0.0], "r": true}));
    assert_eq!(history_types(&mut s, "box"), vec!["polyTweak", "azPolyEdits", "polyCube"]);
    assert_eq!(edits_count(&mut s, "boxEdits"), folded + 1);

    // The bevel takes the moves in, and so on.
    run(&mut s, "polyBevel3", json!({"args": ["box.e[4]"], "o": 0.1}));
    assert_eq!(history_types(&mut s, "box"), vec!["polyBevel3", "azPolyEdits", "polyCube"]);
    assert_eq!(edits_count(&mut s, "boxEdits"), folded + 2);
    run(&mut s, "move", json!({"args": ["box.vtx[3]", 0.0, 0.0, -0.3], "r": true}));
    run(&mut s, "delete", json!({"args": ["box.f[2]"]}));
    let h = history_types(&mut s, "box");
    assert_eq!(h[1..], ["azPolyEdits", "polyCube"], "{h:?}");
    assert_eq!(edits_count(&mut s, "boxEdits"), folded + 4);

    let (c, p) = shape(&mut s, "box");
    assert_eq!(c, counts);
    assert!(same_points(&points, &p), "the same mesh as with per-edit history");

    // Unfolded, every edit is a node of its own again, and the mesh is the same.
    run(&mut s, "polyEdits", json!({"args": ["boxEdits"], "unfold": true}));
    let (c, p) = shape(&mut s, "box");
    assert_eq!(c, counts);
    assert!(same_points(&points, &p));
    assert!(!history_types(&mut s, "box").iter().any(|t| t == "azPolyEdits"));
}

#[test]
fn new_edits_stay_apart_unless_asked() {
    let mut s = Session::new();
    modelled(&mut s);
    run(&mut s, "polyEdits", json!({"args": ["box"], "fold": true, "name": "boxEdits"}));
    assert_eq!(run(&mut s, "polyEdits", json!({"args": ["boxEdits"], "query": true, "joinNew": true})), json!(false));
    let folded = edits_count(&mut s, "boxEdits");
    more(&mut s);
    assert_eq!(edits_count(&mut s, "boxEdits"), folded, "the default is the reference's: one node per edit");
    let h = history_types(&mut s, "box");
    assert_eq!(h.iter().filter(|t| *t == "azPolyEdits").count(), 1);
    assert!(h.len() > 6, "{h:?}");

    // Turned on later, the next edit takes in only what sits right after the node: the run since is not it.
    run(&mut s, "polyEdits", json!({"args": ["box"], "edit": true, "joinNew": true}));
    let (counts, _) = shape(&mut s, "box");
    run(&mut s, "polyExtrudeFacet", json!({"args": ["box.f[0]"], "ltz": 0.2}));
    let after = history_types(&mut s, "box");
    assert_eq!(after, vec!["polyExtrudeFace", "azPolyEdits", "polyCube"], "the edits since the fold joined it, from {h:?}");
    assert_eq!(edits_count(&mut s, "boxEdits"), folded + h.len() as i64 - 2);
    assert_ne!(shape(&mut s, "box").0, counts, "the new extrude is made");

    // Turned off, edits stay apart again.
    run(&mut s, "polyEdits", json!({"args": ["boxEdits"], "edit": true, "joinNew": false}));
    let n = edits_count(&mut s, "boxEdits");
    run(&mut s, "polyExtrudeFacet", json!({"args": ["box.f[1]"], "ltz": 0.2}));
    run(&mut s, "polyExtrudeFacet", json!({"args": ["box.f[1]"], "ltz": 0.2}));
    assert_eq!(edits_count(&mut s, "boxEdits"), n);
}

#[test]
fn undo_of_an_edit_that_joined_puts_the_last_one_back_apart() {
    let mut s = Session::new();
    modelled(&mut s);
    run(&mut s, "polyEdits", json!({"args": ["box"], "fold": true, "joinNew": true, "name": "boxEdits"}));
    let folded = edits_count(&mut s, "boxEdits");
    run(&mut s, "polyExtrudeFacet", json!({"args": ["box.f[0]"], "ltz": 0.5}));
    let (c1, p1) = shape(&mut s, "box");
    let h1 = history_types(&mut s, "box");
    run(&mut s, "polyExtrudeFacet", json!({"args": ["box.f[1]"], "ltz": 0.3}));
    assert_eq!(edits_count(&mut s, "boxEdits"), folded + 1);
    run(&mut s, "undo", json!({}));
    assert_eq!(history_types(&mut s, "box"), h1);
    assert_eq!(edits_count(&mut s, "boxEdits"), folded);
    let (c, p) = shape(&mut s, "box");
    assert_eq!(c, c1);
    assert!(same_points(&p1, &p));
    run(&mut s, "redo", json!({}));
    assert_eq!(edits_count(&mut s, "boxEdits"), folded + 1);
    // Undoing the turn on: the next edit stays apart.
    run(&mut s, "polyEdits", json!({"args": ["boxEdits"], "edit": true, "joinNew": false}));
    run(&mut s, "undo", json!({}));
    assert_eq!(run(&mut s, "polyEdits", json!({"args": ["boxEdits"], "query": true, "joinNew": true})), json!(true));
}

#[test]
fn what_cannot_join_stays_apart_and_the_edit_still_happens() {
    let mut s = Session::new();
    modelled(&mut s);
    run(&mut s, "polyEdits", json!({"args": ["box"], "fold": true, "joinNew": true, "name": "boxEdits"}));
    let folded = edits_count(&mut s, "boxEdits");
    // An edit driven by a connection cannot go in: it and the edits after it stay apart.
    run(&mut s, "spaceLocator", json!({"n": "loc"}));
    let ext = run(&mut s, "polyExtrudeFacet", json!({"args": ["box.f[0]"], "ltz": 0.5}))[0].as_str().unwrap().to_string();
    run(&mut s, "connectAttr", json!({"args": ["loc.translateY", format!("{ext}.localTranslateZ")]}));
    let faces = run(&mut s, "meshInfo", json!({"args": ["box"]}))["faces"].as_i64().unwrap();
    run(&mut s, "polyExtrudeFacet", json!({"args": ["box.f[1]"], "ltz": 0.5}));
    assert_eq!(edits_count(&mut s, "boxEdits"), folded);
    assert!(run(&mut s, "meshInfo", json!({"args": ["box"]}))["faces"].as_i64().unwrap() > faces, "the extrude was made");

    // A node turned off takes nothing in (it would turn the new edits off with it).
    let mut s = Session::new();
    modelled(&mut s);
    run(&mut s, "polyEdits", json!({"args": ["box"], "fold": true, "joinNew": true, "name": "boxEdits"}));
    run(&mut s, "setAttr", json!({"args": ["boxEdits.nodeState", 1]}));
    run(&mut s, "polyExtrudeFacet", json!({"args": ["box.f[0]"], "ltz": 0.5}));
    run(&mut s, "polyExtrudeFacet", json!({"args": ["box.f[1]"], "ltz": 0.5}));
    assert_eq!(history_types(&mut s, "box"), vec!["polyExtrudeFace", "polyExtrudeFace", "azPolyEdits", "polyCube"]);

    // The flags the wrong way round.
    assert!(s.run("polyEdits", json!({"args": ["boxEdits"], "edit": true})).is_err(), "-edit wants -joinNew");
    assert!(s.run("polyEdits", json!({"args": ["boxEdits"], "edit": true, "fold": true, "joinNew": true})).is_err());
    assert!(s.run("polyEdits", json!({"args": ["boxEdits"], "unfold": true, "joinNew": true})).is_err());
    assert!(s.run("polyEdits", json!({"args": ["nothingHere"], "edit": true, "joinNew": true})).is_err());
    run(&mut s, "polyCube", json!({"n": "fresh"}));
    assert!(s.run("polyEdits", json!({"args": ["fresh"], "edit": true, "joinNew": true})).is_err(), "no fold feeds it");
    // Twice the same: no change, no error.
    run(&mut s, "polyEdits", json!({"args": ["boxEdits"], "edit": true, "joinNew": true}));
    run(&mut s, "polyEdits", json!({"args": ["boxEdits"], "edit": true, "joinNew": true}));
    assert_eq!(run(&mut s, "getAttr", json!({"args": ["boxEdits.joinNewEdits"]})), json!(true));
}

#[test]
fn joining_goes_through_ma_and_mb_files() {
    for ext in ["ma", "mb"] {
        let mut s = Session::new();
        modelled(&mut s);
        run(&mut s, "polyEdits", json!({"args": ["box"], "fold": true, "joinNew": true, "name": "boxEdits"}));
        run(&mut s, "polyExtrudeFacet", json!({"args": ["box.f[0]"], "ltz": 0.5}));
        let path = temp(&format!("joining.{ext}"));
        run(&mut s, "file", json!({"rename": path}));
        run(&mut s, "file", json!({"save": true, "type": if ext == "ma" { "mayaAscii" } else { "mayaBinary" }}));
        let mut back = Session::new();
        run(&mut back, "file", json!({"args": [path], "open": true, "force": true}));
        assert_eq!(run(&mut back, "getAttr", json!({"args": ["boxEdits.joinNewEdits"]})), json!(true), "{ext}");
        let n = edits_count(&mut back, "boxEdits");
        run(&mut back, "polyExtrudeFacet", json!({"args": ["box.f[1]"], "ltz": 0.5}));
        assert_eq!(edits_count(&mut back, "boxEdits"), n + 1, "{ext}: the saved extrude joined");
    }
}

#[test]
fn the_lighthouse_example_keeps_joining_after_it_is_opened() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/mantis/geometry/a_lighthouse_on_the_rocks.ma");
    let mut s = Session::new();
    run(&mut s, "file", json!({"args": [path], "open": true, "force": true}));
    assert_eq!(run(&mut s, "polyEdits", json!({"args": ["tower"], "query": true, "joinNew": true})), json!(true));
    assert_eq!(history_types(&mut s, "tower"), vec!["polyBevel3", "azPolyEdits", "polyCylinder"]);
    let n = edits_count(&mut s, "towerEdits");
    let faces = run(&mut s, "meshInfo", json!({"args": ["tower"]}))["faces"].as_i64().unwrap();
    run(&mut s, "polyExtrudeFacet", json!({"args": ["tower.f[0:31]"], "ltz": 0.2}));
    assert_eq!(edits_count(&mut s, "towerEdits"), n + 1, "the bevel joined");
    assert!(run(&mut s, "meshInfo", json!({"args": ["tower"]}))["faces"].as_i64().unwrap() > faces);
}
