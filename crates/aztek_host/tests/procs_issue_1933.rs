//! Issue 1933: the Artisan callbacks, birail history rows and the camera/image plane menus.

use aztek_host::Core;
use serde_json::{json, Value};

fn ok(c: &mut Core, src: &str) -> Value {
    c.mel_checked(src).unwrap_or_else(|e| panic!("{src}: {e}"))
}

fn strs(c: &mut Core, src: &str) -> Vec<String> {
    ok(c, src)
        .as_array()
        .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
        .unwrap_or_default()
}

fn int(c: &mut Core, src: &str) -> i64 {
    ok(c, src).as_i64().unwrap_or_else(|| panic!("{src} is not an int"))
}

#[test]
fn the_select_paint_callback_wires_its_buttons() {
    let mut c = Core::new();
    ok(&mut c, "source artSelectCallback; window selectPaintWindow; columnLayout selectPaintColumn; radioButtonGrp artSelectOperRadioButton0; radioButtonGrp artSelectOperRadioButton1; checkBoxGrp artSelectAddToCurrentChk; button artSelectAllButton; button artUnSelectAllButton; button artToggleAllButton;");
    ok(&mut c, "artSelectCallback(\"artSelectCtx\");");
    ok(&mut c, "artSelectPaintOperation(\"artSelectCtx\", \"Select\"); artSelectPaintOperation(\"artSelectCtx\", \"Unselect\"); artSelectPaintOperation(\"artSelectCtx\", \"Toggle\");");
}

#[test]
fn the_putty_callback_wires_its_operation_and_brush_rows() {
    let mut c = Core::new();
    ok(&mut c, "source artPuttyCallback; window puttyPaintWindow; columnLayout puttyPaintColumn; symbolCheckBox artPuttyPushIcon; symbolCheckBox artPuttyPullIcon; symbolCheckBox artPuttySmoothIcon; symbolCheckBox artPuttyEraseIcon; symbolCheckBox artPuttyRelaxIcon; symbolCheckBox artPuttyPinchIcon; symbolCheckBox artPuttySlideIcon; floatSliderGrp artPuttyBrushStrength; checkBoxGrp autoSmooth; intSliderGrp smoothStrength; radioButtonGrp rv0Radio; radioButtonGrp rv1Radio; radioButtonGrp rv2Radio; floatSliderGrp maxDisp; floatSliderGrp collapseCVTol; checkBox refSurfaceChk; button updateButton; checkBox eraseSurfaceChk; button eraseSurfaceButton; button artPuttyFloodButton; string $puttyCtx = `artPuttyCtx`;");
    ok(&mut c, "artPuttyCallback(\"artPuttyCtx\");");
    ok(&mut c, "artPuttySelChanged();");
}

#[test]
fn the_user_paint_callback_wires_the_setup_fields() {
    let mut c = Core::new();
    ok(&mut c, "source artUserPaintCallback; window userPaintWindow; columnLayout userPaintColumn; textFieldGrp toolSetupTextField; textFieldGrp toolCleanupTextField; textFieldGrp getSrfTextField; textFieldGrp initTextField; textFieldGrp finalizeTextField; textFieldGrp setValueTextField; textFieldGrp getValueTextField; textFieldGrp getArrayAttrTextField; checkBoxGrp fullPathsChkBox; string $userCtx = `artUserPaintCtx`;");
    ok(&mut c, "artUserPaintCallback(\"artUserPaintCtx\"); artUserPaintSetupCallback(\"artUserPaintCtx\");");
}

#[test]
fn the_user_paint_sheet_builds_its_setup_frame() {
    let mut c = Core::new();
    ok(&mut c, "source artUserPaintProperties; window userSheetWindow; columnLayout userSheetColumn; frameLayout artUserPaintFrame;");
    let layout = ok(&mut c, "artUserPaintCreateSetupFrame(\"artUserPaintFrame\", \"userPaintCtx\");");
    assert_eq!(ok(&mut c, "textFieldGrp -exists toolSetupTextField;"), json!(true));
    assert_eq!(ok(&mut c, "checkBoxGrp -exists fullPathsChkBox;"), json!(true));
    ok(&mut c, "artUserPaintProperties();");
    assert!(layout.as_str().unwrap_or("").contains("formLayout"), "{layout}");
}

#[test]
fn the_skin_paint_weights_rows_build() {
    let mut c = Core::new();
    ok(&mut c, "source artAttrSkinProperties; window skinPaintWindow; columnLayout skinPaintColumn;");
    ok(&mut c, "artAttrCreateSkinPaintWeightsProperties();");
    assert_eq!(ok(&mut c, "radioButtonGrp -exists artAttrSkinPaintModeRadioButton;"), json!(true));
    assert_eq!(ok(&mut c, "radioButtonGrp -exists artAttrSkinPaintSelectModeRadioButton;"), json!(true));
    assert_eq!(ok(&mut c, "button -exists artSkinSelectGeometry;"), json!(true));
}

#[test]
fn the_birail_history_sheet_builds_its_rows() {
    let mut c = Core::new();
    ok(&mut c, "source birailHistoryAttributes; window birailWindow; columnLayout birailColumn;");
    ok(&mut c, "birailHistoryAttributes(\"birailColumn\", \"birail1\", \"twoProfiles\");");
    assert_eq!(ok(&mut c, "frameLayout -exists birailHistory_Frame;"), json!(true));
    assert_eq!(ok(&mut c, "floatSliderGrp -exists dpBirailBlend;"), json!(true));
    assert_eq!(ok(&mut c, "radioButtonGrp -exists transformControl;"), json!(true));
    int(&mut c, "checkBoxGrp -q -ncb birailBlendingProfiles_CheckBoxGrp;");
    ok(&mut c, "birailProfileBlendHistoryAttributes(\"birailColumn\", \"singleProfile\", \"First\", \"Second\");");
}

#[test]
fn the_camera_toggle_menu_follows_the_camera() {
    let mut c = Core::new();
    ok(&mut c, "source buildCameraToggleMenu; window cameraToggleWindow; popupMenu cameraToggleMenu; modelPanel -parent cameraToggleWindow togglePanel;");
    ok(&mut c, "buildCameraToggleMenu(\"cameraToggleMenu\", \"togglePanel\");");
    assert!(int(&mut c, "popupMenu -q -numberOfItems cameraToggleMenu;") >= 10);
    assert_eq!(ok(&mut c, "menuItem -exists cameraResGateItem;"), json!(true));
    ok(&mut c, "camera -e -displayResolution true perspShape; updateCameraToggleMenu(\"cameraToggleMenu\", \"togglePanel\");");
    assert_eq!(ok(&mut c, "menuItem -q -radioButton cameraResGateItem;"), json!(true));
}

#[test]
fn the_image_plane_menu_lists_the_camera_planes() {
    let mut c = Core::new();
    ok(&mut c, "source buildImagePlaneMenu; window planeMenuWindow; popupMenu imagePlaneMenu; modelPanel -parent planeMenuWindow planePanel;");
    ok(&mut c, "buildImagePlaneMenu(\"imagePlaneMenu\", \"planePanel\");");
    assert_eq!(ok(&mut c, "menuItem -exists importImageMenuItem;"), json!(true));
    assert_eq!(ok(&mut c, "menuItem -exists imagePlaneEditSubMenu;"), json!(true));
    ok(&mut c, "buildImagePlaneList(\"imagePlaneMenu\", {\"perspShape\"});");
}

#[test]
fn the_binding_influence_tree_lists_the_skin_cluster_joints() {
    let mut c = Core::new();
    ok(&mut c, "source filterUI; source skinClusterInflMenu; source skinBindValues; source bindingSelectInfluence;");
    ok(&mut c, "joint -n bindJoint1; joint -n bindJoint2; polyCube -n bindSkinMesh; skinCluster -n bindSkin1 bindJoint1 bindJoint2 bindSkinMesh;");
    ok(&mut c, "window bindWin; treeView gSkinBindInfluencesList; $gSkinBindInfluencesList = \"gSkinBindInfluencesList\"; select bindSkinMesh; bindingSelectInfluence();");
    assert_eq!(ok(&mut c, "treeView -q -itemExists bindJoint1 gSkinBindInfluencesList;"), json!(true));
    assert_eq!(ok(&mut c, "treeView -q -itemExists bindJoint2 gSkinBindInfluencesList;"), json!(true));
}
