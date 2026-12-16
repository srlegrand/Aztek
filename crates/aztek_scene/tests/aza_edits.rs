//! Scene format 4.1c1: in `.aza` and `.azb` the modelling node's edits are a list of `polyEdit` statements, one per
//! edit with its settings one per line, read back into the same node; `.ma` keeps the one string. A statement that
//! cannot be read is left out with a warning and the rest are kept.

use aztek_scene::aza_edits::{from_lists, to_lists, STATEMENT};
use aztek_scene::ma_file::write_text;
use aztek_scene::Session;
use serde_json::{json, Value};
use std::path::PathBuf;

fn run(s: &mut Session, name: &str, call: Value) -> Value {
    s.run(name, call).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("aztek_aza_edits_{}_{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn p(d: &std::path::Path, f: &str) -> String {
    d.join(f).to_string_lossy().replace('\\', "/")
}

/// A cube with a bevel, an extrude, a point move and a deleted face, folded into one node, the extrude turned off.
fn folded(s: &mut Session) {
    run(s, "polyCube", json!({"w": 2, "h": 2, "d": 2, "n": "box"}));
    run(s, "polyBevel3", json!({"args": ["box.e[0]"], "o": 0.25, "sg": 3}));
    run(s, "polyExtrudeFacet", json!({"args": ["box.f[1]"], "ltz": 1.5}));
    run(s, "move", json!({"args": ["box.vtx[2]", 0.0, 0.4, 0.0], "r": true}));
    run(s, "delete", json!({"args": ["box.f[3]"]}));
    run(s, "polyEdits", json!({"args": ["box"], "fold": true, "name": "boxEdits"}));
}

fn body(s: &mut Session) -> String {
    let (text, _) = write_text(s, "x.ma", None);
    text.lines().filter(|l| !l.starts_with("//Name:") && !l.starts_with("// End of")).collect::<Vec<_>>().join("\n")
}

fn points(s: &mut Session) -> Value {
    run(s, "meshData", json!({"args": ["box"]}))["points"].clone()
}

fn edits(s: &mut Session) -> Value {
    serde_json::from_str(run(s, "getAttr", json!({"args": ["boxEdits.edits"]})).as_str().unwrap()).unwrap()
}

#[test]
fn aza_holds_the_edits_as_a_list_and_reads_back_the_same_node() {
    let d = dir("list");
    let mut s = Session::new();
    folded(&mut s);
    // The measure: the scene saved as .ma and opened again.
    let first = p(&d, "first.ma");
    run(&mut s, "file", json!({"rename": first}));
    run(&mut s, "file", json!({"save": true, "type": "mayaAscii"}));
    run(&mut s, "file", json!({"args": [first], "open": true, "force": true}));
    let ma = body(&mut s);
    let shape = points(&mut s);
    let list = edits(&mut s);
    assert_eq!(list.as_array().unwrap().len(), 4, "{list}");

    let f = p(&d, "box.aza");
    run(&mut s, "file", json!({"rename": f}));
    run(&mut s, "file", json!({"save": true}));
    let text = std::fs::read_to_string(&f).unwrap();
    // One statement per edit, the settings one per line; no edits string.
    let statements: Vec<&str> = text.lines().filter(|l| l.trim_start().starts_with(STATEMENT)).collect();
    assert_eq!(statements.len(), 4, "{text}");
    assert!(statements[0].contains("\"polyBevel3\"") && statements[0].contains("-components \"e[0]\""), "{}", statements[0]);
    assert!(text.contains("\t\t-setting \"offset\" 0.25\n"), "{text}");
    assert!(text.contains("\t\t-setting \"segments\" 3\n"), "{text}");
    assert!(text.contains("polyEdit \"polyTweak\""), "{text}");
    assert!(!text.contains("setAttr \".edits\""), "{text}");

    run(&mut s, "file", json!({"new": true, "force": true}));
    run(&mut s, "file", json!({"args": [f], "open": true, "force": true}));
    assert_eq!(edits(&mut s), list);
    assert_eq!(points(&mut s), shape);
    assert_eq!(body(&mut s), ma);

    // .ma keeps the one string the reference can carry.
    let m = p(&d, "box.ma");
    run(&mut s, "file", json!({"rename": m}));
    run(&mut s, "file", json!({"save": true, "type": "mayaAscii"}));
    let ma_text = std::fs::read_to_string(&m).unwrap();
    assert!(ma_text.contains("setAttr \".edits\" -type \"string\""));
    assert!(!ma_text.contains(STATEMENT));
}

#[test]
fn azb_holds_the_same_list() {
    let d = dir("azb");
    let mut s = Session::new();
    folded(&mut s);
    run(&mut s, "setAttr", json!({"args": ["boxEdits.nodeState", 0]}));
    let list = edits(&mut s);
    let shape = points(&mut s);
    let f = p(&d, "box.azb");
    run(&mut s, "file", json!({"rename": f}));
    run(&mut s, "file", json!({"save": true}));
    let held = aztek_scene::azb_file::decode(&std::fs::read(&f).unwrap()).unwrap();
    assert_eq!(held.lines().filter(|l| l.trim_start().starts_with(STATEMENT)).count(), 4);
    run(&mut s, "file", json!({"args": [f], "open": true, "force": true}));
    assert_eq!(edits(&mut s), list);
    assert_eq!(points(&mut s), shape);
}

#[test]
fn an_edit_turned_off_and_an_empty_fold_go_through() {
    let d = dir("off");
    let mut s = Session::new();
    folded(&mut s);
    run(&mut s, "polyEdits", json!({"args": ["boxEdits"], "edit": true, "index": 1, "on": false}));
    let list = edits(&mut s);
    assert_eq!(list[1]["on"], json!(false));
    let shape = points(&mut s);
    let f = p(&d, "box.aza");
    run(&mut s, "file", json!({"rename": f}));
    run(&mut s, "file", json!({"save": true}));
    assert!(std::fs::read_to_string(&f).unwrap().contains("-on false"));
    run(&mut s, "file", json!({"args": [f], "open": true, "force": true}));
    assert_eq!(edits(&mut s), list);
    assert_eq!(points(&mut s), shape);

    // An empty list stays the string, which reads back as itself.
    let text = "createNode azPolyEdits -n \"e\";\n\tsetAttr \".edits\" -type \"string\" \"[]\";\n";
    assert_eq!(to_lists(text), text);
    assert_eq!(from_lists(text).0, text);
}

#[test]
fn the_list_turns_back_into_the_string_it_came_from() {
    let edits = json!([
        {"type": "polyBevel3", "components": "e[0:3]", "on": true, "symmetryAxis": -1, "symmetryOffset": 0.0,
         "settings": {"offset": 0.25, "worldInverse": [1.0, -0.0, 0.0, 1e-300], "name": "a \"quoted\" ; name\\", "none": null}},
        {"type": "polyTweak", "on": true, "points": [[2, 0.0, 0.3999999999999999, 0.0]]},
        {"type": "polyDelFacet", "components": "f[3]", "settings": {}},
        {"type": "someEditOfALaterAztek", "on": false, "settings": {"x": {"nested": [1, 2]}}}
    ]);
    let string = edits.to_string();
    let ma = format!(
        "createNode transform -n \"box\";\ncreateNode azPolyEdits -n \"boxEdits\";\n\tsetAttr \".edits\" -type \"string\" {};\n\tsetAttr \".join\" yes;\ncreateNode polyCube -n \"c\";\n",
        serde_json::to_string(&string).unwrap()
    );
    let aza = to_lists(&ma);
    assert_ne!(aza, ma);
    assert_eq!(aza.lines().filter(|l| l.trim_start().starts_with(STATEMENT)).count(), 4, "{aza}");
    assert!(aza.contains("\tsetAttr \".join\" yes;\n"), "{aza}");
    let (back, notes) = from_lists(&aza);
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(back, ma);
}

#[test]
fn edits_strings_that_would_not_come_back_the_same_stay_strings() {
    for value in [
        "\"not json\"",
        "\"{\\\"type\\\": \\\"polyBevel3\\\"}\"",
        // Not written as Aztek writes it: spaces in the JSON.
        "\"[ {\\\"type\\\": \\\"polyBevel3\\\"} ]\"",
        // An edit with no kind.
        "\"[{\\\"on\\\":true}]\"",
    ] {
        let ma = format!("createNode azPolyEdits -n \"e\";\n\tsetAttr \".edits\" -type \"string\" {value};\n");
        assert_eq!(to_lists(&ma), ma, "{value}");
    }
    // An edits string on a node of another type is left alone.
    let other = "createNode polyCube -n \"c\";\n\tsetAttr \".edits\" -type \"string\" \"[{\\\"type\\\":\\\"polyTweak\\\"}]\";\n";
    assert_eq!(to_lists(other), other);
}

#[test]
fn a_statement_that_cannot_be_read_is_left_out_and_the_rest_kept() {
    let aza = concat!(
        "createNode azPolyEdits -n \"boxEdits\";\n",
        "\tpolyEdit \"polyBevel3\" -components \"e[0]\" -on true\n",
        "\t\t-setting \"offset\" 0.25;\n",
        "\tpolyEdit \"polyTweak\" -on tru -points [[2,0.0,0.4,0.0]];\n",
        "\tpolyEdit 12 -on true;\n",
        "\tpolyEdit \"polyDelFacet\" -components \"f[3]\" -on true\n",
        "\t\t-setting \"x\" [1, 2\n",
        "\t\t-setting \"y\" 2\n",
        "\tsetAttr \".join\" yes;\n",
        "\tpolyEdit \"polySubdivideFacet\" -components \"f[0]\" -on true;\n",
        "createNode polyCube -n \"c\";\n",
    );
    let (back, notes) = from_lists(aza);
    assert_eq!(notes.len(), 3, "{notes:?}");
    assert!(notes[0].starts_with("boxEdits: line 4:"), "{notes:?}");
    assert!(notes[1].starts_with("boxEdits: line 5:"), "{notes:?}");
    assert!(notes[2].starts_with("boxEdits: line 6:"), "{notes:?}");
    // The setAttr after the broken statement is kept, as is the polyEdit after it (a run of its own).
    assert!(back.contains("\tsetAttr \".join\" yes;\n"), "{back}");
    assert!(back.contains("createNode polyCube -n \"c\";\n"), "{back}");
    let lists: Vec<Value> = back
        .lines()
        .filter_map(|l| l.strip_prefix("\tsetAttr \".edits\" -type \"string\" "))
        .map(|v| serde_json::from_str::<Value>(&serde_json::from_str::<String>(v.trim_end_matches(';')).unwrap()).unwrap())
        .collect();
    assert_eq!(lists.len(), 2, "{back}");
    assert_eq!(lists[0].as_array().unwrap().len(), 1);
    assert_eq!(lists[0][0]["settings"]["offset"], json!(0.25));
    assert_eq!(lists[1][0]["type"], json!("polySubdivideFacet"));
}

#[test]
fn cut_off_and_junk_lists_never_panic() {
    let mut s = Session::new();
    folded(&mut s);
    let (ma, _) = write_text(&mut s, "x.ma", None);
    let aza = aztek_scene::ma_file::to_aza_text(&ma);
    let start = aza.find(STATEMENT).unwrap();
    let end = aza[start..].find("createNode ").map_or(aza.len(), |i| start + i);
    // Cut anywhere in the list.
    for cut in (start..end).filter(|&i| aza.is_char_boundary(i)) {
        let (_, _) = from_lists(&aza[..cut]);
    }
    // A byte changed anywhere in the list.
    for at in start..end {
        let mut b = aza.as_bytes().to_vec();
        for x in [b'"', b';', b'-', b'[', b'\n', b'x'] {
            b[at] = x;
            let t = String::from_utf8_lossy(&b);
            let (_, _) = from_lists(&t);
        }
    }
    // A polyEdit outside a modelling node is not the list's.
    let stray = "createNode polyCube -n \"c\";\n\tpolyEdit \"polyTweak\";\n";
    assert_eq!(from_lists(stray).0, stray);
}

#[test]
fn a_broken_statement_in_a_file_opens_with_a_warning_and_the_rest() {
    let d = dir("broken");
    let mut s = Session::new();
    folded(&mut s);
    let f = p(&d, "box.aza");
    run(&mut s, "file", json!({"rename": f}));
    run(&mut s, "file", json!({"save": true}));
    let text = std::fs::read_to_string(&f).unwrap();
    let broken = text.replacen("polyEdit \"polyTweak\" -on true", "polyEdit \"polyTweak\" -on maybe", 1);
    assert_ne!(broken, text);
    std::fs::write(&f, broken).unwrap();
    let warnings = aztek_scene::ma_file::open_scene(&mut s, &f).unwrap();
    assert!(warnings.iter().any(|w| w.contains("boxEdits") && w.contains("left out")), "{warnings:?}");
    let list = edits(&mut s);
    assert_eq!(list.as_array().unwrap().len(), 3, "{list}");
    assert!(list.as_array().unwrap().iter().all(|e| e["type"] != json!("polyTweak")));
}

#[test]
fn a_long_list_goes_through() {
    let mut list = Vec::new();
    for k in 0..20000 {
        list.push(json!({"type": "polyTweak", "on": k % 3 != 0, "points": [[k, 0.5, -0.25, 1e-9]]}));
    }
    let string = Value::Array(list).to_string();
    let ma = format!("createNode azPolyEdits -n \"big\";\n\tsetAttr \".edits\" -type \"string\" {};\n", serde_json::to_string(&string).unwrap());
    let t = std::time::Instant::now();
    let aza = to_lists(&ma);
    let (back, notes) = from_lists(&aza);
    assert!(notes.is_empty());
    assert_eq!(back, ma);
    assert!(t.elapsed().as_secs() < 20, "{:?}", t.elapsed());
}

#[test]
fn a_referenced_and_an_imported_aza_carry_the_list() {
    let d = dir("ref");
    let mut s = Session::new();
    folded(&mut s);
    let list = edits(&mut s);
    let f = p(&d, "box.aza");
    run(&mut s, "file", json!({"rename": f}));
    run(&mut s, "file", json!({"save": true}));
    run(&mut s, "file", json!({"new": true, "force": true}));
    run(&mut s, "file", json!({"args": [f], "i": true}));
    assert_eq!(edits(&mut s), list);
    run(&mut s, "file", json!({"new": true, "force": true}));
    run(&mut s, "file", json!({"args": [f], "reference": true, "namespace": "a"}));
    let v = run(&mut s, "getAttr", json!({"args": ["a:boxEdits.edits"]}));
    assert_eq!(serde_json::from_str::<Value>(v.as_str().unwrap()).unwrap(), list);
}
