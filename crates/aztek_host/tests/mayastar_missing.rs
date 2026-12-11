//! The MayaStar script set's first missing pieces: the object-pick mask, the channel box's unlock and
//! break-connection commands, the HumanIK wrapper, and the scripts that must be loaded at start for
//! the set's calls to resolve.

use aztek_host::Core;
use serde_json::{json, Value};

fn ok(c: &mut Core, src: &str) -> Value {
    c.mel_checked(src).unwrap_or_else(|e| panic!("{src}: {e}"))
}

#[test]
fn the_scripts_the_set_calls_are_available_at_start() {
    let mut c = Core::new();
    for p in [
        "setObjectPickMask",
        "CBunlockAttr",
        "CBdeleteConnection",
        "mayaHIKsetRigInput",
        "hikGetInputType",
        "hikSetRigInput",
        "hyperShadePanelGraphCommand",
        "art3dPaintAssignFileTexture",
        "DisplayShadedAndTextured",
        "HideManipulators",
        "SelectVertexMask",
        "GoToBindPose",
        "VolumeSkinBinding",
        "doPasteClipArgList",
        "BakeNonDefHistory",
        "WeightHammer",
        "refreshAE",
        "ConvertSelectionToVertices",
        "ConvertSelectionToUVs",
    ] {
        assert_eq!(ok(&mut c, &format!("exists {p};")), json!(1), "{p}");
    }
}

#[test]
fn the_object_pick_mask_groups_turn_on_and_off() {
    let mut c = Core::new();
    ok(&mut c, "setObjectPickMask \"Surface\" false;");
    for mask in ["nurbsSurface", "polymesh", "subdiv", "plane"] {
        assert_eq!(ok(&mut c, &format!("selectType -query -{mask};")), json!(false), "{mask}");
    }
    ok(&mut c, "setObjectPickMask \"Surface\" true;");
    for mask in ["nurbsSurface", "polymesh", "subdiv", "plane"] {
        assert_eq!(ok(&mut c, &format!("selectType -query -{mask};")), json!(true), "{mask}");
    }
    ok(&mut c, "setObjectPickMask \"All\" false;");
    assert_eq!(ok(&mut c, "selectType -query -camera;"), json!(false));
    ok(&mut c, "setObjectPickMask \"All\" true;");
    assert_eq!(ok(&mut c, "selectType -query -camera;"), json!(true));
    ok(&mut c, "setObjectPickMask \"Marker\" false;");
    assert_eq!(ok(&mut c, "selectType -query -handle;"), json!(false));
    assert_eq!(ok(&mut c, "selectType -query -ikHandle;"), json!(false));
    ok(&mut c, "setObjectPickMask \"Dynamic\" false;");
    assert_eq!(ok(&mut c, "selectType -query -particleShape;"), json!(false));
    assert_eq!(ok(&mut c, "selectType -query -spring;"), json!(false));
}

#[test]
fn the_channel_box_unlocks_and_breaks_a_connection() {
    let mut c = Core::new();
    ok(&mut c, "createNode transform -n cbA; createNode transform -n cbB;");
    ok(&mut c, "addAttr -longName weight -attributeType double cbA;");
    ok(&mut c, "setAttr -lock true cbA.weight;");
    assert_eq!(ok(&mut c, "getAttr -lock cbA.weight;"), json!(true));
    ok(&mut c, "CBunlockAttr \"cbA.weight\";");
    assert_eq!(ok(&mut c, "getAttr -lock cbA.weight;"), json!(false));

    ok(&mut c, "connectAttr cbA.weight cbB.visibility;");
    assert_eq!(ok(&mut c, "connectionInfo -isDestination cbB.visibility;"), json!(true));
    ok(&mut c, "CBdeleteConnection \"cbB.visibility\";");
    assert_eq!(ok(&mut c, "connectionInfo -isDestination cbB.visibility;"), json!(false));
}

#[test]
fn the_vertex_mask_is_the_component_selection_step() {
    let mut c = Core::new();
    ok(&mut c, "SelectVertexMask();");
    assert_eq!(ok(&mut c, "selectType -query -polymeshVertex;"), json!(true));
    assert_eq!(ok(&mut c, "selectType -query -polymeshEdge;"), json!(false));
    assert_eq!(ok(&mut c, "selectType -query -polymeshFace;"), json!(false));
    // The other runtime commands run without a scene: the display one needs a focused model panel.
    ok(&mut c, "DisplayShadedAndTextured(); HideManipulators();");
}

#[test]
fn pasting_clips_checks_its_method_and_character() {
    let mut c = Core::new();
    assert!(c.mel_checked("doPasteClipArgList 2 {\"noSuchMethod\", \"currentTime\"};").is_err());
    assert!(c.mel_checked("doPasteClipArgList 6 {\"byMapOrNodeName\", \"specify\", \"noSuchCharacter\", \"0\", \"1\", \"-1\", \"\", \" -defaultAbsolute\"};").is_err());
}

#[test]
fn the_remaining_runtime_wrappers_are_harmless_without_a_selection() {
    let mut c = Core::new();
    ok(&mut c, "BakeNonDefHistory(); WeightHammer(); refreshAE();");
}

#[test]
fn the_selection_conversion_commands_switch_modes() {
    let mut c = Core::new();
    ok(&mut c, "polyCube -n convCube; select -r convCube;");
    ok(&mut c, "ConvertSelectionToVertices();");
    assert_eq!(ok(&mut c, "selectType -query -polymeshVertex;"), json!(true));
    ok(&mut c, "select -r convCube; ConvertSelectionToUVs();");
    assert_eq!(ok(&mut c, "selectType -query -polymeshUV;"), json!(true));
}
