//! The Context View's networks, read off scenes made the usual way.

use aztek_host::context_graph::network;
use aztek_host::Core;
use serde_json::Value;

fn net(c: &Core, context: &str, root: &str) -> Value {
    network(c, &serde_json::json!({"context": context, "root": root}).to_string())
}

fn ids(v: &Value) -> Vec<String> {
    v["nodes"].as_array().unwrap().iter().map(|n| n["id"].as_str().unwrap().to_string()).collect()
}

fn node<'a>(v: &'a Value, id: &str) -> &'a Value {
    v["nodes"].as_array().unwrap().iter().find(|n| n["id"] == id).unwrap_or_else(|| panic!("no node {id} in {:?}", ids(v)))
}

fn wired(v: &Value, a: &str, b: &str) -> bool {
    v["wires"].as_array().unwrap().iter().any(|w| w[0] == a && w[1] == b)
}

#[test]
fn the_scene_lists_objects_and_not_the_start_cameras() {
    let mut c = Core::new();
    c.mel_checked("polyCube -n box; polySphere -n ball; group -n grp box; camera -n shot;").unwrap();
    let v = net(&c, "scene", "");
    let got = ids(&v);
    assert!(got.contains(&"grp".to_string()) && got.contains(&"ball".to_string()), "{got:?}");
    assert!(!got.contains(&"persp".to_string()) && !got.contains(&"box".to_string()), "{got:?}");
    assert_eq!(node(&v, "ball")["type"], "mesh");
    assert_eq!(node(&v, "grp")["type"], "group");
    assert_eq!(node(&v, "grp")["dive"], serde_json::json!(["scene", "grp"]));
    assert_eq!(node(&v, "ball")["dive"], serde_json::json!(["geometry", "ball"]));
    // Inside the group.
    let inner = net(&c, "scene", "grp");
    assert_eq!(ids(&inner), vec!["box".to_string()]);
    assert_eq!(inner["crumbs"].as_array().unwrap().len(), 2);
}

#[test]
fn a_constraint_wires_its_target_to_what_it_drives() {
    let mut c = Core::new();
    c.mel_checked("polyCube -n leader; polyCube -n follower; parentConstraint leader follower;").unwrap();
    let v = net(&c, "scene", "");
    assert!(wired(&v, "leader", "follower"), "{}", v["wires"]);
    assert!(!wired(&v, "follower", "leader"));
}

#[test]
fn an_object_shows_its_history_top_down() {
    let mut c = Core::new();
    c.mel_checked("polyCube -n box; polyExtrudeFacet -ltz 1 box.f[0]; polyBevel3 box.e[0];").unwrap();
    let v = net(&c, "geometry", "box");
    let got = ids(&v);
    for want in ["polyCube1", "polyExtrudeFace1", "polyBevel1", "boxShape"] {
        assert!(got.iter().any(|g| g == want), "{want} in {got:?}");
    }
    assert!(wired(&v, "polyCube1", "polyExtrudeFace1") && wired(&v, "polyExtrudeFace1", "polyBevel1") && wired(&v, "polyBevel1", "boxShape"), "{}", v["wires"]);
    let y = |id: &str| node(&v, id)["y"].as_f64().unwrap();
    assert!(y("polyCube1") < y("polyExtrudeFace1") && y("polyExtrudeFace1") < y("polyBevel1") && y("polyBevel1") < y("boxShape"));
    assert_eq!(node(&v, "polyBevel1")["bypass"], false);
    c.mel_checked("setAttr polyBevel1.nodeState 1;").unwrap();
    assert_eq!(node(&net(&c, "geometry", "box"), "polyBevel1")["bypass"], true);
}

#[test]
fn the_geometry_context_takes_the_selection_when_no_root_is_given() {
    let mut c = Core::new();
    c.mel_checked("polyCube -n a; polySphere -n b; select -r b;").unwrap();
    let v = net(&c, "geometry", "");
    assert_eq!(v["root"], "b");
    assert!(ids(&v).contains(&"polySphere1".to_string()));
}

#[test]
fn geometry_is_the_inside_of_one_object_and_object_is_no_longer_a_key() {
    let mut c = Core::new();
    c.mel_checked("polyCube -n box; group -n grp box; polySmooth box;").unwrap();
    let v = net(&c, "geometry", "box");
    assert_eq!(v["context"], "geometry");
    // The tab, second in the row, and no tab of the old name.
    let tabs: Vec<(String, String)> = v["contexts"].as_array().unwrap().iter().map(|t| (t[0].as_str().unwrap().to_string(), t[1].as_str().unwrap().to_string())).collect();
    assert_eq!(tabs[1], ("geometry".to_string(), "Geometry".to_string()), "{tabs:?}");
    assert!(!tabs.iter().any(|(k, l)| k == "object" || l == "Object"), "{tabs:?}");
    // The way there reads Scene, the group, the object: Scene is the level above.
    let crumbs: Vec<Value> = v["crumbs"].as_array().unwrap().clone();
    assert_eq!(crumbs, vec![serde_json::json!(["Scene", "scene", ""]), serde_json::json!(["grp", "scene", "grp"]), serde_json::json!(["box", "geometry", "box"])], "{crumbs:?}");
    // What the Tab menu makes in it.
    let labels: Vec<&str> = v["tools"].as_array().into_iter().flatten().filter_map(|t| t[1].as_str()).collect();
    assert!(labels.contains(&"Smooth") && labels.contains(&"Bend"), "{labels:?}");
    // The command takes the new key and lists the contexts when given the old one.
    let listed = c.mel_checked("contextView -nodes -context geometry -root box;").unwrap();
    assert!(listed.to_string().contains("polySmoothFace1"), "{listed}");
    let err = c.mel_checked("contextView -nodes -context object -root box;").unwrap_err().to_string();
    assert!(err.contains("object is not a context") && err.contains("geometry"), "{err}");
    // A key that is not one shows the scene, as before.
    assert_eq!(net(&c, "object", "box")["context"], "scene");
}

#[test]
fn a_skinned_mesh_has_its_skeleton_at_the_edge_of_its_object_and_whole_in_the_rig() {
    let mut c = Core::new();
    c.mel_checked("polyCylinder -n arm -h 4 -sy 4; select -cl; joint -n root -p 0 -2 0; joint -n mid -p 0 0 0; joint -n tip -p 0 2 0; skinCluster root mid tip arm;").unwrap();
    let v = net(&c, "geometry", "arm");
    assert!(ids(&v).contains(&"skinCluster1".to_string()), "{:?}", ids(&v));
    assert_eq!(node(&v, "root")["edge"], true);
    assert!(!ids(&v).contains(&"mid".to_string()), "joints fold into their skeleton");
    assert!(wired(&v, "root", "skinCluster1"), "{}", v["wires"]);

    let rig = net(&c, "rig", "");
    assert_eq!(node(&rig, "root")["edge"], false);
    assert_eq!(node(&rig, "root")["info"], "3 joints");
    assert!(wired(&rig, "root", "skinCluster1"), "{}", rig["wires"]);
    assert_eq!(node(&rig, "arm")["edge"], true);
}

#[test]
fn animation_folds_into_one_node_per_animated_node() {
    let mut c = Core::new();
    c.mel_checked("polyCube -n box; setKeyframe -t 1 box.tx box.ty box.tz; setKeyframe -t 10 -v 5 box.tx;").unwrap();
    let rig = net(&c, "rig", "");
    let a = node(&rig, "box:animation");
    assert_eq!(a["info"], "3 curves");
    assert_eq!(a["select"].as_array().unwrap().len(), 3);
    assert!(wired(&rig, "box:animation", "box"));
}

#[test]
fn lights_feed_the_lighting_context() {
    let mut c = Core::new();
    c.mel_checked("directionalLight -n sun -intensity 2; pointLight -n bulb;").unwrap();
    let v = net(&c, "lighting", "");
    let got = ids(&v);
    assert!(got.contains(&"sun".to_string()) && got.contains(&"bulb".to_string()), "{got:?}");
    assert_eq!(node(&v, "sun")["type"], "directionalLight");
    assert_eq!(node(&v, "sun")["info"], "intensity 2");
    assert_eq!(node(&v, "sun")["display"], true);
}

#[test]
fn every_context_answers_and_counts() {
    let mut c = Core::new();
    c.mel_checked("polyCube -n box;").unwrap();
    for (key, _) in aztek_host::context_graph::CONTEXTS {
        let v = net(&c, key, "");
        assert_eq!(v["context"], *key);
        assert_eq!(v["contexts"].as_array().unwrap().len(), aztek_host::context_graph::CONTEXTS.len());
    }
    // An unknown context is the scene.
    assert_eq!(net(&c, "nope", "")["context"], "scene");
}

/// Every entry of the Tab menu runs: on a scene that has what it asks for selected.
#[test]
fn every_tool_of_every_context_runs() {
    let mut failed = Vec::new();
    for (context, group, label, mel) in aztek_host::context_graph::TOOLS {
        let mut c = Core::new();
        c.mel_checked("polyPlane -n cloth1 -sx 6 -sy 6; polyCube -n box; select -cl; joint -n j1 -p 0 0 0; joint -n j2 -p 0 2 0; joint -n j3 -p 0 4 0; setKeyframe -t 1 -v 0 j2.rx; setKeyframe -t 5 -v 30 j2.rx; setKeyframe -t 9 -v 0 j2.rx;").unwrap();
        let select = match (*context, *group, *label) {
            ("rig", "Skeleton", "IK Handle on Selected Joints") => "select -r j1 j3;",
            ("rig", "Skin", _) => "select -r j1 j2 j3 box;",
            ("rig", "Constrain", _) => "select -r cloth1 box;",
            ("rig", "Motion Capture", "T-Pose Selected Skeleton") | ("rig", "Motion Capture", "Ragdoll Collision Pass") => "select -r j1;",
            ("rig", _, _) => "select -r j2;",
            ("ml", "Deform", _) => "polyCube -n box2; select -r box box2 j1;",
            ("simulation", "Cloth", "Collider from Selected") => "select -r box;",
            ("simulation", _, _) => "select -r cloth1;",
            _ => "select -r box;",
        };
        let src = format!("{select} {};", mel.replace("{root}", "box"));
        if let Err(e) = c.mel_checked(&src) {
            failed.push(format!("{context} / {group} / {label}: `{src}`: {e}"));
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}
