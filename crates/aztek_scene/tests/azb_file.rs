//! Aztek's own binary scene file, `.azb` (docs/SCENE_FORMAT.md): it holds the `.aza` text byte for byte, the file
//! command saves, opens, imports, exports and references it as it does `.aza`, and the wrong ways in (missing, empty,
//! cut off, damaged, a header asking for more memory than there is) fail with a message and leave the scene as it was.

use aztek_scene::azb_file;
use aztek_scene::ma_file::{Format, AZA_HEADER, AZB_TYPE};
use aztek_scene::Session;
use serde_json::{json, Value};
use std::path::PathBuf;

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("aztek_azb_{}_{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn p(d: &PathBuf, f: &str) -> String {
    d.join(f).to_string_lossy().replace('\\', "/")
}

/// A scene with history, a dense mesh, a material and keys.
fn scene() -> Session {
    let mut s = Session::new();
    s.run("polyCube", json!({"name": "box"})).unwrap();
    s.run("polyExtrudeFacet", json!({"args": ["box.f[1]"], "localTranslateZ": 0.5})).unwrap();
    s.run("move", json!({"args": [1, 2, 3, "box"]})).unwrap();
    s.run("setKeyframe", json!({"args": ["box.tx"], "time": 1, "value": 1})).unwrap();
    s.run("setKeyframe", json!({"args": ["box.tx"], "time": 10, "value": 5.25})).unwrap();
    s.run("shadingNode", json!({"args": ["lambert"], "asShader": true, "name": "red"})).unwrap();
    s.run("setAttr", json!({"args": ["red.color", 1, 0.1, 0.05], "type": "double3"})).unwrap();
    s.run("polySphere", json!({"name": "ball", "subdivisionsAxis": 40, "subdivisionsHeight": 30})).unwrap();
    s.run("polyMoveVertex", json!({"args": ["ball.vtx[3]"], "translateY": 0.333})).unwrap();
    s
}

fn exists(s: &mut Session, node: &str) -> bool {
    s.run("objExists", json!({"args": [node]})).unwrap() == json!(true)
}

fn get(s: &mut Session, plug: &str) -> Value {
    s.run("getAttr", json!({"args": [plug]})).unwrap()
}

/// The scene's `.ma` text without the lines that name its file.
fn body(s: &mut Session) -> String {
    let (text, _) = aztek_scene::ma_file::write_text(s, "x.ma", None);
    text.lines().filter(|l| !l.starts_with("//Name:") && !l.starts_with("// End of")).collect::<Vec<_>>().join("\n")
}

fn named_lines(t: &str) -> Vec<&str> {
    t.lines().filter(|l| !l.starts_with("//Name:") && !l.starts_with("// End of")).collect()
}

#[test]
fn an_azb_holds_the_aza_text_and_reads_back_the_same_scene() {
    let d = dir("roundtrip");
    let mut s = scene();
    let aza = p(&d, "box.aza");
    s.run("file", json!({"args": [aza], "exportAll": true, "type": "aztekAscii"})).unwrap();
    let f = p(&d, "box.azb");
    s.run("file", json!({"rename": f})).unwrap();
    assert_eq!(s.run("file", json!({"save": true})).unwrap(), json!(f));
    let bytes = std::fs::read(&f).unwrap();
    assert!(azb_file::is_azb(&bytes));
    assert!(!bytes.windows(12).any(|w| w == b"//Maya ASCII"));
    let text = azb_file::decode(&bytes).unwrap();
    assert_eq!(text.lines().next(), Some(AZA_HEADER));
    let aza_text = std::fs::read_to_string(&aza).unwrap();
    assert_eq!(named_lines(&text), named_lines(&aza_text));
    // Smaller than the text it holds.
    assert!(bytes.len() * 2 < aza_text.len(), "{} bytes for {} of text", bytes.len(), aza_text.len());

    let ma = p(&d, "box.ma");
    s.run("file", json!({"args": [ma], "exportAll": true, "type": "mayaAscii"})).unwrap();
    let mut m = Session::new();
    aztek_scene::ma_file::open_scene(&mut m, &ma).unwrap();
    let before = body(&mut m);

    let mut t = Session::new();
    let w = aztek_scene::ma_file::open_scene(&mut t, &f).unwrap();
    assert!(w.is_empty(), "{w:?}");
    assert_eq!(body(&mut t), before);
    assert_eq!(t.scene_type, Some(Format::Azb));
    assert_eq!(t.run("file", json!({"query": true, "type": true})).unwrap(), json!([AZB_TYPE]));
    assert_eq!(get(&mut t, "box.ty"), json!(2.0));
    assert!(t.is_modified() == false);
    // Saved again with no type, it stays binary; twice over is the same file.
    t.run("file", json!({"save": true})).unwrap();
    let once = std::fs::read(&f).unwrap();
    assert!(azb_file::is_azb(&once));
    t.run("file", json!({"save": true})).unwrap();
    assert_eq!(std::fs::read(&f).unwrap(), once);
    let mut u = Session::new();
    aztek_scene::ma_file::open_scene(&mut u, &f).unwrap();
    assert_eq!(body(&mut u), before);
}

#[test]
fn the_type_its_extension_and_the_translator() {
    let d = dir("bare");
    let mut s = scene();
    let bare = p(&d, "plain");
    s.run("file", json!({"rename": bare.clone()})).unwrap();
    let saved = s.run("file", json!({"save": true, "type": AZB_TYPE})).unwrap();
    assert_eq!(saved, json!(format!("{bare}.azb")));
    assert!(azb_file::is_azb(&std::fs::read(format!("{bare}.azb")).unwrap()));
    assert_eq!(s.run("translator", json!({"args": [AZB_TYPE], "query": true, "extension": true})).unwrap(), json!("azb"));
    assert_eq!(s.run("translator", json!({"args": [AZB_TYPE], "query": true, "readSupport": true})).unwrap(), json!(true));
    assert_eq!(s.run("translator", json!({"args": [AZB_TYPE], "query": true, "writeSupport": true})).unwrap(), json!(true));
    let list = s.run("translator", json!({"query": true, "list": true})).unwrap();
    assert!(list.as_array().unwrap().iter().any(|t| t == AZB_TYPE), "{list}");
    // A .ma name with no type stays the reference's text.
    let ma = p(&d, "plain.ma");
    s.run("file", json!({"rename": ma})).unwrap();
    s.run("file", json!({"save": true})).unwrap();
    assert!(std::fs::read_to_string(&ma).unwrap().starts_with("//Maya ASCII"));
}

#[test]
fn export_import_reference_and_compress() {
    let d = dir("export");
    let mut s = scene();
    s.run("select", json!({"args": ["box"]})).unwrap();
    let sel = p(&d, "only_box.azb");
    s.run("file", json!({"args": [sel], "exportSelected": true})).unwrap();
    let text = azb_file::decode(&std::fs::read(&sel).unwrap()).unwrap();
    assert!(text.contains("\"box\"") && !text.contains("\"ball\""));

    let mut t = Session::new();
    t.run("polyCone", json!({"name": "cone"})).unwrap();
    t.run("file", json!({"args": [sel], "import": true})).unwrap();
    assert!(exists(&mut t, "cone") && exists(&mut t, "box"));
    assert_eq!(get(&mut t, "box.ty"), json!(2.0));
    // One undo step takes the import away.
    t.run("undo", json!({})).unwrap();
    assert!(exists(&mut t, "cone") && !exists(&mut t, "box"));

    // Referenced, and the reference written with the binary's type.
    let mut r = Session::new();
    r.run("file", json!({"args": [sel], "reference": true, "namespace": "part"})).unwrap();
    assert!(exists(&mut r, "part:box"));
    let shot = p(&d, "shot.azb");
    r.run("file", json!({"rename": shot})).unwrap();
    r.run("file", json!({"save": true})).unwrap();
    let shot_text = azb_file::decode(&std::fs::read(&shot).unwrap()).unwrap();
    assert!(shot_text.lines().any(|l| l.starts_with("file -r") && l.contains("-typ \"aztekBinary\"") && l.contains("only_box.azb")), "{shot_text}");
    let mut u = Session::new();
    aztek_scene::ma_file::open_scene(&mut u, &shot).unwrap();
    assert!(exists(&mut u, "part:box"));

    // -compress gzips it; it opens all the same.
    let z = p(&d, "packed.azb");
    s.run("file", json!({"rename": z})).unwrap();
    let saved = s.run("file", json!({"save": true, "compress": true})).unwrap();
    let gz = saved.as_str().unwrap().to_string();
    assert!(std::fs::read(&gz).unwrap().starts_with(&[0x1f, 0x8b]));
    let mut v = Session::new();
    aztek_scene::ma_file::open_scene(&mut v, &gz).unwrap();
    assert!(exists(&mut v, "ball") && exists(&mut v, "box"));
}

#[test]
fn wrong_ways_in_fail_and_leave_the_scene() {
    let d = dir("wrong");
    let mut s = scene();
    let missing = p(&d, "missing.azb");
    assert!(s.run("file", json!({"args": [missing], "open": true, "force": true})).is_err());
    assert!(exists(&mut s, "box"));

    // A good file to damage.
    let good = p(&d, "good.azb");
    s.run("file", json!({"rename": good})).unwrap();
    s.run("file", json!({"save": true})).unwrap();
    let bytes = std::fs::read(&good).unwrap();

    // Cut off anywhere, or a byte changed anywhere: an error with a message, and the open scene is untouched.
    let bad = p(&d, "bad.azb");
    let mut keep = Session::new();
    keep.run("polyCone", json!({"name": "keep"})).unwrap();
    // Eight bytes or more and it is known for an .azb; fewer and it reads as text, which is empty or junk.
    let mut cuts: Vec<usize> = (8..bytes.len()).step_by(7).collect();
    cuts.extend(8..48);
    for at in cuts {
        std::fs::write(&bad, &bytes[..at]).unwrap();
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| keep.run("file", json!({"args": [bad.clone()], "open": true, "force": true}))));
        let r = r.unwrap_or_else(|_| panic!("cut at {at} panicked"));
        assert!(r.is_err(), "cut at {at} opened");
        assert!(exists(&mut keep, "keep"), "cut at {at} changed the scene");
    }
    for at in 0..8 {
        std::fs::write(&bad, &bytes[..at]).unwrap();
        let mut t = Session::new();
        let _ = t.run("file", json!({"args": [bad.clone()], "open": true, "force": true}));
        t.run("polyCube", json!({"name": "after"})).unwrap();
    }
    for at in (0..bytes.len()).step_by(5) {
        let mut b = bytes.clone();
        b[at] ^= 0xa5;
        std::fs::write(&bad, &b).unwrap();
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut t = Session::new();
            let _ = t.run("file", json!({"args": [bad.clone()], "open": true, "force": true}));
            let _ = t.run("file", json!({"args": [bad.clone()], "import": true}));
            t.run("polyCube", json!({"name": "after"})).unwrap();
        }));
        assert!(r.is_ok(), "a byte changed at {at} panicked");
    }

    // A header asking for more than the memory free is refused before anything is read, with both numbers.
    aztek_scene::mesh_budget::pretend_free_memory(Some(64 << 20));
    let mut big = bytes.clone();
    big[16..24].copy_from_slice(&(10u64 << 30).to_le_bytes());
    std::fs::write(&bad, &big).unwrap();
    let e = keep.run("file", json!({"args": [bad.clone()], "open": true, "force": true})).unwrap_err().to_string();
    aztek_scene::mesh_budget::pretend_free_memory(None);
    assert!(e.contains("MB free"), "{e}");
    assert!(exists(&mut keep, "keep"));

    // A later version of the format says so.
    let mut later = bytes.clone();
    later[8] = 9;
    std::fs::write(&bad, &later).unwrap();
    let e = keep.run("file", json!({"args": [bad.clone()], "open": true, "force": true})).unwrap_err().to_string();
    assert!(e.contains("version 9"), "{e}");

    // An empty .azb is an empty text file, and opens as an empty scene.
    let empty = p(&d, "empty.azb");
    std::fs::write(&empty, "").unwrap();
    let mut t = Session::new();
    aztek_scene::ma_file::open_scene(&mut t, &empty).unwrap();
    assert!(!exists(&mut t, "box"));

    // A save into a folder that is not there fails and leaves the file saved before.
    let nowhere = p(&d, "no/such/folder/scene.azb");
    s.run("file", json!({"rename": nowhere})).unwrap();
    assert!(s.run("file", json!({"save": true})).is_err());
    assert!(azb_file::decode(&std::fs::read(&good).unwrap()).is_ok());
}

#[test]
fn an_azb_named_otherwise_is_read_by_its_bytes() {
    let d = dir("names");
    let mut s = scene();
    let f = p(&d, "a.azb");
    s.run("file", json!({"rename": f})).unwrap();
    s.run("file", json!({"save": true})).unwrap();
    let as_ma = p(&d, "a_as.ma");
    std::fs::copy(&f, &as_ma).unwrap();
    let mut t = Session::new();
    let w = aztek_scene::ma_file::open_scene(&mut t, &as_ma).unwrap();
    assert!(w.is_empty(), "{w:?}");
    assert!(exists(&mut t, "box") && exists(&mut t, "ball"));
    assert_eq!(t.scene_type, Some(Format::Azb));
    // The reference's text named .azb opens as text.
    let ma = p(&d, "b.ma");
    s.run("file", json!({"args": [ma], "exportAll": true, "type": "mayaAscii"})).unwrap();
    let as_azb = p(&d, "b_as.azb");
    std::fs::copy(&ma, &as_azb).unwrap();
    let mut u = Session::new();
    aztek_scene::ma_file::open_scene(&mut u, &as_azb).unwrap();
    assert!(exists(&mut u, "box"));
}

/// A large scene: many dense meshes with no history, so the file holds their points. Written and read back the same, and the binary is far smaller than its text.
#[test]
fn a_large_scene() {
    let d = dir("large");
    let mut s = Session::new();
    for i in 0..12 {
        let n = format!("rock{i}");
        s.run("polySphere", json!({"name": n, "subdivisionsAxis": 60, "subdivisionsHeight": 40})).unwrap();
        s.run("move", json!({"args": [i as f64 * 2.5, 0.1 * i as f64, -1.0 / 3.0, n]})).unwrap();
        s.run("polyMoveVertex", json!({"args": [format!("{n}.vtx[0:400]")], "translateX": 0.01 * i as f64 + 1.0 / 7.0})).unwrap();
        // Without history the file holds every point, normal and UV.
        s.run("delete", json!({"args": [n], "constructionHistory": true})).unwrap();
    }
    let f = p(&d, "rocks.azb");
    let ma = p(&d, "rocks.ma");
    s.run("file", json!({"args": [ma], "exportAll": true, "type": "mayaAscii"})).unwrap();
    s.run("file", json!({"rename": f})).unwrap();
    s.run("file", json!({"save": true})).unwrap();
    let (bin, text) = (std::fs::metadata(&f).unwrap().len(), std::fs::metadata(&ma).unwrap().len());
    eprintln!("a large scene: {bin} bytes as .azb, {text} as .ma");
    assert!(bin * 4 < text, "{bin} bytes against {text}");
    let mut m = Session::new();
    aztek_scene::ma_file::open_scene(&mut m, &ma).unwrap();
    let mut t = Session::new();
    aztek_scene::ma_file::open_scene(&mut t, &f).unwrap();
    assert_eq!(body(&mut t), body(&mut m));
}

/// Any text comes back byte for byte: numbers that would not print back the same stay words.
#[test]
fn text_comes_back_byte_for_byte() {
    for t in [
        "",
        ";",
        "a",
        "//Aztek ASCII 1.0 scene\nrequires aztek \"1.0.0\";\ncreateNode transform -n \"pCube1\";\n\tsetAttr \".t\" -type \"double3\" 0.1 -2 3.000001 ;\n",
        "setAttr \"a\\\"b\" 1e5 -0 007 0.30000000000000004 1.5 -0.0 18446744073709551616 9223372036854775807 -9223372036854775808;\n\t\t 1 2\r\n\"unclosed",
        "x \u{e9} \u{fc} \"\u{e9};\" ; ;\n\n  \t",
        "\"ends in a backslash\\",
        "\"\\\u{e9}\" \"\\\u{e9}",
    ] {
        assert_eq!(azb_file::decode(&azb_file::encode(t)).unwrap(), t);
    }
}

/// Bytes cut or changed anywhere, lengths that cannot be, a later version: errors, never a panic.
#[test]
fn damage_is_an_error_not_a_panic() {
    let good = azb_file::encode("createNode transform -n \"a\";\nsetAttr \".t\" 1 2 3;\n");
    for cut in 0..good.len() {
        assert!(azb_file::decode(&good[..cut]).is_err(), "{cut}");
    }
    for at in 8..good.len() {
        for bit in 0..8 {
            let mut bad = good.clone();
            bad[at] ^= 1 << bit;
            let _ = azb_file::decode(&bad);
        }
    }
    let mut huge = good.clone();
    huge[16..24].copy_from_slice(&u64::MAX.to_le_bytes());
    assert!(azb_file::decode(&huge).is_err());
    let mut long = good.clone();
    long[24..32].copy_from_slice(&(1u64 << 40).to_le_bytes());
    assert!(azb_file::decode(&long).is_err());
    let mut later = good;
    later[8] = 2;
    assert!(azb_file::decode(&later).unwrap_err().contains("version 2.0"));
}
