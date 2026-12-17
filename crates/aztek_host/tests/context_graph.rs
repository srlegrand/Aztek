//! The Context View's networks, read off scenes made the usual way.

use aztek_host::context_graph::{connect_options, network, offers};
use aztek_host::Core;
use serde_json::Value;

mod support;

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

fn lit(v: &Value) -> Vec<String> {
    v["nodes"].as_array().unwrap().iter().filter(|n| n["selected"] == true).map(|n| n["id"].as_str().unwrap().to_string()).collect()
}

fn holding(v: &Value) -> Vec<String> {
    v["nodes"].as_array().unwrap().iter().filter(|n| n["holds"] == true).map(|n| n["id"].as_str().unwrap().to_string()).collect()
}

#[test]
fn the_selection_lights_its_node_and_the_group_it_is_inside() {
    let mut c = Core::new();
    c.mel_checked("polyCube -n box; polySphere -n ball; group -n inner box; group -n outer inner; select -r ball;").unwrap();
    let v = net(&c, "scene", "");
    assert_eq!(lit(&v), vec!["ball".to_string()]);
    assert!(holding(&v).is_empty());
    // Something two groups down: the group shown holds it, and each level on the way says the same.
    c.mel_checked("select -r box;").unwrap();
    let v = net(&c, "scene", "");
    assert!(lit(&v).is_empty(), "{:?}", lit(&v));
    assert_eq!(holding(&v), vec!["outer".to_string()]);
    assert_eq!(holding(&net(&c, "scene", "outer")), vec!["inner".to_string()]);
    let inside = net(&c, "scene", "inner");
    assert_eq!(lit(&inside), vec!["box".to_string()]);
    assert!(holding(&inside).is_empty());
    // A node is never both.
    c.mel_checked("select -r outer box;").unwrap();
    let v = net(&c, "scene", "");
    assert_eq!(lit(&v), vec!["outer".to_string()]);
    assert!(holding(&v).is_empty());
    c.mel_checked("select -cl;").unwrap();
    let v = net(&c, "scene", "");
    assert!(lit(&v).is_empty() && holding(&v).is_empty());
}

#[test]
fn two_objects_of_one_name_are_told_apart() {
    let mut c = Core::new();
    c.mel_checked("polyCube -n box; group -n left box; polyCube -n box; group -n right |box; select -r left|box;").unwrap();
    assert_eq!(lit(&net(&c, "scene", "left")), vec!["left|box".to_string()]);
    assert!(lit(&net(&c, "scene", "right")).is_empty());
    let top = net(&c, "scene", "");
    assert_eq!(holding(&top), vec!["left".to_string()]);
}

#[test]
fn a_selected_shape_or_component_lights_its_object() {
    let mut c = Core::new();
    c.mel_checked("polyCube -n box; polySphere -n ball; select -r boxShape;").unwrap();
    let v = net(&c, "scene", "");
    assert_eq!(lit(&v), vec!["box".to_string()]);
    assert!(holding(&v).is_empty());
    c.mel_checked("select -r ball.vtx[0:3];").unwrap();
    assert_eq!(lit(&net(&c, "scene", "")), vec!["ball".to_string()]);
}

#[test]
fn an_object_selected_lights_the_shape_its_own_network_ends_in() {
    let mut c = Core::new();
    c.mel_checked("polyCube -n box; polySmooth box; nonLinear -type bend box; select -r box;").unwrap();
    let v = net(&c, "geometry", "box");
    assert_eq!(lit(&v), vec!["boxShape".to_string()], "the shape, and not the copy a deformer reads");
    c.mel_checked("select -r polySmoothFace1;").unwrap();
    assert_eq!(lit(&net(&c, "geometry", "box")), vec!["polySmoothFace1".to_string()]);
    // Another object selected lights nothing in this one.
    c.mel_checked("polyCube -n other; select -r other;").unwrap();
    assert!(lit(&net(&c, "geometry", "box")).is_empty());
}

#[test]
fn any_joint_selected_lights_its_skeleton_in_the_rig_and_at_an_objects_edge() {
    let mut c = Core::new();
    c.mel_checked("polyCylinder -n arm -h 4 -sy 4; select -cl; joint -n root -p 0 -2 0; joint -n mid -p 0 0 0; joint -n tip -p 0 2 0; skinCluster root mid tip arm; select -r mid;").unwrap();
    assert_eq!(lit(&net(&c, "rig", "")), vec!["root".to_string()]);
    let v = net(&c, "geometry", "arm");
    assert_eq!(lit(&v), vec!["root".to_string()]);
    // Clicking it selects the skeleton whole, the same in both.
    let picked: Vec<&str> = node(&v, "root")["select"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
    assert_eq!(picked, vec!["root", "mid", "tip"], "{picked:?}");
    // The skinned object, at the rig's edge.
    c.mel_checked("select -r arm;").unwrap();
    assert_eq!(lit(&net(&c, "rig", "")), vec!["arm".to_string()]);
}

#[test]
fn a_selected_curve_lights_the_animation_node_and_the_object_lights_itself() {
    let mut c = Core::new();
    c.mel_checked("polyCube -n box; setKeyframe -t 1 box.tx box.ty; select -r box_translateX;").unwrap();
    assert_eq!(lit(&net(&c, "rig", "")), vec!["box:animation".to_string()]);
    c.mel_checked("select -r box;").unwrap();
    assert_eq!(lit(&net(&c, "rig", "")), vec!["box".to_string()]);
}

#[test]
fn every_context_marks_what_is_selected() {
    let mut c = Core::new();
    c.mel_checked("polyPlane -n sheet; createNCloth; gravity -n pull; directionalLight -n sun; createNode azRenderOut -n shot; createNode azJob -n farm; createNode azModel -n model; createNode azRtTime -n clock;").unwrap();
    for (context, pick, want) in [("simulation", "pull", "pull"), ("lighting", "sun", "sun"), ("lighting", "sunShape", "sun"), ("compute", "shot", "shot"), ("compute", "farm", "farm"), ("ml", "model", "model"), ("realtime", "clock", "clock"), ("simulation", "sheet", "sheet")] {
        c.mel_checked(&format!("select -r {pick};")).unwrap();
        let v = net(&c, context, "");
        assert_eq!(lit(&v), vec![want.to_string()], "{context}: {pick} of {:?}", ids(&v));
    }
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

/// A number wired into an angle goes through a unit conversion, which is no node of the network: the wire is drawn
/// from the number to the object all the same.
#[test]
fn a_number_driving_a_rotation_is_wired_to_the_object_it_turns() {
    let mut c = Core::new();
    c.mel_checked("polyCube -n box; createNode azRtTime -n clock; connectAttr clock.out box.ry; createNode azRtWave -n rise; connectAttr rise.out box.ty;").unwrap();
    assert_eq!(c.mel_checked("ls -type unitConversion;").unwrap().as_array().map(Vec::len), Some(1), "the scene has the conversion the reference makes");
    let v = net(&c, "realtime", "");
    assert!(wired(&v, "rise", "box"), "{:?}", v["wires"]);
    assert!(wired(&v, "clock", "box"), "{:?}", v["wires"]);
    assert_eq!(v["wires"].as_array().unwrap().len(), 2, "{:?}", v["wires"]);
    assert!(!ids(&v).iter().any(|i| i.contains("unitConversion")), "{:?}", ids(&v));
}

/// The view frames a newly opened scene's network as a new one: the host says which scene a network was read off.
#[test]
fn a_network_says_which_scene_it_is_of() {
    let mut c = Core::new();
    c.mel_checked("createNode azRtTime -n clock;").unwrap();
    let first = net(&c, "realtime", "")["scene"].clone();
    assert!(first.is_u64(), "{first:?}");
    c.mel_checked("createNode azRtWave -n rise; select -r clock;").unwrap();
    assert_eq!(net(&c, "realtime", "")["scene"], first, "the same scene, whatever is made or selected in it");
    c.mel_checked("file -f -new; createNode azRtTime -n clock;").unwrap();
    assert_ne!(net(&c, "realtime", "")["scene"], first, "a new scene, though its node has the old one's name");
}

/// What stands at the top left of a context whatever the network shows: (label, MEL).
fn bar(v: &Value) -> Vec<(String, String)> {
    v["bar"].as_array().unwrap().iter().map(|b| (b[0].as_str().unwrap().to_string(), b[1].as_str().unwrap().to_string())).collect()
}

/// One test, since playing is one state for the whole program.
#[test]
fn real_time_keeps_play_and_build_at_the_top_and_play_reads_stop_while_it_plays() {
    let mut c = Core::new();
    c.mel_checked("polyCube -n box; createNode azRtTime -n clock; connectAttr clock.out box.ty;").unwrap();
    let v = net(&c, "realtime", "");
    let at_rest = bar(&v);
    assert_eq!(at_rest.iter().map(|b| b.0.as_str()).collect::<Vec<_>>(), ["Play", "Build..."]);
    assert_eq!(at_rest[0].1, "rtPlay");
    assert!(at_rest[1].1.contains("rtBuild"), "{}", at_rest[1].1);
    // The menu keeps its entries, and they run what the buttons run.
    let entry = |v: &Value, label: &str| v["tools"].as_array().unwrap().iter().find(|t| t[0] == "Play" && t[1] == label).map(|t| t[2].as_str().unwrap().to_string());
    assert_eq!(entry(&v, "Play"), Some(at_rest[0].1.clone()));
    assert_eq!(entry(&v, "Build..."), Some(at_rest[1].1.clone()));

    c.mel_checked(&format!("{};", at_rest[0].1)).unwrap();
    let v = net(&c, "realtime", "");
    let playing = bar(&v);
    assert_eq!((playing[0].0.as_str(), playing[0].1.as_str()), ("Stop", "rtStop"));
    assert_eq!(playing[1], at_rest[1], "Build stays as it is while the graph plays");
    assert_eq!(entry(&v, "Stop"), Some("rtStop".to_string()));
    assert_eq!(entry(&v, "Play"), None);

    c.mel_checked(&format!("{};", playing[0].1)).unwrap();
    assert_eq!(bar(&net(&c, "realtime", "")), at_rest);

    // An empty graph has the buttons too, and no other context has any.
    let empty = Core::new();
    assert_eq!(bar(&net(&empty, "realtime", "")).len(), 2);
    for (key, _) in aztek_host::context_graph::CONTEXTS {
        if *key != "realtime" {
            assert!(bar(&net(&empty, key, "")).is_empty(), "{key}");
        }
    }
}

/// Every entry of the Tab menu runs: on a scene that has what it asks for selected.
#[test]
fn every_tool_of_every_context_runs() {
    let mut failed = Vec::new();
    for (context, group, label, mel) in aztek_host::context_graph::TOOLS {
        // A thread of its own for each: the built-in plug-ins (USD among them) load once a thread, with its first Core.
        let one = std::thread::spawn(move || -> Option<String> {
            // A stage light's links want a stage with a light and a prim selected.
            if label.contains("Stage Light Links") {
                let src = format!("mayaUsd_createStageWithNewLayer; usdPrim -define \"SphereLight\" \"stageShape1,/key\"; usdPrim -define \"Cube\" \"stageShape1,/box\"; select -r \"stageShape1,/key\" \"stageShape1,/box\"; {mel};");
                return Core::new().mel_checked(&src).err().map(|e| format!("{context} / {group} / {label}: `{src}`: {e}"));
            }
            // A stage's shots want a stage with a sequence layer and a shot over it, selected.
            if *group == "USD Shots" {
                let d = std::env::temp_dir().join(format!("aztek_ctx_tab_shots_{}_{}", std::process::id(), label.len()));
                let _ = std::fs::remove_dir_all(&d);
                std::fs::create_dir_all(&d).unwrap();
                std::fs::write(d.join("sq.usda"), "#usda 1.0\n(\n    customLayerData = {\n        string sequence = \"sq\"\n    }\n)\n").unwrap();
                std::fs::write(d.join("sh010.usda"), "#usda 1.0\n(\n    customLayerData = {\n        string shot = \"sh010\"\n    }\n)\n").unwrap();
                std::fs::write(d.join("root.usda"), "#usda 1.0\n(\n    subLayers = [@./sh010.usda@, @./sq.usda@]\n)\n").unwrap();
                let src = format!("loadPlugin -quiet mayaUsdPlugin; select -r `mayaUsd_createStageFromFile {}`; {mel};", support::mel_path(&d.join("root.usda")));
                return Core::new().mel_checked(&src).err().map(|e| format!("{context} / {group} / {label}: `{src}`: {e}"));
            }
            let mut c = Core::new();
            c.mel_checked("polyPlane -n cloth1 -sx 6 -sy 6; polyCube -n box; select -cl; joint -n j1 -p 0 0 0; joint -n j2 -p 0 2 0; joint -n j3 -p 0 4 0; setKeyframe -t 1 -v 0 j2.rx; setKeyframe -t 5 -v 30 j2.rx; setKeyframe -t 9 -v 0 j2.rx;").unwrap();
            let select = match (*context, *group, *label) {
                ("rig", "Skeleton", "IK Handle on Selected Joints") => "select -r j1 j3;",
                ("rig", "Skin", _) => "select -r j1 j2 j3 box;",
                ("rig", "Constrain", _) => "select -r cloth1 box;",
                ("rig", "Motion Capture", "T-Pose Selected Skeleton") | ("rig", "Motion Capture", "Ragdoll Collision Pass") => "select -r j1;",
                ("rig", _, _) => "select -r j2;",
                ("ml", "Deform", _) => "polyCube -n box2; select -r box box2 j1;",
                // A fold wants an edit to fold.
                ("geometry", "History", "Fold Edits Into One Node") | ("geometry", "History", "Fold Edits and Join New Ones") => "polyBevel3 box; select -r box;",
                ("simulation", "Cloth", "Collider from Selected") => "select -r box;",
                ("simulation", _, _) => "select -r cloth1;",
                ("lighting", "Light Linking", _) => "pointLight -n bulb; select -r bulb box;",
                // A stage's render settings want a stage selected, and a camera for the one through the selected camera.
                ("lighting", "USD Render Settings", _) => "loadPlugin -quiet mayaUsdPlugin; camera -n shotCam; select -r `mayaUsd_createStageWithNewLayer`; select -add shotCam;",
                ("lighting", "Render Layers", l) if l.starts_with("Override") => "pointLight -n bulb; createRenderLayer -n night -makeCurrent box bulb; select -r bulb;",
                _ => "select -r box;",
            };
            let src = format!("{select} {};", mel.replace("{root}", "box"));
            c.mel_checked(&src).err().map(|e| format!("{context} / {group} / {label}: `{src}`: {e}"))
        });
        if let Some(e) = one.join().unwrap_or_else(|_| Some(format!("{context} / {group} / {label}: panicked"))) {
            failed.push(e);
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

/// What dragging from a node's port to nothing offers in Geometry: (group, label, MEL).
fn offered(c: &Core, root: &str, from: &str, side: &str) -> Vec<(String, String, String)> {
    let v = offers(c, &serde_json::json!({"context": "geometry", "root": root, "from": from, "side": side}).to_string());
    v.as_array().unwrap().iter().map(|t| (t[0].as_str().unwrap().to_string(), t[1].as_str().unwrap().to_string(), t[2].as_str().unwrap().to_string())).collect()
}

fn mel_of(list: &[(String, String, String)], label: &str) -> String {
    list.iter().find(|t| t.1 == label).unwrap_or_else(|| panic!("no {label} in {:?}", list.iter().map(|t| &t.1).collect::<Vec<_>>())).2.clone()
}

/// What dropping a wire from one node on another offers in Geometry: (label, MEL).
fn drops(c: &Core, root: &str, from: &str, to: &str) -> Vec<(String, String)> {
    let v = connect_options(c, &serde_json::json!({"context": "geometry", "root": root, "from": from, "to": to}).to_string());
    v.as_array().unwrap().iter().map(|t| (t[0].as_str().unwrap().to_string(), t[1].as_str().unwrap().to_string())).collect()
}

/// Points, edges and faces of a mesh, evaluated.
fn counts(c: &mut Core, object: &str) -> String {
    ["-v", "-e", "-f"].iter().map(|k| c.mel_checked(&format!("polyEvaluate {k} {object};")).unwrap().to_string()).collect::<Vec<_>>().join(" ")
}

fn built(mel: &str) -> Core {
    let mut c = Core::new();
    c.mel_checked(mel).unwrap();
    counts(&mut c, "hero");
    c
}

#[test]
fn an_edit_dragged_from_the_port_under_a_node_lands_after_that_node() {
    let mut c = built("polyCube -n hero; polySmooth hero;");
    let list = offered(&c, "hero", "polyCube1", "out");
    let bevel = mel_of(&list, "Bevel");
    assert!(bevel.contains("connectAttr") && bevel.contains("polyBevel3 hero"), "{bevel}");
    c.mel_checked(&format!("{bevel};")).unwrap();
    let v = net(&c, "geometry", "hero");
    assert!(wired(&v, "polyCube1", "polyBevel1") && wired(&v, "polyBevel1", "polySmoothFace1") && wired(&v, "polySmoothFace1", "heroShape"), "{}", v["wires"]);
    assert!(!wired(&v, "polyCube1", "polySmoothFace1") && !wired(&v, "polyBevel1", "heroShape"), "{}", v["wires"]);
    assert!(v["nodes"].as_array().unwrap().iter().all(|n| n["loose"] == false), "{}", v["nodes"]);
    // The mesh is the one the same edits make when they are made in that order.
    let mut direct = built("polyCube -n hero; polyBevel3 hero; polySmooth hero;");
    assert_eq!(counts(&mut c, "hero"), counts(&mut direct, "hero"));
    // The smooth worked on the whole cube, and goes on working on the whole of what it is given.
    assert_eq!(c.mel_checked("getAttr polySmoothFace1.inputComponents;").unwrap(), "f[*]");
    // Only edits are offered in the middle of a history: a deformer goes on its end.
    assert!(list.iter().all(|t| t.0 == "Polygons"), "{list:?}");
}

#[test]
fn an_edit_dragged_from_the_port_above_a_node_lands_before_that_node() {
    let mut c = built("polyCube -n hero; polySmooth hero; polyTriangulate hero;");
    let list = offered(&c, "hero", "polySmoothFace1", "in");
    c.mel_checked(&format!("{};", mel_of(&list, "Bevel"))).unwrap();
    let v = net(&c, "geometry", "hero");
    assert!(wired(&v, "polyCube1", "polyBevel1") && wired(&v, "polyBevel1", "polySmoothFace1") && wired(&v, "polySmoothFace1", "polyTriangulate1") && wired(&v, "polyTriangulate1", "heroShape"), "{}", v["wires"]);
    let mut direct = built("polyCube -n hero; polyBevel3 hero; polySmooth hero; polyTriangulate hero;");
    assert_eq!(counts(&mut c, "hero"), counts(&mut direct, "hero"));
}

#[test]
fn every_edit_put_in_the_middle_makes_what_the_same_order_makes() {
    let labels: Vec<String> = offered(&built("polyCube -n hero; polySmooth hero;"), "hero", "polyCube1", "out").into_iter().map(|t| t.1).collect();
    assert!(labels.len() >= 10, "{labels:?}");
    for label in labels {
        let mut c = built("polyCube -n hero; polySmooth hero;");
        let before = c.log.len();
        c.mel_checked(&format!("{};", mel_of(&offered(&c, "hero", "polyCube1", "out"), &label))).unwrap_or_else(|e| panic!("{label}: {e}"));
        let v = net(&c, "geometry", "hero");
        let made = ids(&v).into_iter().find(|i| !["polyCube1", "polySmoothFace1", "heroShape"].contains(&i.as_str())).unwrap_or_else(|| panic!("{label}: no new node in {:?}", ids(&v)));
        assert!(wired(&v, "polyCube1", &made) && wired(&v, &made, "polySmoothFace1") && wired(&v, "polySmoothFace1", "heroShape") && v["wires"].as_array().unwrap().len() == 3, "{label}: {}", v["wires"]);
        // The same tool from the Tab menu, in that order.
        let mut direct = built("polyCube -n hero;");
        let plain = net(&direct, "geometry", "hero")["tools"].as_array().unwrap().iter().find(|t| t[1] == label.as_str()).unwrap()[2].as_str().unwrap().to_string();
        direct.mel_checked(&format!("{plain}; polySmooth hero;")).unwrap();
        assert_eq!(counts(&mut c, "hero"), counts(&mut direct, "hero"), "{label}");
        let said: Vec<String> = c.log[before..].iter().filter(|l| matches!(l.kind as i32, 2 | 4)).map(|l| l.text.clone()).collect();
        assert!(said.is_empty(), "{label}: {said:?}");
    }
}

#[test]
fn at_the_end_of_a_history_a_port_offers_what_the_tab_menu_does_and_the_plain_command() {
    let c = built("polyCube -n hero; polySmooth hero;");
    for (from, side) in [("polySmoothFace1", "out"), ("heroShape", "in")] {
        let list = offered(&c, "hero", from, side);
        let bevel = mel_of(&list, "Bevel");
        assert_eq!(bevel, "polyBevel3 hero", "{from} {side}");
        assert_eq!(mel_of(&list, "Bend"), "nonLinear -type bend hero");
        assert!(list.iter().all(|t| t.1 != "Delete History"), "{list:?}");
    }
    // Nothing follows the shape in its own network, and nothing comes before the node that makes the mesh.
    assert!(offered(&c, "hero", "heroShape", "out").is_empty());
    assert!(offered(&c, "hero", "polyCube1", "in").is_empty());
    // Other contexts offer nothing from a port yet.
    assert_eq!(offers(&c, &serde_json::json!({"context": "scene", "root": "", "from": "hero", "side": "out"}).to_string()), serde_json::json!([]));
}

#[test]
fn a_shape_with_no_history_takes_its_first_node_from_its_port() {
    let mut c = built("polyCube -n hero; delete -ch hero;");
    let list = offered(&c, "hero", "heroShape", "in");
    assert_eq!(mel_of(&list, "Smooth"), "polySmooth hero");
    c.mel_checked("polySmooth hero;").unwrap();
    let v = net(&c, "geometry", "hero");
    assert!(wired(&v, "polySmoothFace1", "heroShape"), "{}", v["wires"]);
}

#[test]
fn an_edit_is_put_in_under_a_deformer_and_after_one_the_command_alone_is_enough() {
    let mut c = built("polyCube -n hero; polySmooth hero; select -r hero; nonLinear -type bend;");
    // After the deformer is where an edit's command puts its node, as in the reference.
    let after = offered(&c, "hero", "bend1", "out");
    assert_eq!(mel_of(&after, "Bevel"), "polyBevel3 hero");
    assert_eq!(mel_of(&after, "Twist"), "nonLinear -type twist hero");
    c.mel_checked(&format!("{};", mel_of(&offered(&c, "hero", "polyCube1", "out"), "Bevel"))).unwrap();
    let v = net(&c, "geometry", "hero");
    assert!(wired(&v, "polyCube1", "polyBevel1") && wired(&v, "polyBevel1", "polySmoothFace1") && wired(&v, "bend1", "heroShape") && !wired(&v, "polyCube1", "heroShape"), "{}", v["wires"]);
    let mut direct = built("polyCube -n hero; polyBevel3 hero; polySmooth hero; select -r hero; nonLinear -type bend;");
    assert_eq!(counts(&mut c, "hero"), counts(&mut direct, "hero"));
}

#[test]
fn a_wire_dropped_on_a_node_feeds_it_and_what_it_cuts_out_stays_in_sight() {
    let mut c = built("polyCube -n hero; polySmooth hero; polyBevel3 hero;");
    // Already fed, or a loop: nothing to offer.
    assert!(drops(&c, "hero", "polyCube1", "polySmoothFace1").is_empty());
    assert!(drops(&c, "hero", "polyBevel1", "polySmoothFace1").is_empty());
    assert!(drops(&c, "hero", "heroShape", "polyBevel1").is_empty());
    let feed = drops(&c, "hero", "polyCube1", "polyBevel1");
    assert_eq!(feed.len(), 1, "{feed:?}");
    assert_eq!(feed[0].0, "Feed polyBevel1 from polyCube1");
    c.mel_checked(&format!("{};", feed[0].1)).unwrap();
    let v = net(&c, "geometry", "hero");
    assert!(wired(&v, "polyCube1", "polyBevel1") && wired(&v, "polyBevel1", "heroShape") && wired(&v, "polyCube1", "polySmoothFace1"), "{}", v["wires"]);
    assert_eq!(node(&v, "polySmoothFace1")["loose"], true);
    assert_eq!(node(&v, "polySmoothFace1")["info"], "leads nowhere yet");
    assert_eq!(node(&v, "polyBevel1")["loose"], false);
    // The bevel was of every edge and still is: the mesh is a bevelled cube.
    let mut direct = built("polyCube -n hero; polyBevel3 hero;");
    assert_eq!(counts(&mut c, "hero"), counts(&mut direct, "hero"));
    // The smooth wired back in after the bevel: the other order of the same two edits.
    let back = drops(&c, "hero", "polyBevel1", "polySmoothFace1");
    assert_eq!(back.len(), 1, "{back:?}");
    c.mel_checked(&format!("{};", back[0].1)).unwrap();
    let last = drops(&c, "hero", "polySmoothFace1", "heroShape");
    c.mel_checked(&format!("{};", last[0].1)).unwrap();
    let v = net(&c, "geometry", "hero");
    assert!(wired(&v, "polyCube1", "polyBevel1") && wired(&v, "polyBevel1", "polySmoothFace1") && wired(&v, "polySmoothFace1", "heroShape") && !wired(&v, "polyBevel1", "heroShape"), "{}", v["wires"]);
    assert!(v["nodes"].as_array().unwrap().iter().all(|n| n["loose"] == false), "{}", v["nodes"]);
    let mut direct = built("polyCube -n hero; polyBevel3 hero; polySmooth hero;");
    assert_eq!(counts(&mut c, "hero"), counts(&mut direct, "hero"));
}

#[test]
fn a_node_fed_by_one_object_and_feeding_another_is_not_a_loose_end() {
    let c = built("polySphere -n hero; polySphere -n other; blendShape -n mix hero other;");
    let v = net(&c, "geometry", "hero");
    assert!(!ids(&v).contains(&"mix".to_string()), "{:?}", ids(&v));
}

fn made(mel: &str) -> Core {
    let mut c = Core::new();
    c.mel_checked(mel).unwrap();
    c
}

/// A node's rectangle and its button's, if it has one, in the network's units.
fn rects(n: &Value) -> ([f64; 4], Option<[f64; 4]>) {
    use aztek_host::context_graph::{NODE_H, NODE_W};
    let (x, y) = (n["x"].as_f64().unwrap(), n["y"].as_f64().unwrap());
    let b = n["button"].as_array().map(|b| [x + b[0].as_f64().unwrap(), y + b[1].as_f64().unwrap(), b[2].as_f64().unwrap(), b[3].as_f64().unwrap()]);
    // A node with rows inside it (the modelling node's edits) is taller by them, as the view draws it.
    let rows = n["rows"].as_array().map_or(0, Vec::len);
    let tall = if rows == 0 { NODE_H } else { NODE_H + rows as f64 * aztek_host::context_graph::ROW_H + 6.0 };
    ([x, y, NODE_W, tall], b)
}

fn touch(a: [f64; 4], b: [f64; 4]) -> bool {
    a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3]
}

/// Every pair of things that sit on one another: two nodes, a button and another node, or two buttons.
fn overlaps(v: &Value) -> Vec<String> {
    let all: Vec<(&str, [f64; 4], Option<[f64; 4]>)> = v["nodes"].as_array().unwrap().iter().map(|n| (n["id"].as_str().unwrap(), rects(n).0, rects(n).1)).collect();
    let mut found = Vec::new();
    for (i, a) in all.iter().enumerate() {
        for (j, b) in all.iter().enumerate() {
            if i < j && touch(a.1, b.1) {
                found.push(format!("{} on {}", a.0, b.0));
            }
            if i != j && a.2.is_some_and(|button| touch(button, b.1)) {
                found.push(format!("the button of {} on {}", a.0, b.0));
            }
            if i < j && a.2.zip(b.2).is_some_and(|(p, q)| touch(p, q)) {
                found.push(format!("the button of {} on the button of {}", a.0, b.0));
            }
        }
    }
    found
}

#[test]
fn a_button_sits_beside_its_node_and_a_node_without_one_has_none() {
    use aztek_host::context_graph::{NODE_H, NODE_W};
    let c = made("createNode -n smol azModel; setAttr -type \"string\" smol.source \"smollm2-135m\"; createNode -n ask azInfer; connectAttr smol.message ask.model[0]; createNode -n empty azModel;");
    let v = net(&c, "ml", "");
    let b = node(&v, "smol")["button"].as_array().expect("a model to fetch has a Download button").iter().map(|x| x.as_f64().unwrap()).collect::<Vec<_>>();
    assert!(b[0] > NODE_W && b[1] > 0.0 && b[1] + b[3] < NODE_H, "to the right of the node, within its height: {b:?}");
    // The longer the word, the wider the button.
    let run = node(&v, "ask")["button"][2].as_f64().unwrap();
    assert!(b[2] > run, "Download {} against Run {run}", b[2]);
    // A model with no source has nothing to do yet.
    assert!(node(&v, "empty")["button"].is_null() && node(&v, "empty")["actions"].as_array().unwrap().is_empty());
}

#[test]
fn outputs_in_one_row_keep_clear_of_each_others_buttons() {
    let c = made(
        "polyCube -n box; camera -n shotCam; camera -n sideCam;
         createNode -n wide azRenderOut; setAttr -type \"string\" wide.camera \"shotCam\";
         createNode -n close azRenderOut; setAttr -type \"string\" close.camera \"sideCam\";
         createNode -n boxCache azCacheOut; connectAttr -na box.message boxCache.objects;
         createNode -n night azJob; connectAttr -na wide.message night.outputs; connectAttr -na close.message night.outputs; connectAttr -na boxCache.message night.outputs;
         createNode -n here azDispatcher; connectAttr here.message night.dispatcher[0];",
    );
    let v = net(&c, "compute", "");
    for id in ["wide", "close", "boxCache", "night"] {
        assert!(node(&v, id)["button"].is_array(), "{id} has a Run button");
    }
    assert!(overlaps(&v).is_empty(), "{:?}", overlaps(&v));
    // The three outputs are one row, left to right, each starting past the button before it.
    let mut row: Vec<&Value> = ["wide", "close", "boxCache"].iter().map(|id| node(&v, id)).collect();
    assert!(row.iter().all(|n| n["y"] == row[0]["y"]), "one row");
    row.sort_by(|a, b| a["x"].as_f64().unwrap().total_cmp(&b["x"].as_f64().unwrap()));
    for pair in row.windows(2) {
        let end = rects(pair[0]).1.map(|b| b[0] + b[2]).unwrap();
        assert!(pair[1]["x"].as_f64().unwrap() > end, "{} starts at {} and the button before it ends at {end}", pair[1]["id"], pair[1]["x"]);
    }
}

#[test]
fn nodes_with_no_wire_keep_clear_of_each_others_buttons() {
    // Models not fetched yet and questions not wired to one: rows of loose nodes, each with a button.
    let mut mel = String::new();
    for k in 0..8 {
        mel += &format!("createNode -n model{k} azModel; setAttr -type \"string\" model{k}.source \"smollm2-135m\"; createNode -n ask{k} azInfer;");
    }
    let v = net(&made(&mel), "ml", "");
    assert_eq!(v["nodes"].as_array().unwrap().iter().filter(|n| n["button"].is_array()).count(), 16);
    assert!(overlaps(&v).is_empty(), "{:?}", overlaps(&v));
}

#[test]
fn one_model_feeding_many_keeps_their_buttons_apart_and_stays_over_their_middle() {
    let mut mel = String::from("createNode -n qwen azModel; setAttr -type \"string\" qwen.source \"qwen2.5-0.5b\";");
    for k in 0..5 {
        mel += &format!("createNode -n ask{k} azInfer; connectAttr qwen.message ask{k}.model[0];");
    }
    let v = net(&made(&mel), "ml", "");
    assert!(overlaps(&v).is_empty(), "{:?}", overlaps(&v));
    let xs: Vec<f64> = (0..5).map(|k| node(&v, &format!("ask{k}"))["x"].as_f64().unwrap()).collect();
    let middle = xs.iter().sum::<f64>() / 5.0;
    assert!((node(&v, "qwen")["x"].as_f64().unwrap() - middle).abs() < 1e-6, "the model sits over the middle of what it feeds");
}

#[test]
fn a_row_with_no_buttons_is_spaced_as_before() {
    let c = made("polyCube -n a; polyCube -n b; polyCube -n c; parentConstraint a b; parentConstraint a c;");
    let v = net(&c, "scene", "");
    let (b, c2) = (node(&v, "b")["x"].as_f64().unwrap(), node(&v, "c")["x"].as_f64().unwrap());
    assert_eq!((b - c2).abs(), 190.0);
    assert!(overlaps(&v).is_empty(), "{:?}", overlaps(&v));
}

/// The modelling node in Geometry: its line says it joins new edits, and its menu turns that on and off from MEL.
#[test]
fn the_modelling_node_offers_joining_new_edits() {
    let mut c = Core::new();
    c.mel_checked("polyCube -n box; polyExtrudeFacet -ltz 1 box.f[1]; polyBevel3 box.e[0]; polyEdits -fold -n boxEdits box;").unwrap();
    let labels = |c: &Core| -> Vec<String> { node(&net(c, "geometry", "box"), "boxEdits")["actions"].as_array().unwrap().iter().map(|a| a[0].as_str().unwrap().to_string()).collect() };
    let info = |c: &Core| node(&net(c, "geometry", "box"), "boxEdits")["info"].as_str().unwrap().to_string();
    assert_eq!(labels(&c), ["Unfold", "Join New Edits"]);
    assert_eq!(info(&c), "2 edits");
    let on = node(&net(&c, "geometry", "box"), "boxEdits")["actions"][1][1].as_str().unwrap().to_string();
    c.mel_checked(&format!("{on};")).unwrap();
    assert_eq!(c.mel_checked("polyEdits -q -jn boxEdits;").unwrap(), serde_json::json!(true));
    assert_eq!(labels(&c), ["Unfold", "Stop Joining New Edits"]);
    assert_eq!(info(&c), "2 edits, joins new");
    // An edit, then another: the first joins, the newest stays a node of its own.
    c.mel_checked("polyExtrudeFacet -ltz 0.5 box.f[1]; move -r 0 0.2 0 box.vtx[2]; move -r 0.1 0 0 box.vtx[3];").unwrap();
    let v = net(&c, "geometry", "box");
    assert_eq!(node(&v, "boxEdits")["info"], "3 edits, joins new");
    assert!(wired(&v, "boxEdits", "polyTweak1"), "{}", v["wires"]);
    let off = node(&v, "boxEdits")["actions"][1][1].as_str().unwrap().to_string();
    c.mel_checked(&format!("{off};")).unwrap();
    assert_eq!(c.mel_checked("polyEdits -q -joinNew box;").unwrap(), serde_json::json!(false));
    // The flags the wrong way round are errors, and change nothing.
    assert!(c.mel_checked("polyEdits -e box;").is_err());
    assert!(c.mel_checked("polyEdits -unfold -jn 1 boxEdits;").is_err());
    assert_eq!(info(&c), "3 edits");
    // Undo takes the last change back.
    c.mel_checked("undo;").unwrap();
    assert_eq!(info(&c), "3 edits, joins new");
}

/// Geometry 1c: the modelling node lists its edits inside it, and each row's menu turns an edit off, moves it, takes it
/// out, and sets its settings, by the commands a script would run.
#[test]
fn the_modelling_node_lists_its_edits_and_each_row_changes_one() {
    let mut c = Core::new();
    c.mel_checked("polyCube -n box; polyBevel3 -o 0.25 -sg 3 box.e[0]; polyExtrudeFacet -ltz 1 box.f[1]; move -r 0 0.3 0 box.vtx[2]; polyEdits -fold -n boxEdits box; polySmooth box;").unwrap();
    let rows = |c: &Core| node(&net(c, "geometry", "box"), "boxEdits")["rows"].as_array().unwrap().clone();
    let r = rows(&c);
    let texts: Vec<&str> = r.iter().map(|x| x["text"].as_str().unwrap()).collect();
    assert_eq!(texts, ["1. Bevel e[0]", "2. Extrude Face f[1]", "3. Point Move (1 point)"]);
    let labels = |row: &Value| -> Vec<String> { row["actions"].as_array().unwrap().iter().map(|a| a[0].as_str().unwrap().to_string()).collect() };
    assert_eq!(labels(&r[0]), ["Turn Off", "Settings...", "Move Down", "Take Out"]);
    assert_eq!(labels(&r[1]), ["Turn Off", "Settings...", "Move Up", "Move Down", "Take Out"]);
    assert_eq!(labels(&r[2]), ["Turn Off", "Move Up", "Take Out"], "a point move has no settings");
    let offset = r[0]["settings"].as_array().unwrap().iter().find(|s| s[0] == "offset").expect("offset");
    assert_eq!(offset[1], "float");
    assert_eq!(offset[2].as_str().unwrap().parse::<f64>().unwrap(), 0.25);

    // Turn Off from the row: struck through in the view, one edit off in the node's line.
    let mel = |row: &Value, label: &str| row["actions"].as_array().unwrap().iter().find(|a| a[0] == label).unwrap()[1].as_str().unwrap().to_string();
    c.mel_checked(&format!("{};", mel(&r[1], "Turn Off"))).unwrap();
    let v = net(&c, "geometry", "box");
    assert_eq!(node(&v, "boxEdits")["rows"][1]["on"], false);
    assert_eq!(node(&v, "boxEdits")["rows"][1]["actions"][0][0], "Turn On");
    assert_eq!(node(&v, "boxEdits")["info"], "3 edits, 1 off");
    // Settings: what the view's editor runs, the values quoted.
    let set = r[0]["set"].as_str().unwrap().replace("{settings}", "-setting \"offset\" \"0.1\" -setting \"segments\" \"1\"");
    c.mel_checked(&format!("{set};")).unwrap();
    let r = rows(&c);
    let offset = r[0]["settings"].as_array().unwrap().iter().find(|s| s[0] == "offset").unwrap();
    assert_eq!(offset[2].as_str().unwrap().parse::<f64>().unwrap(), 0.1);
    // A wrong value is an error and changes nothing.
    let bad = r[0]["set"].as_str().unwrap().replace("{settings}", "-setting \"offset\" \"lots\"");
    assert!(c.mel_checked(&format!("{bad};")).is_err());
    assert_eq!(rows(&c), r);
    // Move Up, then Take Out.
    c.mel_checked(&format!("{};", mel(&r[2], "Move Up"))).unwrap();
    let r = rows(&c);
    assert_eq!(r[1]["text"], "2. Point Move (1 point)");
    c.mel_checked(&format!("{};", mel(&r[0], "Take Out"))).unwrap();
    let r = rows(&c);
    assert_eq!(r.len(), 2);
    assert_eq!(r[0]["text"], "1. Point Move (1 point)");
    // Each was one step of undo.
    c.mel_checked("undo; undo;").unwrap();
    assert_eq!(rows(&c).len(), 3);
    assert_eq!(c.mel_checked("polyEdits -q boxEdits;").unwrap(), serde_json::json!(["polyBevel3", "polyExtrudeFace", "polyTweak"]));
    assert!(c.mel_checked("polyEdits -q -index 2 -settings boxEdits;").unwrap().as_array().unwrap().is_empty(), "a point move has no settings");
    assert_eq!(c.mel_checked("polyEdits -q -index 1 -on boxEdits;").unwrap(), serde_json::json!(false), "the extrude, still off");

    // The node is taller by its rows, and the smooth under it is laid out clear of them.
    let v = net(&c, "geometry", "box");
    assert!(overlaps(&v).is_empty(), "{:?}", overlaps(&v));
    let (top, below) = (node(&v, "boxEdits")["y"].as_f64().unwrap(), node(&v, "polySmoothFace1")["y"].as_f64().unwrap());
    assert!(below - top >= aztek_host::context_graph::NODE_H + 3.0 * aztek_host::context_graph::ROW_H, "{top} {below}");
}

/// A node of many edits shows the first of them and says how many more there are.
#[test]
fn a_long_run_of_edits_shows_its_first_rows_and_how_many_more() {
    let mut c = Core::new();
    let mut mel = String::from("polyCube -n box;");
    for k in 0..60 {
        mel += &format!("move -r 0 0.001 0 box.vtx[{}]; polyTriangulate box; polyQuad box;", k % 8);
    }
    mel += "polyEdits -fold -n boxEdits box;";
    c.mel_checked(&mel).unwrap();
    let count = c.mel_checked("polyEdits -q -count boxEdits;").unwrap().as_u64().unwrap() as usize;
    assert!(count > aztek_host::context_graph::MAX_ROWS, "{count}");
    let v = net(&c, "geometry", "box");
    let rows = node(&v, "boxEdits")["rows"].as_array().unwrap().clone();
    assert_eq!(rows.len(), aztek_host::context_graph::MAX_ROWS + 1);
    let last = rows.last().unwrap();
    assert!(last["index"].is_null());
    assert!(last["text"].as_str().unwrap().starts_with(&format!("{} more", count - aztek_host::context_graph::MAX_ROWS)), "{last}");
    assert!(overlaps(&v).is_empty(), "{:?}", overlaps(&v));
}

/// Light linking in the Lighting context: the line under a light says what it lights, a light that lights only some
/// objects is wired to them, and a wire dragged from a light to an object offers to light it or stop lighting it.
#[test]
fn light_links_show_in_the_lighting_context() {
    let mut c = Core::new();
    c.mel_checked(
        "polyPlane -n ground; polySphere -n ballA; polySphere -n ballB; \
         directionalLight -n sun; pointLight -n bulb; spotLight -n spot -exclusive true; pointLight -n glow -exclusive true; \
         lightlink -b -light bulb -object ground; lightlink -make -light glow -object ballA; select -cl;",
    )
    .unwrap();
    let v = net(&c, "lighting", "");
    assert_eq!(node(&v, "sun")["info"], "intensity 1, lights all 3");
    assert_eq!(node(&v, "bulb")["info"], "intensity 1, lights 2 of 3");
    assert_eq!(node(&v, "spot")["info"], "intensity 1, lights none");
    assert_eq!(node(&v, "glow")["info"], "intensity 1, lights 1 of 3");
    // Only a light that lights some is wired to what it lights; those stand at the edge.
    assert!(wired(&v, "bulb", "ballA") && wired(&v, "bulb", "ballB") && !wired(&v, "bulb", "ground"), "{}", v["wires"]);
    assert!(wired(&v, "glow", "ballA") && !wired(&v, "glow", "ballB"), "{}", v["wires"]);
    assert!(!wired(&v, "sun", "ballA") && !wired(&v, "spot", "ballA"), "{}", v["wires"]);
    assert_eq!(node(&v, "ballA")["edge"], true);
    // A wire from a light to an object, either way round.
    let opts = |c: &Core, from: &str, to: &str| -> Vec<(String, String)> {
        let v = connect_options(c, &serde_json::json!({"context": "lighting", "root": "", "from": from, "to": to}).to_string());
        v.as_array().unwrap().iter().map(|o| (o[0].as_str().unwrap().to_string(), o[1].as_str().unwrap().to_string())).collect()
    };
    let o = opts(&c, "bulb", "ground");
    assert_eq!(o[0], ("Light ground".to_string(), "lightlink -make -light bulb -object ground".to_string()), "{o:?}");
    let o = opts(&c, "ballB", "sun");
    assert_eq!(o[0], ("Stop Lighting ballB".to_string(), "lightlink -b -light sun -object ballB".to_string()), "{o:?}");
    // Light to light, or to a camera: nothing about linking.
    c.mel_checked("camera -n shot;").unwrap();
    assert!(!opts(&c, "sun", "bulb").iter().any(|(l, _)| l.starts_with("Light") || l.starts_with("Stop")));
    assert!(!opts(&c, "sun", "shot").iter().any(|(l, _)| l.starts_with("Light") || l.starts_with("Stop")));
    // What the menus run does what they say, and undo takes it back.
    c.mel_checked("lightlink -make -light bulb -object ground").unwrap();
    assert_eq!(node(&net(&c, "lighting", ""), "bulb")["info"], "intensity 1, lights all 3");
    c.mel_checked("undo").unwrap();
    assert_eq!(node(&net(&c, "lighting", ""), "bulb")["info"], "intensity 1, lights 2 of 3");
    // An object selected in the scene stands at the edge, ready to be dragged to.
    c.mel_checked("select -r ground").unwrap();
    let v = net(&c, "lighting", "");
    assert_eq!(node(&v, "ground")["edge"], true);
    // The Tab menu makes and breaks links between what is selected.
    let tools = v["tools"].as_array().unwrap();
    let mel_of = |label: &str| tools.iter().find(|t| t[1].as_str().unwrap().starts_with(label)).map(|t| t[2].as_str().unwrap().to_string()).unwrap();
    c.mel_checked(&format!("select -r spot ballB; {}", mel_of("Make Light Links"))).unwrap();
    assert_eq!(node(&net(&c, "lighting", ""), "spot")["info"], "intensity 1, lights 1 of 3");
    c.mel_checked(&format!("select -r spot ballB; {}", mel_of("Break Light Links"))).unwrap();
    assert_eq!(node(&net(&c, "lighting", ""), "spot")["info"], "intensity 1, lights none");
    // With nothing selected the menu's entry fails as a command does, and nothing changes.
    c.mel_checked("select -cl").unwrap();
    assert!(c.mel_checked(&mel_of("Make Light Links")).is_err());
    // A linked object deleted: the light's line counts what is left, and no wire leads to nothing.
    c.mel_checked("delete ballA").unwrap();
    let v = net(&c, "lighting", "");
    assert_eq!(node(&v, "glow")["info"], "intensity 1, lights none");
    assert!(!ids(&v).iter().any(|i| i == "ballA"));
}

/// A light that lights many objects but not all is not wired to them: its line says how many.
#[test]
fn a_light_that_lights_many_is_not_wired_to_each() {
    let mut c = Core::new();
    c.mel_checked("for ($i = 0; $i < 20; $i++) polyCube -n (\"box\" + $i); pointLight -n bulb; lightlink -b -light bulb -object box0; pointLight -n few -exclusive true; for ($i = 0; $i < 12; $i++) lightlink -make -light few -object (\"box\" + $i);").unwrap();
    let v = net(&c, "lighting", "");
    assert_eq!(node(&v, "bulb")["info"], "intensity 1, lights 19 of 20");
    assert!(!v["wires"].as_array().unwrap().iter().any(|w| w[0] == "bulb" && w[1] != "defaultHaroldRenderOptions"), "{}", v["wires"]);
    assert_eq!(node(&v, "few")["info"], "intensity 1, lights 12 of 20");
    assert!(wired(&v, "few", "box11") && !wired(&v, "few", "box12"));
}

/// Collections in the Lighting context: a collection is wired to what it gathers, a light linked to it is wired to it
/// and not to each object, its line says what it gathers, and wires dragged to it link lights and put objects in or out.
#[test]
fn collections_show_and_take_links_in_the_lighting_context() {
    let mut c = Core::new();
    c.mel_checked(
        "polyPlane -n ground; polySphere -n lampA; polySphere -n lampB; polySphere -n lampBroken; polyCube -n crate; \
         pointLight -n glow -exclusive true; directionalLight -n sun; \
         collection -n lamps -pattern \"lamp* -lampBroken\" -types mesh; lightlink -make -light glow -object lamps; select -cl;",
    )
    .unwrap();
    let v = net(&c, "lighting", "");
    assert_eq!(node(&v, "lamps")["info"], "gathers 2: lamp* -lampBroken, mesh");
    assert!(wired(&v, "lamps", "lampA") && wired(&v, "lamps", "lampB") && !wired(&v, "lamps", "lampBroken"), "{}", v["wires"]);
    assert_eq!(node(&v, "lampA")["edge"], true);
    // The light is wired to the collection, not to each lamp, and its line counts what it lights.
    assert!(wired(&v, "glow", "lamps") && !wired(&v, "glow", "lampA"), "{}", v["wires"]);
    assert_eq!(node(&v, "glow")["info"], "intensity 1, lights 2 of 5");
    // A collection of lights linked to a collection is wired to it.
    c.mel_checked("collection -n bulbs -pattern \"glow\" -types light; lightlink -make -light bulbs -object lamps; lightlink -make -light bulbs -object crate").unwrap();
    let v = net(&c, "lighting", "");
    assert!(wired(&v, "bulbs", "lamps") && wired(&v, "bulbs", "glow") && wired(&v, "bulbs", "crate"), "{}", v["wires"]);
    c.mel_checked("undo; undo; undo").unwrap();
    let v = net(&c, "lighting", "");
    // A collection is no light: it feeds no render settings.
    assert!(!wired(&v, "lamps", "defaultHaroldRenderOptions"), "{}", v["wires"]);
    // A lamp made later joins it.
    c.mel_checked("polySphere -n lampC").unwrap();
    let v = net(&c, "lighting", "");
    assert_eq!(node(&v, "lamps")["info"], "gathers 3: lamp* -lampBroken, mesh");
    assert_eq!(node(&v, "glow")["info"], "intensity 1, lights 3 of 6");
    let opts = |c: &Core, from: &str, to: &str| -> Vec<(String, String)> {
        let v = connect_options(c, &serde_json::json!({"context": "lighting", "root": "", "from": from, "to": to}).to_string());
        v.as_array().unwrap().iter().map(|o| (o[0].as_str().unwrap().to_string(), o[1].as_str().unwrap().to_string())).collect()
    };
    // Light to collection, either way round.
    assert_eq!(opts(&c, "sun", "lamps")[0], ("Light lamps".to_string(), "lightlink -make -light sun -object lamps".to_string()));
    assert_eq!(opts(&c, "lamps", "glow")[0], ("Stop Lighting lamps".to_string(), "lightlink -b -light glow -object lamps".to_string()));
    // Object to collection: add it, leave a gathered one out of the pattern, take one added by hand out.
    let o = opts(&c, "crate", "lamps");
    assert_eq!(o[0], ("Add crate to lamps".to_string(), "sets -add lamps crate".to_string()), "{o:?}");
    c.mel_checked(&o[0].1).unwrap();
    assert_eq!(opts(&c, "crate", "lamps")[0], ("Take crate out of lamps".to_string(), "sets -rm lamps crate".to_string()));
    let o = opts(&c, "lampA", "lamps");
    assert_eq!(o[0].0, "Leave lampA out of lamps", "{o:?}");
    c.mel_checked(&o[0].1).unwrap();
    assert_eq!(node(&net(&c, "lighting", ""), "lamps")["info"], "gathers 3: lamp* -lampBroken -lampA, mesh");
    c.mel_checked("undo").unwrap();
    assert_eq!(node(&net(&c, "lighting", ""), "lamps")["info"], "gathers 4: lamp* -lampBroken, mesh");
    // Two collections dragged together, or an object from the collection: nothing.
    c.mel_checked("collection -n other -pattern ground").unwrap();
    assert!(opts(&c, "other", "lamps").is_empty());
    assert!(!opts(&c, "lamps", "crate").iter().any(|(l, _)| l.contains("lamps")));
    // The Tab menu makes them.
    let tools = net(&c, "lighting", "")["tools"].as_array().unwrap().clone();
    let mel_of = |label: &str| tools.iter().find(|t| t[1].as_str().unwrap() == label).map(|t| t[2].as_str().unwrap().to_string()).unwrap();
    c.mel_checked(&format!("select -r ground crate; {}", mel_of("Collection of the Selected"))).unwrap();
    let made = c.mel_checked("ls -sl").unwrap();
    let v = net(&c, "lighting", "");
    let name = match &made {
        Value::Array(a) => a[0].as_str().unwrap().to_string(),
        v => v.as_str().unwrap().to_string(),
    };
    assert_eq!(node(&v, &name)["info"], "gathers 2: ground crate");
    c.mel_checked(&mel_of("All Lights")).unwrap();
    c.mel_checked("select -cl").unwrap();
    assert!(c.mel_checked(&mel_of("Collection of the Selected")).is_err());
    // An empty one says so, and a collection of more than LINKS_SHOWN is not wired to each.
    c.mel_checked("collection -n nothing; for ($i = 0; $i < 20; $i++) polyCube -n (\"brick\" + $i); collection -n bricks -pattern \"brick*\";").unwrap();
    let v = net(&c, "lighting", "");
    assert_eq!(node(&v, "nothing")["info"], "gathers nothing yet");
    assert_eq!(node(&v, "bricks")["info"], "gathers 20: brick*");
    assert!(!wired(&v, "bricks", "brick0"));
}

/// The lighting network of a scene with no objects says nothing of what its lights light.
#[test]
fn light_links_say_nothing_with_no_objects() {
    let mut c = Core::new();
    c.mel_checked("pointLight -n bulb -exclusive true").unwrap();
    assert_eq!(node(&net(&c, "lighting", ""), "bulb")["info"], "intensity 1");
}

/// Light filters stand over the lights they act on, wired to them, each with a line on what it does; a wire dragged
/// between a filter and a light puts it on the light or takes it off; the Tab menu makes them on the selected lights.
#[test]
fn light_filters_stand_over_their_lights() {
    let mut c = Core::new();
    c.mel_checked(
        "polyPlane -n ground; pointLight -n bulb; spotLight -n spot; \
         createNode aiLightDecay -n fade; setAttr fade.useFarAtten 1; setAttr fade.farStart 4; setAttr fade.farEnd 9; \
         connectAttr -na fade.message bulbShape.aiFilters; \
         string $b = `createNode aiLightBlocker -n flagShape`; string $p[] = `listRelatives -p $b`; rename $p[0] flag; \
         setAttr flagShape.density 1; connectAttr -na flagShape.message spotShape.aiFilters; select -cl;",
    )
    .unwrap();
    let v = net(&c, "lighting", "");
    assert!(wired(&v, "fade", "bulb") && wired(&v, "flag", "spot"), "{}", v["wires"]);
    assert!(!wired(&v, "fade", "defaultHaroldRenderOptions") && !wired(&v, "flag", "defaultHaroldRenderOptions"), "{}", v["wires"]);
    let y = |id: &str| node(&v, id)["y"].as_f64().unwrap();
    assert!(y("fade") < y("bulb") && y("flag") < y("spot"));
    assert_eq!(node(&v, "fade")["info"], "fades out 4 to 9");
    assert_eq!(node(&v, "flag")["info"], "box, density 1");
    assert_eq!(node(&v, "flag")["type"], "aiLightBlocker");
    // Wires either way round.
    let o = options(&c, "lighting", "flag", "bulb");
    assert_eq!(o, vec![("Filter bulb".to_string(), "connectAttr -na flagShape.message bulbShape.aiFilters".to_string())], "{o:?}");
    let o = options(&c, "lighting", "spot", "flag");
    assert_eq!(o[0].0, "Stop Filtering spot", "{o:?}");
    c.mel_checked(&o[0].1).unwrap();
    let v = net(&c, "lighting", "");
    assert!(!wired(&v, "flag", "spot"));
    assert_eq!(node(&v, "flag")["info"], "box, density 1, on no light");
    c.mel_checked("undo").unwrap();
    assert!(wired(&net(&c, "lighting", ""), "flag", "spot"));
    // Light to light: nothing about filters.
    assert!(!options(&c, "lighting", "bulb", "spot").iter().any(|(l, _)| l.contains("Filter")));
    // The Tab menu: a blocker and a decay on the selected lights, the new filter selected.
    let tools = v["tools"].as_array().unwrap().clone();
    let mel_of = |label: &str| tools.iter().find(|t| t[1].as_str().unwrap().starts_with(label)).map(|t| t[2].as_str().unwrap().to_string()).unwrap();
    c.mel_checked(&format!("select -r bulb spot; {}", mel_of("Blocker"))).unwrap();
    let made = c.mel_checked("ls -sl").unwrap();
    let made = made.as_array().unwrap()[0].as_str().unwrap().to_string();
    let v = net(&c, "lighting", "");
    assert!(wired(&v, &made, "bulb") && wired(&v, &made, "spot"), "{made} {}", v["wires"]);
    c.mel_checked(&format!("select -r bulb; {}", mel_of("Decay"))).unwrap();
    let made = c.mel_checked("ls -sl").unwrap().as_array().unwrap()[0].as_str().unwrap().to_string();
    let v = net(&c, "lighting", "");
    assert!(wired(&v, &made, "bulb"), "{made} {}", v["wires"]);
    assert_eq!(node(&v, &made)["info"], "fades out 5 to 10");
    // With no light selected the filter is made on none, and says so.
    c.mel_checked(&format!("select -cl; {}", mel_of("Blocker"))).unwrap();
    let made = c.mel_checked("ls -sl").unwrap().as_array().unwrap()[0].as_str().unwrap().to_string();
    assert_eq!(node(&net(&c, "lighting", ""), &made)["info"], "box, density 1, on no light");
    // A light deleted from under its filter: the filter stays, on no light.
    c.mel_checked("delete spot").unwrap();
    assert_eq!(node(&net(&c, "lighting", ""), "flag")["info"], "box, density 1, on no light");
}

#[test]
fn gobos_and_barn_doors_stand_over_their_spots() {
    let mut c = Core::new();
    c.mel_checked(
        "polyPlane -n ground; pointLight -n bulb; spotLight -n spot; \
         createNode aiGobo -n slide; shadingNode -asTexture checker -n tiles; connectAttr tiles.outColor slide.slidemap; \
         connectAttr -na slide.message spotShape.aiFilters; \
         createNode aiBarndoor -n doors; setAttr doors.barndoorTopLeft 0.25; setAttr doors.barndoorTopRight 0.25; \
         setAttr doors.barndoorRightTop 0.9; connectAttr -na doors.message spotShape.aiFilters; select -cl;",
    )
    .unwrap();
    let v = net(&c, "lighting", "");
    assert!(wired(&v, "slide", "spot") && wired(&v, "doors", "spot"), "{}", v["wires"]);
    let y = |id: &str| node(&v, id)["y"].as_f64().unwrap();
    assert!(y("slide") < y("spot") && y("doors") < y("spot"));
    assert_eq!(node(&v, "slide")["info"], "slide tiles");
    assert_eq!(node(&v, "slide")["type"], "aiGobo");
    assert_eq!(node(&v, "doors")["info"], "flaps top 0.25, right 0.9 to 1");
    // A drag from the gobo to the point light offers to filter it; once there, the line says it is on no spot.
    let o = options(&c, "lighting", "slide", "bulb");
    assert_eq!(o, vec![("Filter bulb".to_string(), "connectAttr -na slide.message bulbShape.aiFilters".to_string())], "{o:?}");
    let o = options(&c, "lighting", "spot", "slide");
    assert_eq!(o[0].0, "Stop Filtering spot", "{o:?}");
    c.mel_checked(&o[0].1).unwrap();
    assert_eq!(node(&net(&c, "lighting", ""), "slide")["info"], "slide tiles, on no light");
    c.mel_checked("connectAttr -na slide.message bulbShape.aiFilters; setAttr slide.density 0.5; disconnectAttr tiles.outColor slide.slidemap").unwrap();
    assert_eq!(node(&net(&c, "lighting", ""), "slide")["info"], "slide a colour, density 0.5, on no spot light");
    // The Tab menu: a gobo with a checker on its slide, and barn doors, on the selected spots only.
    let tools = v["tools"].as_array().unwrap().clone();
    let mel_of = |label: &str| tools.iter().find(|t| t[1].as_str().unwrap().starts_with(label)).map(|t| t[2].as_str().unwrap().to_string()).unwrap();
    c.mel_checked(&format!("select -r bulb spot; {}", mel_of("Gobo"))).unwrap();
    let made = c.mel_checked("ls -sl").unwrap().as_array().unwrap()[0].as_str().unwrap().to_string();
    let v = net(&c, "lighting", "");
    assert!(wired(&v, &made, "spot") && !wired(&v, &made, "bulb"), "{made} {}", v["wires"]);
    assert!(node(&v, &made)["info"].as_str().unwrap().starts_with("slide checker"), "{}", node(&v, &made)["info"]);
    c.mel_checked(&format!("select -r spot; {}", mel_of("Barn Doors"))).unwrap();
    let made = c.mel_checked("ls -sl").unwrap().as_array().unwrap()[0].as_str().unwrap().to_string();
    let v = net(&c, "lighting", "");
    assert!(wired(&v, &made, "spot"));
    assert_eq!(node(&v, &made)["info"], "flaps top 0.2, bottom 0.8");
    // Nothing selected: made on no light, and said. Twice over: two of them, no error.
    for _ in 0..2 {
        c.mel_checked(&format!("select -cl; {}", mel_of("Barn Doors"))).unwrap();
        let made = c.mel_checked("ls -sl").unwrap().as_array().unwrap()[0].as_str().unwrap().to_string();
        assert_eq!(node(&net(&c, "lighting", ""), &made)["info"], "flaps top 0.2, bottom 0.8, on no light");
    }
    // The spot deleted from under them: the filters stay.
    c.mel_checked("delete spot").unwrap();
    assert_eq!(node(&net(&c, "lighting", ""), "doors")["info"], "flaps top 0.25, right 0.9 to 1, on no light");
    c.mel_checked("undo").unwrap();
    assert!(wired(&net(&c, "lighting", ""), "doors", "spot"));
}

// ============================================================================================================ Materials

fn options(c: &Core, context: &str, from: &str, to: &str) -> Vec<(String, String)> {
    let v = connect_options(c, &serde_json::json!({"context": context, "from": from, "to": to}).to_string());
    v.as_array().unwrap().iter().map(|o| (o[0].as_str().unwrap().to_string(), o[1].as_str().unwrap().to_string())).collect()
}

#[test]
fn materials_flow_from_textures_to_materials_to_groups_to_objects() {
    let mut c = Core::new();
    c.mel_checked(
        "polyCube -n box; polySphere -n ball; polyPlane -n floor;
         string $m = `shadingNode -asShader standardSurface -n paint`;
         string $sg = `sets -renderable true -noSurfaceShader true -empty -n paintSG`;
         connectAttr paint.outColor paintSG.surfaceShader;
         sets -e -forceElement paintSG box ball;
         shadingNode -asTexture checker -n tiles; shadingNode -asUtility place2dTexture -n tilesPlace;
         connectAttr tilesPlace.outUV tiles.uvCoord; connectAttr tiles.outColor paint.baseColor;",
    )
    .unwrap();
    let v = net(&c, "materials", "");
    let got = ids(&v);
    for want in ["tilesPlace", "tiles", "paint", "paintSG", "box", "ball", "lambert1", "initialShadingGroup", "floor"] {
        assert!(got.contains(&want.to_string()), "{want} not in {got:?}");
    }
    // The flow runs down: placement, texture, material, group, then the objects in it.
    assert!(wired(&v, "tilesPlace", "tiles") && wired(&v, "tiles", "paint") && wired(&v, "paint", "paintSG"), "{}", v["wires"]);
    assert!(wired(&v, "paintSG", "box") && wired(&v, "paintSG", "ball") && !wired(&v, "box", "paintSG"), "{}", v["wires"]);
    assert!(wired(&v, "initialShadingGroup", "floor"), "{}", v["wires"]);
    assert!(node(&v, "tiles")["y"].as_f64() < node(&v, "paint")["y"].as_f64() && node(&v, "paint")["y"].as_f64() < node(&v, "paintSG")["y"].as_f64());
    // The objects are at the edge and at home in the scene; the shading nodes are at home here.
    assert_eq!(node(&v, "box")["edge"], true);
    assert_eq!(node(&v, "paint")["edge"], false);
    assert_eq!(node(&v, "paint")["home"], "materials");
    // What a glance should tell.
    assert_eq!(node(&v, "paintSG")["info"], "on 2 objects");
    assert_eq!(node(&v, "paint")["info"], "colour from tiles");
    assert_eq!(node(&v, "lambert1")["info"], "colour 0.50 0.50 0.50");
    // A material's button assigns it to what is selected.
    assert_eq!(node(&v, "paint")["actions"][0], serde_json::json!(["Assign", "hyperShade -assign paint"]));
    // The bookkeeping every shading node hangs off is not in the network.
    for quiet in ["defaultTextureList1", "defaultShaderList1", "defaultRenderUtilityList1", "defaultColorMgtGlobals", "renderPartition", "lightLinker1", "initialMaterialInfo"] {
        assert!(!got.contains(&quiet.to_string()), "{quiet} in {got:?}");
    }
    // The tab is fourth from the end of the row, before Lighting, and counts the shading nodes.
    let tabs: Vec<&str> = v["contexts"].as_array().unwrap().iter().map(|t| t[0].as_str().unwrap()).collect();
    assert_eq!(tabs, ["scene", "geometry", "simulation", "rig", "materials", "lighting", "compute", "compositing", "ml", "realtime"]);
    // Listed by the command too.
    let listed = c.mel_checked("contextView -nodes -context materials;").unwrap().to_string();
    assert!(listed.contains("paintSG"), "{listed}");
}

#[test]
fn an_empty_scene_shows_the_default_material_and_group_and_no_other_defaults() {
    let c = Core::new();
    let v = net(&c, "materials", "");
    let mut got = ids(&v);
    got.sort();
    assert_eq!(got, vec!["initialShadingGroup".to_string(), "lambert1".to_string()]);
    assert!(wired(&v, "lambert1", "initialShadingGroup"));
    assert_eq!(node(&v, "initialShadingGroup")["info"], "on nothing yet");
    // The standard surface every scene has comes in once something uses it.
    let mut c = Core::new();
    c.mel_checked("polyCube -n box; hyperShade -assign standardSurface1 box;").unwrap();
    let got = ids(&net(&c, "materials", ""));
    assert!(got.contains(&"standardSurface1".to_string()), "{got:?}");
    assert!(!got.contains(&"particleCloud1".to_string()) && !got.contains(&"initialParticleSE".to_string()), "{got:?}");
}

#[test]
fn a_utility_wired_into_a_material_is_part_of_its_network() {
    let mut c = Core::new();
    c.mel_checked(
        "polyCube -n box; shadingNode -asShader lambert -n clay; hyperShade -assign clay box;
         shadingNode -asTexture fractal -n grain; shadingNode -asUtility gammaCorrect -n lift;
         connectAttr grain.outColor lift.value; connectAttr lift.outValue clay.color;
         shadingNode -asUtility multiplyDivide -n loose;",
    )
    .unwrap();
    let v = net(&c, "materials", "");
    assert!(wired(&v, "grain", "lift") && wired(&v, "lift", "clay"), "{}", v["wires"]);
    assert_eq!(node(&v, "lift")["edge"], false);
    assert_eq!(node(&v, "clay")["info"], "colour from lift");
    // A utility wired to no shading node is not shading.
    assert!(!ids(&v).contains(&"loose".to_string()));
}

#[test]
fn faces_in_two_groups_put_the_object_under_both() {
    let mut c = Core::new();
    c.mel_checked(
        "polyCube -n crate; shadingNode -asShader lambert -n wood; shadingNode -asShader lambert -n label;
         hyperShade -assign wood crate; sets -e -forceElement `sets -renderable true -noSurfaceShader true -empty -n labelSG` crate.f[1];
         connectAttr label.outColor labelSG.surfaceShader;",
    )
    .unwrap();
    let v = net(&c, "materials", "");
    let wood_sg = c.mel_checked("listConnections -type shadingEngine wood;").unwrap()[0].as_str().unwrap().to_string();
    assert!(wired(&v, &wood_sg, "crate") && wired(&v, "labelSG", "crate"), "{}", v["wires"]);
    assert_eq!(node(&v, "labelSG")["info"], "on 1 object");
}

#[test]
fn the_materials_tab_menu_makes_each_node_as_the_hypershade_makes_it() {
    let mut c = Core::new();
    let v = net(&c, "materials", "");
    let tools: Vec<(String, String, String)> = v["tools"].as_array().unwrap().iter().map(|t| (t[0].as_str().unwrap().to_string(), t[1].as_str().unwrap().to_string(), t[2].as_str().unwrap().to_string())).collect();
    let groups: std::collections::BTreeSet<&str> = tools.iter().map(|t| t.0.as_str()).collect();
    assert_eq!(groups, ["2D Textures", "3D Textures", "Harold", "Materials", "Utilities"].into_iter().collect());
    for (group, label, mel) in &tools {
        let before: Vec<String> = ids(&net(&c, "materials", ""));
        // As the view runs a pick: in one chunk of undo.
        c.mel_checked(&format!("undoInfo -openChunk; {mel}; undoInfo -closeChunk;")).map_err(|e| format!("{group} > {label}: {e}")).unwrap();
        let after = ids(&net(&c, "materials", ""));
        let new: Vec<&String> = after.iter().filter(|n| !before.contains(n)).collect();
        assert!(!new.is_empty(), "{group} > {label} made nothing the network shows");
        // A material comes with its shading group, a texture with its placement, both in the network.
        if group == "Materials" || group == "Harold" {
            let sel = c.mel_checked("ls -sl;").unwrap()[0].as_str().unwrap().to_string();
            let sg = c.mel_checked(&format!("listConnections -type shadingEngine {sel};")).unwrap();
            assert_eq!(sg.as_array().map_or(0, Vec::len), 1, "{label}: {sg}");
            assert!(new.len() >= 2, "{label}: {new:?}");
        }
        if group.ends_with("Textures") {
            assert!(new.len() >= 2, "{label}: {new:?}");
        }
        // Undone in one step.
        c.mel_checked("undo;").unwrap();
        assert_eq!(ids(&net(&c, "materials", "")), before, "{group} > {label} not undone in one step");
    }
}

#[test]
fn a_texture_dragged_onto_a_material_asks_which_input() {
    let mut c = Core::new();
    c.mel_checked(
        "polyCube -n box; shadingNode -asShader standardSurface -n paint; hyperShade -assign paint box;
         shadingNode -asTexture noise -n speckle; shadingNode -asUtility bump2d -n dents;
         shadingNode -asUtility place2dTexture -n where; shadingNode -asTexture checker -n tiles;",
    )
    .unwrap();
    let o = options(&c, "materials", "speckle", "paint");
    assert_eq!(o[0], ("Into Base Color".to_string(), "connectAttr -f speckle.outColor paint.baseColor".to_string()), "{o:?}");
    assert!(o.iter().any(|x| x.0 == "Alpha into Specular Roughness"), "{o:?}");
    assert!(o.iter().all(|x| !x.0.contains("Out")), "{o:?}");
    c.mel_checked(&format!("{};", o[0].1)).unwrap();
    assert!(wired(&net(&c, "materials", ""), "speckle", "paint"));
    // Into a bump and the bump into the material, a placement onto a texture, a texture into a texture.
    let o = options(&c, "materials", "speckle", "dents");
    assert_eq!(o, vec![("Bump from speckle".to_string(), "connectAttr -f speckle.outAlpha dents.bumpValue".to_string())]);
    let o = options(&c, "materials", "dents", "paint");
    assert_eq!(o, vec![("Bump paint".to_string(), "connectAttr -f dents.outNormal paint.normalCamera".to_string())]);
    let o = options(&c, "materials", "where", "tiles");
    assert_eq!(o[0].0, "Place tiles");
    c.mel_checked(&format!("{};", o[0].1)).unwrap();
    assert_eq!(c.mel_checked("isConnected where.outUV tiles.uvCoord;").unwrap(), true);
    let o = options(&c, "materials", "speckle", "tiles");
    assert!(o.iter().any(|x| x.0 == "Into Color1"), "{o:?}");
    // A material into a group; a material or a group onto an object, from either end.
    c.mel_checked("sets -renderable true -noSurfaceShader true -empty -n spareSG; polySphere -n ball;").unwrap();
    assert_eq!(options(&c, "materials", "paint", "spareSG")[0].1, "connectAttr -f paint.outColor spareSG.surfaceShader");
    assert_eq!(options(&c, "materials", "paint", "ball")[0].1, "hyperShade -assign paint ball");
    assert_eq!(options(&c, "materials", "ball", "paint")[0].1, "hyperShade -assign paint ball");
    assert_eq!(options(&c, "materials", "spareSG", "ball")[0].1, "sets -e -forceElement spareSG ball");
    c.mel_checked(&format!("{};", options(&c, "materials", "ball", "paint")[0].1)).unwrap();
    assert!(wired(&net(&c, "materials", ""), &c.mel_checked("listConnections -type shadingEngine paint;").unwrap()[0].as_str().unwrap().to_string(), "ball"));
    // The wrong ways: nothing for a node onto itself, a group onto a texture, a material onto a material, a name
    // that is not there.
    assert!(options(&c, "materials", "paint", "paint").is_empty());
    assert!(options(&c, "materials", "spareSG", "tiles").is_empty());
    c.mel_checked("shadingNode -asShader lambert -n other;").unwrap();
    assert!(options(&c, "materials", "paint", "other").is_empty());
    assert!(options(&c, "materials", "nothingHere", "paint").is_empty());
}

#[test]
fn a_drag_from_a_material_to_nothing_offers_textures_for_its_colour() {
    let mut c = Core::new();
    c.mel_checked("shadingNode -asShader blinn -n shiny; shadingNode -asTexture ramp -n fade;").unwrap();
    let o = offers(&c, &serde_json::json!({"context": "materials", "from": "shiny", "side": "in"}).to_string());
    let o: Vec<(String, String, String)> = o.as_array().unwrap().iter().map(|t| (t[0].as_str().unwrap().to_string(), t[1].as_str().unwrap().to_string(), t[2].as_str().unwrap().to_string())).collect();
    let checker = o.iter().find(|x| x.1 == "Checker").unwrap_or_else(|| panic!("{o:?}"));
    assert_eq!(checker.0, "2D Textures into Color");
    c.mel_checked(&format!("{};", checker.2)).unwrap();
    let fed = c.mel_checked("listConnections -s 1 -d 0 shiny.color;").unwrap();
    assert!(fed[0].as_str().unwrap().starts_with("checker"), "{fed}");
    // From a texture: a new material of each kind, fed by it.
    let o = offers(&c, &serde_json::json!({"context": "materials", "from": "fade", "side": "out"}).to_string());
    let made = o.as_array().unwrap().iter().find(|t| t[1] == "Standard Surface" && t[0] == "New Material from It").unwrap()[2].as_str().unwrap().to_string();
    c.mel_checked(&format!("{made};")).unwrap();
    let sel = c.mel_checked("ls -sl;").unwrap()[0].as_str().unwrap().to_string();
    assert_eq!(c.mel_checked(&format!("isConnected fade.outColor {sel}.baseColor;")).unwrap(), true);
    // From a group or a node that is not there, nothing.
    assert_eq!(offers(&c, &serde_json::json!({"context": "materials", "from": "initialShadingGroup"}).to_string()), serde_json::json!([]));
    assert_eq!(offers(&c, &serde_json::json!({"context": "materials", "from": "gone"}).to_string()), serde_json::json!([]));
}

#[test]
fn a_material_assigned_from_its_button_and_deleted_leaves_the_network_whole() {
    let mut c = Core::new();
    c.mel_checked("polyCube -n box; shadingNode -asShader standardSurface -n paint; select -r box;").unwrap();
    let assign = node(&net(&c, "materials", ""), "paint")["actions"][0][1].as_str().unwrap().to_string();
    c.mel_checked(&format!("{assign};")).unwrap();
    let v = net(&c, "materials", "");
    let sg = c.mel_checked("listConnections -type shadingEngine paint;").unwrap()[0].as_str().unwrap().to_string();
    assert!(wired(&v, &sg, "box"), "{}", v["wires"]);
    // Pressed again it does the same; with nothing selected it says so and changes nothing.
    c.mel_checked(&format!("{assign};")).unwrap();
    c.mel_checked("select -cl;").unwrap();
    let err = c.mel_checked(&format!("{assign};")).unwrap_err().to_string();
    assert!(err.contains("nothing selected"), "{err}");
    // The material deleted: the box falls back out of the network's groups, and nothing is left dangling.
    c.mel_checked("delete paint;").unwrap();
    let v = net(&c, "materials", "");
    assert!(!ids(&v).contains(&"paint".to_string()));
    for w in v["wires"].as_array().unwrap() {
        assert!(ids(&v).contains(&w[0].as_str().unwrap().to_string()) && ids(&v).contains(&w[1].as_str().unwrap().to_string()), "{w}");
    }
}

#[test]
fn many_materials_are_laid_out_quickly_and_apart() {
    let mut c = Core::new();
    c.mel_checked(
        "for ($i = 0; $i < 150; $i++) { string $o[] = `polyCube`; string $m = `shadingNode -asShader standardSurface`; \
         string $t = `shadingNode -asTexture checker`; connectAttr ($t + \".outColor\") ($m + \".baseColor\"); hyperShade -assign $m $o[0]; }",
    )
    .unwrap();
    let start = std::time::Instant::now();
    let v = net(&c, "materials", "");
    let took = start.elapsed();
    assert!(ids(&v).len() >= 600, "{}", ids(&v).len());
    assert!(took.as_secs_f64() < 10.0, "{took:?}");
}

#[test]
fn a_group_on_many_objects_shows_them_as_one_node() {
    let mut c = Core::new();
    c.mel_checked(
        "shadingNode -asShader lambert -n wood; shadingNode -asShader lambert -n label;
         for ($i = 0; $i < 5; $i++) { polyCube -n (\"plank\" + $i); hyperShade -assign wood (\"plank\" + $i); }
         sets -e -forceElement `sets -renderable true -noSurfaceShader true -empty -n labelSG` plank0.f[1];
         connectAttr label.outColor labelSG.surfaceShader;",
    )
    .unwrap();
    let sg = c.mel_checked("listConnections -type shadingEngine wood;").unwrap()[0].as_str().unwrap().to_string();
    let v = net(&c, "materials", "");
    let folded = node(&v, &format!("{sg}:objects"));
    assert_eq!(folded["label"], "5 objects");
    assert_eq!(folded["name"], sg.as_str());
    assert_eq!(folded["select"].as_array().unwrap().len(), 5);
    assert!(wired(&v, &sg, &format!("{sg}:objects")));
    // plank0 is under the label's group as well, which holds only it: it stays a node of its own there.
    assert!(wired(&v, "labelSG", "plank0"), "{}", v["wires"]);
    assert!(!ids(&v).contains(&"plank3".to_string()), "{:?}", ids(&v));
    // A material dropped on the folded node renders its group.
    c.mel_checked("shadingNode -asShader blinn -n shiny;").unwrap();
    assert_eq!(options(&c, "materials", "shiny", &sg)[0].1, format!("connectAttr -f shiny.outColor {sg}.surfaceShader"));
    // Selected, any one of the objects lights it.
    c.mel_checked("select -r plank3;").unwrap();
    assert_eq!(node(&net(&c, "materials", ""), &format!("{sg}:objects"))["selected"], true);
}

#[test]
fn materials_and_textures_carry_a_swatch_and_their_rows_make_room_for_it() {
    let mut c = Core::new();
    c.mel_checked(
        "polyCube -n box;
         string $m = `shadingNode -asShader standardSurface -n paint`;
         string $sg = `sets -renderable true -noSurfaceShader true -empty -n paintSG`;
         connectAttr paint.outColor paintSG.surfaceShader;
         sets -e -forceElement paintSG box;
         shadingNode -asTexture checker -n tiles; shadingNode -asUtility place2dTexture -n tilesPlace;
         connectAttr tilesPlace.outUV tiles.uvCoord; connectAttr tiles.outColor paint.baseColor;
         shadingNode -asTexture brownian -n grain; connectAttr grain.outAlpha paint.specularRoughness;",
    )
    .unwrap();
    let v = net(&c, "materials", "");
    assert_eq!(node(&v, "paint")["swatch"], "ball");
    assert_eq!(node(&v, "lambert1")["swatch"], "ball");
    assert_eq!(node(&v, "tiles")["swatch"], "flat");
    assert_eq!(node(&v, "grain")["swatch"], "flat");
    for none in ["tilesPlace", "paintSG", "box", "initialShadingGroup"] {
        assert!(node(&v, none)["swatch"].is_null(), "{none} has a swatch");
    }
    // The row under a row of swatches starts below the pictures.
    let gap = node(&v, "paint")["y"].as_f64().unwrap() - node(&v, "tiles")["y"].as_f64().unwrap();
    let room = aztek_host::context_graph::NODE_H + aztek_host::context_graph::SWATCH_H;
    assert!(gap > room + 20.0, "{gap}");
    let gap = node(&v, "paintSG")["y"].as_f64().unwrap() - node(&v, "paint")["y"].as_f64().unwrap();
    assert!(gap > room + 20.0, "{gap}");
    // Other contexts show no swatches.
    let s = net(&c, "scene", "");
    assert!(s["nodes"].as_array().unwrap().iter().all(|n| n["swatch"].is_null()));
}

#[test]
fn the_renderers_settings_in_lighting_carry_the_live_preview_and_render_from_there() {
    let mut c = Core::new();
    c.mel_checked("polySphere -n ball; pointLight -n bulb; camera -n shot; move 0 0 6 shot;").unwrap();
    let v = net(&c, "lighting", "");
    let settings = node(&v, "defaultHaroldRenderOptions");
    assert_eq!(settings["swatch"], "render", "{settings}");
    let labels: Vec<&str> = settings["actions"].as_array().unwrap().iter().map(|a| a[0].as_str().unwrap()).collect();
    assert_eq!(labels, ["Render", "Render Settings"]);
    assert_eq!(settings["actions"][0][1], "RenderIntoNewWindow");
    assert!(settings["button"].is_array(), "the Render button: {settings}");
    // The lights stand above it, clear of its picture; they have no picture of their own.
    assert!(node(&v, "bulb")["swatch"].is_null());
    let gap = settings["y"].as_f64().unwrap() - node(&v, "bulb")["y"].as_f64().unwrap();
    assert!(gap >= aztek_host::context_graph::NODE_H + 20.0, "{gap}");
    // The preview the node shows, asked for as the Context View asks: through the render camera, and from MEL too.
    let got = c.mel_checked("haroldPreview -id contextGraphTest -w 8;").unwrap();
    assert!(got.to_string().contains("shot"), "{got}");
    c.mel_checked("haroldPreview -id contextGraphTest -stop;").unwrap();
    // Other contexts show no preview.
    for context in ["scene", "materials", "compute"] {
        assert!(net(&c, context, "")["nodes"].as_array().unwrap().iter().all(|n| n["swatch"] != "render"), "{context}");
    }
}

/// What a swatch is drawn again for: its signature, as the Context View asks for it.
fn signature(c: &mut Core, name: &str) -> String {
    c.mel_checked(&format!("haroldSwatch -signature {name};")).unwrap().as_str().unwrap().to_string()
}

#[test]
fn a_swatch_is_drawn_again_only_when_its_network_changes() {
    let mut c = Core::new();
    c.mel_checked(
        "polyCube -n box; shadingNode -asShader standardSurface -n paint; hyperShade -assign paint box;
         shadingNode -asTexture ramp -n bands; shadingNode -asUtility place2dTexture -n bandsPlace;
         connectAttr bandsPlace.outUV bands.uvCoord; connectAttr bands.outColor paint.baseColor;
         shadingNode -asTexture -isColorManaged file -n missing; setAttr -type \"string\" missing.fileTextureName \"/no/such/folder/no_such_image.png\";
         shadingNode -asTexture -isColorManaged file -n unset;",
    )
    .unwrap();
    for name in ["paint", "bands", "missing", "unset", "lambert1"] {
        let before = signature(&mut c, name);
        // Reading the network and drawing the swatch change nothing it depends on, so the view does not draw it
        // again and again (a ramp's colour entries are an array, which counts any change to the scene).
        let _ = net(&c, "materials", "");
        let made = c.mel_checked(&format!("haroldSwatch -size 32 {name};"));
        if let Ok(made) = &made {
            assert_eq!(made["width"], 32, "{name}");
            let _ = std::fs::remove_file(made["file"].as_str().unwrap());
        }
        let _ = net(&c, "materials", "");
        assert_eq!(signature(&mut c, name), before, "{name}");
    }
    // A change upstream is a new picture for the material and the texture, and none for a node it does not feed.
    let (paint, bands, missing) = (signature(&mut c, "paint"), signature(&mut c, "bands"), signature(&mut c, "missing"));
    c.mel_checked("setAttr bandsPlace.repeatU 4;").unwrap();
    assert_ne!(signature(&mut c, "paint"), paint);
    assert_ne!(signature(&mut c, "bands"), bands);
    assert_eq!(signature(&mut c, "missing"), missing);
    // A node gone since the network was read is an error the view takes as nothing to show, not a fall.
    c.mel_checked("delete bands;").unwrap();
    assert!(c.mel_checked("haroldSwatch -size 32 bands;").is_err());
    assert!(c.mel_checked("haroldSwatch -signature bands;").is_err());
    assert!(c.mel_checked("haroldSwatch -size 32 paint;").is_ok());
}

/// Asks for a swatch drawn in the background until it is there, as the view does each tick: the picture, or the error.
fn background_swatch(c: &mut Core, name: &str, size: u32) -> Result<Value, String> {
    for _ in 0..12000 {
        let got = c.mel_checked(&format!("haroldSwatch -background -size {size} {name};")).map_err(|e| format!("{e:?}"))?;
        if got["drawing"] != true {
            return Ok(got);
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    Err(format!("{name} was still drawing after 120 seconds"))
}

#[test]
fn a_swatch_drawn_in_the_background_is_the_one_drawn_at_once() {
    let mut c = Core::new();
    c.mel_checked(
        "polyCube -n box; shadingNode -asShader standardSurface -n paint; hyperShade -assign paint box;
         shadingNode -asTexture checker -n tiles; shadingNode -asUtility place2dTexture -n tilesPlace;
         connectAttr tilesPlace.outUV tiles.uvCoord; connectAttr tiles.outColor paint.baseColor;
         shadingNode -asShader lambert -n red; setAttr red.color -type double3 0.9 0.1 0.1;
         shadingNode -asShader lambert -n green; setAttr green.color -type double3 0.1 0.9 0.1;
         shadingNode -asShader lambert -n blue; setAttr blue.color -type double3 0.1 0.1 0.9;
         shadingNode -asTexture -isColorManaged file -n missing; setAttr -type \"string\" missing.fileTextureName \"/no/such/image.png\";",
    )
    .unwrap();
    // The first ask starts it and returns at once.
    let first = c.mel_checked("haroldSwatch -background -size 48 paint;").unwrap();
    assert!(first["drawing"] == true || first["file"].is_string(), "{first}");
    let read = |v: &Value| {
        let file = v["file"].as_str().unwrap().to_string();
        let bytes = std::fs::read(&file).unwrap();
        let _ = std::fs::remove_file(&file);
        bytes
    };
    let back = background_swatch(&mut c, "paint", 48).unwrap();
    let back_bytes = read(&back);
    let now = c.mel_checked("haroldSwatch -size 48 paint;").unwrap();
    assert_eq!((back["width"].clone(), back["signature"].clone()), (now["width"].clone(), now["signature"].clone()));
    assert_eq!(back_bytes, read(&now), "the same picture either way");
    // Once handed over it is forgotten: asked again, it is drawn again.
    let again = c.mel_checked("haroldSwatch -background -size 48 paint;").unwrap();
    assert_eq!(again["drawing"], true, "{again}");
    let _ = read(&background_swatch(&mut c, "paint", 48).unwrap());
    // Textures, and a file whose image is missing, draw too.
    for name in ["tiles", "missing"] {
        let got = background_swatch(&mut c, name, 32).unwrap();
        assert_eq!(got["width"], 32, "{name}: {got}");
        let _ = read(&got);
    }
    // No more than a few at once: a request past them waits, and is drawn once there is room.
    let asks: Vec<Value> = ["red", "green", "blue"].iter().map(|n| c.mel_checked(&format!("haroldSwatch -background -size 96 {n};")).unwrap()).collect();
    assert!(asks.iter().any(|a| a["waiting"] == true), "{asks:?}");
    for n in ["red", "green", "blue"] {
        let got = background_swatch(&mut c, n, 96).unwrap();
        let mean = got["mean"].as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect::<Vec<_>>();
        let strongest = (0..3).max_by(|a, b| mean[*a].total_cmp(&mean[*b])).unwrap();
        assert_eq!(strongest, ["red", "green", "blue"].iter().position(|x| *x == n).unwrap(), "{n}: {mean:?}");
        let _ = read(&got);
    }
    // A node changed while it was drawn: the new signature is a new picture, and the old one is never handed out.
    let before = c.mel_checked("haroldSwatch -background -size 40 red;").unwrap();
    c.mel_checked("setAttr red.color -type double3 0.1 0.9 0.1;").unwrap();
    let after = background_swatch(&mut c, "red", 40).unwrap();
    assert_ne!(before["signature"], after["signature"]);
    let mean = after["mean"].as_array().unwrap();
    assert!(mean[1].as_f64() > mean[0].as_f64(), "the red ball turned green: {mean:?}");
    let _ = read(&after);
    // A node gone, and one with nothing to show, fail cleanly.
    c.mel_checked("delete blue;").unwrap();
    assert!(c.mel_checked("haroldSwatch -background -size 32 blue;").is_err());
    assert!(c.mel_checked("haroldSwatch -background -size 32 box;").is_err());
}

/// Two materials sharing a texture, one on two objects, the other on one, and a third material apart.
const SHARED: &str = "polyCube -n box; polySphere -n ball; polyPlane -n floor; polyTorus -n ring;
     shadingNode -asShader standardSurface -n paint; hyperShade -assign paint box ball;
     shadingNode -asShader lambert -n clay; hyperShade -assign clay floor;
     shadingNode -asShader blinn -n gold; hyperShade -assign gold ring;
     shadingNode -asTexture checker -n tiles; shadingNode -asUtility place2dTexture -n tilesPlace;
     connectAttr tilesPlace.outUV tiles.uvCoord; connectAttr tiles.outColor paint.baseColor; connectAttr tiles.outColor clay.color;
     shadingNode -asTexture noise -n grain; shadingNode -asUtility place2dTexture -n grainPlace;
     connectAttr grainPlace.outUV grain.uvCoord; connectAttr grain.outAlpha paint.specularRoughness;";

#[test]
fn going_into_a_material_shows_its_own_network_alone() {
    let mut c = Core::new();
    c.mel_checked(SHARED).unwrap();
    let paint_sg = c.mel_checked("listConnections -type shadingEngine paint;").unwrap()[0].as_str().unwrap().to_string();
    // From the whole network a double click on the material leads into it, and on a texture nowhere.
    let all = net(&c, "materials", "");
    assert_eq!(node(&all, "paint")["dive"], serde_json::json!(["materials", "paint"]));
    assert_eq!(node(&all, "tiles")["dive"], Value::Null);
    let v = net(&c, "materials", "paint");
    assert_eq!(v["root"], "paint");
    let mut got = ids(&v);
    got.sort();
    let mut want: Vec<String> = ["tilesPlace", "tiles", "grainPlace", "grain", "paint", paint_sg.as_str(), "box", "ball"].iter().map(|s| s.to_string()).collect();
    want.sort();
    // The texture it shares with clay stays; clay, gold, their groups and their objects do not.
    assert_eq!(got, want);
    assert!(wired(&v, "tiles", "paint") && wired(&v, "grain", "paint") && wired(&v, "paint", &paint_sg) && wired(&v, &paint_sg, "box"), "{}", v["wires"]);
    assert!(!v["wires"].as_array().unwrap().iter().any(|w| w[1] == "clay"), "{}", v["wires"]);
    // The way back: Materials, then the material; the material itself leads nowhere more.
    assert_eq!(v["crumbs"], serde_json::json!([["Materials", "materials", ""], ["paint", "materials", "paint"]]));
    assert_eq!(node(&v, "paint")["dive"], Value::Null);
    // Its network in the Hypershade, as a button over the view and in its menu.
    let bar = v["bar"].as_array().unwrap();
    assert_eq!(bar.len(), 1);
    assert_eq!(bar[0][0], "Graph in UberShade");
    assert!(bar[0][1].as_str().unwrap().contains("HypershadeGraphUpstream"), "{}", bar[0][1]);
    let actions = node(&all, "paint")["actions"].as_array().unwrap().clone();
    assert!(actions.iter().any(|a| a[0] == "Graph in UberShade"), "{actions:?}");
    // Laid out as the whole network is: placements over textures over the material over its group over the objects.
    let y = |id: &str| node(&v, id)["y"].as_f64().unwrap();
    assert!(y("tiles") < y("paint") && y("paint") < y(&paint_sg) && y(&paint_sg) < y("box"));
}

#[test]
fn going_into_what_is_not_a_material_or_is_gone_shows_the_whole_network() {
    let mut c = Core::new();
    c.mel_checked(SHARED).unwrap();
    let whole = ids(&net(&c, "materials", ""));
    for root in ["tiles", "box", "nothingOfThatName", "|box|boxShape"] {
        let v = net(&c, "materials", root);
        assert_eq!(v["root"], "", "{root}");
        assert_eq!(ids(&v), whole, "{root}");
        assert_eq!(v["crumbs"].as_array().unwrap().len(), 1, "{root}");
        assert!(v["bar"].as_array().unwrap().is_empty(), "{root}");
    }
    // Inside a material that is then deleted, and undone.
    assert_eq!(net(&c, "materials", "gold")["root"], "gold");
    c.mel_checked("delete gold;").unwrap();
    assert_eq!(net(&c, "materials", "gold")["root"], "");
    c.mel_checked("undo;").unwrap();
    assert_eq!(net(&c, "materials", "gold")["root"], "gold");
}

#[test]
fn a_material_with_nothing_wired_is_its_own_network() {
    let mut c = Core::new();
    c.mel_checked("shadingNode -asShader lambert -n bare;").unwrap();
    let v = net(&c, "materials", "bare");
    assert_eq!(ids(&v), vec!["bare".to_string()]);
    assert!(v["wires"].as_array().unwrap().is_empty());
    // The default material, on nothing, with its group.
    let v = net(&c, "materials", "lambert1");
    let mut got = ids(&v);
    got.sort();
    assert_eq!(got, vec!["initialShadingGroup".to_string(), "lambert1".to_string()]);
}

#[test]
fn graph_in_the_hypershade_selects_the_groups_and_the_material_and_asks_for_the_graph() {
    let mut c = Core::new();
    c.mel_checked(SHARED).unwrap();
    let paint_sg = c.mel_checked("listConnections -type shadingEngine paint;").unwrap()[0].as_str().unwrap().to_string();
    let _ = aztek_host::take_ui_requests_for_tests();
    c.mel_checked(&aztek_host::context_graph::graph_in_hypershade("paint")).unwrap();
    let sel = c.mel_checked("ls -sl;").unwrap();
    assert_eq!(sel, serde_json::json!([paint_sg, "paint"]));
    assert_eq!(aztek_host::take_ui_requests_for_tests(), serde_json::json!(["HypershadeGraphUpstream"]));
    // A material on nothing: itself alone.
    c.mel_checked("shadingNode -asShader lambert -n bare;").unwrap();
    c.mel_checked(&aztek_host::context_graph::graph_in_hypershade("bare")).unwrap();
    assert_eq!(c.mel_checked("ls -sl;").unwrap(), serde_json::json!(["bare"]));
    // The graph it asks for: the group, the material, what feeds them and the shapes they are on, and nothing past
    // the shapes (their history) nor the bookkeeping.
    let g = aztek_host::query::node_graph(&c, &serde_json::json!({"roots": [paint_sg, "paint"], "upstream": true}).to_string());
    let mut names: Vec<String> = g["nodes"].as_array().unwrap().iter().map(|n| n["name"].as_str().unwrap().to_string()).collect();
    names.sort();
    let mut want: Vec<String> = [paint_sg.as_str(), "paint", "tiles", "tilesPlace", "grain", "grainPlace", "boxShape", "ballShape"].iter().map(|s| s.to_string()).collect();
    want.sort();
    assert_eq!(names, want);
    // Without upstream, as before: depth both ways.
    let g = aztek_host::query::node_graph(&c, &serde_json::json!({"roots": ["tiles"], "depth": 1}).to_string());
    let names: Vec<&str> = g["nodes"].as_array().unwrap().iter().map(|n| n["name"].as_str().unwrap()).collect();
    assert!(names.contains(&"clay") && names.contains(&"paint"), "{names:?}");
}

fn filters(c: &Core, light: &str) -> Value {
    aztek_host::context_graph::light_filters(c, light)
}

fn labels(v: &Value, key: &str, field: &str) -> Vec<String> {
    v[key].as_array().unwrap().iter().map(|x| x[field].as_str().unwrap().to_string()).collect()
}

#[test]
fn a_lights_attribute_editor_lists_makes_adds_and_removes_its_filters() {
    let mut c = Core::new();
    c.mel_checked("polyPlane -n ground; pointLight -n bulb; spotLight -n spot; createNode aiAreaLight -n panelShape; select -cl;").unwrap();
    // Not a light that takes filters, or no node at all: nothing.
    for bad in ["", "nothing", "ground", "groundShape", "spot.aiFilters[0]"] {
        assert!(filters(&c, bad).is_null(), "{bad}: {}", filters(&c, bad));
    }
    // The transform and the shape say the same.
    assert_eq!(filters(&c, "bulb"), filters(&c, "bulbShape"));
    let v = filters(&c, "bulb");
    assert_eq!(v["light"], "bulbShape");
    assert!(v["filters"].as_array().unwrap().is_empty());
    // The gobo and the barn doors act on spot lights only.
    assert_eq!(labels(&v, "add", "label"), vec!["New Blocker", "New Decay"]);
    assert_eq!(labels(&filters(&c, "spot"), "add", "label"), vec!["New Blocker", "New Decay", "New Gobo", "New Barn Doors"]);
    assert_eq!(labels(&filters(&c, "panelShape"), "add", "label"), vec!["New Blocker", "New Decay"]);

    // Each new filter of the spot is made on it, and the selection stays on what it was, so the tab stays.
    c.mel_checked("select -r spot").unwrap();
    for a in filters(&c, "spot")["add"].as_array().unwrap().clone() {
        c.mel_checked(a["mel"].as_str().unwrap()).unwrap();
    }
    let sel: Vec<String> = serde_json::from_value(c.mel_checked("ls -sl").unwrap()).unwrap();
    assert_eq!(sel, vec!["spot"]);
    let v = filters(&c, "spot");
    assert_eq!(labels(&v, "filters", "kind"), vec!["Blocker", "Decay", "Gobo", "Barn Doors"]);
    // The blocker is shown and selected by its transform; the gobo's slide is a checker.
    let blocker = &v["filters"][0];
    assert_eq!(blocker["type"], "aiLightBlocker");
    assert!(!blocker["name"].as_str().unwrap().ends_with("Shape1"), "{blocker}");
    assert_eq!(blocker["line"], "box, density 1");
    assert!(v["filters"][2]["line"].as_str().unwrap().starts_with("slide checker"), "{}", v["filters"][2]);
    assert_eq!(v["filters"][3]["line"], "flaps top 0.2, bottom 0.8");
    c.mel_checked(blocker["select"].as_str().unwrap()).unwrap();
    let sel: Vec<String> = serde_json::from_value(c.mel_checked("ls -sl").unwrap()).unwrap();
    assert_eq!(sel, vec![blocker["name"].as_str().unwrap().to_string()]);

    // The point light is offered the spot's blocker and decay, not its gobo or barn doors.
    let v = filters(&c, "bulb");
    assert_eq!(labels(&v, "others", "kind"), vec!["Blocker", "Decay"]);
    c.mel_checked(v["others"][1]["mel"].as_str().unwrap()).unwrap();
    let v = filters(&c, "bulb");
    assert_eq!(labels(&v, "filters", "kind"), vec!["Decay"]);
    assert_eq!(labels(&v, "others", "kind"), vec!["Blocker"]);
    // The spot is offered nothing more: all four are on it.
    assert!(filters(&c, "spot")["others"].as_array().unwrap().is_empty());

    // Remove takes the decay off the point light only; it stays on the spot and in the scene.
    let decay = filters(&c, "bulb")["filters"][0].clone();
    c.mel_checked(decay["remove"].as_str().unwrap()).unwrap();
    assert!(filters(&c, "bulb")["filters"].as_array().unwrap().is_empty());
    assert_eq!(labels(&filters(&c, "spot"), "filters", "kind"), vec!["Blocker", "Decay", "Gobo", "Barn Doors"]);
    // Running it twice is an error that changes nothing.
    assert!(c.mel_checked(decay["remove"].as_str().unwrap()).is_err());
    assert_eq!(labels(&filters(&c, "spot"), "filters", "kind"), vec!["Blocker", "Decay", "Gobo", "Barn Doors"]);

    // A filter on the same light twice is listed once, and Remove takes both of its wires.
    let gobo = filters(&c, "spot")["filters"][2]["node"].as_str().unwrap().to_string();
    c.mel_checked(&format!("connectAttr -na {gobo}.message spotShape.aiFilters")).unwrap();
    let v = filters(&c, "spot");
    assert_eq!(labels(&v, "filters", "kind"), vec!["Blocker", "Decay", "Gobo", "Barn Doors"]);
    let remove = v["filters"][2]["remove"].as_str().unwrap().to_string();
    assert_eq!(remove.matches("disconnectAttr").count(), 2, "{remove}");
    c.mel_checked(&remove).unwrap();
    assert_eq!(labels(&filters(&c, "spot"), "filters", "kind"), vec!["Blocker", "Decay", "Barn Doors"]);

    // A new filter is one undo, run in a chunk as the Attribute Editor runs it.
    let before = filters(&c, "bulb");
    c.mel_checked("undoInfo -openChunk").unwrap();
    c.mel_checked(before["add"][0]["mel"].as_str().unwrap()).unwrap();
    c.mel_checked("undoInfo -closeChunk").unwrap();
    assert_eq!(labels(&filters(&c, "bulb"), "filters", "kind"), vec!["Blocker"]);
    c.mel_checked("undo").unwrap();
    assert_eq!(filters(&c, "bulb"), before);
}

/// Render layers in Lighting: a node for each layer once there is one besides the default, wired to what it holds and
/// to each of its overrides, which are nodes of their own wired on to what they override; a layer is made current from
/// its button, and a wire dragged between an object and a layer puts it in or takes it out.
#[test]
fn render_layers_and_their_overrides_stand_in_the_lighting_context() {
    let mut c = Core::new();
    c.mel_checked("polyPlane -n ground; polyCube -n crate; pointLight -n bulb; directionalLight -n sun; select -cl;").unwrap();
    // Only the default layer: no layer is shown.
    let v = net(&c, "lighting", "");
    assert!(!ids(&v).contains(&"defaultRenderLayer".to_string()), "{:?}", ids(&v));
    c.mel_checked("createRenderLayer -n night crate bulb; createRenderLayer -n everything -global -empty; select -cl;").unwrap();
    let v = net(&c, "lighting", "");
    assert_eq!(node(&v, "defaultRenderLayer")["info"], "current, holds all");
    assert_eq!(node(&v, "night")["info"], "holds 2");
    assert_eq!(node(&v, "everything")["info"], "holds all");
    assert_eq!(node(&v, "night")["type"], "renderLayer");
    assert_eq!(node(&v, "night")["home"], "lighting");
    // Wired to what it holds: a light in the network, an object at the edge. A layer that holds all, to nothing.
    assert!(wired(&v, "night", "bulb") && wired(&v, "night", "crate") && !wired(&v, "night", "ground"), "{}", v["wires"]);
    assert_eq!(node(&v, "crate")["edge"], true);
    assert!(!v["wires"].as_array().unwrap().iter().any(|w| w[0] == "everything" || w[0] == "defaultRenderLayer"), "{}", v["wires"]);
    // A layer is no light: it feeds no render settings.
    assert!(!wired(&v, "night", "defaultHaroldRenderOptions"));
    // The button makes it current.
    let actions = node(&v, "night")["actions"].as_array().unwrap().clone();
    assert_eq!(actions[0][0], "Make Current");
    assert!(node(&v, "night")["button"].is_array());
    c.mel_checked(actions[0][1].as_str().unwrap()).unwrap();
    assert_eq!(c.mel_checked("editRenderLayerGlobals -q -crl").unwrap(), "night");
    let v = net(&c, "lighting", "");
    assert_eq!(node(&v, "night")["info"], "current, holds 2");
    assert_eq!(node(&v, "night")["actions"][0][0], "Add Selected Objects");
    assert!(node(&v, "night")["button"].is_array());
    assert_eq!(node(&v, "defaultRenderLayer")["actions"][0][0], "Make Current");
    // An override: a node of its own between the layer and the light, with its value here and outside.
    c.mel_checked("editRenderLayerAdjustment bulbShape.intensity; setAttr bulbShape.intensity 0.25;").unwrap();
    let v = net(&c, "lighting", "");
    let o = node(&v, "night:override0");
    assert_eq!(o["label"], "bulbShape.intensity");
    assert_eq!(o["type"], "override");
    assert_eq!(o["info"], "0.25, outside 1");
    assert_eq!(o["select"][0], "bulbShape");
    assert!(wired(&v, "night", "night:override0") && wired(&v, "night:override0", "bulb"), "{}", v["wires"]);
    // Only that way: what the layer holds and overrides is not wired back into it.
    assert!(!wired(&v, "bulb", "night") && !wired(&v, "crate", "night") && !wired(&v, "bulb", "defaultRenderLayer"), "{}", v["wires"]);
    assert_eq!(node(&v, "night")["info"], "current, holds 2, 1 override");
    // The default layer keeps the value outside, which is no override of its own.
    assert_eq!(node(&v, "defaultRenderLayer")["info"], "holds all");
    assert!(!ids(&v).iter().any(|i| i.starts_with("defaultRenderLayer:override")), "{:?}", ids(&v));
    let y = |id: &str| node(&v, id)["y"].as_f64().unwrap();
    assert!(y("night") < y("night:override0") && y("night:override0") < y("bulb"));
    // Out of the layer, the value outside is the plug's, and the layer keeps its own.
    c.mel_checked("editRenderLayerGlobals -crl defaultRenderLayer").unwrap();
    let v = net(&c, "lighting", "");
    assert_eq!(node(&v, "night:override0")["info"], "0.25, outside 1");
    assert_eq!(c.mel_checked("getAttr bulbShape.intensity").unwrap(), 1.0);
    // An override of a colour, and of the render settings, which are in the network already.
    c.mel_checked("editRenderLayerGlobals -crl night; editRenderLayerAdjustment sunShape.color; setAttr sunShape.color 1 0.5 0.25;").unwrap();
    let v = net(&c, "lighting", "");
    assert_eq!(node(&v, "night:override1")["info"], "1 0.5 0.25, outside 1 1 1");
    // A drag onto an override offers nothing: it is not a node of the scene.
    assert!(options(&c, "lighting", "crate", "night:override0").is_empty());
    // Remove Override takes it off, and undo puts it back.
    let remove = node(&v, "night:override0")["actions"][0].clone();
    assert_eq!(remove[0], "Remove Override");
    c.mel_checked(remove[1].as_str().unwrap()).unwrap();
    assert_eq!(c.mel_checked("getAttr bulbShape.intensity").unwrap(), 1.0);
    let v = net(&c, "lighting", "");
    assert!(!ids(&v).contains(&"night:override0".to_string()), "{:?}", ids(&v));
    c.mel_checked("undo").unwrap();
    assert_eq!(c.mel_checked("getAttr bulbShape.intensity").unwrap(), 0.25);
    // A wire between an object and a layer, either way round.
    assert_eq!(options(&c, "lighting", "ground", "night"), vec![("Add ground to night".to_string(), "editRenderLayerMembers night ground".to_string())]);
    let o = options(&c, "lighting", "night", "crate");
    assert_eq!(o, vec![("Take crate out of night".to_string(), "editRenderLayerMembers -remove night crate".to_string())]);
    c.mel_checked(&o[0].1).unwrap();
    assert!(!wired(&net(&c, "lighting", ""), "night", "crate"));
    c.mel_checked("undo").unwrap();
    // A light dragged onto a layer it is in.
    assert_eq!(options(&c, "lighting", "bulb", "night")[0].0, "Take bulb out of night");
    // A layer that holds all, and two layers, offer nothing.
    assert!(options(&c, "lighting", "ground", "everything").is_empty());
    assert!(options(&c, "lighting", "night", "everything").is_empty());
    // Many members: not wired to each, the line says how many.
    c.mel_checked("for ($i = 0; $i < 20; $i++) polyCube -n (\"brick\" + $i); createRenderLayer -n wall -empty; editRenderLayerMembers wall `ls \"brick*\"`;").unwrap();
    let v = net(&c, "lighting", "");
    assert_eq!(node(&v, "wall")["info"], "holds 20");
    assert!(!wired(&v, "wall", "brick0"));
    // The Tab menu.
    let tools = v["tools"].as_array().unwrap().clone();
    let mel_of = |label: &str| tools.iter().find(|t| t[1].as_str().unwrap().starts_with(label)).map(|t| t[2].as_str().unwrap().to_string()).unwrap();
    c.mel_checked(&format!("select -r ground; {}", mel_of("Layer of the Selected"))).unwrap();
    c.mel_checked(&mel_of("Back to the Default Layer")).unwrap();
    assert_eq!(c.mel_checked("editRenderLayerGlobals -q -crl").unwrap(), "defaultRenderLayer");
    // An override in the default layer fails with its line, and nothing changes.
    assert!(c.mel_checked(&format!("select -r bulb; {}", mel_of("Override Intensity"))).is_err());
    c.mel_checked(&format!("editRenderLayerGlobals -crl wall; select -r bulb sun; {}", mel_of("Override Colour"))).unwrap();
    let v = net(&c, "lighting", "");
    assert_eq!(node(&v, "wall")["info"], "current, holds 20, 2 overrides");
    c.mel_checked("select -cl").unwrap();
    assert!(c.mel_checked(&mel_of("Override Intensity")).is_err());
    // A layer deleted while current: the default one is current again, and the network still reads.
    c.mel_checked("delete wall").unwrap();
    let v = net(&c, "lighting", "");
    assert_eq!(node(&v, "defaultRenderLayer")["info"], "current, holds all");
    // Every layer gone: none is shown.
    c.mel_checked("delete night everything; delete `ls \"layer*\"`").unwrap();
    let v = net(&c, "lighting", "");
    assert!(!ids(&v).iter().any(|i| i.contains("Layer") || i.contains("layer")), "{:?}", ids(&v));
}

/// The unit scene the context's layers were built with: saved in `statueAlone`, it opens in it, with its overrides,
/// the global layer's, and a layer of too many posts to wire.
#[test]
fn the_three_layers_scene_opens_with_its_layers_and_overrides() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/unit_scenes/lighting/three_layers_and_their_overrides.ma");
    let mut c = Core::new();
    c.mel_checked(&format!("file -f -o {};", support::mel_path(&path))).unwrap();
    let v = net(&c, "lighting", "");
    assert_eq!(node(&v, "statueAlone")["info"], "current, holds 3, 3 overrides");
    assert_eq!(node(&v, "noFill")["info"], "holds all, 1 override");
    assert_eq!(node(&v, "fence")["info"], "holds 14");
    assert_eq!(node(&v, "defaultRenderLayer")["info"], "holds all");
    let settings = c.mel_checked("ls -type aiOptions").unwrap()[0].as_str().unwrap().to_string();
    let samples = v["nodes"].as_array().unwrap().iter().find(|n| n["label"].as_str().unwrap().ends_with(".AASamples")).unwrap();
    assert_eq!(samples["info"], "6, outside 3");
    assert!(wired(&v, samples["id"].as_str().unwrap(), &settings), "{}", v["wires"]);
    assert!(wired(&v, "statueAlone", "statue") && wired(&v, "statueAlone", "key") && !wired(&v, "fence", "post0"), "{}", v["wires"]);
    let fill = v["nodes"].as_array().unwrap().iter().find(|n| n["label"] == "fillShape.intensity").unwrap();
    assert_eq!(fill["info"], "0, outside 0.3");
}

/// The render setup in Lighting (6.1d3b4): each setup layer stands for the render layer it drives, wired to its
/// collections, each collection to the collections and overrides under it and to what it picks; the lines say what each
/// picks by and sets; a layer is made current from its button, and a collection selects what it picks.
#[test]
fn the_render_setup_stands_in_the_lighting_context() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/unit_scenes/lighting/a_render_setup_of_two_layers.ma");
    let mut c = Core::new();
    c.mel_checked(&format!("file -f -o {};", support::mel_path(&path))).unwrap();
    let v = net(&c, "lighting", "");
    let all = ids(&v);
    for shown in ["beauty", "shadow", "props", "propShapes", "keys", "castsShadows", "intensity", "RenderSettingsCollection", "width", "catcher", "off", "defaultRenderLayer"] {
        assert!(all.contains(&shown.to_string()), "{shown} missing from {all:?}");
    }
    // The driven render layers, the setup's root and the selectors are not nodes of their own.
    for hidden in ["rs_beauty", "rs_shadow", "renderSetup", "propsSelector", "keysSelector"] {
        assert!(!all.contains(&hidden.to_string()), "{hidden} shown in {all:?}");
    }
    assert_eq!(node(&v, "defaultRenderLayer")["info"], "current, holds all");
    assert_eq!(node(&v, "beauty")["info"], "2 collections, holds 3, 3 overrides");
    assert_eq!(node(&v, "shadow")["info"], "3 collections, holds 1, 1 override");
    assert_eq!(node(&v, "beauty")["type"], "renderSetupLayer");
    assert_eq!(node(&v, "beauty")["home"], "lighting");
    assert_eq!(node(&v, "props")["info"], "\"ball, box\", picks 2");
    assert_eq!(node(&v, "propShapes")["info"], "\"*\", shapes, picks 2");
    assert_eq!(node(&v, "keys")["info"], "\"::*key*\", lights, picks 1");
    assert_eq!(node(&v, "catcher")["info"], "1 named, picks 1");
    assert_eq!(node(&v, "off")["info"], "off, \"box\", picks 1");
    assert_eq!(node(&v, "RenderSettingsCollection")["info"], "2 named, picks 2");
    assert_eq!(node(&v, "castsShadows")["info"], "castsShadows = off");
    assert_eq!(node(&v, "intensity")["info"], "intensity = 400");
    assert_eq!(node(&v, "width")["info"], "defaultResolution.width = 320");
    for (a, b) in [
        ("beauty", "props"),
        ("beauty", "keys"),
        ("props", "propShapes"),
        ("propShapes", "castsShadows"),
        ("keys", "intensity"),
        ("props", "ball"),
        ("props", "box"),
        ("propShapes", "ball"),
        ("keys", "key"),
        ("shadow", "RenderSettingsCollection"),
        ("shadow", "catcher"),
        ("shadow", "off"),
        ("RenderSettingsCollection", "width"),
        ("width", "defaultResolution"),
        ("catcher", "floor"),
        ("off", "box"),
    ] {
        assert!(wired(&v, a, b), "{a} -> {b} not in {}", v["wires"]);
    }
    assert_eq!(node(&v, "ball")["edge"], true);
    // No list links, no wires back, and nothing of the setup feeds the render settings as a light does.
    for (a, b) in [("props", "keys"), ("keys", "props"), ("props", "beauty"), ("beauty", "shadow"), ("beauty", "defaultHarold" ), ("keys", "defaultHaroldRenderOptions")] {
        assert!(!wired(&v, a, b), "{a} -> {b} in {}", v["wires"]);
    }
    assert!(!v["wires"].as_array().unwrap().iter().any(|w| w[0].as_str().unwrap().starts_with("rs_") || w[1].as_str().unwrap().starts_with("rs_")), "{}", v["wires"]);
    // A collection's click selects its selector with it, so the Attribute Editor reaches what it picks by.
    let select: Vec<&str> = node(&v, "props")["select"].as_array().unwrap().iter().map(|s| s.as_str().unwrap()).collect();
    assert_eq!(select, vec!["props", "propsSelector"]);
    let y = |v: &Value, id: &str| node(v, id)["y"].as_f64().unwrap();
    assert!(y(&v, "beauty") < y(&v, "props") && y(&v, "props") < y(&v, "propShapes") && y(&v, "propShapes") < y(&v, "castsShadows"));
    // Make Current, from the layer's button: the setup's values go on.
    let actions = node(&v, "beauty")["actions"].as_array().unwrap().clone();
    assert_eq!(actions[0][0], "Make Current");
    assert!(node(&v, "beauty")["button"].is_array());
    c.mel_checked(actions[0][1].as_str().unwrap()).unwrap();
    assert_eq!(c.mel_checked("editRenderLayerGlobals -q -crl").unwrap(), "rs_beauty");
    assert_eq!(c.mel_checked("getAttr keyShape.intensity").unwrap(), 400.0);
    let v = net(&c, "lighting", "");
    assert_eq!(node(&v, "beauty")["info"], "current, 2 collections, holds 3, 3 overrides");
    assert_eq!(node(&v, "defaultRenderLayer")["info"], "holds all");
    let actions = node(&v, "beauty")["actions"].as_array().unwrap().clone();
    assert_eq!(actions[0][0], "Select Members");
    c.mel_checked(actions[0][1].as_str().unwrap()).unwrap();
    let mut sel: Vec<String> = c.mel_checked("ls -sl").unwrap().as_array().unwrap().iter().map(|s| s.as_str().unwrap().to_string()).collect();
    sel.sort();
    assert!(sel.contains(&"ball".to_string()) && sel.contains(&"box".to_string()) && sel.contains(&"keyShape".to_string()), "{sel:?}");
    // A collection selects what it picks; an override of one node selects that node.
    let pick = node(&v, "props")["actions"][0].clone();
    assert_eq!(pick[0], "Select What It Picks");
    c.mel_checked(pick[1].as_str().unwrap()).unwrap();
    assert_eq!(c.mel_checked("ls -sl").unwrap(), serde_json::json!(["ball", "box"]));
    let target = node(&v, "width")["actions"][0].clone();
    assert_eq!(target[0], "Select defaultResolution");
    c.mel_checked(target[1].as_str().unwrap()).unwrap();
    assert_eq!(c.mel_checked("ls -sl").unwrap(), serde_json::json!(["defaultResolution"]));
    assert!(node(&v, "intensity")["actions"].as_array().unwrap().is_empty());
    // The other layer, then back to the default one, from their buttons; undo goes back a layer.
    c.mel_checked(node(&v, "shadow")["actions"][0][1].as_str().unwrap()).unwrap();
    assert_eq!(c.mel_checked("getAttr defaultResolution.width").unwrap(), 320.0);
    assert_eq!(c.mel_checked("getAttr keyShape.intensity").unwrap(), 120.0);
    let v = net(&c, "lighting", "");
    c.mel_checked(node(&v, "defaultRenderLayer")["actions"][0][1].as_str().unwrap()).unwrap();
    assert_eq!(c.mel_checked("editRenderLayerGlobals -q -crl").unwrap(), "defaultRenderLayer");
    c.mel_checked("undo").unwrap();
    assert_eq!(c.mel_checked("editRenderLayerGlobals -q -crl").unwrap(), "rs_shadow");
    assert!(node(&net(&c, "lighting", ""), "shadow")["info"].as_str().unwrap().starts_with("current, "));
    // A wire dragged onto a setup node offers nothing yet: collections are edited through the setup's commands.
    assert!(options(&c, "lighting", "floor", "props").is_empty());
    // The setup layer deleted while its layer is current: the network still reads, and its layer shows again.
    c.mel_checked("delete shadow").unwrap();
    let v = net(&c, "lighting", "");
    assert!(ids(&v).contains(&"rs_shadow".to_string()), "{:?}", ids(&v));
}

/// A render setup built wrong: a layer that drives none, a collection with no selector, collections in a loop, an
/// override with no attribute or value, one naming a node not in the scene, a collection under one turned off, and
/// many picks. The network reads, says so on each line, and offers nothing it cannot do.
#[test]
fn a_render_setup_built_wrong_still_reads_in_the_lighting_context() {
    let mut c = Core::new();
    c.mel_checked("for ($i = 0; $i < 20; $i++) polyCube -n (\"brick\" + $i); select -cl;").unwrap();
    c.mel_checked(
        "createNode renderSetup -n rs; createNode renderSetupLayer -n lost; connectAttr rs.lit lost.pls; \
         createNode collection -n bare; connectAttr lost.lit bare.pls; \
         createNode collection -n loopA; createNode collection -n loopB; connectAttr loopA.lit loopB.pls; connectAttr loopB.lit loopA.pls; connectAttr loopA.nxt loopB.prv; connectAttr loopB.nxt loopA.prv; \
         createNode absOverride -n empty; connectAttr bare.lit empty.pls; \
         createNode absUniqueOverride -n ghost; connectAttr bare.lit ghost.pls; setAttr -type \"string\" ghost.attribute \"width\"; setAttr -type \"string\" ghost.targetNodeName \"noSuchNode\"; \
         createNode collection -n walls; createNode simpleSelector -n wallsSel; setAttr -type \"string\" wallsSel.pattern \"brick*\"; setAttr wallsSel.typeFilter 1; connectAttr wallsSel.c walls.sel; connectAttr lost.lit walls.pls; setAttr walls.selfEnabled 0; \
         createNode collection -n inner; createNode simpleSelector -n innerSel; setAttr -type \"string\" innerSel.pattern \"brick1*\"; connectAttr innerSel.c inner.sel; connectAttr walls.lit inner.pls; \
         createRenderLayer -empty -n rs_kept; createNode renderSetupLayer -n kept; connectAttr rs.lit kept.pls; connectAttr rs_kept.msg kept.lrl; \
         createNode collection -n weird; createNode simpleSelector -n weirdSel; setAttr weirdSel.typeFilter 9; setAttr -type \"string\" weirdSel.pattern \"brick0\"; connectAttr weirdSel.c weird.sel; connectAttr kept.lit weird.pls;",
    )
    .unwrap();
    let v = net(&c, "lighting", "");
    assert_eq!(node(&v, "lost")["info"], "drives no render layer");
    assert!(node(&v, "lost")["actions"].as_array().unwrap().is_empty());
    assert!(node(&v, "lost")["button"].is_null());
    assert_eq!(node(&v, "bare")["info"], "no selector, picks nothing");
    assert!(node(&v, "bare")["actions"].as_array().unwrap().is_empty());
    assert_eq!(node(&v, "empty")["info"], "no attribute = no value");
    assert!(node(&v, "ghost")["info"].as_str().unwrap().starts_with("noSuchNode.width = "), "{}", node(&v, "ghost")["info"]);
    assert!(node(&v, "ghost")["actions"].as_array().unwrap().is_empty());
    assert!(ids(&v).contains(&"loopA".to_string()) && ids(&v).contains(&"loopB".to_string()));
    assert_eq!(node(&v, "walls")["info"], "off, \"brick*\", transforms, picks 20");
    assert_eq!(node(&v, "inner")["info"], "off above, \"brick1*\", picks 11");
    // Twenty picks: not wired to each.
    assert!(!wired(&v, "walls", "brick0") && wired(&v, "walls", "inner"));
    // Eleven: wired to each.
    assert!(wired(&v, "inner", "brick1") && wired(&v, "inner", "brick19"));
    // A type filter not known here: any node, as when the layer is worked out.
    assert_eq!(node(&v, "weird")["info"], "\"brick0\", picks 1");
    // Not worked out until the layer is made current, as when read from a file.
    assert_eq!(node(&v, "kept")["info"], "1 collection, holds nothing");
    // Made current twice, and the picks deleted under it: no failure, the network reads.
    let make = node(&v, "kept")["actions"][0][1].as_str().unwrap().to_string();
    c.mel_checked(&make).unwrap();
    c.mel_checked(&make).unwrap();
    assert_eq!(node(&net(&c, "lighting", ""), "kept")["info"], "current, 1 collection, holds 1");
    c.mel_checked("delete brick0").unwrap();
    let v = net(&c, "lighting", "");
    assert_eq!(node(&v, "weird")["info"], "\"brick0\", picks nothing");
    c.mel_checked("file -f -new").unwrap();
    assert!(!ids(&net(&c, "lighting", "")).contains(&"kept".to_string()));
}

#[test]
fn a_stages_lights_are_rows_under_it_in_the_lighting_context_and_turn_off_and_on() {
    let dir = std::env::temp_dir().join(format!("aztek_ctx_stage_lights_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join("lit.usda");
    std::fs::write(
        &f,
        r#"#usda 1.0
def Xform "Set"
{
    def Cube "box" { double size = 2 }
    def Sphere "ball" { double radius = 1 }
    def RectLight "key" (
        prepend apiSchemas = ["CollectionAPI:lightLink"]
    )
    {
        float inputs:width = 4
        float inputs:height = 2
        float inputs:intensity = 3
        rel collection:lightLink:excludes = </Set/ball>
    }
    def DomeLight "sky" { float inputs:intensity = 0.5 float inputs:exposure = -1 }
    def SphereLight "spare" { token visibility = "invisible" }
}
"#,
    )
    .unwrap();
    let mut c = Core::new();
    c.mel_checked(&format!("mayaUsd_createStageFromFile {};", support::mel_path(&f))).unwrap();
    aztek_host::context_graph::refresh_stage_lights(&mut c.s.graph);
    let v = net(&c, "lighting", "");
    let stage = v["nodes"].as_array().unwrap().iter().find(|n| !n["rows"].as_array().unwrap().is_empty()).unwrap_or_else(|| panic!("no node with rows: {:?}", ids(&v)));
    let rows: Vec<String> = stage["rows"].as_array().unwrap().iter().map(|r| r["text"].as_str().unwrap().to_string()).collect();
    assert_eq!(rows.len(), 3, "{rows:?}");
    assert_eq!(rows[0], "key  rect 4 x 2  3  all but ball");
    assert_eq!(rows[1], "sky  dome  0.5 exp -1  all");
    assert_eq!(stage["rows"][2]["on"], false);
    assert_eq!(stage["info"], "3 lights, 1 off");
    // The square runs the first action: off, then on again.
    let off = stage["rows"][0]["actions"][0][1].as_str().unwrap().to_string();
    assert_eq!(stage["rows"][0]["actions"][0][0], "Turn Off");
    c.mel_checked(&format!("{off};")).unwrap();
    aztek_host::context_graph::refresh_stage_lights(&mut c.s.graph);
    let v = net(&c, "lighting", "");
    let stage = v["nodes"].as_array().unwrap().iter().find(|n| !n["rows"].as_array().unwrap().is_empty()).unwrap();
    assert_eq!(stage["rows"][0]["on"], false);
    assert_eq!(stage["info"], "3 lights, 2 off");
    let on = stage["rows"][2]["actions"][0][1].as_str().unwrap().to_string();
    c.mel_checked(&format!("{on};")).unwrap();
    c.mel_checked("undo;").unwrap();
    c.mel_checked("undo;").unwrap();
    aztek_host::context_graph::refresh_stage_lights(&mut c.s.graph);
    let v = net(&c, "lighting", "");
    let stage = v["nodes"].as_array().unwrap().iter().find(|n| !n["rows"].as_array().unwrap().is_empty()).unwrap();
    assert_eq!(stage["info"], "3 lights, 1 off", "undone");
    // Select selects the prim.
    let select = stage["rows"][1]["actions"][1][1].as_str().unwrap().to_string();
    c.mel_checked(&format!("{select};")).unwrap();
    assert!(aztek_usd::prims::selected().iter().any(|p| p.ends_with(",/Set/sky")), "{:?}", aztek_usd::prims::selected());
}

#[test]
fn a_stage_with_no_lights_or_no_file_says_so_and_has_no_rows() {
    let mut c = Core::new();
    c.mel_checked("mayaUsd_createStageWithNewLayer;").unwrap();
    aztek_host::context_graph::refresh_stage_lights(&mut c.s.graph);
    let v = net(&c, "lighting", "");
    assert!(v["nodes"].as_array().unwrap().iter().all(|n| n["rows"].as_array().is_none_or(|r| r.is_empty())));
    assert!(v["nodes"].as_array().unwrap().iter().any(|n| n["info"] == "no lights"), "{v}");
    c.mel_checked("setAttr -type \"string\" stageShape1.filePath \"/no/such/file.usda\";").ok();
    aztek_host::context_graph::refresh_stage_lights(&mut c.s.graph);
    let v = net(&c, "lighting", "");
    assert!(v["nodes"].as_array().unwrap().iter().any(|n| n["info"] == "no lights"), "{v}");
}

/// The node of the Lighting context with rows: the stage.
fn stage_node(c: &mut Core) -> serde_json::Value {
    aztek_host::context_graph::refresh_stage_lights(&mut c.s.graph);
    let v = net(c, "lighting", "");
    v["nodes"].as_array().unwrap().iter().find(|n| !n["rows"].as_array().unwrap().is_empty()).cloned().unwrap_or_else(|| panic!("no node with rows: {:?}", ids(&v)))
}

fn row_action(row: &serde_json::Value, label: &str) -> Option<String> {
    row["actions"].as_array().unwrap().iter().find(|a| a[0] == label).map(|a| a[1].as_str().unwrap().to_string())
}

#[test]
fn a_stage_lights_links_are_made_and_broken_from_its_row_and_the_tab_menu() {
    let dir = std::env::temp_dir().join(format!("aztek_ctx_stage_links_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join("links.usda");
    std::fs::write(
        &f,
        r#"#usda 1.0
def Xform "Set"
{
    def Cube "box" { double size = 2 }
    def Sphere "ball" { double radius = 1 }
    def Cone "cone" { }
    def RectLight "key" { float inputs:width = 4 float inputs:height = 2 }
    def DomeLight "sky" { float inputs:intensity = 0.5 }
}
"#,
    )
    .unwrap();
    let mut c = Core::new();
    c.mel_checked(&format!("mayaUsd_createStageFromFile {};", support::mel_path(&f))).unwrap();
    let proxy = c.mel_checked("ls -type mayaUsdProxyShape").unwrap()[0].as_str().unwrap().to_string();
    // Nothing selected: the row offers only Light Nothing beyond Turn Off and Select.
    let st = stage_node(&mut c);
    let labels = |r: &serde_json::Value| r["actions"].as_array().unwrap().iter().map(|a| a[0].as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!(labels(&st["rows"][0]), ["Turn Off", "Select", "Light Nothing"]);
    // The ball selected: the key's row offers to stop lighting it; done, the row says so and offers it back.
    c.mel_checked(&format!("select -r \"{proxy},/Set/ball\";")).unwrap();
    let st = stage_node(&mut c);
    let stop = row_action(&st["rows"][0], "Stop Lighting ball").unwrap_or_else(|| panic!("{:?}", labels(&st["rows"][0])));
    c.mel_checked(&format!("{stop};")).unwrap();
    let st = stage_node(&mut c);
    assert!(st["rows"][0]["text"].as_str().unwrap().ends_with("all but ball"), "{}", st["rows"][0]["text"]);
    assert!(st["rows"][1]["text"].as_str().unwrap().ends_with("all"), "the sky is as it was");
    let light = row_action(&st["rows"][0], "Light ball").unwrap();
    assert!(row_action(&st["rows"][0], "Light Everything").is_some());
    c.mel_checked(&format!("{light};")).unwrap();
    assert!(stage_node(&mut c)["rows"][0]["text"].as_str().unwrap().ends_with("all"));
    c.mel_checked("undo;").unwrap();
    assert!(stage_node(&mut c)["rows"][0]["text"].as_str().unwrap().ends_with("all but ball"));
    // Two prims selected: both at once, one undo.
    c.mel_checked(&format!("select -r \"{proxy},/Set/box\" \"{proxy},/Set/cone\";")).unwrap();
    let st = stage_node(&mut c);
    let both = row_action(&st["rows"][0], "Stop Lighting the 2 Selected").unwrap_or_else(|| panic!("{:?}", labels(&st["rows"][0])));
    c.mel_checked(&format!("{both};")).unwrap();
    let text = stage_node(&mut c)["rows"][0]["text"].as_str().unwrap().to_string();
    assert!(text.ends_with("all but ball, box, cone"), "{text}");
    c.mel_checked("undo;").unwrap();
    assert!(stage_node(&mut c)["rows"][0]["text"].as_str().unwrap().ends_with("all but ball"));
    // Light Nothing, then the Tab menu's entry lights the box from the selection of light and prim.
    let nothing = row_action(&stage_node(&mut c)["rows"][0], "Light Nothing").unwrap();
    c.mel_checked(&format!("{nothing};")).unwrap();
    assert!(stage_node(&mut c)["rows"][0]["text"].as_str().unwrap().ends_with("none"));
    let tools = net(&c, "lighting", "")["tools"].as_array().unwrap().clone();
    let tab = |label: &str| tools.iter().find(|t| t[1].as_str().unwrap().starts_with(label)).map(|t| t[2].as_str().unwrap().to_string()).unwrap();
    c.mel_checked(&format!("select -r \"{proxy},/Set/key\" \"{proxy},/Set/box\"; {};", tab("Make Stage Light Links"))).unwrap();
    assert!(stage_node(&mut c)["rows"][0]["text"].as_str().unwrap().ends_with("only box"));
    c.mel_checked(&format!("{};", tab("Break Stage Light Links"))).unwrap();
    assert!(stage_node(&mut c)["rows"][0]["text"].as_str().unwrap().ends_with("none"));
    // The wrong ways: the Tab entry with nothing fit selected fails as a command does and changes nothing; a light
    // selected is not offered to itself.
    c.mel_checked("select -cl;").unwrap();
    assert!(c.mel_checked(&format!("{};", tab("Make Stage Light Links"))).is_err());
    c.mel_checked(&format!("select -r \"{proxy},/Set/key\" \"{proxy},/Set/sky\";")).unwrap();
    let st = stage_node(&mut c);
    assert!(!labels(&st["rows"][0]).iter().any(|l| l.contains("sky") || l.contains("key")), "{:?}", labels(&st["rows"][0]));
    assert!(c.mel_checked(&format!("{};", tab("Make Stage Light Links"))).is_err());
    assert!(stage_node(&mut c)["rows"][0]["text"].as_str().unwrap().ends_with("none"));
    // The stage's file gone: the entry fails, nothing crashes, and the stage has no rows.
    let last = row_action(&st["rows"][0], "Light Everything").unwrap();
    c.mel_checked(&format!("setAttr -type \"string\" {proxy}.filePath \"/no/such/file.usda\";")).unwrap();
    assert!(c.mel_checked(&format!("{last};")).is_err());
    aztek_host::context_graph::refresh_stage_lights(&mut c.s.graph);
    assert!(net(&c, "lighting", "")["nodes"].as_array().unwrap().iter().all(|n| n["rows"].as_array().is_none_or(|r| r.is_empty())));
}

#[test]
fn a_stages_variant_sets_are_rows_whose_square_steps_and_menu_chooses_with_undo() {
    let dir = std::env::temp_dir().join(format!("aztek_ctx_stage_variants_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join("rigs.usda");
    std::fs::write(
        &f,
        r#"#usda 1.0
def Xform "Set"
{
    def Sphere "ball" { double radius = 1 }
    def Xform "Lights" (
        variants = { string time = "dusk" }
        prepend variantSets = "time"
    )
    {
        variantSet "time" = {
            "day" { def DistantLight "sun" { float inputs:intensity = 3 } }
            "dusk" { def DomeLight "sky" { float inputs:intensity = 0.5 } }
            "night" { }
        }
    }
    def Xform "Prop" (
        prepend variantSets = ["look", "size"]
    )
    {
        variantSet "look" = { "red" { } "blue" { } }
        variantSet "size" = { "only" { } }
    }
}
"#,
    )
    .unwrap();
    let mut c = Core::new();
    c.mel_checked(&format!("mayaUsd_createStageFromFile {};", support::mel_path(&f))).unwrap();
    let stage_node = |c: &mut Core| {
        aztek_host::context_graph::refresh_stage_lights(&mut c.s.graph);
        let v = net(c, "lighting", "");
        v["nodes"].as_array().unwrap().iter().find(|n| !n["rows"].as_array().unwrap().is_empty()).cloned().unwrap_or_else(|| panic!("no node with rows: {:?}", ids(&v)))
    };
    let texts = |n: &Value| n["rows"].as_array().unwrap().iter().map(|r| r["text"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    let n = stage_node(&mut c);
    assert_eq!(texts(&n), ["sky  dome  0.5  all", "Lights  time: dusk  or day, night", "Prop  look: none chosen  or red, blue", "Prop  size: none chosen  or only"]);
    assert_eq!(n["info"], "1 light, 3 variant sets");
    assert_eq!(n["rows"][1]["on"], true);
    assert_eq!(n["rows"][2]["on"], false, "nothing chosen is drawn off");
    let menu: Vec<&str> = n["rows"][1]["actions"].as_array().unwrap().iter().map(|a| a[0].as_str().unwrap()).collect();
    assert_eq!(menu, ["Next: night", "Choose day", "Choose night", "Select"]);
    // The square runs the first action: the next variant, and the lights change with it.
    let next = n["rows"][1]["actions"][0][1].as_str().unwrap().to_string();
    c.mel_checked(&format!("{next};")).unwrap();
    let n = stage_node(&mut c);
    assert_eq!(texts(&n)[0], "Lights  time: night  or day, dusk");
    assert_eq!(n["info"], "no lights, 3 variant sets");
    // Round to the first.
    let next = n["rows"][0]["actions"][0][1].as_str().unwrap().to_string();
    assert_eq!(n["rows"][0]["actions"][0][0], "Next: day");
    c.mel_checked(&format!("{next};")).unwrap();
    let n = stage_node(&mut c);
    assert_eq!(texts(&n)[0], "sun  distant  3  all");
    assert_eq!(texts(&n)[1], "Lights  time: day  or dusk, night");
    // A set with nothing chosen steps to its first; choosing from the menu.
    let first = n["rows"][2]["actions"][0][1].as_str().unwrap().to_string();
    assert_eq!(n["rows"][2]["actions"][0][0], "Next: red");
    c.mel_checked(&format!("{first};")).unwrap();
    let n = stage_node(&mut c);
    assert_eq!(texts(&n)[2], "Prop  look: red  or blue");
    let only: Vec<&str> = n["rows"][3]["actions"].as_array().unwrap().iter().map(|a| a[0].as_str().unwrap()).collect();
    assert_eq!(only, ["Next: only", "Choose only", "Select"]);
    // Undo takes each choice back in turn.
    c.mel_checked("undo;").unwrap();
    c.mel_checked("undo;").unwrap();
    c.mel_checked("undo;").unwrap();
    let n = stage_node(&mut c);
    assert_eq!(texts(&n), ["sky  dome  0.5  all", "Lights  time: dusk  or day, night", "Prop  look: none chosen  or red, blue", "Prop  size: none chosen  or only"]);
    // Select selects the prim.
    let select = n["rows"][1]["actions"].as_array().unwrap().last().unwrap()[1].as_str().unwrap().to_string();
    c.mel_checked(&format!("{select};")).unwrap();
    assert!(aztek_usd::prims::selected().iter().any(|p| p.ends_with(",/Set/Lights")), "{:?}", aztek_usd::prims::selected());
    // The stage file gone: no rows, no failure.
    c.mel_checked("file -f -new;").unwrap();
    c.mel_checked(&format!("mayaUsd_createStageFromFile {};", support::mel_path(&f))).unwrap();
    c.mel_checked("setAttr -type \"string\" rigsShape1.filePath \"/no/such/file.usda\";").unwrap();
    aztek_host::context_graph::refresh_stage_lights(&mut c.s.graph);
    let v = net(&c, "lighting", "");
    assert!(v["nodes"].as_array().unwrap().iter().all(|n| n["rows"].as_array().is_none_or(|r| r.is_empty())), "{v}");
    assert!(v["nodes"].as_array().unwrap().iter().any(|n| n["info"] == "no lights"), "{v}");
}

#[test]
fn a_stages_shots_are_rows_whose_square_chooses_and_menu_steps_with_undo() {
    let dir = std::env::temp_dir().join(format!("aztek_ctx_stage_shots_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("sq.usda"),
        "#usda 1.0\n(\n    customLayerData = {\n        string sequence = \"sq010\"\n    }\n    startTimeCode = 1001\n    endTimeCode = 1100\n)\ndef Xform \"Set\"\n{\n    def DistantLight \"sun\" { float inputs:intensity = 3 }\n}\n",
    )
    .unwrap();
    let shot = |n: &str, a: i32, b: i32, i: f32| {
        format!("#usda 1.0\n(\n    customLayerData = {{\n        string shot = \"{n}\"\n    }}\n    startTimeCode = {a}\n    endTimeCode = {b}\n)\nover \"Set\"\n{{\n    over \"sun\" {{ float inputs:intensity = {i} }}\n}}\n")
    };
    std::fs::write(dir.join("sh010.usda"), shot("sh010", 1001, 1048, 5.0)).unwrap();
    std::fs::write(dir.join("sh020.usda"), shot("sh020", 1049, 1100, 7.0)).unwrap();
    let f = dir.join("shots.usda");
    std::fs::write(&f, "#usda 1.0\n(\n    subLayers = [@./sh010.usda@, @./sh020.usda@, @./sq.usda@]\n)\n").unwrap();
    let mut c = Core::new();
    c.mel_checked(&format!("mayaUsd_createStageFromFile {};", support::mel_path(&f))).unwrap();
    let stage_node = |c: &mut Core| {
        aztek_host::context_graph::refresh_stage_lights(&mut c.s.graph);
        let v = net(c, "lighting", "");
        v["nodes"].as_array().unwrap().iter().find(|n| !n["rows"].as_array().unwrap().is_empty()).cloned().unwrap()
    };
    let texts = |n: &Value| n["rows"].as_array().unwrap().iter().map(|r| r["text"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    let menu = |r: &Value| r["actions"].as_array().unwrap().iter().map(|a| a[0].as_str().unwrap().to_string()).collect::<Vec<_>>();
    let n = stage_node(&mut c);
    assert_eq!(
        texts(&n),
        ["sun  distant  5  all", "sequence sq010  frames 1001-1100  shared by 2 shots", "    shot sh010  frames 1001-1048  1 override", "    shot sh020  frames 1049-1100  1 override"]
    );
    assert_eq!(n["info"], "1 light, 2 shots (several compose)");
    assert_eq!(menu(&n["rows"][1]), ["Sequence Alone", "Set Frame Range", "New Shot over the Sequence"]);
    assert_eq!(menu(&n["rows"][3]), ["Choose sh020", "Set Frame Range"]);
    // The square chooses: the light takes sh020's value, and edits go to its layer.
    let choose = n["rows"][3]["actions"][0][1].as_str().unwrap().to_string();
    c.mel_checked(&format!("{choose};")).unwrap();
    let n = stage_node(&mut c);
    assert_eq!(texts(&n)[0], "sun  distant  7  all");
    assert_eq!(texts(&n)[3], "    shot sh020  frames 1049-1100  1 override  edits go here");
    assert_eq!(n["info"], "1 light, 2 shots (sh020 chosen)");
    assert_eq!((n["rows"][2]["on"].clone(), n["rows"][3]["on"].clone()), (Value::Bool(false), Value::Bool(true)));
    assert_eq!(menu(&n["rows"][3]), ["Sequence Alone", "Next: sh010", "Set Frame Range"]);
    // Its frame range.
    let range = n["rows"][3]["actions"][2][1].as_str().unwrap().to_string();
    c.mel_checked(&format!("{range};")).unwrap();
    assert_eq!(c.mel_checked("playbackOptions -q -min;").unwrap().as_f64(), Some(1049.0));
    // The chosen one's square goes back to the sequence alone.
    let alone = n["rows"][3]["actions"][0][1].as_str().unwrap().to_string();
    c.mel_checked(&format!("{alone};")).unwrap();
    let n = stage_node(&mut c);
    assert_eq!(texts(&n)[0], "sun  distant  3  all");
    assert_eq!(texts(&n)[1], "sequence sq010  frames 1001-1100  shared by 2 shots  edits go here");
    assert_eq!(n["info"], "1 light, 2 shots (sequence alone)");
    // A new shot over the sequence, from the sequence's menu.
    let add = n["rows"][1]["actions"][2][1].as_str().unwrap().to_string();
    c.mel_checked(&format!("{add};")).unwrap();
    let n = stage_node(&mut c);
    assert_eq!(n["info"], "1 light, 3 shots (sh030 chosen)");
    assert!(dir.join("sh030.usda").is_file());
    // Undo takes each step back in turn: the add, the sequence alone, the choice (the frame range is not undone, as
    // in the reference).
    for _ in 0..3 {
        c.mel_checked("undo;").unwrap();
    }
    let n = stage_node(&mut c);
    assert_eq!(n["info"], "1 light, 2 shots (several compose)");
    assert_eq!(texts(&n)[0], "sun  distant  5  all");
    // A shot's file gone: its row says so and has no square or menu; the scene opened again is no failure.
    c.mel_checked("file -f -new;").unwrap();
    std::fs::remove_file(dir.join("sh020.usda")).unwrap();
    c.mel_checked(&format!("mayaUsd_createStageFromFile {};", support::mel_path(&f))).unwrap();
    let n = stage_node(&mut c);
    let last = n["rows"].as_array().unwrap().last().unwrap().clone();
    assert!(last["text"].as_str().unwrap().starts_with("    shot sh020  layer missing: "), "{last}");
    assert_eq!((last["on"].clone(), last["index"].clone(), last["actions"].clone()), (Value::Bool(false), Value::Null, serde_json::json!([])));
    assert_eq!(n["info"], "1 light, 2 shots (sh010 chosen)");
}

#[test]
fn a_stage_with_more_variant_sets_than_rows_says_how_many_more() {
    let dir = std::env::temp_dir().join(format!("aztek_ctx_many_variants_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join("many.usda");
    let mut text = String::from("#usda 1.0\ndef Xform \"Set\"\n{\n");
    for i in 0..300 {
        text.push_str(&format!("    def Xform \"p{i}\" (\n        variants = {{ string v = \"a\" }}\n        prepend variantSets = \"v\"\n    )\n    {{\n        variantSet \"v\" = {{ \"a\" {{ }} \"b\" {{ }} }}\n    }}\n"));
    }
    text.push_str("}\n");
    std::fs::write(&f, text).unwrap();
    let mut c = Core::new();
    c.mel_checked(&format!("mayaUsd_createStageFromFile {};", support::mel_path(&f))).unwrap();
    aztek_host::context_graph::refresh_stage_lights(&mut c.s.graph);
    let v = net(&c, "lighting", "");
    let n = v["nodes"].as_array().unwrap().iter().find(|n| !n["rows"].as_array().unwrap().is_empty()).unwrap();
    let rows = n["rows"].as_array().unwrap();
    assert_eq!(rows.len(), aztek_host::context_graph::MAX_ROWS + 1);
    assert_eq!(rows.last().unwrap()["text"], format!("{} more variant sets", 300 - aztek_host::context_graph::MAX_ROWS));
    assert_eq!(n["info"], "no lights, 300 variant sets");
}
