//! A stage's shots: a sequence layer the shots share and each shot's overrides as a layer over it. Choosing a shot
//! composes the sequence with that shot alone and sends edits to its layer; Harold renders what that composes.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use aztek_scene::harold::{self, Request, Translator};
use aztek_scene::session::Session;
use aztek_usd::shots;
use glam::Vec3;
use serde_json::{json, Value};

fn dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("aztek_stage_shots_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// The sequence: a grey cube lit by one white light in front of it, frames 1001 to 1100.
const SEQUENCE: &str = r#"#usda 1.0
(
    customLayerData = {
        string sequence = "sq010"
    }
    startTimeCode = 1001
    endTimeCode = 1100
)
def Xform "World"
{
    def Cube "box" (
        prepend apiSchemas = ["MaterialBindingAPI"]
    )
    {
        double size = 4
        rel material:binding = </World/Looks/grey>
    }
    def Scope "Looks"
    {
        def Material "grey"
        {
            token outputs:surface.connect = </World/Looks/grey/s.outputs:surface>
            def Shader "s"
            {
                uniform token info:id = "UsdPreviewSurface"
                color3f inputs:diffuseColor = (0.8, 0.8, 0.8)
                float inputs:roughness = 1
                token outputs:surface
            }
        }
    }
    def Scope "Lights"
    {
        def RectLight "key"
        {
            float inputs:width = 20
            float inputs:height = 20
            float inputs:intensity = 1
            color3f inputs:color = (1, 1, 1)
            double3 xformOp:translate = (0, 0, 10)
            uniform token[] xformOpOrder = ["xformOp:translate"]
        }
    }
}
"#;

/// A shot's layer that colours the key light.
fn shot(name: &str, colour: &str, start: i32, end: i32) -> String {
    format!(
        "#usda 1.0\n(\n    customLayerData = {{\n        string shot = \"{name}\"\n    }}\n    startTimeCode = {start}\n    endTimeCode = {end}\n)\nover \"World\"\n{{\n    over \"Lights\"\n    {{\n        over \"key\"\n        {{\n            color3f inputs:color = {colour}\n        }}\n    }}\n}}\n"
    )
}

/// A stage whose root holds the shots over the sequence: sh010 red, sh020 blue.
fn write_stage(d: &Path) -> PathBuf {
    std::fs::write(d.join("sq010.usda"), SEQUENCE).unwrap();
    std::fs::write(d.join("sh010.usda"), shot("sh010", "(1, 0, 0)", 1001, 1048)).unwrap();
    std::fs::write(d.join("sh020.usda"), shot("sh020", "(0, 0, 1)", 1049, 1100)).unwrap();
    let root = d.join("lighting.usda");
    std::fs::write(&root, "#usda 1.0\n(\n    subLayers = [\n        @./sh010.usda@,\n        @./sh020.usda@,\n        @./sq010.usda@\n    ]\n)\n").unwrap();
    root
}

fn session(root: &Path) -> (Session, String) {
    let mut s = Session::new();
    aztek_scene::cameras::make_defaults(&mut s.graph);
    aztek_usd::install(&mut s);
    let shape = s.run("mayaUsd_createStageFromFile", json!({"args": [root.to_string_lossy()]})).unwrap();
    for (plug, v) in [("defaultResolution.width", 40), ("defaultResolution.height", 20), ("defaultHaroldRenderOptions.AASamples", 3)] {
        s.run("setAttr", json!({"args": [plug, v]})).unwrap();
    }
    (s, shape.as_str().unwrap().to_string())
}

/// The mean colour over the middle of the cube's face, seen from the front.
fn render(s: &mut Session) -> Vec3 {
    let mut tr = Translator::default();
    let (scene, _) = harold::translate(s, &mut tr, &Request { camera: Some("front".into()), ..Default::default() }).unwrap();
    let (film, _) = aztek_render::render::render(Arc::new(scene), 1);
    let px = film.pixels(0);
    let (w, h) = (film.width as usize, film.height as usize);
    let mut sum = Vec3::ZERO;
    for y in h / 2 - 1..=h / 2 {
        for x in w / 2 - 1..=w / 2 {
            let p = px[y * w + x];
            sum += Vec3::new(p.x, p.y, p.z);
        }
    }
    sum / 4.0
}

fn query(s: &mut Session, shape: &str) -> Value {
    s.run("usdShot", json!({"args": [shape], "query": true})).unwrap()
}

fn colour(s: &mut Session, shape: &str) -> Value {
    s.run("getAttr", json!({"args": [format!("{shape},/World/Lights/key.inputs:color")]})).unwrap()
}

fn is_red(c: Vec3) -> bool {
    c.x > 0.05 && c.z < 0.05 * c.x
}

fn is_blue(c: Vec3) -> bool {
    c.z > 0.05 && c.x < 0.05 * c.z
}

#[test]
fn shots_are_read_from_their_layers() {
    let d = dir("read");
    let (mut s, shape) = session(&write_stage(&d));
    let q = query(&mut s, &shape);
    assert_eq!(q["sequence"]["name"], json!("sq010"), "{q}");
    assert_eq!(q["sequence"]["start"], json!(1001.0));
    let names: Vec<&str> = q["shots"].as_array().unwrap().iter().map(|x| x["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["sh010", "sh020"]);
    assert_eq!(q["shots"][0]["start"], json!(1001.0));
    assert_eq!(q["shots"][0]["end"], json!(1048.0));
    assert_eq!(q["shots"][1]["overrides"], json!(1));
    // Both shots compose as the file was written: no one shot is chosen, and the stronger one wins.
    assert_eq!(q["chosen"], json!(""));
    assert_eq!(q["mixed"], json!(true));
    assert!(is_red(render(&mut s)));
    assert_eq!(s.run("usdShot", json!({"args": [shape], "list": true})).unwrap(), json!(["sh010", "sh020"]));
    let id = aztek_usd::stages::proxy_named(&s.graph, &shape).unwrap();
    let read = shots::of_proxy(&mut s.graph, id);
    assert_eq!(read.shots.len(), 2);
    assert!(shots::last_read(id).is_some());
}

#[test]
fn a_shot_chosen_is_what_harold_renders_and_where_edits_go_and_undo_takes_it_back() {
    let d = dir("choose");
    let (mut s, shape) = session(&write_stage(&d));
    s.run("usdShot", json!({"args": [shape], "choose": "sh020"})).unwrap();
    let q = query(&mut s, &shape);
    assert_eq!(q["chosen"], json!("sh020"), "{q}");
    assert_eq!(q["shots"][0]["muted"], json!(true));
    assert_eq!(q["shots"][1]["editTarget"], json!(true));
    assert_eq!(colour(&mut s, &shape), json!([0.0, 0.0, 1.0]));
    assert!(is_blue(render(&mut s)));

    // An edit goes to the shot's layer, not the sequence's.
    s.run("setAttr", json!({"args": [format!("{shape},/World/Lights/key.inputs:intensity"), 2.0]})).unwrap();
    let t = s.run("usdLayer", json!({"proxy": shape, "query": true})).unwrap().to_string();
    assert!(t.contains("sh020.usda"));
    let id = aztek_usd::stages::proxy_named(&s.graph, &shape).unwrap();
    let e = aztek_usd::stages::entry_of(&mut s.graph, id).unwrap();
    let dirty = aztek_usd::layers::dirty_layers(&e);
    assert!(dirty.iter().any(|l| l.ends_with("sh020.usda")) && !dirty.iter().any(|l| l.ends_with("sq010.usda")), "{dirty:?}");
    s.run("undo", json!({})).unwrap();

    // The sequence alone: no shot composes, edits go to the sequence's layer.
    s.run("usdShot", json!({"args": [shape], "choose": ""})).unwrap();
    let q = query(&mut s, &shape);
    assert_eq!(q["chosen"], json!(""));
    assert_eq!(q["mixed"], json!(false));
    assert_eq!(q["sequence"]["editTarget"], json!(true), "{q}");
    let c = render(&mut s);
    assert!(c.x > 0.05 && (c.x - c.z).abs() < 0.2 * c.x, "white: {c:?}");

    // Undo goes back through each choice, redo forward.
    s.run("undo", json!({})).unwrap();
    assert_eq!(query(&mut s, &shape)["chosen"], json!("sh020"));
    s.run("undo", json!({})).unwrap();
    let q = query(&mut s, &shape);
    assert_eq!(q["mixed"], json!(true));
    assert!(is_red(render(&mut s)));
    s.run("redo", json!({})).unwrap();
    assert_eq!(query(&mut s, &shape)["chosen"], json!("sh020"));
    assert!(is_blue(render(&mut s)));

    // The same choice twice is no error and changes nothing.
    s.run("usdShot", json!({"args": [shape], "choose": "sh020"})).unwrap();
    assert_eq!(query(&mut s, &shape)["chosen"], json!("sh020"));
}

#[test]
fn next_steps_round_the_shots() {
    let d = dir("next");
    let (mut s, shape) = session(&write_stage(&d));
    assert_eq!(s.run("usdShot", json!({"args": [shape], "next": true})).unwrap(), json!("sh010"));
    assert_eq!(s.run("usdShot", json!({"args": [shape], "next": true})).unwrap(), json!("sh020"));
    assert_eq!(s.run("usdShot", json!({"args": [shape], "next": true})).unwrap(), json!("sh010"));
    assert!(is_red(render(&mut s)));
    // Twenty quick steps and twenty undos come back to where it began.
    for _ in 0..20 {
        s.run("usdShot", json!({"args": [shape], "next": true})).unwrap();
    }
    assert_eq!(query(&mut s, &shape)["chosen"], json!("sh010"));
    for _ in 0..23 {
        s.run("undo", json!({})).unwrap();
    }
    assert_eq!(query(&mut s, &shape)["mixed"], json!(true));
}

#[test]
fn a_shot_made_over_the_sequence_is_a_file_beside_it_and_undo_takes_it_out() {
    let d = dir("add");
    let (mut s, shape) = session(&write_stage(&d));
    s.run("usdShot", json!({"args": [shape], "choose": "sh010"})).unwrap();
    let made = s.run("usdShot", json!({"args": [shape], "add": ""})).unwrap();
    assert_eq!(made, json!("sh030"));
    let file = d.join("sh030.usda");
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("string shot = \"sh030\"") && text.contains("startTimeCode = 1001"), "{text}");
    let q = query(&mut s, &shape);
    assert_eq!(q["chosen"], json!("sh030"), "{q}");
    let names: Vec<&str> = q["shots"].as_array().unwrap().iter().map(|x| x["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["sh010", "sh020", "sh030"]);
    // The new shot has nothing of its own: the sequence's white light.
    assert_eq!(colour(&mut s, &shape), json!([1.0, 1.0, 1.0]));
    s.run("setAttr", json!({"args": [format!("{shape},/World/Lights/key.inputs:color"), 0.0, 1.0, 0.0]})).unwrap();
    assert_eq!(colour(&mut s, &shape), json!([0.0, 1.0, 0.0]));
    s.run("usdShot", json!({"args": [shape], "choose": "sh010"})).unwrap();
    assert_eq!(colour(&mut s, &shape), json!([1.0, 0.0, 0.0]), "the green is sh030's alone");

    // Undo the choice, the edit and the add: the shot is out of the stage and sh010 is chosen again.
    for _ in 0..3 {
        s.run("undo", json!({})).unwrap();
    }
    let q = query(&mut s, &shape);
    assert_eq!(q["shots"].as_array().unwrap().len(), 2, "{q}");
    assert_eq!(q["chosen"], json!("sh010"));
    // Made again, the file left behind is taken, not refused.
    assert_eq!(s.run("usdShot", json!({"args": [shape], "add": "sh030"})).unwrap(), json!("sh030"));
    // Wrong ways: a name the stage has, a name that is not one, a file that is another shot's.
    assert!(s.run("usdShot", json!({"args": [shape], "add": "sh010"})).is_err());
    assert!(s.run("usdShot", json!({"args": [shape], "add": "two words"})).is_err());
    assert!(s.run("usdShot", json!({"args": [shape], "add": "sh040", "file": d.join("sh010.usda").to_string_lossy()})).is_err());
    let made = s.run("usdShot", json!({"args": [shape], "add": "sh050", "start": 1200.0, "end": 1250.0, "file": d.join("shots/late.usda").to_string_lossy()}));
    assert_eq!(made.unwrap(), json!("sh050"));
    let q = query(&mut s, &shape);
    let late = q["shots"].as_array().unwrap().iter().find(|x| x["name"] == json!("sh050")).unwrap().clone();
    assert_eq!((late["start"].clone(), late["end"].clone()), (json!(1200.0), json!(1250.0)));
}

#[test]
fn the_wrong_ways_are_errors_and_change_nothing() {
    let d = dir("wrong");
    let (mut s, shape) = session(&write_stage(&d));
    assert!(s.run("usdShot", json!({"args": [shape], "choose": "sh999"})).unwrap_err().to_string().contains("sh010, sh020"));
    assert_eq!(query(&mut s, &shape)["mixed"], json!(true));
    assert!(s.run("usdShot", json!({"args": ["noSuchProxy"], "choose": "sh010"})).is_err());

    // A stage with no shots and no sequence: nothing to choose or add to, and the query is empty.
    let plain = d.join("plain.usda");
    std::fs::write(&plain, "#usda 1.0\ndef Xform \"World\"\n{\n}\n").unwrap();
    let p = s.run("mayaUsd_createStageFromFile", json!({"args": [plain.to_string_lossy()]})).unwrap().as_str().unwrap().to_string();
    let q = query(&mut s, &p);
    assert_eq!((q["sequence"].clone(), q["shots"].clone()), (Value::Null, json!([])));
    assert!(s.run("usdShot", json!({"args": [p], "next": true})).is_err());
    assert!(s.run("usdShot", json!({"args": [p], "choose": "sh010"})).is_err());
    assert!(s.run("usdShot", json!({"args": [p], "add": ""})).unwrap_err().to_string().contains("sequence"));
    // Two stages and no name: which is meant is asked for.
    s.run("select", json!({"args": [], "clear": true})).unwrap();
    assert!(s.run("usdShot", json!({"choose": "sh010"})).is_err());
}

#[test]
fn a_shot_whose_file_has_gone_shows_as_missing_and_cannot_be_chosen() {
    let d = dir("missing");
    let root = write_stage(&d);
    std::fs::remove_file(d.join("sh020.usda")).unwrap();
    let (mut s, shape) = session(&root);
    let q = query(&mut s, &shape);
    let names: Vec<&str> = q["shots"].as_array().unwrap().iter().map(|x| x["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["sh010", "sh020"], "{q}");
    assert_eq!(q["shots"][1]["missing"], json!(true));
    assert_eq!(q["chosen"], json!("sh010"), "the one shot that composes");
    assert!(s.run("usdShot", json!({"args": [shape], "choose": "sh020"})).unwrap_err().to_string().contains("can't be read"));
    // Next skips it.
    s.run("usdShot", json!({"args": [shape], "choose": ""})).unwrap();
    assert_eq!(s.run("usdShot", json!({"args": [shape], "next": true})).unwrap(), json!("sh010"));
    assert_eq!(s.run("usdShot", json!({"args": [shape], "next": true})).unwrap(), json!("sh010"));
    assert!(is_red(render(&mut s)));
}

#[test]
fn the_shot_chosen_is_kept_with_the_scene() {
    let d = dir("scene");
    let (mut s, shape) = session(&write_stage(&d));
    s.run("usdShot", json!({"args": [shape], "choose": "sh020"})).unwrap();
    let ma = d.join("scene.ma").to_string_lossy().into_owned();
    s.run("file", json!({"rename": ma})).unwrap();
    s.run("file", json!({"save": true, "type": "mayaAscii"})).unwrap();
    s.run("file", json!({"args": [ma], "open": true, "force": true})).unwrap();
    let p = aztek_usd::stages::all_proxies(&s.graph)[0];
    let shape = s.graph.path(p);
    let q = query(&mut s, &shape);
    assert_eq!(q["chosen"], json!("sh020"), "{q}");
    assert_eq!(q["shots"][1]["editTarget"], json!(true));
    assert!(is_blue(render(&mut s)));
}

#[test]
fn sixty_shots_read_and_choose_quickly() {
    let d = dir("sixty");
    std::fs::write(d.join("sq010.usda"), SEQUENCE).unwrap();
    let mut subs = Vec::new();
    for i in 1..=60 {
        let n = format!("sh{:03}", i * 10);
        std::fs::write(d.join(format!("{n}.usda")), shot(&n, "(0, 1, 0)", 1000 + i, 1000 + i)).unwrap();
        subs.push(format!("@./{n}.usda@"));
    }
    subs.push("@./sq010.usda@".into());
    let root = d.join("lighting.usda");
    std::fs::write(&root, format!("#usda 1.0\n(\n    subLayers = [{}]\n)\n", subs.join(", "))).unwrap();
    let (mut s, shape) = session(&root);
    let t = std::time::Instant::now();
    s.run("usdShot", json!({"args": [shape], "choose": "sh600"})).unwrap();
    s.run("usdShot", json!({"args": [shape], "choose": "sh010"})).unwrap();
    let q = query(&mut s, &shape);
    assert_eq!(q["shots"].as_array().unwrap().len(), 60);
    assert_eq!(q["chosen"], json!("sh010"));
    assert!(t.elapsed().as_secs() < 30, "{:?}", t.elapsed());
}

/// A stage kept relative to the scene (as the examples keep theirs): the scene and its stage copied elsewhere together
/// open there, with the shot chosen, and a scene opened from where the stage is not found is no failure.
#[test]
fn a_scene_and_its_stage_moved_together_keep_the_shot() {
    let d = dir("moved");
    let stage_dir = d.join("usd");
    std::fs::create_dir_all(&stage_dir).unwrap();
    write_stage(&stage_dir);
    std::fs::create_dir_all(d.join("lighting")).unwrap();
    let ma = d.join("lighting/terrace.ma").to_string_lossy().into_owned();
    let mut s = Session::new();
    aztek_scene::cameras::make_defaults(&mut s.graph);
    aztek_usd::install(&mut s);
    s.run("file", json!({"rename": ma})).unwrap();
    let shape = s.run("mayaUsd_createStageFromFile", json!({"args": ["../usd/lighting.usda"]})).unwrap().as_str().unwrap().to_string();
    s.run("usdShot", json!({"args": [shape], "choose": "sh020"})).unwrap();
    s.run("file", json!({"save": true, "type": "mayaAscii"})).unwrap();
    let text = std::fs::read_to_string(&ma).unwrap();
    assert!(text.contains("\"../usd/lighting.usda\""), "the path as given");
    let here = d.to_string_lossy().into_owned();
    // Only what the node reports of the stage it has open, which is read again on opening.
    let lines: Vec<&str> = text.lines().filter(|l| l.contains(&here) && !l.contains(".rootLayerName")).collect();
    assert!(lines.is_empty(), "no path of this machine kept in the scene: {lines:?}");

    let moved = dir("moved_to");
    for sub in ["usd", "lighting"] {
        std::fs::create_dir_all(moved.join(sub)).unwrap();
        for f in std::fs::read_dir(d.join(sub)).unwrap().flatten() {
            std::fs::copy(f.path(), moved.join(sub).join(f.file_name())).unwrap();
        }
    }
    std::fs::remove_dir_all(&d).unwrap();
    let moved_ma = moved.join("lighting/terrace.ma").to_string_lossy().into_owned();
    s.run("file", json!({"args": [moved_ma], "open": true, "force": true})).unwrap();
    let p = aztek_usd::stages::all_proxies(&s.graph)[0];
    let shape = s.graph.path(p);
    let q = query(&mut s, &shape);
    assert_eq!(q["chosen"], json!("sh020"), "{q}");
    assert!(q["shots"][1]["file"].as_str().unwrap().contains("moved_to"), "{q}");
    assert!(is_blue(render(&mut s)));

    // The stage's folder gone: the scene still opens, with no shots.
    std::fs::remove_dir_all(moved.join("usd")).unwrap();
    s.run("file", json!({"args": [moved_ma], "open": true, "force": true})).unwrap();
    let p = aztek_usd::stages::all_proxies(&s.graph)[0];
    let shape = s.graph.path(p);
    assert!(s.run("usdShot", json!({"args": [shape], "query": true})).is_err() || query(&mut s, &shape)["shots"] == json!([]));
}
