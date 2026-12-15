//! MaterialX documents referenced as layers (`@look.mtlx@</MaterialX/Materials>`), as the reference's usdMtlx reads
//! them: drawn with their textures, imported as standardSurface networks, and documents that are missing, broken,
//! empty or include themselves read without ending the program. The `.mtlx` and `.usda` are written by the tests.

use std::time::{Duration, Instant};

use aztek_scene::session::Session;
use aztek_usd::draw::{Filter, Scene};
use serde_json::{json, Value};

fn session() -> Session {
    let mut s = Session::new();
    aztek_scene::cameras::make_defaults(&mut s.graph);
    aztek_usd::install(&mut s);
    s
}

fn dir(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("aztek_usd_mtlx_{}_{tag}", std::process::id()));
    std::fs::create_dir_all(d.join("tex")).unwrap();
    d
}

fn write(d: &std::path::Path, name: &str, text: &str) -> String {
    let f = d.join(name);
    std::fs::write(&f, text).unwrap();
    f.to_string_lossy().into_owned()
}

/// A tiny PNG (two by two, opaque) so a file node and the viewport have an image to read.
fn png(d: &std::path::Path, name: &str) {
    let bytes: [u8; 75] = [
        0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x02, 0x00, 0x00, 0x00,
        0x02, 0x08, 0x02, 0x00, 0x00, 0x00, 0xfd, 0xd4, 0x9a, 0x73, 0x00, 0x00, 0x00, 0x12, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0x38, 0xd0,
        0xe0, 0x70, 0xa0, 0xc1, 0x81, 0x01, 0x42, 0x01, 0x00, 0x2c, 0x0e, 0x06, 0x01, 0x14, 0x32, 0x00, 0x70, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45,
        0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
    ];
    std::fs::write(d.join("tex").join(name), bytes).unwrap();
}

/// The unit scene's document: a node graph of three images and a normal map feeding a standard_surface, and a plain
/// standard_surface of values only.
const MTLX: &str = include_str!("../../../tests/unit_scenes/usd/materialx_layer/piece_mat.mtlx");

/// A stage of two quads, one bound to each material of `mtlx` (referenced from `Materials`).
fn stage_text(mtlx: &str) -> String {
    format!(
        r#"#usda 1.0
(
    defaultPrim = "Piece"
    upAxis = "Y"
)

def Xform "Piece"
{{
    def Scope "Materials" (
        prepend references = @./{mtlx}@</MaterialX/Materials>
    )
    {{
    }}

    def Mesh "Textured" (
        prepend apiSchemas = ["MaterialBindingAPI"]
    )
    {{
        int[] faceVertexCounts = [4]
        int[] faceVertexIndices = [0, 1, 2, 3]
        point3f[] points = [(0, 0, 0), (1, 0, 0), (1, 1, 0), (0, 1, 0)]
        texCoord2f[] primvars:st = [(0, 0), (1, 0), (1, 1), (0, 1)] (
            interpolation = "vertex"
        )
        rel material:binding = </Piece/Materials/M_Piece>
    }}

    def Mesh "Plain" (
        prepend apiSchemas = ["MaterialBindingAPI"]
    )
    {{
        int[] faceVertexCounts = [4]
        int[] faceVertexIndices = [0, 1, 2, 3]
        point3f[] points = [(2, 0, 0), (3, 0, 0), (3, 1, 0), (2, 1, 0)]
        rel material:binding = </Piece/Materials/M_Plain>
    }}
}}
"#
    )
}

fn scene(tag: &str, mtlx_name: &str, mtlx: Option<&str>) -> (std::path::PathBuf, String) {
    let d = dir(tag);
    for f in ["piece_colour.png", "piece_rough.png", "piece_normal.png"] {
        png(&d, f);
    }
    if let Some(m) = mtlx {
        write(&d, mtlx_name, m);
    }
    let usda = write(&d, "piece.usda", &stage_text(mtlx_name));
    (d, usda)
}

fn get(s: &mut Session, plug: &str) -> Value {
    s.run("getAttr", json!({"args": [plug]})).unwrap()
}

fn num(v: &Value) -> f64 {
    match v {
        Value::Array(a) => num(&a[0]),
        other => other.as_f64().unwrap_or(f64::NAN),
    }
}

fn v3(v: &Value) -> [f64; 3] {
    let a = match v {
        Value::Array(a) if a.len() == 1 && a[0].is_array() => a[0].as_array().unwrap().clone(),
        Value::Array(a) => a.clone(),
        _ => panic!("not three numbers: {v}"),
    };
    [a[0].as_f64().unwrap(), a[1].as_f64().unwrap(), a[2].as_f64().unwrap()]
}

/// The node and plug feeding `plug`, if any.
fn source(s: &mut Session, plug: &str) -> Option<String> {
    let v = s.run("listConnections", json!({"args": [plug], "source": true, "destination": false, "plugs": true})).ok()?;
    v.as_array().and_then(|a| a.first()).and_then(Value::as_str).map(str::to_string)
}

fn node_of(plug: &str) -> String {
    plug.split('.').next().unwrap().to_string()
}

fn draw(s: &mut Session, shape: &str) -> Scene {
    let id = s.graph.find(shape).unwrap().unwrap();
    let e = aztek_usd::stages::entry_of(&mut s.graph, id).unwrap();
    let mut scene = Scene::default();
    let start = Instant::now();
    while !scene.update(&e.stage, e.version.get(), &e.changes.borrow(), &Filter::default(), 1.0, Duration::from_millis(50)) {
        assert!(start.elapsed() < Duration::from_secs(60), "drawing did not finish");
    }
    scene
}

#[test]
fn a_materialx_layer_imports_as_a_standard_surface_network() {
    let (d, usda) = scene("import", "piece_mat.mtlx", Some(MTLX));
    let mut s = session();
    s.run("mayaUSDImport", json!({"file": usda})).unwrap();

    // The textured quad: a standardSurface named after the document's shader, in a group named after its material.
    let sg = s.run("listConnections", json!({"args": ["Piece_SS.outColor"], "type": "shadingEngine"})).unwrap();
    assert_eq!(sg.as_array().and_then(|a| a.first()).and_then(Value::as_str), Some("M_Piece"), "{sg}");
    assert_eq!(s.run("nodeType", json!({"args": ["Piece_SS"]})).unwrap(), json!("standardSurface"));
    assert!((num(&get(&mut s, "Piece_SS.base")) - 1.0).abs() < 1e-6);
    assert!((num(&get(&mut s, "Piece_SS.metalness")) - 0.25).abs() < 1e-6);
    let coat = v3(&get(&mut s, "Piece_SS.coatColor"));
    assert!((coat[0] - 0.2).abs() < 1e-6 && (coat[2] - 0.6).abs() < 1e-6, "{coat:?}");

    // The colour image is read once, in sRGB, and feeds base and subsurface colour.
    let base = source(&mut s, "Piece_SS.baseColor").expect("baseColor is fed");
    assert!(base.ends_with(".outColor"), "{base}");
    let file = node_of(&base);
    assert_eq!(s.run("nodeType", json!({"args": [file.clone()]})).unwrap(), json!("file"));
    let name = get(&mut s, &format!("{file}.fileTextureName"));
    let name = name.as_str().unwrap();
    assert!(name.ends_with("tex/piece_colour.png") && std::path::Path::new(name).is_file(), "{name}");
    assert_eq!(get(&mut s, &format!("{file}.colorSpace")), json!("sRGB"));
    assert_eq!(source(&mut s, "Piece_SS.subsurfaceColor").map(|p| node_of(&p)), Some(file.clone()));

    // A float image into a float input, through its red channel, raw.
    let rough = source(&mut s, "Piece_SS.specularRoughness").expect("roughness is fed");
    assert!(rough.ends_with(".outColorR"), "{rough}");
    assert_eq!(get(&mut s, &format!("{}.colorSpace", node_of(&rough))), json!("Raw"));

    // The normal map through a bump2d in tangent space.
    let normal = source(&mut s, "Piece_SS.normalCamera").expect("normal is fed");
    let bump = node_of(&normal);
    assert_eq!(s.run("nodeType", json!({"args": [bump.clone()]})).unwrap(), json!("bump2d"));
    assert_eq!(num(&get(&mut s, &format!("{bump}.bumpInterp"))), 1.0);
    let nfile = node_of(&source(&mut s, &format!("{bump}.bumpValue")).expect("the bump reads a file"));
    let nname = get(&mut s, &format!("{nfile}.fileTextureName"));
    assert!(nname.as_str().unwrap().ends_with("tex/piece_normal.png"), "{nname}");

    // The plain quad: values only.
    let plain = v3(&get(&mut s, "Plain_SS.baseColor"));
    assert!((plain[0] - 0.9).abs() < 1e-6 && (plain[1] - 0.1).abs() < 1e-6, "{plain:?}");
    assert!((num(&get(&mut s, "Plain_SS.specularRoughness")) - 0.6).abs() < 1e-6);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_materialx_layer_draws_with_its_texture_and_colour() {
    let (d, usda) = scene("draw", "piece_mat.mtlx", Some(MTLX));
    let mut s = session();
    let shape = s.run("mayaUsd_createStageFromFile", json!({"args": [usda]})).unwrap().as_str().unwrap().to_string();
    let scene = draw(&mut s, &shape);
    let textured: Vec<_> = scene.looks.iter().filter(|l| l.texture.is_some()).collect();
    assert_eq!(textured.len(), 1, "{:?}", scene.looks);
    let t = textured[0];
    assert!(t.texture.as_deref().unwrap().ends_with("tex/piece_colour.png"), "{:?}", t.texture);
    assert!(std::path::Path::new(t.texture.as_deref().unwrap()).is_file(), "{:?}", t.texture);
    assert_eq!(t.texture_space, "srgb_texture");
    // base 1.0 over a texture: white, so the image shows as it is.
    assert!(t.color.iter().all(|c| (c - 1.0).abs() < 1e-6), "{:?}", t.color);
    assert!((t.metallic - 0.25).abs() < 1e-6, "{}", t.metallic);
    // The plain one: its colour times standard_surface's base of 0.8, and its roughness.
    let plain = scene.looks.iter().find(|l| l.texture.is_none() && (l.color[0] - 0.72).abs() < 1e-4).unwrap_or_else(|| panic!("{:?}", scene.looks));
    assert!((plain.color[1] - 0.08).abs() < 1e-4 && (plain.roughness - 0.6).abs() < 1e-6, "{plain:?}");
    let _ = std::fs::remove_dir_all(d);
}

/// A missing, broken, empty or self-including document, or one whose images are missing: the stage opens, draws
/// and imports what it can, and the program goes on.
#[test]
fn a_materialx_layer_that_cannot_be_read_ends_nothing() {
    let cases: [(&str, Option<&str>); 5] = [
        ("missing", None),
        ("broken", Some("<?xml version=\"1.0\"?>\n<materialx version=\"1.38\">\n  <nodegraph name=\"NG\">\n    <image name=\"i\" type=\"color3\">\n")),
        ("empty", Some("")),
        ("selfinclude", Some("<?xml version=\"1.0\"?>\n<materialx version=\"1.38\" xmlns:xi=\"http://www.w3.org/2001/XInclude\">\n  <xi:include href=\"piece_mat.mtlx\" />\n  <surfacematerial name=\"M_Piece\" type=\"material\" />\n</materialx>\n")),
        ("notxml", Some("\u{0}\u{1}\u{2} this is not a document \u{ff}")),
    ];
    for (tag, text) in cases {
        let (d, usda) = scene(tag, "piece_mat.mtlx", text);
        let mut s = session();
        let shape = s.run("mayaUsd_createStageFromFile", json!({"args": [usda.clone()]})).unwrap().as_str().unwrap().to_string();
        let scene = draw(&mut s, &shape);
        assert_eq!(scene.items.len(), 2, "{tag}: both quads draw");
        let mut s = session();
        s.run("mayaUSDImport", json!({"file": usda})).unwrap_or_else(|e| panic!("{tag}: {e}"));
        let meshes = s.run("ls", json!({"type": "mesh"})).unwrap();
        assert_eq!(meshes.as_array().map(Vec::len), Some(2), "{tag}: {meshes}");
        let _ = std::fs::remove_dir_all(d);
    }

    // Images that are not there: the network is made with the names the document gives, and nothing ends.
    let (d, usda) = scene("noimages", "piece_mat.mtlx", Some(MTLX));
    std::fs::remove_dir_all(d.join("tex")).unwrap();
    let mut s = session();
    s.run("mayaUSDImport", json!({"file": usda.clone()})).unwrap();
    let base = source(&mut s, "Piece_SS.baseColor").expect("baseColor is fed");
    let name = get(&mut s, &format!("{}.fileTextureName", node_of(&base)));
    assert!(name.as_str().unwrap().ends_with("piece_colour.png"), "{name}");
    let shape = s.run("mayaUsd_createStageFromFile", json!({"args": [usda]})).unwrap().as_str().unwrap().to_string();
    assert_eq!(draw(&mut s, &shape).items.len(), 2);
    let _ = std::fs::remove_dir_all(d);
}

/// The same document imported twice into one scene: two networks, the second named apart, nothing shared wrongly.
#[test]
fn a_materialx_layer_imported_twice() {
    let (d, usda) = scene("twice", "piece_mat.mtlx", Some(MTLX));
    let mut s = session();
    s.run("mayaUSDImport", json!({"file": usda.clone()})).unwrap();
    s.run("mayaUSDImport", json!({"file": usda})).unwrap();
    let shaders = s.run("ls", json!({"type": "standardSurface"})).unwrap();
    let names: Vec<&str> = shaders.as_array().unwrap().iter().filter_map(Value::as_str).filter(|n| n.starts_with("Piece_SS") || n.starts_with("Plain_SS")).collect();
    assert_eq!(names.len(), 4, "{shaders}");
    let _ = std::fs::remove_dir_all(d);
}

/// The unit scene as it is kept in `tests/unit_scenes/usd/materialx_layer/`: drawn with its texture, imported as a
/// standardSurface network.
#[test]
fn the_unit_scene_reads() {
    let file = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/unit_scenes/usd/materialx_layer/piece.usda").canonicalize().unwrap();
    let file = file.to_string_lossy().into_owned();
    let mut s = session();
    let shape = s.run("mayaUsd_createStageFromFile", json!({"args": [file.clone()]})).unwrap().as_str().unwrap().to_string();
    let scene = draw(&mut s, &shape);
    assert_eq!(scene.items.len(), 2);
    assert!(scene.looks.iter().any(|l| l.texture.as_deref().is_some_and(|t| t.ends_with("piece_colour.png") && std::path::Path::new(t).is_file())), "{:?}", scene.looks);
    let mut s = session();
    s.run("mayaUSDImport", json!({"file": file})).unwrap();
    assert!(source(&mut s, "Piece_SS.baseColor").is_some());
    assert!(source(&mut s, "Piece_SS.normalCamera").is_some());
}

/// Warning lines, as Aztek's log gives them to the Script Editor.
static LINES: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

struct Lines;

impl log::Log for Lines {
    fn enabled(&self, m: &log::Metadata) -> bool {
        m.level() <= log::Level::Warn
    }
    fn log(&self, r: &log::Record) {
        LINES.lock().unwrap().push(r.args().to_string());
    }
    fn flush(&self) {}
}

static LOGGER: Lines = Lines;

/// A document that is not there, or not MaterialX, is said in a warning line naming the file, not passed over in
/// silence with the stage looking empty of materials.
#[test]
fn a_materialx_layer_that_cannot_be_read_is_said() {
    let _ = log::set_logger(&LOGGER);
    log::set_max_level(log::LevelFilter::Warn);
    for (tag, text, said) in [("saymissing", None, "is not found"), ("saybroken", Some("<materialx><nodegraph"), "not read")] {
        let (d, usda) = scene(tag, "piece_mat.mtlx", text);
        let mut s = session();
        let shape = s.run("mayaUsd_createStageFromFile", json!({"args": [usda]})).unwrap().as_str().unwrap().to_string();
        draw(&mut s, &shape);
        let lines = LINES.lock().unwrap().clone();
        assert!(lines.iter().any(|l| l.contains(&format!("aztek_usd_mtlx_{}_{tag}", std::process::id())) && l.contains("piece_mat.mtlx") && l.contains(said)), "{tag}: {lines:?}");
        let _ = std::fs::remove_dir_all(d);
    }
}
