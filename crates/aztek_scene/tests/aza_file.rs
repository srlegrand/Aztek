//! Aztek's own scene text, `.aza` (docs/SCENE_FORMAT.md): the file command saves, opens, imports, exports and
//! references it as it does `.ma`, under Aztek's header, and the wrong ways in fail without harm.

use aztek_scene::ma_file::{Format, AZA_HEADER, AZA_TYPE};
use aztek_scene::Session;
use serde_json::{json, Value};
use std::path::PathBuf;

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("aztek_aza_{}_{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn p(d: &PathBuf, f: &str) -> String {
    d.join(f).to_string_lossy().replace('\\', "/")
}

/// A small scene with history, a material and a key.
fn scene() -> Session {
    let mut s = Session::new();
    s.run("polyCube", json!({"name": "box"})).unwrap();
    s.run("polyExtrudeFacet", json!({"args": ["box.f[1]"], "localTranslateZ": 0.5})).unwrap();
    s.run("move", json!({"args": [1, 2, 3, "box"]})).unwrap();
    s.run("setKeyframe", json!({"args": ["box.tx"], "time": 1, "value": 1})).unwrap();
    s.run("setKeyframe", json!({"args": ["box.tx"], "time": 10, "value": 5})).unwrap();
    s.run("shadingNode", json!({"args": ["lambert"], "asShader": true, "name": "red"})).unwrap();
    s.run("setAttr", json!({"args": ["red.color", 1, 0, 0], "type": "double3"})).unwrap();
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

#[test]
fn a_scene_saved_as_aza_has_aztek_header_and_reads_back_the_same() {
    let d = dir("roundtrip");
    let mut s = scene();
    let f = p(&d, "box.aza");
    s.run("file", json!({"rename": f})).unwrap();
    assert_eq!(s.run("file", json!({"save": true})).unwrap(), json!(f));
    let text = std::fs::read_to_string(&f).unwrap();
    assert_eq!(text.lines().next(), Some(AZA_HEADER));
    assert!(!text.contains("//Maya ASCII"), "{}", &text[..300]);
    assert!(!text.lines().any(|l| l.starts_with("requires maya ")));
    assert!(text.lines().any(|l| l.starts_with("requires aztek ")));
    assert!(text.contains("createNode polyExtrudeFace"));
    // The same scene saved as .ma and read back is the measure.
    let ma = p(&d, "box.ma");
    s.run("file", json!({"args": [ma], "exportAll": true, "type": "mayaAscii"})).unwrap();
    let mut m = Session::new();
    aztek_scene::ma_file::open_scene(&mut m, &ma).unwrap();
    let before = body(&mut m);

    let mut t = Session::new();
    let w = aztek_scene::ma_file::open_scene(&mut t, &f).unwrap();
    assert!(w.is_empty(), "{w:?}");
    assert_eq!(body(&mut t), before);
    assert_eq!(t.scene_type, Some(Format::Aza));
    assert_eq!(t.run("file", json!({"query": true, "type": true})).unwrap(), json!([AZA_TYPE]));
    // Saved again with no type, it stays Aztek's text.
    t.run("file", json!({"save": true})).unwrap();
    assert_eq!(std::fs::read_to_string(&f).unwrap().lines().next(), Some(AZA_HEADER));
    // Twice over is the same.
    t.run("file", json!({"save": true})).unwrap();
    let mut u = Session::new();
    aztek_scene::ma_file::open_scene(&mut u, &f).unwrap();
    assert_eq!(body(&mut u), before);
}

#[test]
fn ma_stays_the_reference_s() {
    let d = dir("ma");
    let mut s = scene();
    let f = p(&d, "box.ma");
    s.run("file", json!({"rename": f})).unwrap();
    s.run("file", json!({"save": true})).unwrap();
    let text = std::fs::read_to_string(&f).unwrap();
    assert!(text.starts_with("//Maya ASCII"));
    assert!(text.lines().any(|l| l.starts_with("requires maya ")));
    assert!(!text.contains("Aztek ASCII"));
    // An .aza opened and saved under a .ma name is the reference's again.
    let a = p(&d, "box.aza");
    s.run("file", json!({"rename": a})).unwrap();
    s.run("file", json!({"save": true, "type": AZA_TYPE})).unwrap();
    let mut t = Session::new();
    aztek_scene::ma_file::open_scene(&mut t, &a).unwrap();
    let back = p(&d, "back.ma");
    t.run("file", json!({"rename": back})).unwrap();
    t.run("file", json!({"save": true, "type": "mayaAscii"})).unwrap();
    assert!(std::fs::read_to_string(&back).unwrap().starts_with("//Maya ASCII"));
}

#[test]
fn the_type_gives_a_bare_name_its_extension() {
    let d = dir("bare");
    let mut s = scene();
    let bare = p(&d, "plain");
    let r = s.run("file", json!({"rename": bare.clone()})).unwrap();
    let _ = r;
    let saved = s.run("file", json!({"save": true, "type": AZA_TYPE})).unwrap();
    assert_eq!(saved, json!(format!("{bare}.aza")));
    assert!(std::fs::read_to_string(format!("{bare}.aza")).unwrap().starts_with(AZA_HEADER));
    assert_eq!(s.run("translator", json!({"args": [AZA_TYPE], "query": true, "extension": true})).unwrap(), json!("aza"));
    assert_eq!(s.run("translator", json!({"args": [AZA_TYPE], "query": true, "readSupport": true})).unwrap(), json!(true));
    assert_eq!(s.run("translator", json!({"args": [AZA_TYPE], "query": true, "writeSupport": true})).unwrap(), json!(true));
    let list = s.run("translator", json!({"query": true, "list": true})).unwrap();
    assert!(list.as_array().unwrap().iter().any(|t| t == AZA_TYPE), "{list}");
}

#[test]
fn export_import_and_compress() {
    let d = dir("export");
    let mut s = scene();
    s.run("polySphere", json!({"name": "ball"})).unwrap();
    s.run("select", json!({"args": ["box"]})).unwrap();
    let sel = p(&d, "only_box.aza");
    s.run("file", json!({"args": [sel], "exportSelected": true, "type": AZA_TYPE})).unwrap();
    let text = std::fs::read_to_string(&sel).unwrap();
    assert!(text.starts_with(AZA_HEADER));
    assert!(text.contains("\"box\"") && !text.contains("\"ball\""));
    let all = p(&d, "all.aza");
    s.run("file", json!({"args": [all], "exportAll": true})).unwrap();
    assert!(std::fs::read_to_string(&all).unwrap().starts_with(AZA_HEADER));

    let mut t = Session::new();
    t.run("polyCone", json!({"name": "cone"})).unwrap();
    t.run("file", json!({"args": [sel], "import": true})).unwrap();
    assert!(exists(&mut t, "cone") && exists(&mut t, "box"));
    assert_eq!(get(&mut t, "box.ty"), json!(2.0));

    let z = p(&d, "packed.aza");
    s.run("file", json!({"rename": z})).unwrap();
    let saved = s.run("file", json!({"save": true, "compress": true})).unwrap();
    let gz = saved.as_str().unwrap().to_string();
    assert!(std::fs::read(&gz).unwrap().starts_with(&[0x1f, 0x8b]));
    let mut u = Session::new();
    aztek_scene::ma_file::open_scene(&mut u, &gz).unwrap();
    assert!(exists(&mut u, "ball") && exists(&mut u, "box"));
}

#[test]
fn a_reference_to_an_aza_file() {
    let d = dir("reference");
    let mut s = scene();
    let part = p(&d, "part.aza");
    s.run("file", json!({"rename": part})).unwrap();
    s.run("file", json!({"save": true})).unwrap();

    let mut t = Session::new();
    t.run("file", json!({"args": [part], "reference": true, "namespace": "part"})).unwrap();
    assert!(exists(&mut t, "part:box"));
    let shot = p(&d, "shot.aza");
    t.run("file", json!({"rename": shot})).unwrap();
    t.run("file", json!({"save": true})).unwrap();
    let text = std::fs::read_to_string(&shot).unwrap();
    assert!(text.lines().any(|l| l.starts_with("file -r") && l.contains("-typ \"aztekAscii\"") && l.contains("part.aza")), "{text}");
    let mut u = Session::new();
    aztek_scene::ma_file::open_scene(&mut u, &shot).unwrap();
    assert!(exists(&mut u, "part:box"));
    assert_eq!(get(&mut u, "part:box.ty"), json!(2.0));
}

#[test]
fn wrong_ways_in_fail_and_leave_the_scene() {
    let d = dir("wrong");
    let mut s = scene();
    // A file that is not there: an error, and the scene is as it was.
    let missing = p(&d, "missing.aza");
    assert!(s.run("file", json!({"args": [missing], "open": true, "force": true})).is_err());
    assert!(exists(&mut s, "box"));
    assert!(s.run("file", json!({"args": [missing], "import": true})).is_err());
    assert!(exists(&mut s, "box"));

    // An empty file opens as an empty scene.
    let empty = p(&d, "empty.aza");
    std::fs::write(&empty, "").unwrap();
    let mut t = Session::new();
    aztek_scene::ma_file::open_scene(&mut t, &empty).unwrap();
    assert!(!exists(&mut t, "box"));

    // Bytes that are not a scene: no panic, and whatever comes of it the session goes on working.
    let junk = p(&d, "junk.aza");
    let mut bytes: Vec<u8> = (0..20000u32).map(|i| (i.wrapping_mul(2654435761) >> 13) as u8).collect();
    bytes.extend_from_slice(b"\ncreateNode \"\" -n ;\nsetAttr \".t\" -type;\nconnectAttr;\n\"unterminated");
    std::fs::write(&junk, &bytes).unwrap();
    let mut u = Session::new();
    let _ = aztek_scene::ma_file::open_scene(&mut u, &junk);
    u.run("polyCube", json!({"name": "after"})).unwrap();
    assert!(exists(&mut u, "after"));

    // An .aza cut off half way reads what it holds.
    let mut v = scene();
    let half = p(&d, "half.aza");
    v.run("file", json!({"rename": half})).unwrap();
    v.run("file", json!({"save": true})).unwrap();
    let full = std::fs::read_to_string(&half).unwrap();
    std::fs::write(&half, &full[..full.len() / 2]).unwrap();
    let mut w = Session::new();
    let _ = aztek_scene::ma_file::open_scene(&mut w, &half);
    w.run("polyCube", json!({"name": "after"})).unwrap();

    // A save into a folder that is not there fails and keeps the scene's name.
    let mut x = scene();
    let good = p(&d, "good.aza");
    x.run("file", json!({"rename": good})).unwrap();
    x.run("file", json!({"save": true})).unwrap();
    let nowhere = p(&d, "no/such/folder/scene.aza");
    x.run("file", json!({"rename": nowhere})).unwrap();
    assert!(x.run("file", json!({"save": true})).is_err());
    assert!(std::fs::read_to_string(&good).unwrap().starts_with(AZA_HEADER));
}

#[test]
fn a_reference_file_is_read_whatever_its_name_says() {
    // A file of the reference's text named .aza, and one of Aztek's named .ma, both open.
    let d = dir("names");
    let mut s = scene();
    let ma = p(&d, "a.ma");
    s.run("file", json!({"rename": ma})).unwrap();
    s.run("file", json!({"save": true})).unwrap();
    let as_aza = p(&d, "a_as.aza");
    std::fs::copy(&ma, &as_aza).unwrap();
    let mut t = Session::new();
    aztek_scene::ma_file::open_scene(&mut t, &as_aza).unwrap();
    assert!(exists(&mut t, "box"));
    let aza = p(&d, "b.aza");
    s.run("file", json!({"rename": aza})).unwrap();
    s.run("file", json!({"save": true})).unwrap();
    let as_ma = p(&d, "b_as.ma");
    std::fs::copy(&aza, &as_ma).unwrap();
    let mut u = Session::new();
    let w = aztek_scene::ma_file::open_scene(&mut u, &as_ma).unwrap();
    assert!(w.is_empty(), "{w:?}");
    assert!(exists(&mut u, "box"));
    // Opened by its first line, it is saved back as Aztek's text.
    assert_eq!(u.scene_type, Some(Format::Aza));
}

/// A scene file cut off anywhere (inside a string, a number, a statement, a comment) is read as far as it goes and
/// never takes Aztek down. A file cut inside a string ran the reader past its end (16/12/2026).
#[test]
fn a_scene_file_cut_off_anywhere_never_panics() {
    let d = dir("cut");
    let mut s = scene();
    let f = p(&d, "whole.aza");
    s.run("file", json!({"rename": f})).unwrap();
    s.run("file", json!({"save": true})).unwrap();
    let text = std::fs::read(&f).unwrap();
    // Every place just inside and just after a quote, a semicolon or a comment, and a spread of others.
    let mut cuts: Vec<usize> = text.iter().enumerate().filter(|(_, c)| matches!(c, b'"' | b';' | b'/' | b'-' | b'.')).flat_map(|(i, _)| [i, i + 1]).collect();
    cuts.extend((0..text.len()).step_by(37));
    cuts.sort();
    cuts.dedup();
    let cut = p(&d, "cut.aza");
    for &at in cuts.iter().filter(|&&at| at <= text.len()) {
        std::fs::write(&cut, &text[..at]).unwrap();
        let mut t = Session::new();
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _ = aztek_scene::ma_file::open_scene(&mut t, &cut);
            let _ = t.run("file", json!({"args": [cut.clone()], "import": true}));
        }));
        assert!(r.is_ok(), "cut at byte {at} of {}: {:?}", text.len(), String::from_utf8_lossy(&text[at.saturating_sub(40)..at]));
    }
}
