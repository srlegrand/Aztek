//! A stage's render settings, products and vars (UsdRender's prims): read, listed, and rendered by, the right way and
//! the wrong ways.

use std::path::{Path, PathBuf};

use aztek_scene::session::Session;
use aztek_usd::render_settings::{self, harold_aov, product_path};
use serde_json::{json, Value};

fn dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("aztek_stage_render_settings_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// A red cube on the left and a blue one on the right, a camera in front looking at them, a dome to light them, and
/// what `render` puts under `/Render`. `meta` goes in the layer's metadata.
fn stage(meta: &str, render: &str) -> String {
    format!(
        r#"#usda 1.0
(
{meta}
)
def Xform "World"
{{
    def Cube "red" (
        prepend apiSchemas = ["MaterialBindingAPI"]
    )
    {{
        double size = 2
        double3 xformOp:translate = (-1.5, 0, 0)
        uniform token[] xformOpOrder = ["xformOp:translate"]
        rel material:binding = </World/Looks/red>
    }}
    def Cube "blue" (
        prepend apiSchemas = ["MaterialBindingAPI"]
    )
    {{
        double size = 2
        double3 xformOp:translate = (1.5, 0, 0)
        uniform token[] xformOpOrder = ["xformOp:translate"]
        rel material:binding = </World/Looks/blue>
    }}
    def Scope "Looks"
    {{
        def Material "red"
        {{
            token outputs:surface.connect = </World/Looks/red/s.outputs:surface>
            def Shader "s"
            {{
                uniform token info:id = "UsdPreviewSurface"
                color3f inputs:diffuseColor = (0.8, 0.05, 0.05)
                float inputs:roughness = 1
                token outputs:surface
            }}
        }}
        def Material "blue"
        {{
            token outputs:surface.connect = </World/Looks/blue/s.outputs:surface>
            def Shader "s"
            {{
                uniform token info:id = "UsdPreviewSurface"
                color3f inputs:diffuseColor = (0.05, 0.05, 0.8)
                float inputs:roughness = 1
                token outputs:surface
            }}
        }}
    }}
    def DomeLight "sky"
    {{
        float inputs:intensity = 1
    }}
    def Camera "shot"
    {{
        float focalLength = 35
        float horizontalAperture = 36
        float verticalAperture = 24
        double3 xformOp:translate = (0, 0, 10)
        uniform token[] xformOpOrder = ["xformOp:translate"]
    }}
    def Cube "notACamera"
    {{
        double size = 0.1
        double3 xformOp:translate = (0, 50, 0)
        uniform token[] xformOpOrder = ["xformOp:translate"]
    }}
}}
def Scope "Render"
{{
{render}
}}
"#
    )
}

/// Settings at 64 x 32 through the shot camera, writing `file` with the beauty, the albedo, the depth and one var
/// Harold has nothing for.
fn settings(file: &str) -> String {
    format!(
        r#"    def RenderSettings "settings"
    {{
        uniform int2 resolution = (64, 32)
        rel camera = </World/shot>
        rel products = </Render/beauty>
    }}
    def RenderProduct "beauty"
    {{
        token productName = "{file}"
        rel orderedVars = [</Render/Vars/color>, </Render/Vars/albedo>, </Render/Vars/depth>, </Render/Vars/glints>]
    }}
    def Scope "Vars"
    {{
        def RenderVar "color"
        {{
            uniform string sourceName = "C.*"
            uniform token sourceType = "lpe"
            uniform token dataType = "color4f"
        }}
        def RenderVar "albedo"
        {{
            uniform string sourceName = "albedo"
            uniform token dataType = "color3f"
        }}
        def RenderVar "depth"
        {{
            uniform string sourceName = "depth"
            uniform token dataType = "float"
        }}
        def RenderVar "glints"
        {{
            uniform string sourceName = "C<RS><L.'glint'>"
            uniform token sourceType = "lpe"
        }}
    }}"#
    )
}

fn session_with(d: &Path, text: &str) -> (Session, String) {
    let mut s = Session::new();
    aztek_scene::cameras::make_defaults(&mut s.graph);
    aztek_usd::install(&mut s);
    // A file of its own each time: stages are kept open by their file.
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let f = d.join(format!("shot{}.usda", N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    std::fs::write(&f, text).unwrap();
    s.run("mayaUsd_createStageFromFile", json!({"args": [f.to_string_lossy()]})).unwrap();
    s.run("setAttr", json!({"args": ["defaultHaroldRenderOptions.AASamples", 2]})).unwrap();
    let shape = aztek_usd::stages::all_proxies(&s.graph)[0];
    let name = s.graph.path(shape);
    (s, name)
}

fn run(s: &mut Session, args: Value) -> Result<Value, String> {
    s.run("usdRenderSettings", args).map_err(|e| e.to_string())
}

/// An EXR's channels by name, and its size.
fn read_exr(path: &Path) -> (usize, usize, Vec<(String, Vec<f32>)>) {
    let img = exr::prelude::read_all_flat_layers_from_file(path).unwrap();
    let layer = &img.layer_data[0];
    let size = layer.size;
    let chans = layer
        .channel_data
        .list
        .iter()
        .map(|c| {
            let v: Vec<f32> = match &c.sample_data {
                exr::prelude::FlatSamples::F16(x) => x.iter().map(|h| h.to_f32()).collect(),
                exr::prelude::FlatSamples::F32(x) => x.clone(),
                exr::prelude::FlatSamples::U32(x) => x.iter().map(|u| *u as f32).collect(),
            };
            (c.name.to_string(), v)
        })
        .collect();
    (size.0, size.1, chans)
}

fn channel<'a>(chans: &'a [(String, Vec<f32>)], name: &str) -> &'a [f32] {
    &chans.iter().find(|(n, _)| n == name).unwrap_or_else(|| panic!("no channel {name}: {:?}", chans.iter().map(|c| &c.0).collect::<Vec<_>>())).1
}

/// The mean of a channel over the left and right halves of the middle rows.
fn halves(v: &[f32], w: usize, h: usize) -> (f32, f32) {
    let (mut l, mut r, mut nl, mut nr) = (0.0, 0.0, 0.0, 0.0);
    for y in h / 3..2 * h / 3 {
        for x in 0..w {
            if x < w / 2 {
                l += v[y * w + x];
                nl += 1.0;
            } else {
                r += v[y * w + x];
                nr += 1.0;
            }
        }
    }
    (l / nl, r / nr)
}

#[test]
fn source_names_map_to_harolds_aovs() {
    assert_eq!(harold_aov("color", "raw").as_deref(), Some("RGBA"));
    assert_eq!(harold_aov("C.*", "lpe").as_deref(), Some("RGBA"));
    assert_eq!(harold_aov("C<RD>.*", "lpe").as_deref(), Some("diffuse"));
    assert_eq!(harold_aov("depth", "raw").as_deref(), Some("Z"));
    assert_eq!(harold_aov("normal", "raw").as_deref(), Some("N"));
    assert_eq!(harold_aov("primId", "raw").as_deref(), Some("ID"));
    assert_eq!(harold_aov("specular_indirect", "raw").as_deref(), Some("specular_indirect"));
    assert_eq!(harold_aov("st", "primvar"), None);
    assert_eq!(harold_aov("C<RS><L.'glint'>", "lpe"), None);
    assert_eq!(harold_aov("", "raw"), None);
}

#[test]
fn product_names_take_the_frame_and_the_images_folder() {
    let images = Path::new("/images");
    assert_eq!(product_path("beauty.$F4.exr", 7.0, false, images), Path::new("/images/beauty.0007.exr"));
    assert_eq!(product_path("beauty.####.png", 12.0, true, images), Path::new("/images/beauty.0012.png"));
    assert_eq!(product_path("beauty.$F.exr", 3.0, false, images), Path::new("/images/beauty.3.exr"));
    assert_eq!(product_path("shot/beauty", 1.0, false, images), Path::new("/images/shot/beauty.exr"));
    assert_eq!(product_path("beauty.exr", 5.0, true, images), Path::new("/images/beauty.0005.exr"));
    assert_eq!(product_path("/out/b.exr", 5.0, false, images), Path::new("/out/b.exr"));
}

#[test]
fn settings_are_read_listed_and_queried() {
    let d = dir("query");
    let render = format!("{}\n    def RenderSettings \"other\"\n    {{\n        uniform int2 resolution = (10, 10)\n    }}", settings("beauty.exr"));
    let (mut s, proxy) = session_with(&d, &stage("    renderSettingsPrimPath = \"/Render/settings\"", &render));
    let list = run(&mut s, json!({"args": [proxy], "list": true})).unwrap();
    assert_eq!(list, json!(["/Render/settings", "/Render/other"]), "the default first");
    // The proxy alone gives the default.
    let q = run(&mut s, json!({"args": [proxy]})).unwrap();
    assert_eq!(q["path"], json!("/Render/settings"));
    assert_eq!(q["default"], json!(true));
    assert_eq!(q["resolution"], json!([64, 32]));
    assert_eq!(q["camera"], json!("/World/shot"));
    assert_eq!(q["aspectRatioConformPolicy"], json!("expandAperture"));
    let p = &q["products"][0];
    assert_eq!(p["productName"], json!("beauty.exr"));
    let aovs: Vec<Value> = p["vars"].as_array().unwrap().iter().map(|v| v["aov"].clone()).collect();
    assert_eq!(aovs, vec![json!("RGBA"), json!("albedo"), json!("Z"), Value::Null]);
    let unread = q["notHonoured"].as_array().unwrap();
    assert!(unread.iter().any(|u| u.as_str().unwrap().starts_with("glints")), "{unread:?}");
    // The other by its path: no camera, no products.
    let o = run(&mut s, json!({"args": [format!("{proxy},/Render/other")]})).unwrap();
    assert_eq!(o["resolution"], json!([10, 10]));
    assert_eq!(o["camera"], Value::Null);
    // A prim that is not settings, and a proxy that is not one.
    assert!(run(&mut s, json!({"args": [format!("{proxy},/World/red")]})).unwrap_err().contains("not a RenderSettings prim"));
    assert!(run(&mut s, json!({"args": ["nothing"], "list": true})).unwrap_err().contains("no proxy shape"));
    // The row texts the Lighting context shows.
    let shape = aztek_usd::stages::all_proxies(&s.graph)[0];
    let all = render_settings::of_proxy(&mut s.graph, shape);
    assert_eq!(render_settings::settings_text(&all[0]), "64 x 32  shot  1 product");
    assert_eq!(render_settings::product_text(&all[0], &all[0].products[0]), "beauty.exr  color, albedo, depth, glints (not made)");
    assert_eq!(render_settings::settings_text(&all[1]), "10 x 10  no camera  no products, one beauty");
}

#[test]
fn a_render_by_the_settings_writes_the_product_with_its_vars() {
    let d = dir("render");
    let file = d.join("out").join("beauty.exr");
    let (mut s, proxy) = session_with(&d, &stage("", &settings(&file.to_string_lossy())));
    let before = s.graph.time();
    let files = run(&mut s, json!({"args": [proxy], "render": true})).unwrap();
    assert_eq!(files, json!([file.to_string_lossy()]));
    let (w, h, chans) = read_exr(&file);
    assert_eq!((w, h), (64, 32), "the settings' resolution");
    let names: Vec<&str> = chans.iter().map(|c| c.0.as_str()).collect();
    for n in ["R", "G", "B", "A", "albedo.R", "albedo.G", "albedo.B", "Z"] {
        assert!(names.contains(&n), "{n} in {names:?}");
    }
    assert!(!names.iter().any(|n| n.starts_with("glints")), "{names:?}");
    // Through the shot camera: the red cube on the left, the blue one on the right.
    let (rl, rr) = halves(channel(&chans, "albedo.R"), w, h);
    let (bl, br) = halves(channel(&chans, "albedo.B"), w, h);
    assert!(rl > 2.0 * bl && br > 2.0 * rr, "red left, blue right: R {rl} {rr}, B {bl} {br}");
    let (lum_l, _) = halves(channel(&chans, "R"), w, h);
    assert!(lum_l > 0.05, "lit by the dome: {lum_l}");
    // Depth: the cubes' fronts are 9 units from the camera.
    let z = channel(&chans, "Z");
    let mid = z[(h / 2) * w + w / 2 - w / 8];
    assert!((mid - 9.0).abs() < 0.6, "depth {mid}");
    assert_eq!(s.graph.time(), before);
    // Twice gives the same file again.
    let again = run(&mut s, json!({"args": [proxy], "render": true})).unwrap();
    assert_eq!(again, files);
}

#[test]
fn a_products_own_resolution_camera_and_a_sequence() {
    let d = dir("product");
    let seq = d.join("seq.$F4.exr");
    let render = format!(
        r#"    def RenderSettings "settings"
    {{
        uniform int2 resolution = (40, 20)
        rel camera = </World/shot>
        rel products = [</Render/wide>, </Render/square>]
    }}
    def RenderProduct "wide"
    {{
        token productName = "{}"
        rel orderedVars = </Render/color>
    }}
    def RenderProduct "square"
    {{
        token productName = "{}"
        uniform int2 resolution = (16, 16)
        rel orderedVars = </Render/color>
    }}
    def RenderVar "color"
    {{
        uniform string sourceName = "color"
    }}"#,
        seq.to_string_lossy(),
        d.join("square.exr").to_string_lossy()
    );
    let (mut s, proxy) = session_with(&d, &stage("", &render));
    let files = run(&mut s, json!({"args": [proxy], "render": true, "startFrame": 1, "endFrame": 2})).unwrap();
    let files: Vec<String> = files.as_array().unwrap().iter().map(|f| f.as_str().unwrap().to_string()).collect();
    assert_eq!(files.len(), 4, "{files:?}");
    assert!(d.join("seq.0001.exr").exists() && d.join("seq.0002.exr").exists(), "{files:?}");
    assert!(d.join("square.0001.exr").exists() && d.join("square.0002.exr").exists(), "numbered when several frames: {files:?}");
    assert_eq!(read_exr(&d.join("seq.0001.exr")).0, 40);
    let (w, h, _) = read_exr(&d.join("square.0002.exr"));
    assert_eq!((w, h), (16, 16), "the product's own resolution");
}

#[test]
fn settings_without_products_write_one_beauty_named_after_them() {
    let d = dir("noproducts");
    let render = r#"    def RenderSettings "plain"
    {
        uniform int2 resolution = (12, 8)
        rel camera = </World/shot>
    }"#;
    let (mut s, proxy) = session_with(&d, &stage("", render));
    // A project of its own: the relative name goes in its images folder.
    s.run("workspace", json!({"openWorkspace": d.to_string_lossy()})).unwrap();
    let files = run(&mut s, json!({"args": [proxy], "render": true})).unwrap();
    let f = files[0].as_str().unwrap().to_string();
    assert_eq!(Path::new(&f), d.join("images").join("plain.exr"));
    assert!(Path::new(&f).exists(), "{f}");
    assert_eq!(read_exr(Path::new(&f)).0, 12);
}

#[test]
fn the_wrong_ways_fail_with_a_reason_and_leave_the_scene() {
    let d = dir("wrong");
    // No settings prim at all.
    let (mut s, proxy) = session_with(&d, &stage("", ""));
    assert!(run(&mut s, json!({"args": [proxy], "render": true})).unwrap_err().contains("no RenderSettings prim"));
    assert_eq!(run(&mut s, json!({"args": [proxy], "list": true})).unwrap(), json!([]));

    // Two and no default named.
    let two = "    def RenderSettings \"a\" {}\n    def RenderSettings \"b\" {}";
    let (mut s, proxy) = session_with(&d, &stage("", two));
    let e = run(&mut s, json!({"args": [proxy], "render": true})).unwrap_err();
    assert!(e.contains("2 RenderSettings prims") && e.contains("/Render/a"), "{e}");

    // No camera, a camera that is not one, a camera that is not there.
    for (cam, says) in [("", "no camera"), ("rel camera = </World/notACamera>", "not a Camera prim"), ("rel camera = </World/gone>", "no such prim")] {
        let text = format!("    def RenderSettings \"s\"\n    {{\n        uniform int2 resolution = (8, 8)\n        {cam}\n    }}");
        let (mut s, proxy) = session_with(&d, &stage("", &text));
        let e = run(&mut s, json!({"args": [proxy], "render": true})).unwrap_err();
        assert!(e.contains(says), "{cam}: {e}");
    }

    // Sizes out of range, and too large for the memory free: refused with both numbers, nothing written.
    for res in ["(0, 10)", "(100000, 10)"] {
        let text = format!("    def RenderSettings \"s\"\n    {{\n        uniform int2 resolution = {res}\n        rel camera = </World/shot>\n    }}");
        let (mut s, proxy) = session_with(&d, &stage("", &text));
        let e = run(&mut s, json!({"args": [proxy], "render": true})).unwrap_err();
        assert!(e.contains("is not rendered"), "{res}: {e}");
    }
    let out = d.join("big.exr");
    let text = format!(
        "    def RenderSettings \"s\"\n    {{\n        uniform int2 resolution = (4000, 4000)\n        rel camera = </World/shot>\n        rel products = </Render/p>\n    }}\n    def RenderProduct \"p\"\n    {{\n        token productName = \"{}\"\n    }}",
        out.to_string_lossy()
    );
    let (mut s, proxy) = session_with(&d, &stage("", &text));
    aztek_scene::mesh_budget::pretend_free_memory(Some(64 << 20));
    let e = run(&mut s, json!({"args": [proxy], "render": true})).unwrap_err();
    aztek_scene::mesh_budget::pretend_free_memory(None);
    assert!(e.contains("MB and 64 MB is free"), "{e}");
    assert!(!out.exists());

    // A product whose vars Harold makes none of.
    let text = r#"    def RenderSettings "s"
    {
        uniform int2 resolution = (8, 8)
        rel camera = </World/shot>
        rel products = </Render/p>
    }
    def RenderProduct "p"
    {
        rel orderedVars = </Render/uv>
    }
    def RenderVar "uv"
    {
        uniform string sourceName = "st"
        uniform token sourceType = "primvar"
    }"#;
    let (mut s, proxy) = session_with(&d, &stage("", text));
    assert!(run(&mut s, json!({"args": [proxy], "render": true})).unwrap_err().contains("none of its render vars"));

    // A stage whose file has gone: a failure, not a crash.
    let (mut s, proxy) = session_with(&d, &stage("", &settings("x.exr")));
    let f = d.join("gone.usda");
    s.run("setAttr", json!({"args": [format!("{proxy}.filePath"), f.to_string_lossy()], "type": "string"})).unwrap();
    assert!(run(&mut s, json!({"args": [proxy], "render": true})).is_err());
    assert!(run(&mut s, json!({"args": [proxy], "list": true})).is_err());

    // Nothing named.
    assert!(run(&mut s, json!({})).is_err());
}
