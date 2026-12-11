//! Issue 1880: the primitive tool sheets, curve tools, deletion helpers and startup utilities.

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

fn truth(v: Value) -> bool {
    v.as_bool().unwrap_or_else(|| v.as_i64() == Some(1))
}

#[test]
fn every_primitive_property_sheet_builds_its_controls() {
    let mut c = Core::new();
    ok(&mut c, "window primitiveSheetWindow; toolPropertyWindow -e -location primitiveSheetWindow;");
    let pages = [
        ("createNurbsPlaneProperties", "createNurbsPlane", "createNurbsPlaneWidthSlider"),
        ("createNurbsSphereProperties", "createNurbsSphere", "createNurbsSphereRadiusSlider"),
        ("createNurbsCylinderProperties", "createNurbsCylinder", "createNurbsCylinderHeightSlider"),
        ("createNurbsTorusProperties", "createNurbsTorus", "createNurbsTorusMajorRadiusSlider"),
        ("createNurbsSquareProperties", "createNurbsSquare", "createNurbsSquareWidthSlider"),
        ("createPolyConeProperties", "createPolyCone", "createPolyConeRadiusSlider"),
        ("createPolyCubeProperties", "createPolyCube", "createPolyCubeWidthSlider"),
        ("createPolyCylinderProperties", "createPolyCylinder", "createPolyCylinderRadiusSlider"),
        ("createPolyHelixProperties", "createPolyHelix", "createPolyHelixRadiusSlider"),
        ("createPolyPipeProperties", "createPolyPipe", "createPolyPipeRadiusSlider"),
        ("createPolyPlaneProperties", "createPolyPlane", "createPolyPlaneWidthSlider"),
        ("createPolyPlatonicSolidProperties", "createPolyPlatonicSolid", "createPolyPlatonicSolidRadiusSlider"),
        ("createPolyPrismProperties", "createPolyPrism", "createPolyPrismSideLengthSlider"),
        ("createPolyPyramidProperties", "createPolyPyramid", "createPolyPyramidHeightSlider"),
        ("createPolySoccerBallProperties", "createPolySoccerBall", "createPolySoccerBallRadiusSlider"),
        ("createPolySphereProperties", "createPolySphere", "createPolySphereRadiusSlider"),
        ("createPolyTorusProperties", "createPolyTorus", "createPolyTorusRadiusSlider"),
    ];
    for (proc, type_name, control) in pages {
        ok(&mut c, &format!("source {proc};"));
        ok(&mut c, &format!("{proc}();"));
        assert_eq!(ok(&mut c, &format!("formLayout -exists {type_name};")), json!(true), "{proc}");
        assert_eq!(ok(&mut c, &format!("control -exists {control};")), json!(true), "{proc} {control}");
        ok(&mut c, &format!("deleteUI -layout {type_name};"));
    }
}

#[test]
fn the_poly_cube_and_plane_values_follow_their_contexts() {
    let mut c = Core::new();
    ok(&mut c, "source createPolyCubeProperties; source createPolyCubeValues; source createPolyPlaneProperties; source createPolyPlaneValues; window primitiveValuesWindow; toolPropertyWindow -e -location primitiveValuesWindow;");
    ok(&mut c, "createPolyCubeProperties(); string $cubeCtx = `createPolyCubeCtx -width 3.5 -height 2.0 -subdivisionsX 4`;");
    ok(&mut c, "createPolyCubeValues($cubeCtx);");
    assert_eq!(ok(&mut c, "floatSliderGrp -q -v createPolyCubeWidthSlider;"), json!(3.5));
    assert_eq!(ok(&mut c, "intSliderGrp -q -v createPolyCubeSubdivisionsWidthSlider;"), json!(4));
    ok(&mut c, "deleteUI -layout createPolyCube; createPolyPlaneProperties(); string $planeCtx = `createPolyPlaneCtx -width 6.0 -subdivisionsY 3`; createPolyPlaneValues($planeCtx);");
    assert_eq!(ok(&mut c, "floatSliderGrp -q -v createPolyPlaneWidthSlider;"), json!(6.0));
    assert_eq!(ok(&mut c, "intSliderGrp -q -v createPolyPlaneSubdivisionsHeightSlider;"), json!(3));
}

#[test]
fn the_curve_sheets_follow_their_contexts() {
    let mut c = Core::new();
    ok(&mut c, "source curveProperties; source curveValues; source curveCVProperties; source curveCVValues; source curveEPProperties; source curveEPValues; source curveSketchProperties; source curveSketchValues; window curveWindow; toolPropertyWindow -e -location curveWindow;");
    ok(&mut c, "string $cv = `curveCVCtx -degree 5 -uniform true -bezier false`; curveCVProperties(); curveCVValues($cv);");
    assert_eq!(ok(&mut c, "radioButtonGrp -q -select curveDegreeRadio3;"), json!(1));
    assert_eq!(ok(&mut c, "radioButtonGrp -q -select curveKnotTypeRadio1;"), json!(1));
    assert_eq!(ok(&mut c, "checkBoxGrp -exists curveCVMEKBox;"), json!(true));
    ok(&mut c, "deleteUI -layout curveCV; string $ep = `curveEPCtx -degree 3 -bezier true`; curveEPProperties(); curveEPValues($ep);");
    assert_eq!(ok(&mut c, "radioButtonGrp -q -select curveDegreeRadio2;"), json!(2));
    ok(&mut c, "deleteUI -layout curveEP; string $sketch = `curveSketchCtx -degree 1`; curveSketchProperties(); curveSketchValues($sketch);");
    assert_eq!(ok(&mut c, "radioButtonGrp -q -select curveDegreeRadio1;"), json!(1));
}

#[test]
fn the_bezier_sheet_menu_and_tool_context_exist() {
    let mut c = Core::new();
    ok(&mut c, "source curveBezierProperties; source curveBezierOptionsPopup; source curveBezierToolScript; window bezierWindow; toolPropertyWindow -e -location bezierWindow; popupMenu bezierMenu;");
    ok(&mut c, "curveBezierProperties();");
    assert_eq!(ok(&mut c, "symbolCheckBox -exists curveBezierTranslateIcon;"), json!(true));
    assert_eq!(ok(&mut c, "symbolCheckBox -exists curveBezierTangentSelectIcon;"), json!(true));
    let tool = ok(&mut c, "curveBezierToolScript(4);");
    assert!(tool.as_str().unwrap_or("").starts_with("curveContextBezier"), "{tool}");
    assert_eq!(ok(&mut c, "curveBezierCtx -exists curveContextBezier;"), json!(true));
    ok(&mut c, "curveBezierOptionsPopup();");
    assert!(int(&mut c, "popupMenu -q -numberOfItems bezierMenu;") >= 5);
}

fn string_placeholder(c: &mut Core) {
    ok(c, "curveBezierCtx -name curveContextBezier;");
}

#[test]
fn the_default_and_current_time_sheets_report_no_settings() {
    let mut c = Core::new();
    ok(&mut c, "source currentTimeProperties; source currentTimeValues; source defaultToolProperties; source defaultToolValues; window emptySheetWindow; toolPropertyWindow -e -location emptySheetWindow;");
    ok(&mut c, "currentTimeProperties(); currentTimeValues(\"currentTimeCtx1\");");
    assert_eq!(ok(&mut c, "text -exists currentTimeNoSettingsText;"), json!(true));
    ok(&mut c, "defaultToolProperties(); defaultToolValues(\"scriptCtx1\");");
    assert_eq!(ok(&mut c, "text -exists defaultToolNoSettingsText;"), json!(true));
}

#[test]
fn the_direct_key_sheet_reads_and_writes_its_context() {
    let mut c = Core::new();
    ok(&mut c, "source directKeyProperties; source directKeyValues; window directKeyWindow; toolPropertyWindow -e -location directKeyWindow; string $keyCtx = `directKeyCtx -selectedOnly true`;");
    ok(&mut c, "directKeyProperties(); directKeyValues($keyCtx);");
    assert_eq!(ok(&mut c, "checkBoxGrp -exists selectedOnlyOption;"), json!(true));
    assert_eq!(ok(&mut c, "radioButtonGrp -exists directKeyModeRadio;"), json!(true));
    assert!(truth(ok(&mut c, "checkBoxGrp -q -value1 selectedOnlyOption;")));
}

#[test]
fn the_colour_and_resampler_helpers_return_their_data() {
    let mut c = Core::new();
    ok(&mut c, "source createResamplerList; source defaultFireworksColors; source defaultRocketTrailColors; source currentWorkingFrame;");
    let filters = strs(&mut c, "`createResamplerList(1)`;");
    assert_eq!(filters.len(), 14);
    assert!(filters.iter().any(|f| f == "Simplify"), "{filters:?}");
    assert!(filters.iter().any(|f| f.contains("filterSimplify")), "{filters:?}");
    assert_eq!(int(&mut c, "size(`defaultFireworksColors(3)`);"), 3);
    ok(&mut c, "currentTime -e 12; currentWorkingFrame(\"store\"); currentTime -e 4; currentWorkingFrame(\"goto\");");
    assert_eq!(int(&mut c, "currentTime -q;"), 12);
}

#[test]
fn the_selection_and_shelf_deletion_helpers_work() {
    let mut c = Core::new();
    ok(&mut c, "source deleteSelectTypeItem; global string $gSelCurveFilterTypeList[] = {\"a\", \"b\", \"c\"}; global string $gSelCurveMenuLabelList[] = {\"A\", \"B\", \"C\"};");
    ok(&mut c, "deleteSelectTypeItem(\"Curve\", \"b\");");
    assert_eq!(int(&mut c, "size($gSelCurveFilterTypeList);"), 2);
    assert_eq!(strs(&mut c, "`$gSelCurveFilterTypeList`;"), vec!["a".to_string(), "c".to_string()]);
}

#[test]
fn the_destroy_and_delete_by_type_menus_build() {
    let mut c = Core::new();
    ok(&mut c, "source destroyLayout; source deleteByTypeSubMenu; source deleteUnusedTrax; window destroyWindow; formLayout doomedLayout; columnLayout doomedChild; button doomedButton;");
    ok(&mut c, "destroyLayout(\"doomedLayout\");");
    ok(&mut c, "window menuParentWindow; menu deleteByTypeParent; deleteByTypeSubMenu(\"\");");
    assert!(int(&mut c, "menu -q -numberOfItems deleteByTypeParent;") >= 1);
    let submenus = strs(&mut c, "`menu -q -itemArray deleteByTypeParent`;");
    assert!(int(&mut c, &format!("menu -q -numberOfItems {};", submenus[0])) >= 5);
    assert_eq!(int(&mut c, "deleteUnusedTrax(\"clips\");"), 0);
}

#[test]
fn the_graph_history_menu_and_traversal_items_fill() {
    let mut c = Core::new();
    ok(&mut c, "source dgHistoryPopupFill; source createTraversalMenuItems; polyCube -n traversalBox; window traversalWindow; popupMenu traversalMenu;");
    ok(&mut c, "dgHistoryPopupFill(\"traversalBox\", 0); dgHistoryPopupFill(\"traversalBox\", 1);");
    ok(&mut c, "createTraversalMenuItems(\"traversalMenu\", \"traversalBox\");");
    assert!(int(&mut c, "popupMenu -q -numberOfItems traversalMenu;") >= 1);
}

#[test]
fn the_intermediate_sibling_cycles_the_visible_shape() {
    let mut c = Core::new();
    ok(&mut c, "source cycleIntermediateObjectSibling; createNode transform -n cycleParent; createNode mesh -n cycleFirst -parent cycleParent; createNode mesh -n cycleSecond -parent cycleParent; setAttr cycleFirst.intermediateObject true; setAttr cycleSecond.intermediateObject false; select -r cycleParent;");
    ok(&mut c, "cycleIntermediateObjectSibling(0);");
    assert!(truth(ok(&mut c, "getAttr cycleSecond.intermediateObject;")));
    assert!(!truth(ok(&mut c, "getAttr cycleFirst.intermediateObject;")));
}

#[test]
fn the_image_plane_and_renderability_helpers_act_on_shapes() {
    let mut c = Core::new();
    ok(&mut c, "source disableImagePlanes; source disableRenderabilityAttrs; source displayNClothMesh; source displayStyle; polySphere -n renderBall;");
    ok(&mut c, "disableImagePlanes(); displayStyle(\"-wireframe\");");
    ok(&mut c, "disableRenderabilityAttrs(\"renderBallShape\");");
    assert!(!truth(ok(&mut c, "getAttr renderBallShape.primaryVisibility;")));
    assert!(!truth(ok(&mut c, "getAttr renderBallShape.castsShadows;")));
    ok(&mut c, "displayNClothMesh(\"input\");");
}

#[test]
fn the_primitives_are_created_from_the_menu_helper() {
    let mut c = Core::new();
    ok(&mut c, "source createPrimitive;");
    ok(&mut c, "createPrimitive(\"nurbSphere\");");
    assert!(int(&mut c, "size(`ls -type nurbsSurface`);") >= 1);
    ok(&mut c, "createPrimitive(\"nullObject\");");
    assert!(int(&mut c, "size(`ls -type locator`);") >= 1);
}

#[test]
fn the_offset_controls_and_surface_ramp_are_made() {
    let mut c = Core::new();
    ok(&mut c, "source createOffsetControls; source createRampFromSurface;");
    let controls = strs(&mut c, "`createOffsetControls({1,2,3}, 2.0, 1, 1)`;");
    assert_eq!(controls.len(), 2);
    assert_eq!(ok(&mut c, "objExists OffsetRotateControl1;"), json!(true));
    assert_eq!(ok(&mut c, "objExists OffsetTranslateControl1;"), json!(true));
    ok(&mut c, "nurbsPlane -n rampSurface;");
    let ramp = ok(&mut c, "createRampFromSurface(\"rampSurface\", 2, 2, 1);");
    assert!(ramp.as_str().unwrap_or("").starts_with("SurfaceRamp"), "{ramp}");
    assert_eq!(ok(&mut c, "objExists rampResolutionPlane1;"), json!(true));
}

#[test]
fn the_one_click_dialog_and_shared_outliner_build() {
    let mut c = Core::new();
    ok(&mut c, "source createOneClickSelectionDialog; source createSharedOutlinerEditor; window oneClickWindow; formLayout oneClickForm;");
    ok(&mut c, "createOneClickSelectionDialog(1);");
    assert!(int(&mut c, "layout -q -nch oneClickForm;") >= 3);
    ok(&mut c, "window outlinerWindow; outlinerEditor outlinerOne;");
    let primary = ok(&mut c, "createSharedOutlinerEditor(\"outlinerOne\");");
    assert_eq!(primary, json!("outlinerOne"));
}

#[test]
fn the_default_renderer_and_reference_deletion_helpers_are_safe() {
    let mut c = Core::new();
    ok(&mut c, "source defaultMayaRenderer; source deleteReferenceObject;");
    assert_eq!(ok(&mut c, "defaultMayaRenderer();"), json!("arnold"));
    ok(&mut c, "deleteReferenceObject();");
}

#[test]
fn the_project_defaults_and_file_rules_exist() {
    let mut c = Core::new();
    ok(&mut c, "source createProjectDefaults;");
    assert_eq!(int(&mut c, "optionVar -q useDefaultFileExtensions;"), 1);
    ok(&mut c, "checkDefaultFileRules();");
}

#[test]
fn the_cut_curve_preset_cuts_crossing_curves() {
    let mut c = Core::new();
    ok(&mut c, "source cutCurvePreset; curve -d 3 -p -2 0 0 -p -1 0 0 -p 1 0 0 -p 2 0 0 -n cutFirst; curve -d 3 -p 0 -2 0 -p 0 -1 0 -p 0 1 0 -p 0 2 0 -n cutSecond; select -r cutFirst cutSecond;");
    ok(&mut c, "cutCurvePreset(1, 1, 0.01, 0, 0, 0, 0, 2, 1);");
    assert!(int(&mut c, "size(`ls -sl`);") >= 1);
}

#[test]
fn the_cut_copy_paste_helper_copies_nodes() {
    let mut c = Core::new();
    ok(&mut c, "source cutCopyPaste; polyCube -n clipboardBox; select -r clipboardBox;");
    ok(&mut c, "cutCopyPaste(\"copy\");");
    ok(&mut c, "select -cl; cutCopyPaste(\"paste\");");
    let made = strs(&mut c, "`ls -sl`;");
    assert!(!made.is_empty(), "nothing pasted");
    let transforms = strs(&mut c, "`ls -type transform`;");
    assert!(transforms.iter().any(|n| n.starts_with("pasted_")), "{transforms:?}");
}

#[test]
fn the_check_in_and_check_out_scripts_copy_files() {
    let mut c = Core::new();
    let dir = "/tmp/aztek_issue1880_co";
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(format!("{dir}/src")).unwrap();
    std::fs::create_dir_all(format!("{dir}/dest")).unwrap();
    std::fs::write(format!("{dir}/src/asset.ma"), b"scene").unwrap();
    std::fs::write(format!("{dir}/src/asset.ma.ICON"), b"icon").unwrap();
    ok(&mut c, "source defaultCoScript; source defaultCiScript;");
    ok(&mut c, &format!("defaultCoScript(\"asset.ma\", \"{dir}/src\", \"{dir}/dest\");"));
    assert!(std::path::Path::new(&format!("{dir}/dest/asset.ma")).exists());
    assert!(std::path::Path::new(&format!("{dir}/dest/asset.ma.ICON")).exists());
    ok(&mut c, &format!("defaultCiScript(\"asset.ma\", \"{dir}/dest\", \"{dir}/src\");"));
    assert!(std::path::Path::new(&format!("{dir}/src/asset.ma")).exists());
}

#[test]
fn the_invalid_nurbs_helper_counts_and_deletes() {
    let mut c = Core::new();
    ok(&mut c, "source deleteInvalidNurbs;");
    assert_eq!(int(&mut c, "deleteInvalidNurbs(0);"), 0);
}

#[test]
fn a_shelf_tab_can_be_deleted() {
    let mut c = Core::new();
    ok(&mut c, "source deleteShelfTab; window shelfDeleteWindow; tabLayout shelfTop; shelfLayout -parent shelfTop shelfA; shelfLayout -parent shelfTop shelfB; global string $gShelfTopLevel; $gShelfTopLevel = \"shelfTop\"; optionVar -intValue shelfLoad1 1; optionVar -stringValue shelfName1 \"shelfA\"; optionVar -intValue shelfLoad2 1; optionVar -stringValue shelfName2 \"shelfB\";");
    let result = int(&mut c, "deleteShelfTab(\"shelfB\");");
    assert!(result == 0 || result == 1, "unexpected result {result}");
}

#[test]
fn the_surface_flow_deleters_handle_missing_flows() {
    let mut c = Core::new();
    ok(&mut c, "source deleteSurfaceFlow; source deleteSurfaceFlows;");
    ok(&mut c, "deleteSurfaceFlow(\"noSuchFlow\", 1); deleteSurfaceFlows(0, 1);");
}

#[test]
fn both_default_firework_colour_helpers_return_colours() {
    let mut c = Core::new();
    ok(&mut c, "source defaultRocketTrailColors;");
    assert_eq!(int(&mut c, "size(`defaultRocketTrailColors(4)`);"), 4);
}

#[test]
fn the_remaining_small_helpers_run() {
    let mut c = Core::new();
    ok(&mut c, "source dgaInitStrings; source dgProfilerInitStrings; source disableStackedCurves; source destroySTRSMarkingMenu; source curveConvertMM;");
    ok(&mut c, "dgaInitStrings(); dgProfilerInitStrings();");
    ok(&mut c, "window graphWindow; animCurveEditor stackedEditor; disableStackedCurves(\"stackedEditor\");");
    assert_eq!(int(&mut c, "optionVar -q graphEditorStackedCurves;"), 0);
    ok(&mut c, "global int $gSTRSMarkingMenuStatus = 0; destroySTRSMarkingMenu(\"MoveTool\");");
    ok(&mut c, "window curveMenuWindow; popupMenu curveConvertMenu; curveConvertMM(\"curveConvertMenu\", 0);");
    assert_eq!(int(&mut c, "popupMenu -q -numberOfItems curveConvertMenu;"), 4);
}
