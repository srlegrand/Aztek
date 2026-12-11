//! Issue 1850: the Mirror Skin Weights option box.

use aztek_host::Core;
use serde_json::Value;

fn ok(c: &mut Core, src: &str) -> Value {
    c.mel_checked(src).unwrap_or_else(|e| panic!("{src}: {e}"))
}

fn int(c: &mut Core, src: &str) -> i64 {
    ok(c, src).as_i64().unwrap_or_else(|| panic!("{src} is not an int"))
}

#[test]
fn the_mirror_skin_weights_options_round_trip() {
    let mut c = Core::new();
    ok(&mut c, "source performMirrorSkinWeights; window mwWin; columnLayout mwCol; radioButtonGrp -numberOfRadioButtons 3 mirrorSkinWeightsPlane; checkBoxGrp -numberOfCheckBoxes 1 mirrorSkinWeightsPositiveToNegative; optionMenuGrp mirrorSkinWeightsSurfaceAssociation; menuItem; menuItem; menuItem; optionMenuGrp mirrorSkinWeightsInfluenceAssociation1; menuItem; menuItem; menuItem; menuItem; menuItem; menuItem; optionMenuGrp mirrorSkinWeightsInfluenceAssociation2; menuItem; menuItem; menuItem; menuItem; menuItem; menuItem; optionMenuGrp mirrorSkinWeightsInfluenceAssociation3; menuItem; menuItem; menuItem; menuItem; menuItem; menuItem; checkBoxGrp -numberOfCheckBoxes 1 mirrorSkinWeightsNormalize;");
    ok(&mut c, "mirrorSkinWeightsSetup(\"mwCol\", 1);");
    assert_eq!(int(&mut c, "radioButtonGrp -q -select mirrorSkinWeightsPlane;"), 2);
    assert_eq!(int(&mut c, "optionMenuGrp -q -select mirrorSkinWeightsSurfaceAssociation;"), 1);
    assert_eq!(int(&mut c, "optionMenuGrp -q -select mirrorSkinWeightsInfluenceAssociation2;"), 6);
    ok(&mut c, "radioButtonGrp -e -select 3 mirrorSkinWeightsPlane; checkBoxGrp -e -value1 false mirrorSkinWeightsPositiveToNegative; optionMenuGrp -e -select 3 mirrorSkinWeightsSurfaceAssociation; optionMenuGrp -e -select 2 mirrorSkinWeightsInfluenceAssociation1; checkBoxGrp -e -value1 true mirrorSkinWeightsNormalize; mirrorSkinWeightsCallback(\"mwCol\", 0);");
    assert_eq!(int(&mut c, "optionVar -q mirrorSkinWeightsPlane;"), 3);
    assert_eq!(int(&mut c, "optionVar -q mirrorSkinWeightsPositiveToNegative;"), 0);
    assert_eq!(int(&mut c, "optionVar -q mirrorSkinWeightsSurfaceAssociation;"), 3);
    assert_eq!(int(&mut c, "optionVar -q mirrorSkinWeightsInfluenceAssociation1;"), 2);
    assert_eq!(int(&mut c, "optionVar -q mirrorSkinWeightsNormalize;"), 1);
    let command = ok(&mut c, "performMirrorSkinWeights(2);");
    let command = command.as_str().unwrap_or("");
    assert!(command.contains("-mirrorMode XZ"), "{command}");
    assert!(command.contains("-mirrorInverse"), "{command}");
    assert!(command.contains("-surfaceAssociation closestComponent"), "{command}");
    assert!(command.contains("-influenceAssociation closestBone"), "{command}");
    assert!(command.contains("-normalize"), "{command}");
}
