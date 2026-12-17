//! A stage's UsdLux lights light Harold's render: by their kind and values, by their light links, and turned off by
//! their visibility.

use std::path::PathBuf;
use std::sync::Arc;

use aztek_scene::harold::external::Links;
use aztek_scene::harold::{self, Request, Translator};
use aztek_scene::session::Session;
use glam::Vec3;
use serde_json::json;

fn dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("aztek_stage_lights_{tag}_{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Two grey cubes either side of the origin, seen by the front camera, and the lights given.
fn stage(lights: &str) -> String {
    format!(
        r#"#usda 1.0
def Xform "World"
{{
    def Cube "left" (
        prepend apiSchemas = ["MaterialBindingAPI"]
    )
    {{
        double size = 2
        double3 xformOp:translate = (-3, 0, 0)
        uniform token[] xformOpOrder = ["xformOp:translate"]
        rel material:binding = </World/Looks/grey>
    }}
    def Cube "right" (
        prepend apiSchemas = ["MaterialBindingAPI"]
    )
    {{
        double size = 2
        double3 xformOp:translate = (3, 0, 0)
        uniform token[] xformOpOrder = ["xformOp:translate"]
        rel material:binding = </World/Looks/grey>
    }}
    def Scope "Looks"
    {{
        def Material "grey"
        {{
            token outputs:surface.connect = </World/Looks/grey/s.outputs:surface>
            def Shader "s"
            {{
                uniform token info:id = "UsdPreviewSurface"
                color3f inputs:diffuseColor = (0.8, 0.8, 0.8)
                float inputs:roughness = 1
                token outputs:surface
            }}
        }}
    }}
    def Scope "Lights"
    {{
{lights}
    }}
}}
"#
    )
}

/// A wide soft light in front of the cubes, facing them.
const FRONT_LIGHT: &str = r#"        def RectLight "key"
        {
            float inputs:width = 20
            float inputs:height = 20
            float inputs:intensity = 1
            double3 xformOp:translate = (0, 0, 10)
            uniform token[] xformOpOrder = ["xformOp:translate"]
        }"#;

fn session_with(tag: &str, text: &str) -> (Session, PathBuf) {
    let mut s = Session::new();
    aztek_scene::cameras::make_defaults(&mut s.graph);
    aztek_usd::install(&mut s);
    let f = dir(tag).join("lights.usda");
    std::fs::write(&f, text).unwrap();
    s.run("mayaUsd_createStageFromFile", json!({"args": [f.to_string_lossy()]})).unwrap();
    for (plug, v) in [("defaultResolution.width", 60), ("defaultResolution.height", 30), ("defaultHaroldRenderOptions.AASamples", 3)] {
        s.run("setAttr", json!({"args": [plug, v]})).unwrap();
    }
    (s, f)
}

/// The mean colour over the middle of each cube's front face, left and right, and the scene's warnings.
fn render(s: &mut Session) -> (Vec3, Vec3, Vec<String>, usize) {
    let mut tr = Translator::default();
    let (scene, _) = harold::translate(s, &mut tr, &Request { camera: Some("front".into()), ..Default::default() }).unwrap();
    let warnings = scene.warnings.clone();
    let lights = scene.lights.len();
    let (film, _) = aztek_render::render::render(Arc::new(scene), 1);
    let px = film.pixels(0);
    let (w, h) = (film.width as usize, film.height as usize);
    // The front camera is 30 units across: a cube 3 to the side stands at a tenth of the width from the middle.
    let at = |cx: usize| {
        let mut sum = Vec3::ZERO;
        for y in h / 2 - 1..=h / 2 {
            for x in cx - 1..=cx {
                let p = px[y * w + x];
                sum += Vec3::new(p.x, p.y, p.z);
            }
        }
        sum / 4.0
    };
    (at(w / 2 - w / 10), at(w / 2 + w / 10), warnings, lights)
}

#[test]
fn a_stage_light_lights_the_render_and_the_default_light_stays_off() {
    let (mut s, _) = session_with("lit", &stage(FRONT_LIGHT));
    let (l, r, warnings, n) = render(&mut s);
    assert_eq!(n, 1, "one light, the stage's: {warnings:?}");
    assert!(!warnings.iter().any(|w| w.contains("no lights")), "{warnings:?}");
    assert!(l.x > 0.05 && r.x > 0.05, "{l:?} {r:?}");
    assert!((l.x - r.x).abs() < 0.25 * l.x.max(r.x), "lit alike: {l:?} {r:?}");
}

#[test]
fn a_stage_lights_links_leave_out_what_it_excludes() {
    let linked = r#"        def RectLight "key" (
            prepend apiSchemas = ["CollectionAPI:lightLink"]
        )
        {
            float inputs:width = 20
            float inputs:height = 20
            float inputs:intensity = 1
            rel collection:lightLink:excludes = </World/right>
            double3 xformOp:translate = (0, 0, 10)
            uniform token[] xformOpOrder = ["xformOp:translate"]
        }"#;
    let (mut s, _) = session_with("linked", &stage(linked));
    let (l, r, warnings, _) = render(&mut s);
    assert!(l.x > 0.05, "{l:?} {warnings:?}");
    assert!(r.x < 0.01 * l.x.max(0.05), "the right cube is not lit: {r:?}");
}

#[test]
fn a_stage_light_with_only_includes_lights_only_those() {
    let linked = r#"        def RectLight "key" (
            prepend apiSchemas = ["CollectionAPI:lightLink"]
        )
        {
            float inputs:width = 20
            float inputs:height = 20
            float inputs:intensity = 1
            uniform bool collection:lightLink:includeRoot = 0
            rel collection:lightLink:includes = </World/right>
            double3 xformOp:translate = (0, 0, 10)
            uniform token[] xformOpOrder = ["xformOp:translate"]
        }"#;
    let (mut s, _) = session_with("includes", &stage(linked));
    let (l, r, _, _) = render(&mut s);
    assert!(r.x > 0.05, "{r:?}");
    assert!(l.x < 0.01 * r.x.max(0.05), "the left cube is not lit: {l:?}");
}

#[test]
fn an_invisible_stage_light_lights_nothing_and_turns_on_again() {
    let off = FRONT_LIGHT.replace("float inputs:intensity = 1", "float inputs:intensity = 1\n            token visibility = \"invisible\"");
    let (mut s, _) = session_with("off", &stage(&off));
    let (_, _, warnings, n) = render(&mut s);
    // Without it there are no lights, so the default light comes on and says so.
    assert!(warnings.iter().any(|w| w.contains("no lights")), "{warnings:?}");
    assert_eq!(n, 5, "the default lights");
    let shape = aztek_usd::stages::all_proxies(&s.graph)[0];
    let name = s.graph.path(shape);
    s.run("setAttr", json!({"args": [format!("{name},/World/Lights/key.visibility"), 1]})).unwrap();
    let (l, _, warnings, n) = render(&mut s);
    assert_eq!(n, 1, "{warnings:?}");
    assert!(l.x > 0.05, "{l:?}");
    // Undo turns it off again.
    s.run("undo", json!({})).unwrap();
    let (_, _, _, n) = render(&mut s);
    assert_eq!(n, 5);
}

#[test]
fn intensity_exposure_and_colour_temperature_are_honoured() {
    let (mut s, _) = session_with("base", &stage(FRONT_LIGHT));
    let (base, _, _, _) = render(&mut s);
    let brighter = FRONT_LIGHT.replace("float inputs:intensity = 1", "float inputs:intensity = 1\n            float inputs:exposure = 1");
    let (mut s, _) = session_with("exposure", &stage(&brighter));
    let (two, _, _, _) = render(&mut s);
    let ratio = two.x / base.x;
    assert!((ratio - 2.0).abs() < 0.3, "one stop up doubles it: {ratio} ({base:?} {two:?})");
    let warm = FRONT_LIGHT.replace("float inputs:intensity = 1", "float inputs:intensity = 1\n            bool inputs:enableColorTemperature = 1\n            float inputs:colorTemperature = 2500");
    let (mut s, _) = session_with("warm", &stage(&warm));
    let (w, _, _, _) = render(&mut s);
    assert!(w.x > w.y && w.y > w.z, "warm: {w:?}");
}

#[test]
fn every_kind_of_stage_light_lights_and_a_missing_dome_image_is_a_warning() {
    let kinds = [
        r#"def SphereLight "k" { float inputs:radius = 0.5 float inputs:intensity = 40 double3 xformOp:translate = (0, 0, 6) uniform token[] xformOpOrder = ["xformOp:translate"] }"#,
        r#"def SphereLight "k" ( prepend apiSchemas = ["ShapingAPI"] ) { float inputs:radius = 0.2 float inputs:intensity = 200 float inputs:shaping:cone:angle = 40 double3 xformOp:translate = (0, 0, 8) uniform token[] xformOpOrder = ["xformOp:translate"] }"#,
        r#"def DistantLight "k" { float inputs:intensity = 2 }"#,
        r#"def DiskLight "k" { float inputs:radius = 6 float inputs:intensity = 1 double3 xformOp:translate = (0, 0, 8) uniform token[] xformOpOrder = ["xformOp:translate"] }"#,
        r#"def CylinderLight "k" { float inputs:radius = 1 float inputs:length = 20 float inputs:intensity = 2 double3 xformOp:translate = (0, 0, 6) uniform token[] xformOpOrder = ["xformOp:translate"] }"#,
        r#"def DomeLight "k" { float inputs:intensity = 1 }"#,
        r#"def DomeLight "k" { float inputs:intensity = 1 asset inputs:texture:file = @./no_such_sky.hdr@ }"#,
    ];
    for (i, k) in kinds.iter().enumerate() {
        let (mut s, _) = session_with(&format!("kind{i}"), &stage(k));
        let (l, r, warnings, n) = render(&mut s);
        assert_eq!(n, 1, "{k}: {warnings:?}");
        assert!(l.x > 0.01 && r.x > 0.01 && l.is_finite() && r.is_finite(), "{k}: {l:?} {r:?}");
        if k.contains("no_such_sky") {
            assert!(warnings.iter().any(|w| w.contains("no_such_sky.hdr")), "{warnings:?}");
        }
    }
}

#[test]
fn a_stage_lights_change_and_a_missing_stage_file_gives_no_lights() {
    let (mut s, _) = session_with("edit", &stage(FRONT_LIGHT));
    let (base, _, _, _) = render(&mut s);
    let shape = aztek_usd::stages::all_proxies(&s.graph)[0];
    let name = s.graph.path(shape);
    s.run("setAttr", json!({"args": [format!("{name},/World/Lights/key.inputs:intensity"), 4.0]})).unwrap();
    let (more, _, _, _) = render(&mut s);
    assert!(more.x > base.x * 3.0, "{base:?} {more:?}");
    // The proxy pointed at a file that is not there: no surfaces, no lights, no failure.
    s.run("setAttr", json!({"args": [format!("{name}.filePath"), "/no/such/stage.usda"], "type": "string"})).unwrap();
    let (_, _, warnings, n) = render(&mut s);
    assert_eq!(n, 5, "the default lights: {warnings:?}");
    assert!(aztek_usd::lights::of_proxy(&mut s.graph, shape).is_empty());
}

#[test]
fn links_follow_the_nearest_include_or_exclude() {
    let l = Links { include_root: true, includes: vec![], excludes: vec!["/World/set".into()] };
    assert!(l.lights("/World/hero"));
    assert!(!l.lights("/World/set"));
    assert!(!l.lights("/World/set/wall"));
    assert!(l.lights("/World/settle"), "a name that only starts the same is not under it");
    let l = Links { include_root: true, includes: vec!["/World/set/lamp".into()], excludes: vec!["/World/set".into()] };
    assert!(l.lights("/World/set/lamp/bulb"));
    assert!(!l.lights("/World/set/wall"));
    let l = Links { include_root: false, includes: vec![], excludes: vec![] };
    assert!(!l.lights("/World/hero"));
    let l = Links { include_root: false, includes: vec!["/".into()], excludes: vec!["/World/a".into(), "/World/a".into()] };
    assert!(l.lights("/World/b") && !l.lights("/World/a"));
    let l = Links { include_root: true, includes: vec!["/World/a".into()], excludes: vec!["/World/a".into()] };
    assert!(!l.lights("/World/a"), "excluded and included at once is excluded");
    assert!(Links::default().all());
}

#[test]
fn many_stage_lights_render_and_say_where_links_stop() {
    let mut text = String::new();
    for i in 0..70 {
        text.push_str(&format!(
            "        def SphereLight \"l{i}\" ( prepend apiSchemas = [\"CollectionAPI:lightLink\"] ) {{ float inputs:radius = 0.1 float inputs:intensity = 10 rel collection:lightLink:excludes = </World/right> double3 xformOp:translate = (0, {}, 6) uniform token[] xformOpOrder = [\"xformOp:translate\"] }}\n",
            i as f64 * 0.01
        ));
    }
    let (mut s, _) = session_with("many", &stage(&text));
    let (l, _, warnings, n) = render(&mut s);
    assert_eq!(n, 70);
    assert!(l.x > 0.01, "{l:?}");
    assert!(warnings.iter().any(|w| w.contains("first 64")), "{warnings:?}");
}

#[test]
fn a_stage_lights_glyph_is_not_rendered() {
    let (mut s, _) = session_with("glyph", &stage(FRONT_LIGHT));
    let mut tr = Translator::default();
    let (scene, _) = harold::translate(&mut s, &mut tr, &Request { camera: Some("front".into()), ..Default::default() }).unwrap();
    let names: Vec<&str> = scene.geo.instances.iter().map(|i| i.name.as_str()).collect();
    assert_eq!(names.len(), 2, "the two cubes and no glyph for the light: {names:?}");
}

/// A light link kept an object from a light sampled directly but not from the same light met by a bounce: an area
/// light or the dome lit a surface it was linked away from through the rays its BSDF sent out.
#[test]
fn a_scene_area_light_linked_away_lights_nothing_by_any_path() {
    let mut s = Session::new();
    aztek_scene::cameras::make_defaults(&mut s.graph);
    aztek_usd::install(&mut s);
    for (name, x) in [("left", -3.0), ("right", 3.0)] {
        s.run("polyCube", json!({"name": name, "width": 2, "height": 2, "depth": 2})).unwrap();
        s.run("setAttr", json!({"args": [format!("{name}.translateX"), x]})).unwrap();
    }
    let light = s.run("shadingNode", json!({"args": ["areaLight"], "asLight": true})).unwrap();
    let light = light.as_str().unwrap().to_string();
    for (attr, v) in [("translateZ", 10.0), ("scaleX", 10.0), ("scaleY", 10.0)] {
        s.run("setAttr", json!({"args": [format!("{light}.{attr}"), v]})).unwrap();
    }
    let shape = s.run("listRelatives", json!({"args": [light.clone()], "shapes": true})).unwrap();
    let shape = shape[0].as_str().unwrap().to_string();
    s.run("setAttr", json!({"args": [format!("{shape}.intensity"), 400.0]})).unwrap();
    for (plug, v) in [("defaultResolution.width", 60), ("defaultResolution.height", 30), ("defaultHaroldRenderOptions.AASamples", 3), ("defaultHaroldRenderOptions.physicalLights", 1)] {
        s.run("setAttr", json!({"args": [plug, v]})).unwrap();
    }
    s.run("lightlink", json!({"b": true, "light": [light], "object": ["right"]})).unwrap();
    let (l, r, warnings, _) = render(&mut s);
    assert!(l.x > 0.02, "{l:?} {warnings:?}");
    assert!(r.x < 0.01 * l.x, "the right cube is not lit: {r:?}");
}

#[test]
fn links_made_and_broken_keep_to_the_fewest_entries() {
    let mut l = Links::default();
    l.unlight("/World/right");
    assert_eq!(l, Links { include_root: true, includes: vec![], excludes: vec!["/World/right".into()] });
    l.unlight("/World/right");
    assert_eq!(l.excludes.len(), 1, "twice is once");
    l.light("/World/right");
    assert_eq!(l, Links::default(), "lit again, the exclude goes");
    // Only one thing lit: the root off, one include.
    l.unlight("/");
    assert!(!l.lights("/World/left") && !l.lights("/World/right"));
    l.light("/World/right/bolt");
    assert_eq!(l.includes, vec!["/World/right/bolt".to_string()]);
    l.light("/World/right");
    assert_eq!(l.includes, vec!["/World/right".to_string()], "the include under it goes");
    assert!(l.lights("/World/right/bolt") && !l.lights("/World/left"));
    // One part of what is lit left out, then put back.
    l.unlight("/World/right/bolt");
    assert!(!l.lights("/World/right/bolt") && l.lights("/World/right/nut"));
    l.light("/World/right/bolt");
    assert_eq!(l, Links { include_root: false, includes: vec!["/World/right".into()], excludes: vec![] });
    // Breaking the include leaves nothing, with no stray exclude.
    l.unlight("/World/right");
    assert_eq!(l, Links { include_root: false, includes: vec![], excludes: vec![] });
    // An exclude under an exclude is one too many; a name that only starts the same is not under it.
    let mut l = Links::default();
    l.unlight("/World/set/wall");
    l.unlight("/World/set");
    assert_eq!(l.excludes, vec!["/World/set".to_string()]);
    l.unlight("/World/settle");
    assert_eq!(l.excludes.len(), 2);
    l.light("/");
    assert_eq!(l, Links::default());
    // A file that has the same path both ways round: lighting it clears the tie.
    let mut l = Links { include_root: true, includes: vec!["/World/a".into()], excludes: vec!["/World/a".into()] };
    assert!(!l.lights("/World/a"));
    l.light("/World/a");
    assert!(l.lights("/World/a") && l.excludes.is_empty());
}

fn light_name(s: &Session) -> String {
    let shape = aztek_usd::stages::all_proxies(&s.graph)[0];
    format!("{},/World/Lights/key", s.graph.path(shape))
}

#[test]
fn usd_prim_makes_and_breaks_a_stage_lights_links_with_undo_and_harold_follows() {
    let (mut s, f) = session_with("edit_links", &stage(FRONT_LIGHT));
    let key = light_name(&s);
    let (l0, r0, _, _) = render(&mut s);
    assert!(l0.x > 0.05 && r0.x > 0.05);
    s.run("usdPrim", json!({"args": [key.clone()], "breakLightLink": "/World/right"})).unwrap();
    let q = s.run("usdPrim", json!({"args": [key.clone()], "query": true, "lightLinks": true})).unwrap();
    assert_eq!(q["excludes"], json!(["/World/right"]), "{q}");
    assert_eq!(q["text"], json!("all but right"));
    let (l, r, _, _) = render(&mut s);
    assert!(l.x > 0.05 && r.x < 0.01 * l.x, "{l:?} {r:?}");
    // The proxy's name works for the prim as well as a bare path; lighting the left only.
    let shape = aztek_usd::stages::all_proxies(&s.graph)[0];
    let left = format!("{},/World/left", s.graph.path(shape));
    s.run("usdPrim", json!({"args": [key.clone()], "breakLightLink": "/"})).unwrap();
    s.run("usdPrim", json!({"args": [key.clone()], "lightLink": left})).unwrap();
    let q = s.run("usdPrim", json!({"args": [key.clone()], "query": true, "lightLinks": true})).unwrap();
    assert_eq!(q["text"], json!("only left"), "{q}");
    // Undo, step by step, back to all.
    s.run("undo", json!({})).unwrap();
    let q = s.run("usdPrim", json!({"args": [key.clone()], "query": true, "lightLinks": true})).unwrap();
    assert_eq!(q["text"], json!("none"), "{q}");
    s.run("undo", json!({})).unwrap();
    s.run("undo", json!({})).unwrap();
    let q = s.run("usdPrim", json!({"args": [key.clone()], "query": true, "lightLinks": true})).unwrap();
    assert_eq!(q["text"], json!("all"), "{q}");
    let (l, r, _, _) = render(&mut s);
    assert!(r.x > 0.05 && l.x > 0.05, "{l:?} {r:?}");
    s.run("redo", json!({})).unwrap();
    let q = s.run("usdPrim", json!({"args": [key.clone()], "query": true, "lightLinks": true})).unwrap();
    assert_eq!(q["text"], json!("all but right"), "{q}");
    // The file on disk is not touched until the stage is saved.
    assert!(!std::fs::read_to_string(&f).unwrap().contains("lightLink"));
}

#[test]
fn light_links_from_the_selection_and_the_wrong_ways() {
    let (mut s, _) = session_with("sel_links", &stage(FRONT_LIGHT));
    let key = light_name(&s);
    let shape = aztek_usd::stages::all_proxies(&s.graph)[0];
    let proxy = s.graph.path(shape);
    let right = format!("{proxy},/World/right");
    s.run("select", json!({"args": [key.clone(), right.clone()], "replace": true})).unwrap();
    let n = s.run("usdPrim", json!({"breakSelection": true})).unwrap();
    assert_eq!(n, json!(1));
    let (l, r, _, _) = render(&mut s);
    assert!(l.x > 0.05 && r.x < 0.01 * l.x, "{l:?} {r:?}");
    // Twice changes nothing and leaves nothing to undo.
    assert_eq!(s.run("usdPrim", json!({"breakSelection": true})).unwrap(), json!(0));
    s.run("usdPrim", json!({"linkSelection": true})).unwrap();
    let q = s.run("usdPrim", json!({"args": [key.clone()], "query": true, "lightLinks": true})).unwrap();
    assert_eq!(q["text"], json!("all"), "{q}");
    // Wrong ways: no light selected, only a light, a prim that is not there, a name that is not a light, another
    // stage's prim, a bare name.
    s.run("select", json!({"args": [right.clone()], "replace": true})).unwrap();
    assert!(s.run("usdPrim", json!({"linkSelection": true})).is_err());
    s.run("select", json!({"args": [key.clone()], "replace": true})).unwrap();
    assert!(s.run("usdPrim", json!({"breakSelection": true})).is_err());
    assert!(s.run("usdPrim", json!({"args": [key.clone()], "lightLink": "/World/nothing"})).is_err());
    assert!(s.run("usdPrim", json!({"args": [right.clone()], "lightLink": "/World/left"})).is_err());
    assert!(s.run("usdPrim", json!({"args": [key.clone()], "lightLink": "left"})).is_err());
    let other = dir("sel_links_other").join("other.usda");
    std::fs::write(&other, stage("")).unwrap();
    s.run("mayaUsd_createStageFromFile", json!({"args": [other.to_string_lossy()]})).unwrap();
    let shape2 = *aztek_usd::stages::all_proxies(&s.graph).iter().find(|&&x| x != shape).unwrap();
    let elsewhere = format!("{},/World/left", s.graph.path(shape2));
    let e = s.run("usdPrim", json!({"args": [key.clone()], "lightLink": elsewhere})).unwrap_err();
    assert!(e.to_string().contains("not on the stage"), "{e}");
    let q = s.run("usdPrim", json!({"args": [key.clone()], "query": true, "lightLinks": true})).unwrap();
    assert_eq!(q["text"], json!("all"), "nothing changed by the failures: {q}");
    // The stage's file gone: a failure, not a crash.
    s.run("setAttr", json!({"args": [format!("{proxy}.filePath"), "/no/such/stage.usda"], "type": "string"})).unwrap();
    assert!(s.run("usdPrim", json!({"args": [key.clone()], "lightLink": "/World/left"})).is_err());
}

#[test]
fn a_hundred_prims_linked_from_the_selection_at_once() {
    let mut cubes = String::new();
    for i in 0..100 {
        cubes.push_str(&format!("        def Cube \"c{i}\" {{ double size = 0.1 }}\n"));
    }
    let text = stage(FRONT_LIGHT).replace("    def Scope \"Lights\"", &format!("    def Xform \"Many\"\n    {{\n{cubes}    }}\n    def Scope \"Lights\""));
    let (mut s, _) = session_with("many_links", &text);
    let key = light_name(&s);
    let shape = aztek_usd::stages::all_proxies(&s.graph)[0];
    let proxy = s.graph.path(shape);
    let mut names = vec![key.clone()];
    names.extend((0..100).map(|i| format!("{proxy},/World/Many/c{i}")));
    s.run("select", json!({"args": names, "replace": true})).unwrap();
    s.run("usdPrim", json!({"breakSelection": true})).unwrap();
    let q = s.run("usdPrim", json!({"args": [key.clone()], "query": true, "lightLinks": true})).unwrap();
    assert_eq!(q["excludes"].as_array().unwrap().len(), 100);
    // Breaking the parent folds the hundred into one.
    s.run("usdPrim", json!({"args": [key.clone()], "breakLightLink": "/World/Many"})).unwrap();
    let q = s.run("usdPrim", json!({"args": [key.clone()], "query": true, "lightLinks": true})).unwrap();
    assert_eq!(q["excludes"], json!(["/World/Many"]), "{q}");
}

/// A lighting rig in a variant set: `left` lights only the left cube, `right` only the right one, `dark` has no lights.
const RIG_VARIANTS: &str = r#"        def Xform "Rig" (
            variants = {
                string rig = "left"
            }
            prepend variantSets = "rig"
        )
        {
            variantSet "rig" = {
                "left" {
                    def RectLight "key" (
                        prepend apiSchemas = ["CollectionAPI:lightLink"]
                    )
                    {
                        float inputs:width = 20
                        float inputs:height = 20
                        float inputs:intensity = 1
                        uniform bool collection:lightLink:includeRoot = 0
                        rel collection:lightLink:includes = </World/left>
                        double3 xformOp:translate = (0, 0, 10)
                        uniform token[] xformOpOrder = ["xformOp:translate"]
                    }
                }
                "right" {
                    def RectLight "key" (
                        prepend apiSchemas = ["CollectionAPI:lightLink"]
                    )
                    {
                        float inputs:width = 20
                        float inputs:height = 20
                        float inputs:intensity = 1
                        uniform bool collection:lightLink:includeRoot = 0
                        rel collection:lightLink:includes = </World/right>
                        double3 xformOp:translate = (0, 0, 10)
                        uniform token[] xformOpOrder = ["xformOp:translate"]
                    }
                }
                "dark" {
                }
            }
        }"#;

#[test]
fn a_lighting_variant_chosen_is_what_harold_renders_and_undo_takes_it_back() {
    let (mut s, _) = session_with("variants", &stage(RIG_VARIANTS));
    let shape = aztek_usd::stages::all_proxies(&s.graph)[0];
    let rig = format!("{},/World/Lights/Rig", s.graph.path(shape));
    let sets = aztek_usd::variants::of_proxy(&mut s.graph, shape);
    assert_eq!(sets.len(), 1, "{sets:?}");
    assert_eq!((sets[0].path.as_str(), sets[0].set.as_str(), sets[0].selection.as_str()), ("/World/Lights/Rig", "rig", "left"));
    assert_eq!(sets[0].options, ["left", "right", "dark"]);
    assert_eq!(sets[0].next(), Some("right"));
    let (l, r, _, n) = render(&mut s);
    assert_eq!(n, 1);
    assert!(l.x > 0.05 && r.x < 0.01 * l.x, "left lit only: {l:?} {r:?}");

    s.run("usdPrim", json!({"args": [rig.clone()], "setVariant": ["rig", "right"]})).unwrap();
    assert_eq!(aztek_usd::variants::of_proxy(&mut s.graph, shape)[0].selection, "right", "read again after the edit");
    let (l, r, _, n) = render(&mut s);
    assert_eq!(n, 1);
    assert!(r.x > 0.05 && l.x < 0.01 * r.x, "right lit only: {l:?} {r:?}");

    // The same choice again changes nothing and is no error.
    s.run("usdPrim", json!({"args": [rig.clone()], "setVariant": ["rig", "right"]})).unwrap();
    let (_, r2, _, _) = render(&mut s);
    assert!((r2.x - r.x).abs() < 0.02, "{r:?} {r2:?}");

    // A rig with no lights leaves the default light to come on, and says so.
    s.run("usdPrim", json!({"args": [rig.clone()], "setVariant": ["rig", "dark"]})).unwrap();
    let (_, _, warnings, n) = render(&mut s);
    assert!(warnings.iter().any(|w| w.contains("no lights")), "{warnings:?}");
    assert_eq!(n, 5, "the default lights");

    // Undo goes back through each choice.
    s.run("undo", json!({})).unwrap();
    s.run("undo", json!({})).unwrap();
    s.run("undo", json!({})).unwrap();
    assert_eq!(aztek_usd::variants::of_proxy(&mut s.graph, shape)[0].selection, "left");
    let (l, r, _, _) = render(&mut s);
    assert!(l.x > 0.05 && r.x < 0.01 * l.x, "left lit again: {l:?} {r:?}");
}

#[test]
fn a_variant_not_in_the_set_composes_none_and_a_stage_without_a_file_has_no_sets() {
    let (mut s, f) = session_with("variants_wrong", &stage(RIG_VARIANTS));
    let shape = aztek_usd::stages::all_proxies(&s.graph)[0];
    let rig = format!("{},/World/Lights/Rig", s.graph.path(shape));
    s.run("usdPrim", json!({"args": [rig.clone()], "setVariant": ["rig", "nope"]})).unwrap();
    let v = aztek_usd::variants::of_proxy(&mut s.graph, shape);
    assert_eq!(v[0].selection, "nope");
    assert!(!v[0].chosen_is_known());
    assert_eq!(v[0].next(), Some("left"), "the first when the choice is unknown");
    let (_, _, _, n) = render(&mut s);
    assert_eq!(n, 5, "no stage light: the default lights");
    // A set filtered out by the proxy's prim path is not listed.
    s.run("setAttr", json!({"args": [format!("{}.primPath", s.graph.path(shape)), "/World/left"], "type": "string"})).unwrap();
    assert!(aztek_usd::variants::of_proxy(&mut s.graph, shape).is_empty());
    s.run("setAttr", json!({"args": [format!("{}.primPath", s.graph.path(shape)), ""], "type": "string"})).unwrap();
    assert_eq!(aztek_usd::variants::of_proxy(&mut s.graph, shape).len(), 1);
    // The file gone: no sets, no failure.
    drop(f);
    s.run("setAttr", json!({"args": [format!("{}.filePath", s.graph.path(shape)), "/no/such/stage.usda"], "type": "string"})).unwrap();
    assert!(aztek_usd::variants::of_proxy(&mut s.graph, shape).is_empty());
    assert!(aztek_usd::variants::last_read(shape).is_none_or(|v| v.is_empty()));
}
