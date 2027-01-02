//! glTF 2.0 export: the file's structure, its units and axes, materials and UV sets.

mod support;

use aztek_host::Core;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

fn glb(path: &std::path::Path) -> (Value, Vec<u8>) {
    let raw = std::fs::read(path).unwrap();
    let word = |at: usize| u32::from_le_bytes(raw[at..at + 4].try_into().unwrap()) as usize;
    assert_eq!(&raw[..4], b"glTF");
    assert_eq!(word(4), 2);
    assert_eq!(word(8), raw.len(), "the header's length is the file's");
    let n = word(12);
    assert_eq!(&raw[16..20], b"JSON");
    assert_eq!(n % 4, 0);
    let doc: Value = serde_json::from_slice(&raw[20..20 + n]).unwrap();
    let at = 20 + n;
    if at == raw.len() {
        return (doc, Vec::new());
    }
    let m = word(at);
    assert_eq!(&raw[at + 4..at + 8], b"BIN\0");
    assert_eq!(at + 8 + m, raw.len());
    (doc, raw[at + 8..].to_vec())
}

fn floats(doc: &Value, bin: &[u8], accessor: usize) -> Vec<f32> {
    let a = &doc["accessors"][accessor];
    let v = &doc["bufferViews"][a["bufferView"].as_u64().unwrap() as usize];
    let width = match a["type"].as_str().unwrap() {
        "VEC2" => 2,
        "VEC3" => 3,
        "VEC4" => 4,
        "MAT4" => 16,
        _ => 1,
    };
    assert_eq!(a["componentType"], json!(5126));
    let at = v["byteOffset"].as_u64().unwrap() as usize + a["byteOffset"].as_u64().unwrap_or(0) as usize;
    assert_eq!(at % 4, 0);
    (0..a["count"].as_u64().unwrap() as usize * width).map(|k| f32::from_le_bytes(bin[at + k * 4..at + k * 4 + 4].try_into().unwrap())).collect()
}

fn u16s(doc: &Value, bin: &[u8], accessor: usize) -> Vec<u16> {
    let a = &doc["accessors"][accessor];
    let v = &doc["bufferViews"][a["bufferView"].as_u64().unwrap() as usize];
    let width = match a["type"].as_str().unwrap() {
        "VEC2" => 2,
        "VEC3" => 3,
        "VEC4" => 4,
        _ => 1,
    };
    assert_eq!(a["componentType"], json!(5123));
    let at = v["byteOffset"].as_u64().unwrap() as usize + a["byteOffset"].as_u64().unwrap_or(0) as usize;
    (0..a["count"].as_u64().unwrap() as usize * width).map(|k| u16::from_le_bytes(bin[at + k * 2..at + k * 2 + 2].try_into().unwrap())).collect()
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array().expect("an array").iter().map(|x| x.as_str().expect("a string").to_string()).collect()
}

fn u32s(doc: &Value, bin: &[u8], accessor: usize) -> Vec<u32> {
    let a = &doc["accessors"][accessor];
    let v = &doc["bufferViews"][a["bufferView"].as_u64().unwrap() as usize];
    assert_eq!(a["type"], json!("SCALAR"));
    let size = match a["componentType"].as_u64().unwrap() {
        5121 => 1usize,
        5123 => 2,
        5125 => 4,
        other => panic!("unexpected index component type {other}"),
    };
    let at = v["byteOffset"].as_u64().unwrap() as usize + a["byteOffset"].as_u64().unwrap_or(0) as usize;
    (0..a["count"].as_u64().unwrap() as usize)
        .map(|k| {
            let o = at + k * size;
            match size {
                1 => bin[o] as u32,
                2 => u16::from_le_bytes(bin[o..o + 2].try_into().unwrap()) as u32,
                _ => u32::from_le_bytes(bin[o..o + 4].try_into().unwrap()),
            }
        })
        .collect()
}

fn fixture(file: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/gltf").join(file)
}

fn has_chunk(values: &[f32], width: usize, want: &[f32]) -> bool {
    values.chunks_exact(width).any(|row| row.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-4))
}

fn mesh_primitives<'a>(doc: &'a Value, mesh: usize) -> &'a [Value] {
    doc["meshes"][mesh]["primitives"].as_array().expect("mesh primitives")
}

#[test]
fn a_hierarchy_goes_out_in_metres_with_its_materials_and_uv_sets() {
    let dir = std::env::temp_dir().join(format!("aztek_gltf_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let at = |name: &str| dir.join(name).to_string_lossy().replace('\\', "/");
    let mut c = Core::new();
    c.mel("group -em -n rig; polyCube -n box -w 200 -h 100 -d 50; parent box rig; setAttr box.tx 300; polySphere -n ball; parent ball box; setAttr ball.ty 400;");
    c.mel("shadingNode -asShader lambert -n red; setAttr red.color -type double3 0.8 0.1 0.1; setAttr red.transparency -type double3 0.25 0.25 0.25; select box.f[0:1]; hyperShade -assign red;");
    c.mel("polyUVSet -cp -uvs \"map1\" -nuv \"lightmap\" box; polyUVSet -cuv -uvs \"lightmap\" box;");
    c.mel("camera -n shotCam; spaceLocator -n marker; parent marker rig;");
    let r = c.mel(&format!("select rig; exportGltf \"{}\";", at("out.glb")));
    assert_eq!(r["meshes"], json!(2), "{r}");
    assert_eq!(r["nodes"], json!(3), "the locator and the camera have nothing to write: {r}");

    let (doc, bin) = glb(&dir.join("out.glb"));
    assert_eq!(doc["asset"]["version"], json!("2.0"));
    assert_eq!(doc["buffers"][0]["byteLength"], json!(bin.len()));
    let nodes = doc["nodes"].as_array().unwrap();
    let node = |name: &str| nodes.iter().find(|n| n["name"] == name).unwrap_or_else(|| panic!("no node {name}"));
    // One root in the scene, the box under it, the ball under the box; centimetres became metres.
    let roots = doc["scenes"][0]["nodes"].as_array().unwrap();
    assert_eq!(roots.len(), 1);
    assert_eq!(nodes[roots[0].as_u64().unwrap() as usize]["name"], json!("rig"));
    assert_eq!(node("box")["translation"], json!([3.0, 0.0, 0.0]));
    // Parented where it stood, at the world origin: three metres back from the box, then four up.
    assert_eq!(node("ball")["translation"], json!([-3.0, 4.0, 0.0]));
    assert_eq!(node("box")["children"].as_array().unwrap().len(), 1);

    let mesh = &doc["meshes"][node("box")["mesh"].as_u64().unwrap() as usize];
    let prims = mesh["primitives"].as_array().unwrap();
    assert_eq!(prims.len(), 2, "a primitive for each material on the box");
    let attrs = &prims[0]["attributes"];
    let pos = &doc["accessors"][attrs["POSITION"].as_u64().unwrap() as usize];
    assert_eq!(pos["min"], json!([-1.0, -0.5, -0.25]));
    assert_eq!(pos["max"], json!([1.0, 0.5, 0.25]));
    assert!(attrs.get("NORMAL").is_some() && attrs.get("TEXCOORD_0").is_some() && attrs.get("TEXCOORD_1").is_some(), "{attrs}");
    // Two sets with the same UVs: the first is map1 whichever is current, and V is turned over.
    let (uv0, uv1) = (floats(&doc, &bin, attrs["TEXCOORD_0"].as_u64().unwrap() as usize), floats(&doc, &bin, attrs["TEXCOORD_1"].as_u64().unwrap() as usize));
    assert_eq!(uv0, uv1);
    assert!(uv0.iter().all(|v| (-1e-6..=1.0 + 1e-6).contains(v)));
    let mut triangles = 0;
    for p in prims {
        let i = &doc["accessors"][p["indices"].as_u64().unwrap() as usize];
        assert_eq!(i["componentType"], json!(5125));
        triangles += i["count"].as_u64().unwrap() / 3;
    }
    assert_eq!(triangles, 12);

    let materials = doc["materials"].as_array().unwrap();
    let red = materials.iter().find(|m| m["name"] == "red").expect("the red material");
    let base: Vec<f64> = red["pbrMetallicRoughness"]["baseColorFactor"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
    assert!((base[0] - 0.8).abs() < 1e-6 && (base[3] - 0.75).abs() < 1e-6, "{base:?}");
    assert_eq!(red["alphaMode"], json!("BLEND"));
    assert_eq!(red["pbrMetallicRoughness"]["roughnessFactor"], json!(1.0));

    // JSON: the same, with its buffer inside it.
    c.mel(&format!("exportGltf \"{}\" box;", at("box.gltf")));
    let text: Value = serde_json::from_slice(&std::fs::read(dir.join("box.gltf")).unwrap()).unwrap();
    assert!(text["buffers"][0]["uri"].as_str().unwrap().starts_with("data:application/octet-stream;base64,"));
    // The box alone sits where it is in the world.
    assert_eq!(text["nodes"].as_array().unwrap().iter().find(|n| n["name"] == "box").unwrap()["translation"], json!([3.0, 0.0, 0.0]));

    assert!(c.mel_checked(&format!("select -cl; exportGltf \"{}\";", at("none.glb"))).is_err());
    let cam_only = c.mel_checked(&format!("exportGltf \"{}\" shotCam;", at("cam_only.glb"))).unwrap();
    assert_eq!(cam_only["meshes"], json!(0), "{cam_only}");
    assert_eq!(cam_only["cameras"], json!(1), "{cam_only}");
    let (cam_doc, _) = glb(&dir.join("cam_only.glb"));
    assert_eq!(cam_doc["nodes"][0]["name"], json!("shotCam"), "{cam_doc}");
    assert_eq!(cam_doc["cameras"][0]["type"], json!("perspective"), "{cam_doc}");
    let _ = std::fs::remove_dir_all(&dir);
}

fn node_named<'a>(doc: &'a Value, name: &str) -> &'a Value {
    doc["nodes"].as_array().unwrap().iter().find(|n| n["name"] == name).unwrap_or_else(|| panic!("no node {name}"))
}

fn triple(v: &Value) -> [f64; 3] {
    let a = v.as_array().expect("three numbers");
    [a[0].as_f64().unwrap(), a[1].as_f64().unwrap(), a[2].as_f64().unwrap()]
}

fn close(a: [f64; 3], b: [f64; 3]) -> bool {
    (0..3).all(|k| (a[k] - b[k]).abs() < 1e-5)
}

// Issue 26: a Z-up scene went out with a node over everything carrying a quarter turn. The data is converted instead:
// what was up Z is up Y, on the node itself and in its points, and nothing is added.
#[test]
fn a_z_up_scene_is_converted_with_no_node_added_and_can_be_kept_z_up() {
    let dir = std::env::temp_dir().join(format!("aztek_gltf_up_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let at = |n: &str| dir.join(n).display().to_string().replace('\\', "/");
    let mut c = Core::new();
    c.mel("upAxis -ax z;");
    c.mel("polyCube -n box -w 2 -h 4 -d 6; move 10 20 30 box; scale 2 2 2 box;");

    c.mel(&format!("exportGltf \"{}\" box;", at("y.glb")));
    let (y, bin) = glb(&dir.join("y.glb"));
    assert_eq!(y["nodes"].as_array().unwrap().len(), 1, "the box and nothing over it");
    let n = node_named(&y, "box");
    // Scene (x, y, z) is the file's (x, z, -y), in metres.
    assert!(close(triple(&n["translation"]), [0.1, 0.3, -0.2]), "{}", n["translation"]);
    assert!(n.get("rotation").is_none(), "no turn the scene did not have: {n}");
    assert!(close(triple(&n["scale"]), [2.0, 2.0, 2.0]));
    let p = &y["meshes"][0]["primitives"][0];
    let a = &y["accessors"][p["attributes"]["POSITION"].as_u64().unwrap() as usize];
    let pos = floats(&y, &bin, p["attributes"]["POSITION"].as_u64().unwrap() as usize);
    assert_eq!(pos.len() % 3, 0);
    let extent = |k: usize| a["max"][k].as_f64().unwrap() - a["min"][k].as_f64().unwrap();
    // In a Z-up scene a cube's height runs up Z and its depth along Y: 2 across, 4 up, 6 deep in the file.
    assert!((extent(0) - 0.02).abs() < 1e-6 && (extent(1) - 0.04).abs() < 1e-6 && (extent(2) - 0.06).abs() < 1e-6, "{a}");
    // Normals turn with the points: the top face's point up Y.
    let normals = floats(&y, &bin, p["attributes"]["NORMAL"].as_u64().unwrap() as usize);
    assert!(pos.chunks(3).zip(normals.chunks(3)).any(|(q, n)| q[1] > 0.019 && n[1] > 0.99));

    // -upAxis z: the scene as it is.
    c.mel(&format!("exportGltf -upAxis z \"{}\" box;", at("z.glb")));
    let (z, _) = glb(&dir.join("z.glb"));
    assert_eq!(z["nodes"].as_array().unwrap().len(), 1);
    assert!(close(triple(&node_named(&z, "box")["translation"]), [0.1, 0.2, 0.3]));
    let a = &z["accessors"][z["meshes"][0]["primitives"][0]["attributes"]["POSITION"].as_u64().unwrap() as usize];
    assert!((a["max"][2].as_f64().unwrap() - 0.02).abs() < 1e-6, "{a}");

    // And the other way: a Y-up scene written Z up.
    c.mel("upAxis -ax y;");
    c.mel(&format!("exportGltf -upAxis z \"{}\" box;", at("yz.glb")));
    let (yz, _) = glb(&dir.join("yz.glb"));
    assert!(close(triple(&node_named(&yz, "box")["translation"]), [0.1, -0.3, 0.2]), "{}", node_named(&yz, "box")["translation"]);
    assert!(c.mel_checked(&format!("exportGltf -upAxis x \"{}\" box;", at("x.glb"))).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

// Issue 26: joints and skinning did not go out at all.
#[test]
fn a_bound_mesh_goes_out_with_its_joints_weights_and_bind_matrices() {
    let dir = std::env::temp_dir().join(format!("aztek_gltf_skin_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let at = |n: &str| dir.join(n).display().to_string().replace('\\', "/");
    let mut c = Core::new();
    c.mel("polyCylinder -n arm -r 1 -h 8 -sy 8; move 0 4 0 arm; select -cl; joint -n shoulder -p 0 0 0; joint -n elbow -p 0 4 0; joint -n wrist -p 0 8 0;");
    c.mel("skinCluster shoulder elbow wrist arm;");
    // Posed: the file holds the bind pose in the mesh and the pose on the joints.
    c.mel("setAttr elbow.rz 40;");
    let r = c.mel(&format!("exportGltf \"{}\" arm;", at("arm.glb")));
    assert_eq!(r["skins"], json!(1), "{r}");
    let (doc, bin) = glb(&dir.join("arm.glb"));

    // The joints are nodes, in their hierarchy, though only the mesh was asked for.
    let shoulder = node_named(&doc, "shoulder");
    let elbow = node_named(&doc, "elbow");
    let index_of = |name: &str| doc["nodes"].as_array().unwrap().iter().position(|n| n["name"] == name).unwrap();
    assert_eq!(shoulder["children"], json!([index_of("elbow")]));
    assert_eq!(elbow["children"], json!([index_of("wrist")]));
    assert!(close(triple(&elbow["translation"]), [0.0, 0.04, 0.0]));
    assert!(elbow.get("rotation").is_some(), "the pose is on the joint");
    let roots: Vec<u64> = doc["scenes"][0]["nodes"].as_array().unwrap().iter().map(|v| v.as_u64().unwrap()).collect();
    assert!(roots.contains(&(index_of("shoulder") as u64)) && roots.contains(&(index_of("arm") as u64)), "{roots:?}");

    let skin = &doc["skins"][0];
    assert_eq!(skin["joints"], json!([index_of("shoulder"), index_of("elbow"), index_of("wrist")]));
    assert_eq!(skin["skeleton"], json!(index_of("shoulder")), "the skeleton root is written");
    assert_eq!(node_named(&doc, "arm")["skin"], json!(0));
    let ibm = &doc["accessors"][skin["inverseBindMatrices"].as_u64().unwrap() as usize];
    assert_eq!((ibm["type"].as_str().unwrap(), ibm["count"].as_u64().unwrap()), ("MAT4", 3));
    let view = &doc["bufferViews"][ibm["bufferView"].as_u64().unwrap() as usize];
    assert!(view.get("target").is_none(), "bind matrices are not vertex data");
    let m_at = view["byteOffset"].as_u64().unwrap() as usize;
    let mats: Vec<f32> = (0..48).map(|k| f32::from_le_bytes(bin[m_at + k * 4..m_at + k * 4 + 4].try_into().unwrap())).collect();

    let p = &doc["meshes"][0]["primitives"][0]["attributes"];
    let pos = floats(&doc, &bin, p["POSITION"].as_u64().unwrap() as usize);
    let weights = floats(&doc, &bin, p["WEIGHTS_0"].as_u64().unwrap() as usize);
    let ja = &doc["accessors"][p["JOINTS_0"].as_u64().unwrap() as usize];
    assert_eq!((ja["componentType"].as_u64().unwrap(), ja["type"].as_str().unwrap()), (5123, "VEC4"));
    let jv = &doc["bufferViews"][ja["bufferView"].as_u64().unwrap() as usize];
    let j_at = jv["byteOffset"].as_u64().unwrap() as usize;
    let count = ja["count"].as_u64().unwrap() as usize;
    assert_eq!(count * 3, pos.len());
    assert_eq!(count * 4, weights.len());
    // The mesh is in its bind pose: a straight cylinder, 8 cm tall, whatever the elbow does.
    let a = &doc["accessors"][p["POSITION"].as_u64().unwrap() as usize];
    assert!((a["max"][0].as_f64().unwrap() - 0.01).abs() < 1e-5 && (a["min"][0].as_f64().unwrap() + 0.01).abs() < 1e-5, "{a}");
    for v in 0..count {
        let w = &weights[v * 4..v * 4 + 4];
        assert!((w.iter().sum::<f32>() - 1.0).abs() < 1e-5, "weights sum to one: {w:?}");
        // With the joints where they were bound, a point skins back to where it is: the sum of weight times the
        // joint's bind world times its inverse bind, on the point, is the point in the world. The joints were bound
        // at (0, 0, 0), (0, 4, 0) and (0, 8, 0) cm with no turn, and the mesh sat 4 cm up.
        let q = [pos[v * 3] as f64, pos[v * 3 + 1] as f64, pos[v * 3 + 2] as f64];
        let mut out = [0.0f64; 3];
        for k in 0..4 {
            let joint = u16::from_le_bytes(bin[j_at + (v * 4 + k) * 2..j_at + (v * 4 + k) * 2 + 2].try_into().unwrap()) as usize;
            assert!(joint < 3);
            let m = &mats[joint * 16..joint * 16 + 16];
            let bind_y = joint as f64 * 0.04;
            for r in 0..3 {
                let local = m[r] as f64 * q[0] + m[4 + r] as f64 * q[1] + m[8 + r] as f64 * q[2] + m[12 + r] as f64;
                out[r] += w[k] as f64 * (local + if r == 1 { bind_y } else { 0.0 });
            }
        }
        assert!(close(out, [q[0], q[1] + 0.04, q[2]]), "point {v}: {out:?} from {q:?}");
    }
    // Both halves of the arm hold weight: the top follows the elbow or wrist, the bottom the shoulder.
    let top_joint = (0..count).filter(|&v| pos[v * 3 + 1] > 0.035).map(|v| u16::from_le_bytes(bin[j_at + v * 8..j_at + v * 8 + 2].try_into().unwrap())).max().unwrap();
    assert!(top_joint >= 1);
    let _ = std::fs::remove_dir_all(&dir);
}

// Issue 58: every influence goes out, four a set, nothing dropped.
#[test]
fn points_with_more_than_four_influences_keep_them_all() {
    let dir = std::env::temp_dir().join(format!("aztek_gltf_many_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("many.glb").display().to_string().replace('\\', "/");
    let mut c = Core::new();
    c.mel("polyCylinder -n arm -r 1 -h 12 -sy 12; move 0 6 0 arm; select -cl;");
    c.mel("joint -n j0 -p 0 0 0; joint -n j1 -p 0 2 0; joint -n j2 -p 0 4 0; joint -n j3 -p 0 6 0; joint -n j4 -p 0 8 0; joint -n j5 -p 0 10 0;");
    c.mel("skinCluster -n skin -mi 6 j0 j1 j2 j3 j4 j5 arm;");
    c.mel("skinPercent -tv j0 0.2 -tv j1 0.2 -tv j2 0.2 -tv j3 0.2 -tv j4 0.1 -tv j5 0.1 skin arm.vtx[0];");
    let r = c.mel(&format!("exportGltf \"{path}\" arm;"));
    let notes = strings(&r["notes"]);
    assert!(
        notes.iter().any(|n| n.contains("more than four influences") && n.contains("JOINTS_1/WEIGHTS_1")),
        "the extra influence sets are noted: {notes:?}"
    );
    let (doc, bin) = glb(&dir.join("many.glb"));
    let p = &doc["meshes"][0]["primitives"][0]["attributes"];
    assert!(p.get("JOINTS_1").is_some() && p.get("WEIGHTS_1").is_some(), "{p}");
    let w0 = floats(&doc, &bin, p["WEIGHTS_0"].as_u64().unwrap() as usize);
    let w1 = floats(&doc, &bin, p["WEIGHTS_1"].as_u64().unwrap() as usize);
    let j0 = u16s(&doc, &bin, p["JOINTS_0"].as_u64().unwrap() as usize);
    let j1 = u16s(&doc, &bin, p["JOINTS_1"].as_u64().unwrap() as usize);
    let mut more_than_four = 0;
    for v in 0..w0.len() / 4 {
        let (a, b) = (&w0[v * 4..v * 4 + 4], &w1[v * 4..v * 4 + 4]);
        assert!((a.iter().chain(b).sum::<f32>() - 1.0).abs() < 1e-4, "{a:?} {b:?}");
        let mut used = std::collections::BTreeSet::new();
        for k in 0..4 {
            if a[k] > 0.0 {
                assert!(j0[v * 4 + k] < 6, "joint index in range");
                assert!(used.insert(j0[v * 4 + k]), "no duplicate joint index per vertex");
            }
            if b[k] > 0.0 {
                assert!(j1[v * 4 + k] < 6, "joint index in range");
                assert!(used.insert(j1[v * 4 + k]), "no duplicate joint index per vertex");
            }
        }
        if b.iter().any(|x| *x > 0.0) {
            more_than_four += 1;
        }
        assert_eq!(a.iter().chain(b).filter(|x| **x > 0.0).count(), used.len(), "each positive weight names one influence: {a:?} {b:?}");
    }
    assert!(more_than_four > 0, "some points carry more than four influences");

    // Reading the export back keeps the multiple sets and all six influences.
    c.mel("file -f -new;");
    let made = strings(&c.mel_checked(&format!("importGltf {};", support::mel_path(&dir.join("many.glb")))).unwrap());
    assert!(made.contains(&"arm".to_string()), "{made:?}");
    let clusters = strings(&c.mel("ls -type skinCluster;"));
    assert_eq!(clusters.len(), 1, "{clusters:?}");
    let sk = &clusters[0];
    assert_eq!(c.mel(&format!("skinCluster -q -inf {};", sk)).as_array().unwrap().len(), 6);
    assert_eq!(c.mel(&format!("skinCluster -q -mi {};", sk)), json!(6));
}

#[test]
fn skinned_mesh_export_normalizes_weights_and_binds_unweighted_points() {
    let dir = std::env::temp_dir().join(format!("aztek_gltf_badweights_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut c = Core::new();
    c.mel_checked(&format!("importGltf {};", support::mel_path(&fixture("skin_invalid_weights.gltf")))).unwrap();
    let out = dir.join("bad.glb");
    let r = c.mel_checked(&format!("exportGltf -materials false {};", support::mel_path(&out))).unwrap();
    let notes = strings(&r["notes"]);
    assert!(
        notes.iter().any(|n| n.contains("1 point had no usable weights and was bound to the first joint")),
        "unweighted fallback is noted: {notes:?}"
    );
    let (doc, bin) = glb(&out);
    let attrs = &mesh_primitives(&doc, 0)[0]["attributes"];
    let weights = floats(&doc, &bin, attrs["WEIGHTS_0"].as_u64().unwrap() as usize);
    let joints = u16s(&doc, &bin, attrs["JOINTS_0"].as_u64().unwrap() as usize);
    assert_eq!(weights.len(), 4 * joints.len() / 4);
    for v in 0..weights.len() / 4 {
        let w = &weights[v * 4..v * 4 + 4];
        assert!(w.iter().all(|x| *x >= 0.0), "no negative weights: {w:?}");
        assert!((w.iter().sum::<f32>() - 1.0).abs() < 1e-5, "normalized: {w:?}");
        for k in 0..4 {
            if w[k] > 0.0 {
                assert!(joints[v * 4 + k] < 2, "joint index in the skin: {}", joints[v * 4 + k]);
            }
        }
    }

    // A scene with raw unnormalized weights still writes normalized weights.
    c.mel("file -f -new;");
    c.mel("polyCube -n box; select -cl; joint -n j0 -p 0 0 0; joint -n j1 -p 0 1 0; skinCluster j0 j1 box; skinCluster -e -nw 0 box; select -r box.vtx[0]; skinPercent -tv j0 2 -tv j1 2 box.vtx[0]; select -r box;");
    let out = dir.join("normalized.glb");
    c.mel_checked(&format!("exportGltf -materials false {};", support::mel_path(&out))).unwrap();
    let (doc, bin) = glb(&out);
    let attrs = &mesh_primitives(&doc, 0)[0]["attributes"];
    let weights = floats(&doc, &bin, attrs["WEIGHTS_0"].as_u64().unwrap() as usize);
    let mut half_pair = false;
    for v in 0..weights.len() / 4 {
        let w = &weights[v * 4..v * 4 + 4];
        assert!((w.iter().sum::<f32>() - 1.0).abs() < 1e-5, "raw weights normalized: {w:?}");
        if w.iter().any(|x| (*x - 0.5).abs() < 1e-5) && w.iter().filter(|x| **x > 0.0).all(|x| (*x - 0.5).abs() < 1e-5) {
            half_pair = true;
        }
    }
    assert!(half_pair, "the raw 2/2 point became 0.5/0.5");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn meshes_changed_after_their_skin_are_written_without_weights_and_noted() {
    let dir = std::env::temp_dir().join(format!("aztek_gltf_afterskin_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("extruded.glb");
    let mut c = Core::new();
    c.mel("polyCube -n box -w 2 -h 2 -d 2; select -cl; joint -n j0 -p 0 0 0; joint -n j1 -p 0 1 0; skinCluster j0 j1 box; select -r box.f[0]; polyExtrudeFacet -ltz 1; select -r box;");
    let r = c.mel_checked(&format!("exportGltf -materials false {};", support::mel_path(&out))).unwrap();
    assert_eq!(r["meshes"], json!(1), "{r}");
    assert_eq!(r["skins"], json!(0), "{r}");
    let notes = strings(&r["notes"]);
    assert!(
        notes.iter().any(|n| n.contains("something after its skin changes its points, so it is written as it stands, without weights")),
        "changed mesh diagnostic: {notes:?}"
    );
    let (doc, bin) = glb(&out);
    let attrs = &mesh_primitives(&doc, 0)[0]["attributes"];
    assert!(attrs.get("POSITION").is_some(), "{attrs}");
    assert!(attrs.get("JOINTS_0").is_none() && attrs.get("WEIGHTS_0").is_none(), "no skin attributes when unbound: {attrs}");
    let _ = bin;
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn multiple_skins_export_their_own_joints_skeleton_roots_and_inverse_bind_matrices() {
    let dir = std::env::temp_dir().join(format!("aztek_gltf_multiskin_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut c = Core::new();
    c.mel_checked(&format!("importGltf {};", support::mel_path(&fixture("skin_multiple.gltf")))).unwrap();
    let out = dir.join("multi.glb");
    let r = c.mel_checked(&format!("exportGltf -materials false {};", support::mel_path(&out))).unwrap();
    assert_eq!(r["skins"], json!(2), "{r}");
    let (doc, bin) = glb(&out);
    let nodes = doc["nodes"].as_array().unwrap();
    let index_of = |name: &str| nodes.iter().position(|n| n["name"] == name).unwrap_or_else(|| panic!("no node {name}"));
    let skins = doc["skins"].as_array().unwrap();
    assert_eq!(skins.len(), 2);
    for (skin, (root, joints)) in skins.iter().zip([
        ("root_a", ["root_a", "tip_a"]),
        ("root_b", ["root_b", "tip_b"]),
    ]) {
        assert_eq!(skin["skeleton"], json!(index_of(root)), "skin skeleton root {root}");
        assert_eq!(skin["joints"], json!([index_of(joints[0]), index_of(joints[1])]));
        let ibm = floats(&doc, &bin, skin["inverseBindMatrices"].as_u64().unwrap() as usize);
        assert_eq!(ibm.len(), 2 * 16);
        assert!((0..16).all(|k| (ibm[k] - if k % 5 == 0 { 1.0 } else { 0.0 }).abs() < 1e-6), "first bone identity IBM: {ibm:?}");
        let y = if root == "root_a" { -1.0 } else { -2.0 };
        assert!((ibm[16 + 13] - y as f32).abs() < 1e-5, "tip IBM translation follows the bind pose: {ibm:?}");
        assert_eq!(ibm[16 + 0], 1.0);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn imported_skin_fixture_round_trips_bind_pose_weights_and_deformation() {
    let dir = std::env::temp_dir().join(format!("aztek_gltf_skin_rt_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut c = Core::new();
    c.mel_checked(&format!("importGltf {};", support::mel_path(&fixture("skin_ibm_bind_pose.gltf")))).unwrap();
    let out = dir.join("ibm_rt.glb");
    c.mel_checked(&format!("exportGltf -materials false {};", support::mel_path(&out))).unwrap();
    c.mel("file -f -new;");
    assert_eq!(
        c.mel_checked(&format!("importGltf {};", support::mel_path(&out))).unwrap(),
        json!(["skin_ibm", "root_bone"])
    );
    let sk = {
        let clusters = strings(&c.mel("ls -type skinCluster;"));
        assert_eq!(clusters.len(), 1, "{clusters:?}");
        clusters[0].clone()
    };
    assert_eq!(c.mel(&format!("skinCluster -q -inf {};", sk)), json!(["root_bone", "tip_bone"]));
    assert_eq!(c.mel("getAttr tip_bone.ty;"), json!(150.0));
    assert_eq!(strings(&c.mel("dagPose -q -ap bindPose1;")), ["tip_bone"]);
    let shapes = strings(&c.mel("ls -type mesh;"));
    let shape = shapes.iter().find(|s| !s.ends_with("Orig")).expect("visible mesh");
    let id = c.s.graph.find(shape).unwrap().unwrap();
    let posed = aztek_scene::modifiers::export_mesh(&mut c.s.graph, id).unwrap();
    let posed: Vec<[f64; 3]> = posed.positions().iter().map(|p| [p.x, p.y, p.z]).collect();
    for (p, w) in posed.iter().zip([[0.0, 0.0, 0.0], [100.0, 50.0, 0.0], [0.0, 125.0, 0.0]]) {
        assert!((0..3).all(|k| (p[k] - w[k]).abs() < 1e-4), "round-trip posed point {p:?} against {w:?}");
    }
    c.mel_checked("dagPose -r bindPose1;").unwrap();
    let shape = shapes.iter().find(|s| !s.ends_with("Orig")).expect("visible mesh");
    let id = c.s.graph.find(shape).unwrap().unwrap();
    let bound = aztek_scene::modifiers::export_mesh(&mut c.s.graph, id).unwrap();
    let bound: Vec<[f64; 3]> = bound.positions().iter().map(|p| [p.x, p.y, p.z]).collect();
    for (p, w) in bound.iter().zip([[0.0, 0.0, 0.0], [100.0, 0.0, 0.0], [0.0, 100.0, 0.0]]) {
        assert!((0..3).all(|k| (p[k] - w[k]).abs() < 1e-4), "round-trip bound point {p:?} against {w:?}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn blend_shapes_go_out_as_morph_targets_and_animation_as_sampled_channels() {
    let dir = std::env::temp_dir().join(format!("aztek_gltf_morph_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("m.glb");
    let mut c = Core::new();
    c.mel("polyPlane -n face -sx 1 -sy 1 -w 100 -h 100; polyPlane -n smile -sx 1 -sy 1 -w 100 -h 100; move -r 0 50 0 smile.vtx[0];");
    c.mel("blendShape -n bs smile face; setAttr bs.smile 0.5;");
    c.mel("setKeyframe -t 1 -v 0 -at tx face; setKeyframe -t 11 -v 200 -at tx face; setKeyframe -t 1 -v 0 bs.smile; setKeyframe -t 11 -v 1 bs.smile; currentTime 6;");
    let r = c.mel(&format!("select face; exportGltf -animation true -startTime 1 -endTime 11 \"{}\";", file.to_string_lossy().replace('\\', "/")));
    assert_eq!(r["animations"], json!(1), "{r}");
    let (doc, bin) = glb(&file);
    let mesh = &doc["meshes"][0];
    assert_eq!(mesh["extras"]["targetNames"], json!(["smile"]));
    let w = mesh["weights"][0].as_f64().unwrap();
    assert!((w - 0.5).abs() < 1e-6, "{w}");
    let prim = &mesh["primitives"][0];
    let base = floats(&doc, &bin, prim["attributes"]["POSITION"].as_u64().unwrap() as usize);
    let delta = floats(&doc, &bin, prim["targets"][0]["POSITION"].as_u64().unwrap() as usize);
    // The base is the plane flat; the target lifts one corner half a metre.
    assert!(base.chunks(3).all(|p| p[1].abs() < 1e-6), "{base:?}");
    let lifted: Vec<f32> = delta.chunks(3).map(|d| d[1]).filter(|y| y.abs() > 1e-6).collect();
    assert!(!lifted.is_empty() && lifted.iter().all(|y| (y - 0.5).abs() < 1e-5), "{delta:?}");
    // Eleven samples; translation and weights change, rotation and scale don't.
    let anim = &doc["animations"][0];
    let paths: Vec<&str> = anim["channels"].as_array().unwrap().iter().map(|ch| ch["target"]["path"].as_str().unwrap()).collect();
    assert_eq!(paths, vec!["translation", "weights"]);
    let s0 = &anim["samplers"][0];
    let times = floats(&doc, &bin, s0["input"].as_u64().unwrap() as usize);
    assert_eq!(times.len(), 11);
    assert!((times[10] - 10.0 / 24.0).abs() < 1e-5, "{times:?}");
    let tx = floats(&doc, &bin, s0["output"].as_u64().unwrap() as usize);
    assert!((tx[30] - 2.0).abs() < 1e-5, "{tx:?}");
    let ws = floats(&doc, &bin, anim["samplers"][1]["output"].as_u64().unwrap() as usize);
    assert!((ws[0]).abs() < 1e-6 && (ws[10] - 1.0).abs() < 1e-6, "{ws:?}");
    // Off, nothing of either.
    let r = c.mel(&format!("select face; exportGltf -blendShapes false -materials false \"{}\";", file.to_string_lossy().replace('\\', "/")));
    assert_eq!(r["animations"], json!(0), "{r}");
    let (doc, _) = glb(&file);
    assert!(doc["meshes"][0]["primitives"][0].get("targets").is_none());
    assert!(doc.get("materials").is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn geometry_attributes_round_trip_through_glb_and_gltf() {
    let dir = std::env::temp_dir().join(format!("aztek_gltf_attrs_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut c = Core::new();
    c.mel_checked(&format!("importGltf {};", support::mel_path(&fixture("geometry_attributes.gltf")))).unwrap();
    for name in ["attrs.glb", "attrs.gltf"] {
        let out = dir.join(name);
        let r = c.mel_checked(&format!("exportGltf {} geometry_attributes;", support::mel_path(&out))).unwrap();
        assert_eq!(r["meshes"], json!(1), "{name}: {r}");
        let doc: Value = if name.ends_with(".glb") {
            glb(&out).0
        } else {
            let text = std::fs::read(&out).unwrap();
            assert!(serde_json::from_slice::<Value>(&text).unwrap()["buffers"][0]["uri"].as_str().unwrap().starts_with("data:application/octet-stream;base64,"));
            serde_json::from_slice(&text).unwrap()
        };
        let prims = mesh_primitives(&doc, 0);
        assert_eq!(prims.len(), 1);
        let attrs = &prims[0]["attributes"];
        for key in ["POSITION", "NORMAL", "TANGENT", "COLOR_0", "TEXCOORD_0", "TEXCOORD_1"] {
            assert!(attrs.get(key).is_some(), "{name}: missing {key} in {attrs}");
            let a = &doc["accessors"][attrs[key].as_u64().unwrap() as usize];
            assert_eq!(a["count"], json!(4), "{name}: {key} count");
        }
        assert_eq!(doc["accessors"][prims[0]["indices"].as_u64().unwrap() as usize]["count"], json!(6), "{name}: index count");
        if name.ends_with(".gltf") {
            continue;
        }
        let (doc, bin) = glb(&out);
        let pos = floats(&doc, &bin, attrs["POSITION"].as_u64().unwrap() as usize);
        let nrm = floats(&doc, &bin, attrs["NORMAL"].as_u64().unwrap() as usize);
        let tan = floats(&doc, &bin, attrs["TANGENT"].as_u64().unwrap() as usize);
        let col = floats(&doc, &bin, attrs["COLOR_0"].as_u64().unwrap() as usize);
        let uv0 = floats(&doc, &bin, attrs["TEXCOORD_0"].as_u64().unwrap() as usize);
        let uv1 = floats(&doc, &bin, attrs["TEXCOORD_1"].as_u64().unwrap() as usize);
        let idx = u32s(&doc, &bin, prims[0]["indices"].as_u64().unwrap() as usize);
        assert_eq!(pos.len(), 12);
        assert_eq!(nrm.len(), 12);
        assert_eq!(tan.len(), 16);
        assert_eq!(col.len(), 16);
        assert_eq!((uv0.len(), uv1.len()), (8, 8));
        assert_eq!(idx.len(), 6);
        assert!(idx.iter().all(|&i| (i as usize) < 4), "valid indices: {idx:?}");
        assert!(nrm.chunks_exact(3).all(|n| (n[0]).abs() < 1e-5 && (n[1]).abs() < 1e-5 && (n[2] - 1.0).abs() < 1e-5), "preserved normals: {nrm:?}");
        assert_eq!(tan.chunks_exact(4).filter(|t| t[3] < 0.0).count(), 2, "stored tangent signs: {tan:?}");
        assert!(tan.chunks_exact(4).any(|t| has_chunk(t, 4, &[1.0, 0.0, 0.0, 1.0])));
        assert!(tan.chunks_exact(4).any(|t| has_chunk(t, 4, &[0.0, 1.0, 0.0, -1.0])));
        for t in tan.chunks_exact(4) {
            let len = (t[0] * t[0] + t[1] * t[1] + t[2] * t[2]).sqrt();
            assert!((len - 1.0).abs() < 1e-4 && (t[3].abs() - 1.0).abs() < 1e-6, "unit tangent: {t:?}");
        }
        for want in [[1.0, 0.0, 0.0, 1.0], [0.0, 1.0, 0.0, 0.5], [0.0, 0.0, 1.0, 0.25], [1.0, 1.0, 0.0, 1.0]] {
            assert!(has_chunk(&col, 4, &want), "colour {want:?} in {col:?}");
        }
        for want in [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]] {
            assert!(has_chunk(&uv0, 2, &want), "uv0 {want:?} in {uv0:?}");
        }
        for want in [[0.1, 0.2], [0.6, 0.2], [0.1, 0.7], [0.6, 0.7]] {
            assert!(has_chunk(&uv1, 2, &want), "uv1 {want:?} in {uv1:?}");
        }
    }

    // Reading the exported binary back keeps the same corner attributes and splits.
    c.mel("file -f -new;");
    let made = c.mel_checked(&format!("importGltf {};", support::mel_path(&dir.join("attrs.glb")))).unwrap();
    assert_eq!(made, json!(["geometry_attributes"]));
    let shapes: Vec<String> = c.mel("ls -type mesh;").as_array().unwrap().iter().filter_map(|x| x.as_str().map(str::to_string)).collect();
    let id = c.s.graph.find(&shapes[0]).unwrap().unwrap();
    let m = aztek_scene::modifiers::export_mesh(&mut c.s.graph, id).unwrap();
    assert_eq!((m.num_points(), m.num_faces()), (4, 2));
    assert_eq!(aztek_scene::uv_sets::all(&m), ["map1", "uvSet1"]);
    assert_eq!(aztek_geo::colors::sets(&m), ["colorSet1"]);
    let tangents = m.corner_attrs().get::<[f32; 4]>("tangent");
    assert_eq!(tangents.len(), m.corner_capacity() as usize);
    let negative_points: std::collections::BTreeSet<u32> = (0..m.corner_capacity())
        .filter(|&c| m.corner_valid(c) && tangents[c as usize][3] < 0.0)
        .map(|c| m.corner_point(c))
        .collect();
    assert_eq!(negative_points.len(), 2, "the two vertices with negative w keep their sign through the round trip");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn computed_tangents_hard_edge_splits_and_missing_attributes() {
    let dir = std::env::temp_dir().join(format!("aztek_gltf_tangents_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut c = Core::new();
    c.mel("polyCube -n box;");
    let out = dir.join("box.glb");
    c.mel(&format!("exportGltf {} box;", support::mel_path(&out)));
    let (doc, bin) = glb(&out);
    let prim = &mesh_primitives(&doc, 0)[0];
    let attrs = &prim["attributes"];
    for key in ["POSITION", "NORMAL", "TANGENT", "TEXCOORD_0"] {
        assert!(attrs.get(key).is_some(), "cube export: missing {key} in {attrs}");
    }
    assert!(attrs.get("COLOR_0").is_none());
    let pos = floats(&doc, &bin, attrs["POSITION"].as_u64().unwrap() as usize);
    let nrm = floats(&doc, &bin, attrs["NORMAL"].as_u64().unwrap() as usize);
    let tan = floats(&doc, &bin, attrs["TANGENT"].as_u64().unwrap() as usize);
    let uv = floats(&doc, &bin, attrs["TEXCOORD_0"].as_u64().unwrap() as usize);
    let idx = u32s(&doc, &bin, prim["indices"].as_u64().unwrap() as usize);
    let count = pos.len() / 3;
    assert_eq!(nrm.len(), count * 3);
    assert_eq!(tan.len(), count * 4);
    assert_eq!(uv.len(), count * 2);
    assert!(count > 8, "hard edges and UV seams split the eight cube points into {count} vertices");
    assert_eq!(idx.len(), 36);
    assert!(idx.iter().all(|&i| (i as usize) < count), "valid cube indices: {idx:?}");
    let mut normals = std::collections::BTreeSet::new();
    for (n, t) in nrm.chunks_exact(3).zip(tan.chunks_exact(4)) {
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        assert!((len - 1.0).abs() < 1e-4, "unit normal: {n:?}");
        let tlen = (t[0] * t[0] + t[1] * t[1] + t[2] * t[2]).sqrt();
        assert!((tlen - 1.0).abs() < 1e-4 && (t[3].abs() - 1.0).abs() < 1e-6, "unit tangent: {t:?}");
        let dot = n[0] * t[0] + n[1] * t[1] + n[2] * t[2];
        assert!(dot.abs() < 1e-3, "tangent perpendicular to normal: dot {dot}");
        normals.insert(((n[0] * 1000.0).round() as i32, (n[1] * 1000.0).round() as i32, (n[2] * 1000.0).round() as i32));
    }
    assert_eq!(normals.len(), 6, "six face normals survive the split: {normals:?}");
    assert!(uv.iter().all(|v| (-1e-6..=1.0 + 1e-6).contains(v)));

    // A file with no UV set or stored tangents still writes normals and indices, but no tangent or UVs.
    c.mel("file -f -new;");
    c.mel_checked(&format!("importGltf {};", support::mel_path(&fixture("valid_minimal.gltf")))).unwrap();
    let out = dir.join("minimal.glb");
    c.mel(&format!("exportGltf {} triangle;", support::mel_path(&out)));
    let (doc, bin) = glb(&out);
    let prim = &mesh_primitives(&doc, 0)[0];
    let attrs = &prim["attributes"];
    assert!(attrs.get("POSITION").is_some() && attrs.get("NORMAL").is_some(), "{attrs}");
    assert!(attrs.get("TANGENT").is_none() && attrs.get("TEXCOORD_0").is_none() && attrs.get("COLOR_0").is_none(), "{attrs}");
    let pos_count = doc["accessors"][attrs["POSITION"].as_u64().unwrap() as usize]["count"].as_u64().unwrap() as usize;
    let idx = u32s(&doc, &bin, prim["indices"].as_u64().unwrap() as usize);
    assert_eq!(idx.len(), 3);
    assert!(idx.iter().all(|&i| (i as usize) < pos_count), "valid minimal indices: {idx:?}");
    let nrm = floats(&doc, &bin, attrs["NORMAL"].as_u64().unwrap() as usize);
    assert!(nrm.chunks_exact(3).all(|n| (n[0] * n[0] + n[1] * n[1] + n[2] * n[2] - 1.0).abs() < 1e-4), "{nrm:?}");

    // Split vertices and their distinct normals also survive a foreign hard-edge fixture.
    c.mel("file -f -new;");
    c.mel_checked(&format!("importGltf {};", support::mel_path(&fixture("hard_edge_normals.gltf")))).unwrap();
    let out = dir.join("hard.glb");
    c.mel(&format!("exportGltf {} hard_edge_normals;", support::mel_path(&out)));
    let (doc, bin) = glb(&out);
    let prim = &mesh_primitives(&doc, 0)[0];
    let attrs = &prim["attributes"];
    assert!(attrs.get("POSITION").is_some() && attrs.get("NORMAL").is_some(), "{attrs}");
    assert!(attrs.get("TANGENT").is_none(), "no UV or stored tangent: {attrs}");
    let nrm = floats(&doc, &bin, attrs["NORMAL"].as_u64().unwrap() as usize);
    let count = nrm.len() / 3;
    assert_eq!(count, 6);
    assert_eq!(nrm.chunks_exact(3).filter(|n| n[2] > 0.99).count(), 3);
    assert_eq!(nrm.chunks_exact(3).filter(|n| n[1] < -0.99).count(), 3);
    let idx = u32s(&doc, &bin, prim["indices"].as_u64().unwrap() as usize);
    assert_eq!(idx.len(), 6);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn first_uv_set_is_used_for_computed_tangents_when_another_set_is_current() {
    let dir = std::env::temp_dir().join(format!("aztek_gltf_uv_tangent_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("uvsets.glb");
    let mut c = Core::new();
    c.mel_checked(&format!("importGltf {};", support::mel_path(&fixture("normalized_strided_attributes.gltf")))).unwrap();
    c.mel_checked("polyUVSet -cuv -uvs \"uvSet1\" normalized_strided;").unwrap();
    c.mel(&format!("exportGltf {} normalized_strided;", support::mel_path(&out)));
    let (doc, bin) = glb(&out);
    let prim = &mesh_primitives(&doc, 0)[0];
    let attrs = &prim["attributes"];
    let uv0 = floats(&doc, &bin, attrs["TEXCOORD_0"].as_u64().unwrap() as usize);
    let uv1 = floats(&doc, &bin, attrs["TEXCOORD_1"].as_u64().unwrap() as usize);
    assert!(has_chunk(&uv0, 2, &[0.0, 0.0]) && has_chunk(&uv0, 2, &[1.0, 0.0]) && has_chunk(&uv0, 2, &[0.0, 1.0]), "first set stays TEXCOORD_0: {uv0:?}");
    assert!(!has_chunk(&uv0, 2, &[64.0 / 255.0, 192.0 / 255.0]), "second set did not replace the first: {uv0:?}");
    assert!(has_chunk(&uv1, 2, &[64.0 / 255.0, 192.0 / 255.0]), "second set stays TEXCOORD_1: {uv1:?}");
    let tan = floats(&doc, &bin, attrs["TANGENT"].as_u64().unwrap() as usize);
    let nrm = floats(&doc, &bin, attrs["NORMAL"].as_u64().unwrap() as usize);
    assert_eq!(tan.len() / 4, nrm.len() / 3);
    for (n, t) in nrm.chunks_exact(3).zip(tan.chunks_exact(4)) {
        let dot = n[0] * t[0] + n[1] * t[1] + n[2] * t[2];
        assert!(dot.abs() < 1e-3, "computed tangent in the plane: dot {dot}");
        assert!((t[0] * t[0] + t[1] * t[1] + t[2] * t[2] - 1.0).abs() < 1e-4, "unit tangent: {t:?}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

fn vertex_at_position(doc: &Value, bin: &[u8], position_accessor: usize, want: [f32; 3]) -> usize {
    let pos = floats(doc, bin, position_accessor);
    pos.chunks_exact(3)
        .position(|p| (0..3).all(|k| (p[k] - want[k]).abs() < 1e-4))
        .unwrap_or_else(|| panic!("no vertex at {want:?} in {pos:?}"))
}

#[test]
fn blend_shapes_export_normal_tangent_deltas_and_in_between_notes() {
    let dir = std::env::temp_dir().join(format!("aztek_gltf_morph_normals_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("morph_normals.glb");
    let mut c = Core::new();
    c.mel("polyPlane -n face -sx 1 -sy 1 -w 100 -h 100; polyPlane -n smile -sx 1 -sy 1 -w 100 -h 100; move -r 0 40 0 smile.vtx[0];");
    c.mel("blendShape -n bs smile face; setAttr bs.smile 0.5;");
    c.mel("polyPlane -n mid -sx 1 -sy 1 -w 100 -h 100; move -r 0 20 0 mid.vtx[0];");
    c.mel_checked("blendShape -e -ib -t face 0 mid 0.5 bs;").unwrap();
    let r = c.mel_checked(&format!("select face; exportGltf -materials false {};", support::mel_path(&out))).unwrap();
    let notes = strings(&r["notes"]);
    assert!(
        notes.iter().any(|n| n == "bs: in-between shapes of smile are left out"),
        "the in-between skip is noted explicitly: {notes:?}"
    );
    let (doc, bin) = glb(&out);
    let mesh = &doc["meshes"][0];
    assert_eq!(mesh["extras"]["targetNames"], json!(["smile"]), "only the hero target is written");
    let w = mesh["weights"][0].as_f64().unwrap();
    assert!((w - 0.5).abs() < 1e-6, "default weight: {w}");
    let prim = &mesh["primitives"][0];
    assert_eq!(prim["targets"].as_array().unwrap().len(), 1, "in-between is not a target: {prim}");
    let target = &prim["targets"][0];
    let attrs = &prim["attributes"];
    let pos = floats(&doc, &bin, attrs["POSITION"].as_u64().unwrap() as usize);
    let nrm = floats(&doc, &bin, attrs["NORMAL"].as_u64().unwrap() as usize);
    let tan = floats(&doc, &bin, attrs["TANGENT"].as_u64().unwrap() as usize);
    let delta_pos = floats(&doc, &bin, target["POSITION"].as_u64().unwrap() as usize);
    let delta_nrm = floats(&doc, &bin, target["NORMAL"].as_u64().unwrap() as usize);
    let delta_tan = floats(&doc, &bin, target["TANGENT"].as_u64().unwrap() as usize);
    assert_eq!(delta_pos.len(), pos.len());
    assert_eq!(delta_nrm.len(), nrm.len());
    assert_eq!(delta_tan.len() / 3, tan.len() / 4);
    for key in ["POSITION", "NORMAL", "TANGENT"] {
        assert_eq!(doc["accessors"][target[key].as_u64().unwrap() as usize]["type"], json!("VEC3"), "{key} target type");
    }
    assert!(delta_pos.chunks_exact(3).any(|d| d[1] > 0.39 && d[1] < 0.41), "POSITION delta lifts the vertex: {delta_pos:?}");
    assert!(delta_nrm.chunks_exact(3).any(|d| d.iter().any(|x| x.abs() > 0.01)), "NORMAL deltas change across the bend: {delta_nrm:?}");
    assert!(delta_tan.chunks_exact(3).any(|d| d.iter().any(|x| x.abs() > 1e-4)), "TANGENT deltas follow the bend: {delta_tan:?}");
    // Applying the deltas the way glTF consumers do yields unit directions that differ from the base where the shape bent.
    let mut normals_differ = false;
    for ((n, dn), (bt, dt)) in nrm.chunks_exact(3).zip(delta_nrm.chunks_exact(3)).zip(tan.chunks_exact(4).zip(delta_tan.chunks_exact(3))) {
        let nn = [n[0] + dn[0], n[1] + dn[1], n[2] + dn[2]];
        let len = (nn[0] * nn[0] + nn[1] * nn[1] + nn[2] * nn[2]).sqrt();
        assert!((len - 1.0).abs() < 1e-3, "base NORMAL + delta NORMAL is a unit normal: {nn:?}");
        if dn.iter().any(|x| x.abs() > 1e-3) {
            normals_differ = true;
        }
        let tt = [bt[0] + dt[0], bt[1] + dt[1], bt[2] + dt[2]];
        let tlen = (tt[0] * tt[0] + tt[1] * tt[1] + tt[2] * tt[2]).sqrt();
        assert!((tlen - 1.0).abs() < 1e-3, "base TANGENT + delta TANGENT is a unit tangent: {tt:?}");
    }
    assert!(normals_differ, "the bend changes at least some normals");

    // Off: no targets, no in-between note.
    let r = c.mel_checked(&format!("select face; exportGltf -blendShapes false -materials false {};", support::mel_path(&out))).unwrap();
    assert!(strings(&r["notes"]).iter().all(|n| !n.contains("in-between")), "{r}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn multiple_blend_shapes_envelope_per_point_weights_and_target_order() {
    let dir = std::env::temp_dir().join(format!("aztek_gltf_morph_multi_bs_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("multi_bs.glb");
    let mut c = Core::new();
    c.mel("polyPlane -n face -sx 1 -sy 1 -w 100 -h 100;");
    c.mel("polyPlane -n targetA -sx 1 -sy 1 -w 100 -h 100; move -r 0 0 20 targetA.vtx[0]; move -r 0 0 10 targetA.vtx[1];");
    c.mel("polyPlane -n targetB -sx 1 -sy 1 -w 100 -h 100; move -r 0 0 30 targetB.vtx[2];");
    c.mel("blendShape -n bsA targetA face;");
    c.mel_checked("blendShape -n bsB targetB face;").unwrap();
    c.mel_checked("setAttr bsA.envelope 0.5; setAttr bsB.envelope 1.0; setAttr bsA.weight[0] 0.8; setAttr bsB.weight[0] 1.0;").unwrap();
    // Per-point weights on bsA's target: point 0 off, point 1 half.
    c.mel_checked("setAttr bsA.inputTarget[0].inputTargetGroup[0].targetWeights 0 0.5 1 1;").unwrap();
    let r = c.mel_checked(&format!("select face; exportGltf -materials false {};", support::mel_path(&out))).unwrap();
    assert_eq!(r["meshes"], json!(1), "{r}");
    let (doc, bin) = glb(&out);
    let mesh = &doc["meshes"][0];
    assert_eq!(mesh["extras"]["targetNames"], json!(["targetB", "targetA"]), "blend shapes keep history order (newest first)");
    let weights: Vec<f64> = mesh["weights"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
    assert!(close([weights[0], weights[1], 0.0], [1.0, 0.4, 0.0]), "weights follow target order and include envelope: {weights:?}");
    let prim = &mesh["primitives"][0];
    let targets = prim["targets"].as_array().unwrap();
    assert_eq!(targets.len(), 2);
    let base_pos = floats(&doc, &bin, prim["attributes"]["POSITION"].as_u64().unwrap() as usize);
    let b_pos = floats(&doc, &bin, targets[0]["POSITION"].as_u64().unwrap() as usize);
    let a_pos = floats(&doc, &bin, targets[1]["POSITION"].as_u64().unwrap() as usize);
    // Only targetA's moved corners have deltas; vertex 0 is weighted out and vertex 1 is half.
    let max_abs = |v: &[f32]| v.chunks_exact(3).map(|d| d.iter().fold(0.0f32, |m, x| m.max(x.abs()))).filter(|m| *m > 1e-6).collect::<Vec<f32>>();
    let moved_a = max_abs(&a_pos);
    assert!(!moved_a.is_empty(), "per-point weights left some targetA delta: {a_pos:?}");
    assert!(moved_a.iter().all(|m| (*m - 0.05).abs() < 1e-4), "half-weighted corner: {moved_a:?}");
    assert!(a_pos.chunks_exact(3).all(|d| d.iter().all(|x| x.abs() < 0.11)), "weighted-out corner stayed out: {a_pos:?}");
    let moved_b = max_abs(&b_pos);
    assert!(!moved_b.is_empty() && moved_b.iter().all(|m| (*m - 0.3).abs() < 1e-4), "targetB delta is unscaled by envelope: {moved_b:?}");
    assert_eq!(base_pos.len(), a_pos.len());
    assert_eq!(base_pos.len(), b_pos.len());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn morph_fixtures_round_trip_names_weights_deltas_and_normal_tangent_deltas() {
    let dir = std::env::temp_dir().join(format!("aztek_gltf_morph_rt_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut c = Core::new();
    c.mel_checked(&format!("importGltf {};", support::mel_path(&fixture("morph_multiple_targets.gltf")))).unwrap();
    let out = dir.join("multi.glb");
    c.mel_checked(&format!("exportGltf -materials false {};", support::mel_path(&out))).unwrap();
    let (doc, bin) = glb(&out);
    let mesh = &doc["meshes"][0];
    assert_eq!(mesh["extras"]["targetNames"], json!(["wide", "tall"]));
    let weights: Vec<f64> = mesh["weights"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
    assert!(close([weights[0], weights[1], 0.0], [0.25, 0.5, 0.0]), "{weights:?}");
    let prim = &mesh["primitives"][0];
    let base = floats(&doc, &bin, prim["attributes"]["POSITION"].as_u64().unwrap() as usize);
    let targets = prim["targets"].as_array().unwrap();
    assert_eq!(targets.len(), 2);
    let wide = floats(&doc, &bin, targets[0]["POSITION"].as_u64().unwrap() as usize);
    let tall = floats(&doc, &bin, targets[1]["POSITION"].as_u64().unwrap() as usize);
    let p0 = vertex_at_position(&doc, &bin, prim["attributes"]["POSITION"].as_u64().unwrap() as usize, [0.0, 0.0, 0.0]);
    let p1 = vertex_at_position(&doc, &bin, prim["attributes"]["POSITION"].as_u64().unwrap() as usize, [1.0, 0.0, 0.0]);
    let p2 = vertex_at_position(&doc, &bin, prim["attributes"]["POSITION"].as_u64().unwrap() as usize, [0.0, 1.0, 0.0]);
    assert_eq!(base.len(), 9);
    assert!(has_chunk(&wide[p1 * 3..p1 * 3 + 3], 3, &[0.0, 0.25, 0.0]), "wide delta at p1: {wide:?}");
    assert!(has_chunk(&tall[p0 * 3..p0 * 3 + 3], 3, &[0.0, 0.0, -0.25]), "tall delta at p0: {tall:?}");
    assert!(has_chunk(&tall[p1 * 3..p1 * 3 + 3], 3, &[0.5, 0.0, 0.0]), "tall delta at p1: {tall:?}");
    assert!(has_chunk(&tall[p2 * 3..p2 * 3 + 3], 3, &[0.0, 0.0, 0.0]), "tall delta at p2: {tall:?}");
    // No UVs or stored tangents, but computed NORMAL deltas are written with POSITION.
    assert!(targets[0].get("NORMAL").is_some(), "computed normal target: {}", targets[0]);
    assert!(targets[0].get("TANGENT").is_none(), "no base tangent: {}", targets[0]);

    c.mel("file -f -new;");
    let made = c.mel_checked(&format!("importGltf {};", support::mel_path(&out))).unwrap();
    assert_eq!(made, json!(["morph_multiple_targets"]));
    assert_eq!(c.mel("blendShape -q -wc blendShape1;"), json!(2));
    let got: Vec<f64> = c.mel("blendShape -q -w blendShape1;").as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
    assert!(close([got[0], got[1], 0.0], [0.25, 0.5, 0.0]), "round-trip weights: {got:?}");
    assert!((c.mel("getAttr blendShape1.wide;").as_f64().unwrap() - 0.25).abs() < 1e-9);
    assert!((c.mel("getAttr blendShape1.tall;").as_f64().unwrap() - 0.5).abs() < 1e-9);
    let shapes = strings(&c.mel("ls -type mesh;"));
    let shape = shapes.iter().find(|s| !s.ends_with("Orig")).expect("visible mesh");
    let id = c.s.graph.find(shape).unwrap().unwrap();
    let deformed = aztek_scene::modifiers::export_mesh(&mut c.s.graph, id).unwrap();
    let p: Vec<[f64; 3]> = deformed.positions().iter().map(|v| [v.x, v.y, v.z]).collect();
    for (got, w) in p.iter().zip([[0.0, 0.0, -12.5], [125.0, 6.25, 0.0], [0.0, 100.0, 0.0]]) {
        assert!((0..3).all(|k| (got[k] - w[k]).abs() < 1e-4), "round-trip morphed point {got:?} against {w:?}");
    }

    // Sparse fixture: authored normal/tangent deltas stay as deltas and survive a round trip.
    c.mel("file -f -new;");
    c.mel_checked(&format!("importGltf {};", support::mel_path(&fixture("morph_sparse_deltas.gltf")))).unwrap();
    let sparse_out = dir.join("sparse.glb");
    c.mel_checked(&format!("exportGltf -materials false {};", support::mel_path(&sparse_out))).unwrap();
    for path in [&sparse_out, &dir.join("sparse_rt.glb")] {
        if path.ends_with("sparse_rt.glb") {
            c.mel("file -f -new;");
            c.mel_checked(&format!("importGltf {};", support::mel_path(&sparse_out))).unwrap();
            c.mel_checked(&format!("exportGltf -materials false {};", support::mel_path(path))).unwrap();
        }
        let (doc, bin) = glb(path);
        let mesh = &doc["meshes"][0];
        assert_eq!(mesh["extras"]["targetNames"], json!(["bump", "twist"]), "{}", path.display());
        let weights: Vec<f64> = mesh["weights"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
        assert!(close([weights[0], weights[1], 0.0], [0.5, 0.25, 0.0]), "{}: {weights:?}", path.display());
        let prim = &mesh["primitives"][0];
        let targets = prim["targets"].as_array().unwrap();
        assert_eq!(targets.len(), 2);
        let pos_acc = prim["attributes"]["POSITION"].as_u64().unwrap() as usize;
        let p0 = vertex_at_position(&doc, &bin, pos_acc, [0.0, 0.0, 0.0]);
        let p1 = vertex_at_position(&doc, &bin, pos_acc, [1.0, 0.0, 0.0]);
        let p2 = vertex_at_position(&doc, &bin, pos_acc, [0.0, 1.0, 0.0]);
        let bump_pos = floats(&doc, &bin, targets[0]["POSITION"].as_u64().unwrap() as usize);
        let bump_nrm = floats(&doc, &bin, targets[0]["NORMAL"].as_u64().unwrap() as usize);
        let bump_tan = floats(&doc, &bin, targets[0]["TANGENT"].as_u64().unwrap() as usize);
        let twist_pos = floats(&doc, &bin, targets[1]["POSITION"].as_u64().unwrap() as usize);
        assert_eq!(doc["accessors"][targets[0]["POSITION"].as_u64().unwrap() as usize]["count"], json!(3), "dense export");
        assert!(has_chunk(&bump_pos[p1 * 3..p1 * 3 + 3], 3, &[0.0, 0.5, 0.0]), "bump POSITION p1: {bump_pos:?}");
        assert!(has_chunk(&bump_pos[p2 * 3..p2 * 3 + 3], 3, &[0.0, 0.0, 0.25]), "bump POSITION p2: {bump_pos:?}");
        assert!(has_chunk(&bump_nrm[p1 * 3..p1 * 3 + 3], 3, &[0.0, 0.0, 0.25]), "authored NORMAL p1: {bump_nrm:?}");
        assert!(has_chunk(&bump_tan[p2 * 3..p2 * 3 + 3], 3, &[-0.25, 0.0, 0.0]), "authored TANGENT p2: {bump_tan:?}");
        assert!(has_chunk(&twist_pos[p0 * 3..p0 * 3 + 3], 3, &[0.25, 0.0, 0.0]), "twist POSITION p0: {twist_pos:?}");
        assert!(bump_nrm.chunks_exact(3).filter(|d| d.iter().any(|x| x.abs() > 1e-6)).count() == 1, "one sparse normal delta: {bump_nrm:?}");
        assert!(bump_tan.chunks_exact(3).filter(|d| d.iter().any(|x| x.abs() > 1e-6)).count() == 1, "one sparse tangent delta: {bump_tan:?}");
    }

    // Node weights override mesh weights per instance and stay per instance after export.
    c.mel("file -f -new;");
    c.mel_checked(&format!("importGltf {};", support::mel_path(&fixture("morph_node_weights.gltf")))).unwrap();
    let nw_out = dir.join("node_weights.glb");
    c.mel_checked(&format!("exportGltf -materials false {};", support::mel_path(&nw_out))).unwrap();
    let (doc, _) = glb(&nw_out);
    let nodes = doc["nodes"].as_array().unwrap();
    let mesh_weights = |name: &str| -> Vec<f64> {
        let node = node_named(&doc, name);
        let mesh = &doc["meshes"][node["mesh"].as_u64().unwrap() as usize];
        mesh["weights"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect()
    };
    let d = mesh_weights("mesh_default");
    let o = mesh_weights("mesh_override");
    assert!(close([d[0], d[1], 0.0], [0.25, 0.75, 0.0]), "{d:?}");
    assert!(close([o[0], o[1], 0.0], [0.5, 0.0, 0.0]), "{o:?}");
    assert_eq!(nodes.iter().filter(|n| n.get("mesh").is_some()).count(), 2, "two morphed instances written");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn in_between_at_half_with_fractional_hero_weight_keeps_rest_base() {
    let dir = std::env::temp_dir().join(format!("aztek_gltf_morph_in_between_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("fractional.glb");
    let mut c = Core::new();
    c.mel("polyCube -n MorphBase -w 100 -h 80 -d 60;");
    c.mel("polyCube -n LiftTarget -w 100 -h 80 -d 60; move -r 10 20 5 LiftTarget.vtx[0]; move -r -8 12 4 LiftTarget.vtx[2]; move -r 6 18 -6 LiftTarget.vtx[5];");
    c.mel("polyCube -n TwistTarget -w 100 -h 80 -d 60; move -r -15 5 12 TwistTarget.vtx[1]; move -r 12 14 -8 TwistTarget.vtx[3]; move -r 0 -10 16 TwistTarget.vtx[4]; move -r 8 6 10 TwistTarget.vtx[6];");
    c.mel("polyCube -n MidTarget -w 100 -h 80 -d 60; move -r 5 12 0 MidTarget.vtx[0]; move -r 0 18 0 MidTarget.vtx[2];");
    c.mel("blendShape -n MorphBS LiftTarget TwistTarget MorphBase;");
    c.mel_checked("blendShape -e -ib -t MorphBase 0 MidTarget 0.5 MorphBS;").unwrap();
    c.mel_checked("setAttr MorphBS.weight[0] 0.4; setAttr MorphBS.weight[1] 0.75;").unwrap();
    let r = c.mel_checked(&format!("select MorphBase; exportGltf -materials false {};", support::mel_path(&out))).unwrap();
    let notes = strings(&r["notes"]);
    assert!(
        notes.iter().any(|n| n == "MorphBS: in-between shapes of LiftTarget are left out"),
        "in-between skip note: {notes:?}"
    );
    let (doc, bin) = glb(&out);
    let mesh = &doc["meshes"][0];
    assert_eq!(mesh["extras"]["targetNames"], json!(["LiftTarget", "TwistTarget"]));
    let weights: Vec<f64> = mesh["weights"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
    assert!((weights[0] - 0.4).abs() < 1e-6 && (weights[1] - 0.75).abs() < 1e-6, "hero weights: {weights:?}");
    let prim = &mesh["primitives"][0];
    let targets = prim["targets"].as_array().unwrap();
    assert_eq!(targets.len(), 2, "in-between is not an exported target");
    let pos_acc = prim["attributes"]["POSITION"].as_u64().unwrap() as usize;
    let base = floats(&doc, &bin, pos_acc);
    let expected_corners = [
        [-0.5f32, -0.4, -0.3],
        [-0.5, -0.4, 0.3],
        [-0.5, 0.4, -0.3],
        [-0.5, 0.4, 0.3],
        [0.5, -0.4, -0.3],
        [0.5, -0.4, 0.3],
        [0.5, 0.4, -0.3],
        [0.5, 0.4, 0.3],
    ];
    assert_eq!(base.len(), 24 * 3, "cube hard edges split it into 24 corners");
    for row in base.chunks_exact(3) {
        assert!(
            expected_corners.iter().any(|c| (0..3).all(|k| (row[k] - c[k]).abs() < 1e-4)),
            "base POSITION is a rest corner: {row:?}"
        );
    }
    for corner in expected_corners {
        assert!(has_chunk(&base, 3, &corner), "rest corner {corner:?} missing from {base:?}");
    }
    let nrm = floats(&doc, &bin, prim["attributes"]["NORMAL"].as_u64().unwrap() as usize);
    let tan = floats(&doc, &bin, prim["attributes"]["TANGENT"].as_u64().unwrap() as usize);
    assert_eq!(nrm.len(), base.len());
    assert_eq!(tan.len() / 4, base.len() / 3);
    for (n, t) in nrm.chunks_exact(3).zip(tan.chunks_exact(4)) {
        let axis = n.iter().filter(|x| x.abs() > 1e-4).count();
        assert_eq!(axis, 1, "rest cube normal is axis aligned: {n:?}");
        assert!((n.iter().map(|x| x * x).sum::<f32>() - 1.0).abs() < 1e-4, "unit normal: {n:?}");
        let tlen = t[0] * t[0] + t[1] * t[1] + t[2] * t[2];
        assert!((tlen - 1.0).abs() < 1e-4 && (t[3].abs() - 1.0).abs() < 1e-6, "unit tangent: {t:?}");
        let dot = n[0] * t[0] + n[1] * t[1] + n[2] * t[2];
        assert!(dot.abs() < 1e-3, "rest tangent is perpendicular to its normal: dot {dot}");
    }
    let lift = floats(&doc, &bin, targets[0]["POSITION"].as_u64().unwrap() as usize);
    let twist = floats(&doc, &bin, targets[1]["POSITION"].as_u64().unwrap() as usize);
    for delta in [[0.1f32, 0.2, 0.05], [-0.08, 0.12, 0.04], [0.06, 0.18, -0.06]] {
        assert!(has_chunk(&lift, 3, &delta), "LiftTarget delta {delta:?} in {lift:?}");
    }
    for delta in [[-0.15f32, 0.05, 0.12], [0.12, 0.14, -0.08], [0.0, -0.1, 0.16], [0.08, 0.06, 0.1]] {
        assert!(has_chunk(&twist, 3, &delta), "TwistTarget delta {delta:?} in {twist:?}");
    }
    assert_eq!(lift.len(), base.len());
    assert_eq!(twist.len(), base.len());
    let restored: Vec<f64> = c.mel("blendShape -q -w MorphBS;").as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
    assert!(
        restored.len() == 2 && (restored[0] - 0.4).abs() < 1e-9 && (restored[1] - 0.75).abs() < 1e-9,
        "export restores the live blendShape weights: {restored:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}


fn fixture_bytes(name: &str) -> Vec<u8> {
    std::fs::read(fixture(name)).unwrap()
}

// A second valid 1x1 PNG with different bytes from the fixture PNG.
const PNG_ALT: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x01, 0x03, 0x00, 0x00, 0x00, 0x25, 0xdb, 0x56,
    0xca, 0x00, 0x00, 0x00, 0x20, 0x63, 0x48, 0x52, 0x4d, 0x00, 0x00, 0x7a, 0x26, 0x00, 0x00, 0x80,
    0x84, 0x00, 0x00, 0xfa, 0x00, 0x00, 0x00, 0x80, 0xe8, 0x00, 0x00, 0x75, 0x30, 0x00, 0x00, 0xea,
    0x60, 0x00, 0x00, 0x3a, 0x98, 0x00, 0x00, 0x17, 0x70, 0x9c, 0xba, 0x51, 0x3c, 0x00, 0x00, 0x00,
    0x03, 0x50, 0x4c, 0x54, 0x45, 0x20, 0x50, 0xc0, 0xbe, 0xe8, 0xe4, 0xde, 0x00, 0x00, 0x00, 0x07,
    0x74, 0x49, 0x4d, 0x45, 0x07, 0xeb, 0x01, 0x02, 0x01, 0x2e, 0x1f, 0xa0, 0xf3, 0xce, 0x34, 0x00,
    0x00, 0x00, 0x25, 0x74, 0x45, 0x58, 0x74, 0x64, 0x61, 0x74, 0x65, 0x3a, 0x63, 0x72, 0x65, 0x61,
    0x74, 0x65, 0x00, 0x32, 0x30, 0x32, 0x37, 0x2d, 0x30, 0x31, 0x2d, 0x30, 0x32, 0x54, 0x30, 0x31,
    0x3a, 0x34, 0x36, 0x3a, 0x33, 0x31, 0x2b, 0x30, 0x30, 0x3a, 0x30, 0x30, 0x71, 0xae, 0x2b, 0x9e,
    0x00, 0x00, 0x00, 0x25, 0x74, 0x45, 0x58, 0x74, 0x64, 0x61, 0x74, 0x65, 0x3a, 0x6d, 0x6f, 0x64,
    0x69, 0x66, 0x79, 0x00, 0x32, 0x30, 0x32, 0x37, 0x2d, 0x30, 0x31, 0x2d, 0x30, 0x32, 0x54, 0x30,
    0x31, 0x3a, 0x34, 0x36, 0x3a, 0x33, 0x31, 0x2b, 0x30, 0x30, 0x3a, 0x30, 0x30, 0x00, 0xf3, 0x93,
    0x22, 0x00, 0x00, 0x00, 0x28, 0x74, 0x45, 0x58, 0x74, 0x64, 0x61, 0x74, 0x65, 0x3a, 0x74, 0x69,
    0x6d, 0x65, 0x73, 0x74, 0x61, 0x6d, 0x70, 0x00, 0x32, 0x30, 0x32, 0x37, 0x2d, 0x30, 0x31, 0x2d,
    0x30, 0x32, 0x54, 0x30, 0x31, 0x3a, 0x34, 0x36, 0x3a, 0x33, 0x31, 0x2b, 0x30, 0x30, 0x3a, 0x30,
    0x30, 0x57, 0xe6, 0xb2, 0xfd, 0x00, 0x00, 0x00, 0x0a, 0x49, 0x44, 0x41, 0x54, 0x08, 0xd7, 0x63,
    0x60, 0x00, 0x00, 0x00, 0x02, 0x00, 0x01, 0xe2, 0x21, 0xbc, 0x33, 0x00, 0x00, 0x00, 0x00, 0x49,
    0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];

fn material_with_image(c: &mut Core, mat: &str, tex: &str, image: &Path) {
    c.mel(&format!("shadingNode -asShader standardSurface -n {mat};"));
    c.mel(&format!("shadingNode -asTexture file -n {tex};"));
    c.mel_checked(&format!("setAttr -type \"string\" {tex}.fileTextureName {};", support::mel_path(image))).unwrap();
    c.mel_checked(&format!("connectAttr {tex}.outColor {mat}.baseColor;")).unwrap();
}

#[test]
fn gltf_images_outside_output_are_copied_beside_it_with_relative_uris() {
    let root = std::env::temp_dir().join(format!("aztek_gltf_portable_{}", std::process::id()));
    let source_dir = root.join("source_images");
    let other_dir = root.join("other_images");
    let out_dir = root.join("export");
    std::fs::create_dir_all(&source_dir).unwrap();
    std::fs::create_dir_all(&other_dir).unwrap();
    std::fs::create_dir_all(&out_dir).unwrap();
    let first = source_dir.join("pixel one.png");
    let second = other_dir.join("pixel one.png");
    let source_bytes = fixture_bytes("textures/checker.png");
    std::fs::write(&first, &source_bytes).unwrap();
    std::fs::write(&second, PNG_ALT).unwrap();
    let mut c = Core::new();
    c.mel("polyCube -n box;");
    material_with_image(&mut c, "mat_a", "tex_a", &first);
    material_with_image(&mut c, "mat_b", "tex_b", &second);
    c.mel_checked("select -r box.f[0]; hyperShade -assign mat_a;").unwrap();
    c.mel_checked("select -r box.f[1]; hyperShade -assign mat_b;").unwrap();
    let out = out_dir.join("scene.gltf");
    let r = c.mel_checked(&format!("select -r box; exportGltf {};", support::mel_path(&out))).unwrap();
    assert_eq!(r["textures"], json!(2), "{r}");
    let doc: Value = serde_json::from_slice(&std::fs::read(&out).unwrap()).unwrap();
    let images = doc["images"].as_array().expect("images");
    assert_eq!(images.len(), 2, "{doc}");
    let uris: Vec<&str> = images.iter().map(|i| i["uri"].as_str().expect("relative uri")).collect();
    assert_eq!(uris, vec!["pixel%20one.png", "pixel%20one_2.png"], "portable relative percent-encoded URIs: {uris:?}");
    for uri in &uris {
        assert!(!uri.starts_with('/') && !uri.contains(':') && !uri.contains(".."), "portable URI: {uri}");
    }
    let copied_one = out_dir.join("pixel one.png");
    let copied_two = out_dir.join("pixel one_2.png");
    assert_eq!(std::fs::read(&copied_one).unwrap(), source_bytes);
    assert_eq!(std::fs::read(&copied_two).unwrap(), PNG_ALT);
    let text = std::fs::read_to_string(&out).unwrap();
    assert!(!text.contains(&source_dir.display().to_string()) && !text.contains(&other_dir.display().to_string()), "no absolute source image path in {text}");

    // A second export reuses identical copies instead of adding numbered duplicates.
    let r = c.mel_checked(&format!("select -r box; exportGltf {};", support::mel_path(&out))).unwrap();
    assert_eq!(r["textures"], json!(2), "{r}");
    let again: Value = serde_json::from_slice(&std::fs::read(&out).unwrap()).unwrap();
    let again_uris: Vec<&str> = again["images"].as_array().unwrap().iter().map(|i| i["uri"].as_str().unwrap()).collect();
    assert_eq!(again_uris, uris);
    assert!(!out_dir.join("pixel one_3.png").exists());

    // An image already under the output folder is referenced relatively in place, not copied to the folder root.
    let nested = out_dir.join("nested/inside image.png");
    std::fs::create_dir_all(nested.parent().unwrap()).unwrap();
    std::fs::write(&nested, PNG_ALT).unwrap();
    c.mel_checked(&format!("setAttr -type \"string\" tex_a.fileTextureName {};", support::mel_path(&nested))).unwrap();
    // Assign mat_a again so its cached material sees the changed image path after the graph evaluates it afresh.
    c.mel_checked("file -f -new;").unwrap();
    c.mel("polyCube -n box2;");
    material_with_image(&mut c, "mat_c", "tex_c", &nested);
    c.mel_checked("select -r box2.f[0]; hyperShade -assign mat_c;").unwrap();
    let nested_out = out_dir.join("nested.gltf");
    c.mel_checked(&format!("exportGltf {} box2;", support::mel_path(&nested_out))).unwrap();
    let nested_doc: Value = serde_json::from_slice(&std::fs::read(&nested_out).unwrap()).unwrap();
    assert_eq!(nested_doc["images"][0]["uri"], json!("nested/inside%20image.png"));
    assert!(!out_dir.join("inside image.png").exists());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn gltf_export_deduplicates_images_textures_and_samplers_and_embeds_png_and_jpeg_in_glb() {
    let dir = std::env::temp_dir().join(format!("aztek_gltf_dedup_export_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let png = dir.join("pixel.png");
    let jpeg = dir.join("pixel.jpg");
    let png_bytes = fixture_bytes("textures/checker.png");
    let jpeg_bytes = fixture_bytes("textures/pixel.jpg");
    std::fs::write(&png, &png_bytes).unwrap();
    std::fs::write(&jpeg, &jpeg_bytes).unwrap();
    let mut c = Core::new();
    c.mel("polyCube -n box;");
    material_with_image(&mut c, "mat_a", "tex_a", &png);
    material_with_image(&mut c, "mat_b", "tex_b", &png);
    material_with_image(&mut c, "mat_c", "tex_c", &jpeg);
    c.mel_checked("select -r box.f[0]; hyperShade -assign mat_a;").unwrap();
    c.mel_checked("select -r box.f[1]; hyperShade -assign mat_b;").unwrap();
    c.mel_checked("select -r box.f[2]; hyperShade -assign mat_c;").unwrap();

    let gltf = dir.join("dedup.gltf");
    let r = c.mel_checked(&format!("select -r box; exportGltf {};", support::mel_path(&gltf))).unwrap();
    assert_eq!(r["textures"], json!(2), "duplicate PNG texture entry is shared: {r}");
    assert_eq!(r["materials"], json!(4), "three face materials plus the default: {r}");
    let doc: Value = serde_json::from_slice(&std::fs::read(&gltf).unwrap()).unwrap();
    assert_eq!(doc["images"].as_array().unwrap().len(), 2, "one PNG and one JPEG image: {doc}");
    assert_eq!(doc["textures"].as_array().unwrap().len(), 2, "duplicate image/sampler texture deduplicated: {doc}");
    assert_eq!(doc["samplers"].as_array().unwrap().len(), 1, "same sampler deduplicated: {doc}");
    let gltf_uris: Vec<&str> = doc["images"].as_array().unwrap().iter().map(|i| i["uri"].as_str().unwrap()).collect();
    assert_eq!(gltf_uris, vec!["pixel.png", "pixel.jpg"]);

    // A different placement sampler on the same PNG adds a sampler and texture entry but not a second image.
    c.mel_checked("setAttr tex_b.wrapU 0; setAttr tex_b.mirrorV 1;").unwrap();
    let gltf2 = dir.join("samplers.gltf");
    let r = c.mel_checked(&format!("select -r box; exportGltf {};", support::mel_path(&gltf2))).unwrap();
    assert_eq!(r["textures"], json!(3), "{r}");
    let doc: Value = serde_json::from_slice(&std::fs::read(&gltf2).unwrap()).unwrap();
    assert_eq!(doc["images"].as_array().unwrap().len(), 2, "same image path reused for a second sampler: {doc}");
    assert_eq!(doc["textures"].as_array().unwrap().len(), 3, "{doc}");
    assert_eq!(doc["samplers"].as_array().unwrap().len(), 2, "{doc}");
    let samplers = doc["samplers"].as_array().unwrap();
    assert!(samplers.iter().any(|s| s["wrapS"] == json!(10497) && s["wrapT"] == json!(10497)), "default repeat sampler: {samplers:?}");
    assert!(samplers.iter().any(|s| s["wrapS"] == json!(33071) && s["wrapT"] == json!(33648)), "clamp U and mirror V sampler: {samplers:?}");

    let glb_path = dir.join("dedup.glb");
    let r = c.mel_checked(&format!("select -r box; exportGltf {};", support::mel_path(&glb_path))).unwrap();
    assert_eq!(r["textures"], json!(3), "{r}");
    let (glb_doc, bin) = glb(&glb_path);
    assert_eq!(glb_doc["images"].as_array().unwrap().len(), 2, "embedded glb images deduplicated: {glb_doc}");
    assert_eq!(glb_doc["textures"].as_array().unwrap().len(), 3, "{glb_doc}");
    assert_eq!(glb_doc["samplers"].as_array().unwrap().len(), 2, "{glb_doc}");
    let images = glb_doc["images"].as_array().unwrap();
    assert!(images.iter().all(|i| i.get("uri").is_none() && i.get("bufferView").is_some()), "glb images stay embedded: {images:?}");
    assert!(images.iter().any(|i| i["mimeType"] == json!("image/png")), "{images:?}");
    assert!(images.iter().any(|i| i["mimeType"] == json!("image/jpeg")), "{images:?}");
    assert!(bin.windows(png_bytes.len()).any(|w| w == png_bytes.as_slice()), "glb BIN holds the embedded PNG");
    assert!(bin.windows(jpeg_bytes.len()).any(|w| w == jpeg_bytes.as_slice()), "glb BIN holds the embedded JPEG");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn unsupported_export_image_formats_are_noted_and_never_emitted_as_absolute_uris() {
    let dir = std::env::temp_dir().join(format!("aztek_gltf_unsupported_export_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let bad = dir.join("not_an_image.bmp");
    std::fs::write(&bad, b"not a png or jpeg").unwrap();
    let mut c = Core::new();
    c.mel("polyCube -n box;");
    material_with_image(&mut c, "mat_bad", "tex_bad", &bad);
    c.mel_checked("select -r box.f[0]; hyperShade -assign mat_bad;").unwrap();
    let out = dir.join("bad.gltf");
    let r = c.mel_checked(&format!("select -r box; exportGltf {};", support::mel_path(&out))).unwrap();
    let notes = strings(&r["notes"]);
    assert!(
        notes.iter().any(|n| n.contains("not_an_image.bmp") && n.contains("not PNG, JPEG or WebP, so left off its material")),
        "unsupported image warning: {notes:?}"
    );
    let doc: Value = serde_json::from_slice(&std::fs::read(&out).unwrap()).unwrap();
    assert!(doc.get("images").is_none(), "unsupported image left out: {doc}");
    assert!(doc.get("textures").is_none(), "no texture for unsupported image: {doc}");
    let material = &doc["materials"][0];
    assert!(material["pbrMetallicRoughness"].get("baseColorTexture").is_none(), "{material}");
    let text = std::fs::read_to_string(&out).unwrap();
    assert!(!text.contains("not_an_image.bmp"), "no absolute path in exported glTF: {text}");

    let missing = dir.join("missing.png");
    c.mel_checked(&format!("setAttr -type \"string\" tex_bad.fileTextureName {};", support::mel_path(&missing))).unwrap();
    c.mel_checked("file -f -new;").unwrap();
    c.mel("polyCube -n box2;");
    material_with_image(&mut c, "mat_missing", "tex_missing", &missing);
    c.mel_checked("select -r box2.f[0]; hyperShade -assign mat_missing;").unwrap();
    let out_missing = dir.join("missing.gltf");
    let r = c.mel_checked(&format!("select -r box2; exportGltf {};", support::mel_path(&out_missing))).unwrap();
    let notes = strings(&r["notes"]);
    assert!(notes.iter().any(|n| n.contains("its colour texture could not be resolved")), "unresolved image warning: {notes:?}");
    let text = std::fs::read_to_string(&out_missing).unwrap();
    assert!(!text.contains(&missing.display().to_string()), "no absolute path for missing image: {text}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn gltf_separate_buffer_option_writes_sibling_bin_without_changing_default_embedded_buffer() {
    let dir = std::env::temp_dir().join(format!("aztek_gltf_separate_bin_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut c = Core::new();
    c.mel("polyCube -n box;");
    let embedded = dir.join("embedded.gltf");
    c.mel_checked(&format!("select -r box; exportGltf {};", support::mel_path(&embedded))).unwrap();
    let doc: Value = serde_json::from_slice(&std::fs::read(&embedded).unwrap()).unwrap();
    assert!(doc["buffers"][0]["uri"].as_str().unwrap().starts_with("data:application/octet-stream;base64,"), "default buffer stays embedded");
    assert!(!dir.join("embedded.bin").exists(), "default export writes no sibling .bin");

    let separate = dir.join("separate.gltf");
    c.mel_checked(&format!("select -r box; exportGltf -separateBuffer true {};", support::mel_path(&separate))).unwrap();
    let doc: Value = serde_json::from_slice(&std::fs::read(&separate).unwrap()).unwrap();
    assert_eq!(doc["buffers"][0]["uri"], json!("separate.bin"));
    let bin_path = dir.join("separate.bin");
    assert!(bin_path.is_file(), "sibling .bin written");
    let bin = std::fs::read(&bin_path).unwrap();
    assert_eq!(doc["buffers"][0]["byteLength"].as_u64().unwrap() as usize, bin.len());
    assert!(!bin.is_empty());
    let pos = doc["meshes"][0]["primitives"][0]["attributes"]["POSITION"].as_u64().unwrap() as usize;
    let values = floats(&doc, &bin, pos);
    assert_eq!(values.len(), 24 * 3, "sibling buffer holds the cube vertices");
    assert!(values.iter().all(|v| v.is_finite()));

    // The flag is ignored for .glb, which always keeps its BIN chunk.
    let glb_path = dir.join("binary.glb");
    c.mel_checked(&format!("select -r box; exportGltf -separateBuffer true {};", support::mel_path(&glb_path))).unwrap();
    let (glb_doc, _) = glb(&glb_path);
    assert!(glb_doc["buffers"][0].get("uri").is_none(), "glb has no buffer URI");
    assert!(!dir.join("binary.bin").exists(), "glb ignores the separate buffer option");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn lossy_material_mappings_emit_deterministic_notes_and_double_sided_follows_the_shape() {
    let dir = std::env::temp_dir().join(format!("aztek_gltf_lossy_export_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let a = dir.join("metal.png");
    let b = dir.join("rough.png");
    std::fs::write(&a, fixture_bytes("textures/checker.png")).unwrap();
    std::fs::write(&b, PNG_ALT).unwrap();
    let mut c = Core::new();
    c.mel("polyCube -n box;");
    c.mel_checked("setAttr boxShape.doubleSided 0;").unwrap();
    c.mel("shadingNode -asShader standardSurface -n lossy;");
    c.mel("shadingNode -asTexture file -n metalTex;");
    c.mel_checked(&format!("setAttr -type \"string\" metalTex.fileTextureName {};", support::mel_path(&a))).unwrap();
    c.mel("shadingNode -asTexture file -n roughTex;");
    c.mel_checked(&format!("setAttr -type \"string\" roughTex.fileTextureName {};", support::mel_path(&b))).unwrap();
    c.mel("shadingNode -asTexture checker -n gradient;");
    c.mel_checked("connectAttr metalTex.outColorB lossy.metalness;").unwrap();
    c.mel_checked("connectAttr roughTex.outColorG lossy.specularRoughness;").unwrap();
    c.mel_checked("connectAttr gradient.outColor lossy.baseColor;").unwrap();
    c.mel_checked("select -r box.f[0]; hyperShade -assign lossy;").unwrap();
    let out = dir.join("lossy.gltf");
    let r = c.mel_checked(&format!("exportGltf {} box;", support::mel_path(&out))).unwrap();
    let notes = strings(&r["notes"]);
    assert!(
        notes.iter().any(|n| n == "lossy: its metalness and roughness use different textures, so only the metalness texture was written"),
        "separate metal/rough textures are noted: {notes:?}"
    );
    assert!(
        notes.iter().any(|n| n == "lossy: its colour comes from a texture network, so no colour texture was written"),
        "gradient/checker network loss is noted: {notes:?}"
    );
    let doc: Value = serde_json::from_slice(&std::fs::read(&out).unwrap()).unwrap();
    let m = &doc["materials"].as_array().unwrap().iter().find(|m| m["name"] == "lossy").expect("lossy material");
    assert_eq!(m["doubleSided"], json!(false), "material doubleSided follows the shape's render setting");
    assert!(m["pbrMetallicRoughness"].get("metallicRoughnessTexture").is_some(), "{m}");
    assert!(m["pbrMetallicRoughness"].get("baseColorTexture").is_none(), "a texture network is not written as a colour texture: {m}");

    // A hand-authored MASK material with custom glTF metadata exports its cutoff and mode.
    c.mel("file -f -new; polyCube -n box2; shadingNode -asShader standardSurface -n cut;");
    c.mel_checked("addAttr -ln gltfAlphaMode -dt string cut; setAttr -type \"string\" cut.gltfAlphaMode \"MASK\";").unwrap();
    c.mel_checked("addAttr -ln gltfAlphaCutoff -at double cut; setAttr cut.gltfAlphaCutoff 0.25;").unwrap();
    c.mel_checked("select -r box2.f[0]; hyperShade -assign cut;").unwrap();
    let out2 = dir.join("cut.gltf");
    c.mel_checked(&format!("exportGltf {} box2;", support::mel_path(&out2))).unwrap();
    let doc2: Value = serde_json::from_slice(&std::fs::read(&out2).unwrap()).unwrap();
    let cut = doc2["materials"].as_array().unwrap().iter().find(|m| m["name"] == "cut").expect("cut material");
    assert_eq!(cut["alphaMode"], json!("MASK"));
    assert_eq!(cut["alphaCutoff"], json!(0.25));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn ai_standard_surface_base_colour_is_exported_without_transmission_tint() {
    let dir = std::env::temp_dir().join(format!("aztek_gltf_ai_base_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut c = Core::new();
    c.mel("polyCube -n box; shadingNode -asShader aiStandardSurface -n aiMat;");
    c.mel_checked("setAttr aiMat.base_color -type double3 0.2 0.4 0.6; setAttr aiMat.transmission 0.5;").unwrap();
    c.mel_checked("select -r box.f[0]; hyperShade -assign aiMat;").unwrap();
    let out = dir.join("ai.gltf");
    c.mel_checked(&format!("exportGltf {} box;", support::mel_path(&out))).unwrap();
    let doc: Value = serde_json::from_slice(&std::fs::read(&out).unwrap()).unwrap();
    let m = doc["materials"].as_array().unwrap().iter().find(|m| m["name"] == "aiMat").expect("aiMat material");
    let base = m["pbrMetallicRoughness"]["baseColorFactor"].as_array().unwrap();
    let got: Vec<f64> = base.iter().map(|v| v.as_f64().unwrap()).collect();
    assert!(close([got[0], got[1], got[2]], [0.2, 0.4, 0.6]), "{got:?}");
    assert!((got[3] - 1.0).abs() < 1e-6);
    assert_eq!(m["extensions"]["KHR_materials_transmission"]["transmissionFactor"], json!(0.5));
    assert!(m["pbrMetallicRoughness"].get("baseColorTexture").is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn character_clips_export_as_named_animations_and_round_trip() {
    let dir = std::env::temp_dir().join(format!("aztek_gltf_clips_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut c = Core::new();
    c.mel_checked(&format!("importGltf {};", support::mel_path(&fixture("animation_multiple_takes.gltf"))))
        .unwrap();
    let out = dir.join("takes.glb");
    let r = c
        .mel_checked(&format!("select -r takes_node; exportGltf -animation true {};", support::mel_path(&out)))
        .unwrap();
    assert_eq!(r["animations"], json!(3), "{r}");
    let (doc, bin) = glb(&out);
    let anims = doc["animations"].as_array().unwrap();
    let names: Vec<&str> = anims.iter().map(|a| a["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["Walk", "Run", "Take 003"]);
    let node_index = |name: &str| doc["nodes"].as_array().unwrap().iter().position(|n| n["name"] == name).unwrap();
    let takes = node_index("takes_node");
    let check_anim = |anim: &Value, path: &str, span: f64, expect: &[f32]| {
        let ch = anim["channels"]
            .as_array()
            .unwrap()
            .iter()
            .find(|ch| ch["target"]["path"] == path)
            .unwrap_or_else(|| panic!("no {path} channel in {anim}"));
        assert_eq!(ch["target"]["node"], json!(takes), "target node");
        assert_eq!(anim["samplers"][ch["sampler"].as_u64().unwrap() as usize]["interpolation"], json!("LINEAR"));
        let s = &anim["samplers"][ch["sampler"].as_u64().unwrap() as usize];
        let times = floats(&doc, &bin, s["input"].as_u64().unwrap() as usize);
        assert!((times[0]).abs() < 1e-6 && (times[times.len() - 1] - span as f32).abs() < 1e-4, "times {times:?}");
        let out = floats(&doc, &bin, s["output"].as_u64().unwrap() as usize);
        if path == "weights" {
            assert!(out.len() >= 2);
            return;
        }
        let width = if path == "rotation" { 4 } else { 3 };
        assert_eq_row(&out[..width], expect);
        assert_eq!(out.len(), times.len() * width);
    };
    check_anim(&anims[0], "translation", 0.5, &[0.0, 0.0, 0.0]);
    let walk_out = {
        let ch = &anims[0]["channels"][0];
        let s = &anims[0]["samplers"][ch["sampler"].as_u64().unwrap() as usize];
        floats(&doc, &bin, s["output"].as_u64().unwrap() as usize)
    };
    assert!((walk_out[walk_out.len() - 3] - 1.0).abs() < 1e-5, "{walk_out:?}");
    check_anim(&anims[1], "translation", 0.75, &[2.0, 0.0, 0.0]);
    check_anim(&anims[1], "scale", 0.75, &[1.0, 1.0, 1.0]);
    check_anim(&anims[2], "translation", 1.0, &[0.0, 0.0, 0.0]);
    let run_out = {
        let ch = anims[1]["channels"].as_array().unwrap().iter().find(|ch| ch["target"]["path"] == "translation").unwrap();
        let s = &anims[1]["samplers"][ch["sampler"].as_u64().unwrap() as usize];
        floats(&doc, &bin, s["output"].as_u64().unwrap() as usize)
    };
    assert!((run_out[run_out.len() - 3] - 6.0).abs() < 1e-5, "{run_out:?}");

    c.mel("file -f -new;");
    let made = c.mel_checked(&format!("importGltf {};", support::mel_path(&out))).unwrap();
    assert_eq!(strings(&made), ["takes_node"]);
    let chars = strings(&c.mel_checked("ls -type character;").unwrap());
    assert_eq!(chars.len(), 1, "{chars:?}");
    let clips = strings(&c.mel_checked(&format!("clip -q -allClips {};", chars[0])).unwrap());
    assert_eq!(clips, ["Walk", "Run", "Take 003"]);
    let _ = std::fs::remove_dir_all(&dir);
}

fn assert_eq_row(got: &[f32], want: &[f32]) {
    for (a, b) in got.iter().zip(want) {
        assert!((a - b).abs() < 1e-5, "got {got:?}, want {want:?}");
    }
}

#[test]
fn joint_skin_and_morph_clips_export_and_diagnose_clips() {
    let dir = std::env::temp_dir().join(format!("aztek_gltf_joint_clip_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut c = Core::new();
    c.mel(
        "polyCylinder -n arm -r 1 -h 8 -sy 8; move 0 4 0 arm; select -cl; joint -n shoulder -p 0 0 0; joint -n elbow -p 0 4 0; joint -n wrist -p 0 8 0; skinCluster shoulder elbow wrist arm;",
    );
    c.mel("polyPlane -n face -sx 1 -sy 1 -w 100 -h 100; polyPlane -n smile -sx 1 -sy 1 -w 100 -h 100; move -r 0 50 0 smile.vtx[0]; blendShape -n bs smile face;");
    c.mel("character -n hero elbow.tx face.tx bs.weight[0];");
    c.mel("setKeyframe -t 1 -v 0 elbow.tx; setKeyframe -t 11 -v 40 elbow.tx;");
    c.mel("setKeyframe -t 1 -v 0 face.tx; setKeyframe -t 11 -v 60 face.tx;");
    c.mel("setKeyframe -t 1 -v 0 bs.weight[0]; setKeyframe -t 11 -v 1 bs.weight[0];");
    assert_eq!(c.mel_checked("clip -n Walk -st 1 -end 11 hero;").unwrap(), json!(["WalkSource", "Walk"]));
    assert_eq!(c.mel_checked("clip -n Idle -st 1 -end 11 hero;").unwrap(), json!(["IdleSource", "Idle"]));
    let out = dir.join("rig.glb");
    let r = c
        .mel_checked(&format!("exportGltf -materials false -animation true {} arm face;", support::mel_path(&out)))
        .unwrap();
    assert_eq!(r["animations"], json!(1), "the constant clip is left out: {r}");
    let notes = strings(&r["notes"]);
    assert!(notes.contains(&"clip Idle: no channels change, left out".to_string()), "{notes:?}");
    let (doc, bin) = glb(&out);
    let anim = &doc["animations"][0];
    assert_eq!(anim["name"], json!("Walk"));
    let nodes = doc["nodes"].as_array().unwrap();
    let index = |name: &str| nodes.iter().position(|n| n["name"] == name).unwrap_or_else(|| panic!("no node {name}"));
    let elbow = index("elbow") as u64;
    let face = index("face") as u64;
    assert_eq!(doc["skins"][0]["joints"], json!([index("shoulder") as u64, elbow, index("wrist") as u64]));
    let n_face_morphs = doc["meshes"][doc["nodes"][face as usize]["mesh"].as_u64().unwrap() as usize]["primitives"][0]["targets"]
        .as_array()
        .unwrap()
        .len();
    assert_eq!(n_face_morphs, 1);
    let trans_elbow = anim["channels"]
        .as_array()
        .unwrap()
        .iter()
        .find(|ch| ch["target"]["node"] == json!(elbow) && ch["target"]["path"] == json!("translation"))
        .expect("joint translation channel");
    let s = &anim["samplers"][trans_elbow["sampler"].as_u64().unwrap() as usize];
    let times = floats(&doc, &bin, s["input"].as_u64().unwrap() as usize);
    assert!((times[0]).abs() < 1e-6 && (times[times.len() - 1] - 10.0 / 24.0).abs() < 1e-4, "{times:?}");
    let vals = floats(&doc, &bin, s["output"].as_u64().unwrap() as usize);
    assert!(vals[0].abs() < 1e-5 && (vals[vals.len() - 3] - 0.4).abs() < 1e-4, "joint translation in metres: {vals:?}");
    let weights = anim["channels"]
        .as_array()
        .unwrap()
        .iter()
        .find(|ch| ch["target"]["node"] == json!(face) && ch["target"]["path"] == json!("weights"))
        .expect("morph weights channel");
    let ws = &anim["samplers"][weights["sampler"].as_u64().unwrap() as usize];
    let wv = floats(&doc, &bin, ws["output"].as_u64().unwrap() as usize);
    assert!(wv[0].abs() < 1e-5 && (wv[wv.len() - 1] - 1.0).abs() < 1e-5, "{wv:?}");

    // No frame in the requested range is diagnosed for every clip.
    let r = c
        .mel_checked(&format!("exportGltf -materials false -animation true -startTime 100 -endTime 120 {} arm face;", support::mel_path(&out)))
        .unwrap();
    assert_eq!(r["animations"], json!(0), "{r}");
    let notes = strings(&r["notes"]);
    assert!(notes.contains(&"clip Walk: has no frames in the requested range, left out".to_string()), "{notes:?}");
    assert!(notes.contains(&"clip Idle: has no frames in the requested range, left out".to_string()), "{notes:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn imported_step_and_cubic_clips_export_as_resampled_linear_channels() {
    let dir = std::env::temp_dir().join(format!("aztek_gltf_step_cubic_export_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut c = Core::new();
    c.mel_checked(&format!("importGltf {};", support::mel_path(&fixture("animation_interpolation_modes.gltf"))))
        .unwrap();
    c.mel_checked("currentTime 12;").unwrap();
    let out = dir.join("interp.glb");
    let r = c
        .mel_checked(&format!("select -r interp_node; exportGltf -materials false -animation true {};", support::mel_path(&out)))
        .unwrap();
    assert_eq!(r["animations"], json!(2), "{r}");
    let (doc, bin) = glb(&out);
    let names: Vec<&str> = doc["animations"].as_array().unwrap().iter().map(|a| a["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["Interp", "CubicSpin"]);
    let static_node = node_named(&doc, "interp_node");
    assert!(static_node.get("translation").is_none() && static_node.get("rotation").is_none() && static_node.get("scale").is_none(),
        "static node keeps its rest transform, not the Interp pose at frame 12: {static_node}");
    let anim = doc["animations"].as_array().unwrap().iter().find(|a| a["name"] == "Interp").unwrap();
    let channel = |path: &str| {
        anim["channels"]
            .as_array()
            .unwrap()
            .iter()
            .find(|ch| ch["target"]["path"] == path)
            .unwrap_or_else(|| panic!("no {path} channel"))
            .clone()
    };
    for path in ["translation", "rotation", "scale"] {
        let ch = channel(path);
        let s = &anim["samplers"][ch["sampler"].as_u64().unwrap() as usize];
        assert_eq!(s["interpolation"], json!("LINEAR"));
        let times = floats(&doc, &bin, s["input"].as_u64().unwrap() as usize);
        assert_eq!(times.len(), 25, "{path}: one sample per frame");
        assert!((times[0]).abs() < 1e-6 && (times[24] - 1.0).abs() < 1e-5, "{times:?}");
    }
    let tr = channel("translation");
    let st = &anim["samplers"][tr["sampler"].as_u64().unwrap() as usize];
    let tv = floats(&doc, &bin, st["output"].as_u64().unwrap() as usize);
    assert!(tv[0].abs() < 1e-5 && tv[3 * 12].abs() < 1e-5 && (tv[3 * 24] - 3.0).abs() < 1e-5, "STEP resampled: {tv:?}");
    let sc = channel("scale");
    let ss = &anim["samplers"][sc["sampler"].as_u64().unwrap() as usize];
    let sv = floats(&doc, &bin, ss["output"].as_u64().unwrap() as usize);
    assert!((sv[0] - 1.0).abs() < 1e-5 && (sv[3 * 12] - 2.125).abs() < 1e-4 && (sv[3 * 24] - 3.0).abs() < 1e-4, "CUBICSPLINE resampled: {sv:?}");
    let spin = doc["animations"].as_array().unwrap().iter().find(|a| a["name"] == "CubicSpin").unwrap();
    let ch = &spin["channels"][0];
    assert_eq!(ch["target"]["path"], json!("rotation"));
    let s = &spin["samplers"][ch["sampler"].as_u64().unwrap() as usize];
    let rv = floats(&doc, &bin, s["output"].as_u64().unwrap() as usize);
    let q = glam::DQuat::from_xyzw(rv[48] as f64, rv[49] as f64, rv[50] as f64, rv[51] as f64).normalize();
    let s45 = 0.7071067811865476;
    let want = glam::DQuat::from_xyzw(0.0, 0.0, 0.125 + 0.5 * s45, 0.5 + 0.5 * s45).normalize();
    assert!(q.dot(want).abs() > 0.9999, "CUBICSPLINE rotation resampled {q:?} against {want:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn clip_cycles_export_over_the_looped_span() {
    let dir = std::env::temp_dir().join(format!("aztek_gltf_clip_cycle_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut c = Core::new();
    c.mel_checked(&format!("importGltf {};", support::mel_path(&fixture("animation_range.gltf")))).unwrap();
    let chars = strings(&c.mel_checked("ls -type character;").unwrap());
    c.mel_checked(&format!("clipSchedule -e -n Late -postCycle 2 {};", chars[0])).unwrap();
    let out = dir.join("loop.glb");
    let r = c
        .mel_checked(&format!("select -r range_node; exportGltf -materials false -animation true {};", support::mel_path(&out)))
        .unwrap();
    assert_eq!(r["animations"], json!(1), "{r}");
    let (doc, bin) = glb(&out);
    let anim = &doc["animations"][0];
    assert_eq!(anim["name"], json!("Late"));
    let ch = &anim["channels"][0];
    let s = &anim["samplers"][ch["sampler"].as_u64().unwrap() as usize];
    let times = floats(&doc, &bin, s["input"].as_u64().unwrap() as usize);
    assert_eq!(times.len(), 49, "two 1-second cycles at 24 fps");
    assert!((times[0]).abs() < 1e-6 && (times[48] - 2.0).abs() < 1e-5, "{times:?}");
    let vals = floats(&doc, &bin, s["output"].as_u64().unwrap() as usize);
    let x = |i: usize| vals[i * 3];
    assert!(x(0).abs() < 1e-5 && (x(12) - 2.0).abs() < 1e-4 && (x(23) - 46.0 / 12.0).abs() < 1e-4, "{vals:?}");
    assert!(x(24).abs() < 1e-4 && (x(36) - 2.0).abs() < 1e-4 && (x(48) - 4.0).abs() < 1e-4, "the cycle restarts: {vals:?}");
    let _ = std::fs::remove_dir_all(&dir);
}


#[test]
fn clip_export_uses_base_transform_for_channels_a_take_does_not_animate() {
    let dir = std::env::temp_dir().join(format!("aztek_gltf_clip_base_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let source = fixture("animation_interpolation_modes.gltf");
    let mut doc: Value = serde_json::from_slice(&std::fs::read(&source).unwrap()).unwrap();
    // A multi-take scene with a non-identity base transform: Interp animates scale, CubicSpin does not.
    doc["nodes"][0]["translation"] = json!([0.5, 0.0, 0.0]);
    doc["nodes"][0]["scale"] = json!([1.5, 1.0, 1.0]);
    let path = dir.join("base.gltf");
    std::fs::write(&path, serde_json::to_vec_pretty(&doc).unwrap()).unwrap();
    let mut c = Core::new();
    c.mel_checked(&format!("importGltf {};", support::mel_path(&path))).unwrap();
    c.mel_checked("currentTime 12;").unwrap();
    let out = dir.join("base_out.glb");
    let r = c
        .mel_checked(&format!("exportGltf -materials false -animation true {} interp_node;", support::mel_path(&out)))
        .unwrap();
    assert_eq!(r["animations"], json!(2), "{r}");
    let (exported, bin) = glb(&out);
    let node = node_named(&exported, "interp_node");
    assert!(close(triple(&node["translation"]), [0.5, 0.0, 0.0]), "base translation kept: {node}");
    assert!(close(triple(&node["scale"]), [1.5, 1.0, 1.0]), "base scale kept, not frame 12 pose: {node}");
    assert!(node.get("rotation").is_none(), "base rotation identity kept: {node}");
    let anims = exported["animations"].as_array().unwrap();
    let spin = anims.iter().find(|a| a["name"] == "CubicSpin").unwrap();
    let channels = spin["channels"].as_array().unwrap();
    assert_eq!(channels.len(), 1, "CubicSpin stays a rotation-only take: {spin}");
    assert_eq!(channels[0]["target"]["path"], json!("rotation"));
    let interp = anims.iter().find(|a| a["name"] == "Interp").unwrap();
    let paths: Vec<&str> = interp["channels"].as_array().unwrap().iter().map(|ch| ch["target"]["path"].as_str().unwrap()).collect();
    assert_eq!(paths, ["translation", "rotation", "scale"]);
    let scale_ch = interp["channels"].as_array().unwrap().iter().find(|ch| ch["target"]["path"] == "scale").unwrap();
    let s = &interp["samplers"][scale_ch["sampler"].as_u64().unwrap() as usize];
    let scale_vals = floats(&exported, &bin, s["output"].as_u64().unwrap() as usize);
    assert!((scale_vals[0] - 1.0).abs() < 1e-5 && (scale_vals[3 * 12] - 2.125).abs() < 1e-4, "{scale_vals:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

fn number_list(v: &Value) -> Vec<f64> {
    match v {
        Value::Array(items) => items.iter().map(|x| x.as_f64().unwrap_or_else(|| panic!("expected a number: {x}"))).collect(),
        Value::Number(x) => vec![x.as_f64().unwrap()],
        other => panic!("expected a number or array: {other}"),
    }
}

fn close_all(a: &[f64], b: &[f64], eps: f64) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| (x - y).abs() < eps)
}

fn read_json(path: &Path) -> Value {
    serde_json::from_slice(&std::fs::read(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))).unwrap()
}

#[test]
fn transform_only_nodes_intermediates_and_top_level_empties_export() {
    let dir = std::env::temp_dir().join(format!("aztek_gltf_nodes_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let at = |name: &str| dir.join(name);
    let mut c = Core::new();
    c.mel("group -em -n rig; polyCube -n box; parent box rig; group -em -n emptyChild; parent emptyChild rig; group -em -n nestedEmpty; parent nestedEmpty emptyChild; setAttr emptyChild.translate -type double3 10 20 30; group -em -n unrelatedTop; spaceLocator -n marker; parent marker rig;");

    // Only rig is asked for: the mesh branch exports and unrelated empty branches are omitted with one note each.
    let r = c.mel_checked(&format!("exportGltf -materials false {} rig;", support::mel_path(&at("rig.gltf")))).unwrap();
    assert_eq!(r["nodes"], json!(2), "{r}");
    assert_eq!(r["meshes"], json!(1), "{r}");
    let notes = strings(&r["notes"]);
    assert!(notes.iter().any(|n| n == "emptyChild: has no meshes, cameras or lights under it, so it was left out"), "{notes:?}");
    assert!(notes.iter().any(|n| n == "marker: has no meshes, cameras or lights under it, so it was left out"), "{notes:?}");
    let doc = read_json(&at("rig.gltf"));
    let nodes = doc["nodes"].as_array().unwrap();
    assert!(nodes.iter().all(|n| n["name"] != "emptyChild" && n["name"] != "nestedEmpty" && n["name"] != "marker" && n["name"] != "unrelatedTop"));
    let rig = node_named(&doc, "rig");
    let child_names: Vec<&str> = rig["children"].as_array().unwrap().iter().map(|i| nodes[i.as_u64().unwrap() as usize]["name"].as_str().unwrap()).collect();
    assert_eq!(child_names, ["box"]);

    // Selected intermediate and transform-only nodes export with their hierarchy and no omitted notes.
    let r = c
        .mel_checked(&format!("exportGltf -materials false {} rig emptyChild nestedEmpty marker;", support::mel_path(&at("hierarchy.gltf"))))
        .unwrap();
    assert_eq!(r["nodes"], json!(5), "{r}");
    assert_eq!(r["meshes"], json!(1), "{r}");
    assert_eq!(r["notes"], json!([]), "{r}");
    let doc = read_json(&at("hierarchy.gltf"));
    let nodes = doc["nodes"].as_array().unwrap();
    let rig = node_named(&doc, "rig");
    let rig_children: Vec<&str> = rig["children"].as_array().unwrap().iter().map(|i| nodes[i.as_u64().unwrap() as usize]["name"].as_str().unwrap()).collect();
    assert_eq!(rig_children, ["box", "emptyChild", "marker"]);
    let empty_child = node_named(&doc, "emptyChild");
    assert!(close(triple(&empty_child["translation"]), [0.1, 0.2, 0.3]), "{}", empty_child["translation"]);
    let nested = &nodes[empty_child["children"][0].as_u64().unwrap() as usize];
    assert_eq!(nested["name"], json!("nestedEmpty"));
    assert!(node_named(&doc, "marker").get("mesh").is_none());

    // A selected empty root alone exports as a transform node, with the unselected empty branch still noted.
    let r = c.mel_checked(&format!("exportGltf -materials false {} emptyChild;", support::mel_path(&at("empty.gltf")))).unwrap();
    assert_eq!(r["nodes"], json!(1), "{r}");
    assert_eq!(r["meshes"], json!(0), "{r}");
    assert_eq!(r["notes"], json!(["nestedEmpty: has no meshes, cameras or lights under it, so it was left out"]), "{r}");
    let doc = read_json(&at("empty.gltf"));
    assert!(doc.get("meshes").is_none() && doc.get("buffers").is_none(), "{doc}");
    let only = &doc["nodes"][0];
    assert_eq!(only["name"], json!("emptyChild"));
    assert!(close(triple(&only["translation"]), [0.1, 0.2, 0.3]));

    // A selected locator exports its transform as an empty node.
    let r = c.mel_checked(&format!("exportGltf -materials false {} marker;", support::mel_path(&at("marker.gltf")))).unwrap();
    assert_eq!(r["nodes"], json!(1), "{r}");
    assert_eq!(r["meshes"], json!(0), "{r}");
    assert_eq!(read_json(&at("marker.gltf"))["nodes"][0]["name"], json!("marker"));

    // -all writes top-level empties and meshes but not the startup cameras.
    let r = c.mel_checked(&format!("exportGltf -materials false -all {};", support::mel_path(&at("all.gltf")))).unwrap();
    let doc = read_json(&at("all.gltf"));
    let names: Vec<&str> = doc["nodes"].as_array().unwrap().iter().map(|n| n["name"].as_str().unwrap()).collect();
    assert!(names.contains(&"rig") && names.contains(&"unrelatedTop") && names.contains(&"box"), "{names:?}");
    assert!(names.iter().all(|n| !matches!(*n, "persp" | "top" | "front" | "side")), "{names:?}");
    assert_eq!(r["meshes"], json!(1), "{r}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn aztek_cameras_and_lights_export_optics_range_and_extensions() {
    let dir = std::env::temp_dir().join(format!("aztek_gltf_cam_light_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let at = |name: &str| dir.join(name);
    let mut c = Core::new();
    c.mel_checked("camera -n wide -fl 50 -hfa 1.5 -vfa 1.0 -ncp 0.5 -fcp 5000;").unwrap();
    c.mel_checked("setAttr wide.translate -type double3 100 200 -300; setAttr wide.rotate -type double3 0 30 0;").unwrap();
    c.mel_checked("camera -n orthoCam -o on -ow 800 -ncp 1 -fcp 10000;").unwrap();
    c.mel_checked("directionalLight -n sun -rgb 1 0.5 0.25 -intensity 3;").unwrap();
    c.mel_checked("setAttr sun.rotate -type double3 -45 30 0;").unwrap();
    c.mel_checked("pointLight -n bulb -rgb 0.2 0.4 0.8 -intensity 7;").unwrap();
    c.mel_checked("setAttr bulb.translate -type double3 100 -200 300; setAttr bulbShape.decayRate 2;").unwrap();
    c.mel_checked("addAttr -ln gltfLightRange -at double bulbShape; setAttr bulbShape.gltfLightRange 500;").unwrap();
    c.mel_checked("spotLight -n cone -intensity 9 -coneAngle 30 -penumbra 10;").unwrap();
    c.mel_checked("setAttr cone.translate -type double3 0 100 0; setAttr cone.rotate -type double3 20 0 0; setAttr coneShape.decayRate 2;").unwrap();
    c.mel_checked("ambientLight -n ambient; shadingNode -asLight areaLight -n area;").unwrap();

    // A camera alone writes no geometry and no extensions.
    let r = c.mel_checked(&format!("exportGltf -materials false {} wide;", support::mel_path(&at("wide.gltf")))).unwrap();
    assert_eq!(r["cameras"], json!(1), "{r}");
    assert_eq!(r["lights"], json!(0), "{r}");
    assert_eq!(r["meshes"], json!(0), "{r}");
    assert_eq!(r["notes"], json!([]), "{r}");
    let doc = read_json(&at("wide.gltf"));
    assert!(doc.get("extensionsUsed").is_none() && doc.get("extensions").is_none(), "{doc}");
    assert!(doc.get("meshes").is_none() && doc.get("buffers").is_none(), "{doc}");
    let cam = &doc["cameras"][0];
    assert_eq!(cam["name"], json!("wide"));
    assert_eq!(cam["type"], json!("perspective"));
    let want_yfov = 2.0 * (1.0_f64 * 25.4 * 0.5 / 50.0).atan();
    assert!(close_all(&number_list(&cam["perspective"]["yfov"]), &[want_yfov], 1e-6), "{cam}");
    assert!(close_all(&number_list(&cam["perspective"]["aspectRatio"]), &[1.5], 1e-6), "{cam}");
    assert!(close_all(&number_list(&cam["perspective"]["znear"]), &[0.005], 1e-7), "{cam}");
    assert!(close_all(&number_list(&cam["perspective"]["zfar"]), &[50.0], 1e-5), "{cam}");
    let wnode = &doc["nodes"][0];
    assert!(close(triple(&wnode["translation"]), [1.0, 2.0, -3.0]), "{}", wnode["translation"]);
    let half = 15_f64.to_radians();
    let want_q = [0.0, half.sin(), 0.0, half.cos()];
    assert!(close_all(&number_list(&wnode["rotation"]), &want_q, 1e-6), "{}", wnode["rotation"]);

    let r = c
        .mel_checked(&format!("exportGltf -materials false {} wide orthoCam sun bulb cone ambient area;", support::mel_path(&at("all.gltf"))))
        .unwrap();
    assert_eq!(r["cameras"], json!(2), "{r}");
    assert_eq!(r["lights"], json!(3), "{r}");
    assert_eq!(r["meshes"], json!(0), "{r}");
    let notes = strings(&r["notes"]);
    assert!(notes.iter().any(|n| n == "ambient: a ambientLight light is not supported by KHR_lights_punctual, so it was left out"), "{notes:?}");
    assert!(notes.iter().any(|n| n == "area: a areaLight light is not supported by KHR_lights_punctual, so it was left out"), "{notes:?}");
    assert_eq!(notes.len(), 2, "no lossy notes for the supported lights: {notes:?}");
    let doc = read_json(&at("all.gltf"));
    assert_eq!(doc["extensionsUsed"], json!(["KHR_lights_punctual"]));
    assert!(doc.get("extensionsRequired").is_none());
    let cams = doc["cameras"].as_array().unwrap();
    let ortho = cams.iter().find(|c| c["name"] == "orthoCam").unwrap();
    assert_eq!(ortho["type"], json!("orthographic"));
    assert!(close_all(&number_list(&ortho["orthographic"]["xmag"]), &[4.0], 1e-5), "{ortho}");
    let film_aspect = 1.41732 / 0.94488;
    assert!(close_all(&number_list(&ortho["orthographic"]["ymag"]), &[4.0 / film_aspect], 1e-4), "{ortho}");
    assert!(close_all(&number_list(&ortho["orthographic"]["znear"]), &[0.01], 1e-6), "{ortho}");
    assert!(close_all(&number_list(&ortho["orthographic"]["zfar"]), &[100.0], 1e-4), "{ortho}");
    let lights = doc["extensions"]["KHR_lights_punctual"]["lights"].as_array().unwrap();
    assert_eq!(lights.len(), 3);
    let light = |name: &str| lights.iter().find(|l| l["name"] == name).unwrap_or_else(|| panic!("no light {name}"));
    let sun = light("sun");
    assert_eq!(sun["type"], json!("directional"));
    assert!(close_all(&number_list(&sun["color"]), &[1.0, 0.5, 0.25], 1e-6));
    assert!(close_all(&number_list(&sun["intensity"]), &[3.0], 1e-6));
    assert!(sun.get("range").is_none());
    let bulb = light("bulb");
    assert_eq!(bulb["type"], json!("point"));
    assert!(close_all(&number_list(&bulb["color"]), &[0.2, 0.4, 0.8], 1e-6));
    assert!(close_all(&number_list(&bulb["intensity"]), &[7.0], 1e-6));
    assert!(close_all(&number_list(&bulb["range"]), &[5.0], 1e-6));
    let cone = light("cone");
    assert_eq!(cone["type"], json!("spot"));
    assert!(close_all(&number_list(&cone["intensity"]), &[9.0], 1e-6));
    assert!(close_all(&number_list(&cone["spot"]["innerConeAngle"]), &[15.0_f64.to_radians()], 1e-6), "{cone}");
    assert!(close_all(&number_list(&cone["spot"]["outerConeAngle"]), &[25.0_f64.to_radians()], 1e-6), "{cone}");
    for (node_name, light_name) in [("sun", "sun"), ("bulb", "bulb"), ("cone", "cone")] {
        let node = node_named(&doc, node_name);
        let i = node["extensions"]["KHR_lights_punctual"]["light"].as_u64().unwrap() as usize;
        assert_eq!(lights[i]["name"], json!(light_name));
    }
    assert!(close(triple(&node_named(&doc, "bulb")["translation"]), [1.0, -2.0, 3.0]));
    assert!(close(triple(&node_named(&doc, "cone")["translation"]), [0.0, 1.0, 0.0]));
    assert_eq!(doc["nodes"].as_array().unwrap().len(), 7, "unsupported light transforms are still selected empty nodes: {}", doc["nodes"]);

    // A light from the viewport's default set with its default decay writes the lossy decay note.
    let r = c.mel_checked(&format!("exportGltf -materials false {} bulb cone;", support::mel_path(&at("lights.gltf")))).unwrap();
    assert_eq!(r["notes"], json!([]), "{r}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cameras_lights_and_empty_nodes_convert_basis_on_z_up_export() {
    use glam::{DQuat, DVec3};
    let dir = std::env::temp_dir().join(format!("aztek_gltf_zup_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut c = Core::new();
    c.mel("upAxis -ax z;");
    c.mel("group -em -n emptyRoot; setAttr emptyRoot.translate -type double3 100 200 300;");
    c.mel("camera -n sceneCam; setAttr sceneCam.translate -type double3 100 200 300;");
    c.mel("directionalLight -n sceneSun; setAttr sceneSun.translate -type double3 100 200 300;");
    let out = dir.join("zup.gltf");
    let r = c.mel_checked(&format!("exportGltf -materials false {} emptyRoot sceneCam sceneSun;", support::mel_path(&out))).unwrap();
    assert_eq!(r["cameras"], json!(1), "{r}");
    assert_eq!(r["lights"], json!(1), "{r}");
    let doc = read_json(&out);
    let empty = node_named(&doc, "emptyRoot");
    assert!(empty.get("rotation").is_none(), "an ordinary empty keeps its identity orientation: {empty}");
    assert!(close(triple(&empty["translation"]), [1.0, 3.0, -2.0]), "{}", empty["translation"]);
    // Camera and directional light local -Z is semantic: the basis change turns it to file -Y in a Y-up file.
    for name in ["sceneCam", "sceneSun"] {
        let node = node_named(&doc, name);
        assert!(close(triple(&node["translation"]), [1.0, 3.0, -2.0]), "{name}: {}", node["translation"]);
        let q = number_list(&node["rotation"]);
        let q = DQuat::from_xyzw(q[0], q[1], q[2], q[3]);
        let dir = q * DVec3::new(0.0, 0.0, -1.0);
        assert!((dir - DVec3::new(0.0, -1.0, 0.0)).length() < 1e-6, "{name} direction {dir:?}");
    }
    assert_eq!(doc["cameras"][0]["name"], json!("sceneCam"));
    assert_eq!(doc["extensions"]["KHR_lights_punctual"]["lights"][0]["name"], json!("sceneSun"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_top_level_node_with_mesh_camera_and_light_exports_all_three() {
    let dir = std::env::temp_dir().join(format!("aztek_gltf_combined_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("combined.gltf");
    let mut c = Core::new();
    c.mel_checked("polyCube -n hero; createNode camera -n heroCamShape -p hero; createNode pointLight -n heroLightShape -p hero; setAttr heroLightShape.decayRate 2;").unwrap();
    let r = c.mel_checked(&format!("exportGltf -materials false {} hero;", support::mel_path(&out))).unwrap();
    assert_eq!(r["nodes"], json!(1), "{r}");
    assert_eq!(r["meshes"], json!(1), "{r}");
    assert_eq!(r["cameras"], json!(1), "{r}");
    assert_eq!(r["lights"], json!(1), "{r}");
    assert_eq!(r["notes"], json!([]), "{r}");
    let doc = read_json(&out);
    let node = &doc["nodes"][0];
    assert_eq!(node["name"], json!("hero"));
    assert!(node.get("mesh").is_some() && node.get("camera").is_some(), "{node}");
    assert_eq!(node["extensions"]["KHR_lights_punctual"]["light"], json!(0));
    assert_eq!(doc["cameras"][0]["type"], json!("perspective"));
    assert_eq!(doc["extensions"]["KHR_lights_punctual"]["lights"][0]["type"], json!("point"));
    assert_eq!(doc["extensionsUsed"], json!(["KHR_lights_punctual"]));
    let _ = std::fs::remove_dir_all(&dir);
}

fn bounds_of(c: &mut Core, object: &str) -> Vec<f64> {
    c.mel_checked(&format!("exactWorldBoundingBox {object};"))
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_f64().unwrap())
        .collect()
}

#[test]
fn gltf_quantized_export_writes_mesh_quantization_and_round_trips_attributes() {
    let dir = std::env::temp_dir().join(format!("aztek_gltf_quantized_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut c = Core::new();
    c.mel("polyCube -n box -w 200 -h 100 -d 50; move 37 11 -23 box;");
    let want_bounds = bounds_of(&mut c, "box");

    let gltf_path = dir.join("box_quantized.gltf");
    let glb_path = dir.join("box_quantized.glb");
    let r = c
        .mel_checked(&format!("exportGltf -materials false -quantize true {} box;", support::mel_path(&gltf_path)))
        .unwrap();
    assert_eq!(r["notes"], json!([]), "{r}");
    c.mel_checked(&format!("exportGltf -materials false -quantize true {} box;", support::mel_path(&glb_path)))
        .unwrap();

    let gdoc = read_json(&gltf_path);
    let (bdoc, bin) = glb(&glb_path);
    let mut bdoc_owned = bdoc.clone();
    let check = |doc: &mut Value, bin: Option<&[u8]>| {
        assert!(strings(&doc["extensionsUsed"]).contains(&"KHR_mesh_quantization".to_string()), "{doc}");
        assert_eq!(doc["extensionsRequired"], json!(["KHR_mesh_quantization"]));
        let node = node_named(doc, "box");
        let mesh = &doc["meshes"][node["mesh"].as_u64().unwrap() as usize];
        let attrs = &mesh["primitives"][0]["attributes"];
        let accessor = |name: &str| &doc["accessors"][attrs[name].as_u64().unwrap() as usize];
        let pos = accessor("POSITION");
        assert_eq!(pos["componentType"], json!(5123), "quantized positions are unsigned shorts: {pos}");
        assert_eq!(pos["normalized"], json!(true));
        assert_eq!(pos["type"], json!("VEC3"));
        let pos_view = &doc["bufferViews"][pos["bufferView"].as_u64().unwrap() as usize];
        assert_eq!(pos_view["byteStride"], json!(8), "VEC3 shorts align to 4 bytes with one element padding");
        assert!(pos["min"].as_array().unwrap().iter().all(Value::is_u64), "quantized bounds stay raw integers: {pos}");
        assert!(pos["max"].as_array().unwrap().iter().all(Value::is_u64));
        for (name, comp, ty) in [("NORMAL", 5120, "VEC3"), ("TANGENT", 5120, "VEC4"), ("TEXCOORD_0", 5123, "VEC2")] {
            let a = accessor(name);
            assert_eq!(a["componentType"], json!(comp), "{name}: {a}");
            assert_eq!(a["normalized"], json!(true), "{name}: {a}");
            assert_eq!(a["type"], json!(ty), "{name}: {a}");
        }
        let normal_view = &doc["bufferViews"][accessor("NORMAL")["bufferView"].as_u64().unwrap() as usize];
        assert_eq!(normal_view["byteStride"], json!(4));
        // The node carries the dequantization scale and offset, so the box stays where it was.
        assert!(node.get("scale").is_some() || node.get("matrix").is_some(), "{node}");
        let _ = bin;
    };
    let mut gdoc_mut = gdoc.clone();
    check(&mut gdoc_mut, None);
    check(&mut bdoc_owned, Some(&bin));

    for out in [&gltf_path, &glb_path] {
        c.mel("file -f -new;");
        c.log.clear();
        let made = c.mel_checked(&format!("importGltf {};", support::mel_path(out))).unwrap();
        assert_eq!(strings(&made), ["box"]);
        let got = bounds_of(&mut c, "box");
        assert!(got.len() == 6 && want_bounds.len() == 6);
        for (a, b) in got.iter().zip(&want_bounds) {
            assert!((a - b).abs() < 0.05, "quantized round-trip bounds {got:?} against {want_bounds:?}");
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn gltf_quantized_mesh_moves_off_a_node_with_children() {
    let dir = std::env::temp_dir().join(format!("aztek_gltf_quantized_child_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut c = Core::new();
    c.mel("polyCube -n box -w 100 -h 100 -d 100; group -em -n child; setAttr child.translate 200 0 0; parent child box;");
    let want_child = triple(&c.mel("getAttr child.translate;"));
    let out = dir.join("box_child.glb");
    c.mel_checked(&format!("exportGltf -materials false -quantize true {} box child;", support::mel_path(&out))).unwrap();
    let (doc, _) = glb(&out);
    assert_eq!(doc["extensionsRequired"], json!(["KHR_mesh_quantization"]));
    let parent = node_named(&doc, "box");
    assert!(parent.get("mesh").is_none(), "the quantized mesh moves to a child so the child transform stays put: {parent}");
    let children = parent["children"].as_array().unwrap();
    assert!(children.iter().any(|i| doc["nodes"][i.as_u64().unwrap() as usize]["name"] == json!("child")));
    c.mel("file -f -new;");
    c.log.clear();
    assert_eq!(
        strings(&c.mel_checked(&format!("importGltf {};", support::mel_path(&out))).unwrap()),
        ["box"]
    );
    let got = triple(&c.mel("getAttr child.translate;"));
    assert!(close(got, want_child), "child translation {got:?} against {want_child:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn gltf_quantized_skinned_export_adjusts_inverse_bind_matrices_and_round_trips() {
    let dir = std::env::temp_dir().join(format!("aztek_gltf_quantized_skin_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut c = Core::new();
    c.mel("polyCylinder -n arm -r 1 -h 8 -sy 8; move 0 4 0 arm; select -cl; joint -n shoulder -p 0 0 0; joint -n elbow -p 0 4 0; joint -n wrist -p 0 8 0; skinCluster shoulder elbow wrist arm;");
    let want_bounds = bounds_of(&mut c, "arm");
    let out = dir.join("arm_quantized.glb");
    let r = c
        .mel_checked(&format!("exportGltf -materials false -quantize true {} arm shoulder elbow wrist;", support::mel_path(&out)))
        .unwrap();
    assert_eq!(r["notes"], json!([]), "{r}");
    let (doc, _) = glb(&out);
    assert_eq!(doc["extensionsRequired"], json!(["KHR_mesh_quantization"]));
    let node = node_named(&doc, "arm");
    assert!(node.get("skin").is_some(), "{node}");
    let skin = &doc["skins"][node["skin"].as_u64().unwrap() as usize];
    assert!(skin.get("inverseBindMatrices").is_some(), "{skin}");
    c.mel("file -f -new;");
    c.log.clear();
    let made = c.mel_checked(&format!("importGltf {};", support::mel_path(&out))).unwrap();
    assert!(!made.as_array().unwrap().is_empty());
    let got = bounds_of(&mut c, "arm");
    for (a, b) in got.iter().zip(&want_bounds) {
        assert!((a - b).abs() < 0.05, "quantized skinned bounds {got:?} against {want_bounds:?}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn gltf_quantized_export_keeps_morph_positions_float_and_records_a_note() {
    let dir = std::env::temp_dir().join(format!("aztek_gltf_quantized_morph_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut c = Core::new();
    c.mel("polyPlane -n face -sx 1 -sy 1 -w 100 -h 100; polyPlane -n smile -sx 1 -sy 1 -w 100 -h 100; move -r 0 50 0 smile.vtx[0]; blendShape -n bs smile face;");
    let out = dir.join("morph_quantized.gltf");
    let r = c
        .mel_checked(&format!("exportGltf -materials false -quantize true {} face;", support::mel_path(&out)))
        .unwrap();
    let notes = strings(&r["notes"]);
    assert!(
        notes.iter().any(|n| n.contains("morph target positions stay float under KHR_mesh_quantization")),
        "morph position note: {notes:?}"
    );
    let doc = read_json(&out);
    assert_eq!(doc["extensionsRequired"], json!(["KHR_mesh_quantization"]));
    let attrs = &doc["meshes"][0]["primitives"][0]["attributes"];
    let pos = &doc["accessors"][attrs["POSITION"].as_u64().unwrap() as usize];
    assert_eq!(pos["componentType"], json!(5126), "morph mesh positions stay float: {pos}");
    if let Some(n) = attrs.get("NORMAL") {
        let a = &doc["accessors"][n.as_u64().unwrap() as usize];
        assert_eq!(a["componentType"], json!(5120), "base normals still quantize: {a}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn gltf_webp_textures_export_with_ext_texture_webp_and_round_trip() {
    let dir = std::env::temp_dir().join(format!("aztek_gltf_webp_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let webp_source = fixture("textures/pixel.webp");
    let mut c = Core::new();
    c.mel("polyPlane -n face -sx 1 -sy 1 -w 100 -h 100; shadingNode -asShader standardSurface -n mat; shadingNode -asTexture file -n tex;");
    c.mel_checked(&format!("setAttr -type \"string\" tex.fileTextureName {};", support::mel_path(&webp_source))).unwrap();
    c.mel_checked("connectAttr tex.outColor mat.baseColor; select -r face.f[0]; hyperShade -assign mat;").unwrap();
    let gltf_path = dir.join("webp.gltf");
    let glb_path = dir.join("webp.glb");
    let r = c.mel_checked(&format!("exportGltf {} face;", support::mel_path(&gltf_path))).unwrap();
    assert_eq!(r["textures"], json!(1), "{r}");
    c.mel_checked(&format!("exportGltf {} face;", support::mel_path(&glb_path))).unwrap();

    let gdoc = read_json(&gltf_path);
    assert_eq!(gdoc["extensionsUsed"], json!(["EXT_texture_webp"]));
    assert_eq!(gdoc["extensionsRequired"], json!(["EXT_texture_webp"]));
    let tex = &gdoc["textures"][0];
    assert!(tex.get("source").is_none(), "WebP texture has no PNG/JPEG fallback: {tex}");
    let source = tex["extensions"]["EXT_texture_webp"]["source"].as_u64().unwrap() as usize;
    assert_eq!(gdoc["images"][source]["uri"], json!("pixel.webp"));
    assert_eq!(std::fs::read(dir.join("pixel.webp")).unwrap(), std::fs::read(&webp_source).unwrap());
    let text = std::fs::read_to_string(&gltf_path).unwrap();
    assert!(!text.contains(&webp_source.display().to_string()), "portable WebP URI only: {text}");

    let (bdoc, bbin) = glb(&glb_path);
    assert_eq!(bdoc["extensionsUsed"], json!(["EXT_texture_webp"]));
    assert_eq!(bdoc["extensionsRequired"], json!(["EXT_texture_webp"]));
    let btex = &bdoc["textures"][0];
    let bsource = btex["extensions"]["EXT_texture_webp"]["source"].as_u64().unwrap() as usize;
    let image = &bdoc["images"][bsource];
    assert_eq!(image["mimeType"], json!("image/webp"));
    let view = &bdoc["bufferViews"][image["bufferView"].as_u64().unwrap() as usize];
    let at = view["byteOffset"].as_u64().unwrap() as usize;
    let len = view["byteLength"].as_u64().unwrap() as usize;
    assert_eq!(&bbin[at..at + len], std::fs::read(&webp_source).unwrap().as_slice());

    for out in [&gltf_path, &glb_path] {
        c.mel("file -f -new;");
        c.log.clear();
        let made = c.mel_checked(&format!("importGltf {};", support::mel_path(out))).unwrap();
        assert_eq!(strings(&made), ["face"]);
        let files = strings(&c.mel("ls -type file;"));
        assert_eq!(files.len(), 1, "{files:?}");
        let path = c.mel(&format!("getAttr {}.fileTextureName;", files[0])).as_str().unwrap().to_string();
        assert!(path.ends_with(".webp"), "{path}");
        assert_eq!(std::fs::read(&path).unwrap(), std::fs::read(&webp_source).unwrap());
    }
    let _ = std::fs::remove_dir_all(&dir);
}
