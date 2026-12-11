//! The reset, selection, marking-menu and set batch: every file loads, every procedure runs, and the selection
//! priority, grids, curve locks, image scale and resource setters keep their state.

use aztek_host::Core;
use serde_json::json;

fn ok(c: &mut Core, src: &str) -> serde_json::Value {
    c.mel_checked(src).unwrap_or_else(|e| panic!("{src}: {e}"))
}

fn int(c: &mut Core, src: &str) -> i64 {
    ok(c, src).as_i64().unwrap_or_else(|| panic!("{src} is not an int"))
}

fn truthy(c: &mut Core, src: &str) -> bool {
    let v = ok(c, src);
    v.as_bool() == Some(true) || v.as_i64() == Some(1)
}

fn text(c: &mut Core, src: &str) -> String {
    ok(c, src).as_str().unwrap_or_else(|| panic!("{src} is not a string")).to_string()
}

fn run(c: &mut Core, src: &str) {
    let v = c.mel(src);
    let errors: Vec<String> = c.take_log().as_array().unwrap().iter()
        .filter(|l| l["kind"] == 2).map(|l| l["text"].as_str().unwrap_or("").to_string()).collect();
    assert!(errors.is_empty(), "{src}: {errors:?} ({v})");
}

fn fails(c: &mut Core, src: &str, message: &str) {
    c.mel(src);
    let errors: Vec<String> = c.take_log().as_array().unwrap().iter()
        .filter(|l| l["kind"] == 2).map(|l| l["text"].as_str().unwrap_or("").to_string()).collect();
    assert!(errors.iter().any(|e| e.contains(message)), "{src}: {errors:?}");
}

fn core() -> Core {
    let mut c = Core::new();
    ok(&mut c, "window aztekSetWindow; columnLayout aztekSetColumn;");
    ok(&mut c, "polyCube -n testCube; polySphere -n testSphere;");
    ok(&mut c, "curve -degree 3 -point 0 0 0 -point 1 0 0 -point 2 0 0 -name testCurve;");
    ok(&mut c, "tabLayout aztekTabs; columnLayout; setParent ..;");
    ok(&mut c, "popupMenu aztekMenu;");
    c
}

fn rows() -> Vec<String> {
    include_str!("../../../parity/mel_procs.tsv")
        .lines().filter(|l| l.contains("procs_reset_select_set.rs")).map(str::to_owned).collect()
}

#[test]
fn every_row_is_done_and_its_procedure_exists() {
    let rows = rows();
    assert_eq!(rows.len(), 100, "the batch ledger rows");
    let mut c = Core::new();
    for row in &rows {
        let f: Vec<&str> = row.split('\t').collect();
        assert_eq!(f[4], "done", "{}: status", f[0]);
        ok(&mut c, &format!("source {};", f[3].trim_end_matches(".mel")));
        assert_eq!(int(&mut c, &format!("exists {};", f[0])), 1, "{}", f[0]);
    }
}

#[test]
fn reset_restore_retime_rigid_roll_rotate_round() {
    let mut c = core();
    for file in ["resetFontFieldText", "resetGridToDefault", "resetModelEditor", "resetWire",
        "resolutionFormats", "restoreLastContext", "restoreLastPanelWithFocus", "restoreMainWindowComponents",
        "retargeterNodesInitStrings", "retimeKeyProperties", "retimeKeyValues", "rigidBodyInterpenetrate",
        "rollProperties", "rollValues", "rotateFilterScript", "rotateHelperInitStrings",
        "rotateMarkingMenuImpl", "roundCRHistoryAttributes", "roundCRHistoryLink", "roundCRHistoryReset",
        "roundCRProperties", "roundCRValues", "roundToolScript", "runupTessellation"] {
        ok(&mut c, &format!("source {file};"));
    }
    run(&mut c, "if (!`textFieldGrp -exists font`) textFieldGrp font;");
    run(&mut c, "setParent aztekSetColumn; resetFontFieldText(\"aztekSetColumn\", \"Arial|Bold\");");
    assert_eq!(text(&mut c, "optionVar -query textCurvesFont;"), "Arial|Bold");
    run(&mut c, "resetGridToDefault();");
    run(&mut c, "resetModelEditor(\"persp\", \"modelPanel1\");");
    ok(&mut c, "select -replace testCurve;");
    run(&mut c, "resetWire();");
    assert_eq!(text(&mut c, "resolutionFormats_melToUI(\"hd\");"), "HD 1080");
    run(&mut c, "restoreLastContext(\"selectSuperContext\");");
    run(&mut c, "restoreLastPanelWithFocus();");
    run(&mut c, "restoreMainWindowComponents();");
    run(&mut c, "retargeterNodesInitStrings();");
    run(&mut c, "retimeKeyProperties(); retimeKeyValues(\"retimeKey\");");
    run(&mut c, "rigidBodyInterpenetrate(1);");
    assert_eq!(int(&mut c, "optionVar -query rigidBodyInterpenetrateFlag;"), 1);
    run(&mut c, "rollProperties(); rollValues(\"roll\");");
    assert_eq!(int(&mut c, "rotateFilterScript(\"node\", \"rotateY\");"), 1);
    assert_eq!(int(&mut c, "rotateFilterScript(\"node\", \"translateY\");"), 0);
    run(&mut c, "rotateHelperInitStrings();");
    run(&mut c, "popupMenu -edit -deleteAllItems aztekMenu; setParent -menu aztekMenu; rotateMarkingMenuImpl();");
    assert!(int(&mut c, "popupMenu -query -numberOfItems aztekMenu;") > 10);
    run(&mut c, "roundCRHistoryReset(\"aztekSetColumn\", \"testCube\", \"roundHistoryColumn\");");
    run(&mut c, "roundCRProperties(); roundCRValues(\"roundContext\");");
    assert_eq!(text(&mut c, "roundToolScript(4);"), "roundContext");
    ok(&mut c, "string $surfaces[] = `ls -type nurbsSurface`;");
    run(&mut c, "runupTessellation(\"-allCameras\", 1, 2, 1, $surfaces);");
}

#[test]
fn save_scale_scene_script_sculpt() {
    let mut c = core();
    for file in ["saveAEFilterPreset", "saveComponentMaskToShelf", "saveCurrentPanelLayout", "saveEvalString",
        "saveInitialStateForSelected", "saveObjectMaskToShelf", "scaleFilterScript", "scaleKeyProperties",
        "scaleKeyValues", "scaleMarkingMenuImpl", "sceneTimeWarp", "scriptToolProperties", "scriptToolValues",
        "sculptKeyProperties", "sculptMeshCacheConvertMM"] {
        ok(&mut c, &format!("source {file};"));
    }
    run(&mut c, "saveAEFilterPreset();");
    assert!(truthy(&mut c, "optionVar -exists AEshowPresets;"));
    run(&mut c, "saveComponentMaskToShelf(); saveObjectMaskToShelf();");
    ok(&mut c, "string $layout = saveCurrentPanelLayout();");
    assert!(int(&mut c, "size($layout);") > 0);
    run(&mut c, "saveEvalString(\"polyCube;\");");
    assert_eq!(text(&mut c, "global string $gSavedEvalString; $gSavedEvalString;"), "polyCube;");
    ok(&mut c, "select -replace testCube;");
    run(&mut c, "saveInitialStateForSelected();");
    assert_eq!(int(&mut c, "scaleFilterScript(\"node\", \"scaleZ\");"), 1);
    assert_eq!(int(&mut c, "scaleFilterScript(\"node\", \"rotateZ\");"), 0);
    run(&mut c, "scaleKeyProperties(); scaleKeyValues(\"scaleKey\");");
    run(&mut c, "popupMenu -edit -deleteAllItems aztekMenu; setParent -menu aztekMenu; scaleMarkingMenuImpl();");
    assert!(int(&mut c, "popupMenu -query -numberOfItems aztekMenu;") > 5);
    run(&mut c, "sceneTimeWarp(\"add\");");
    run(&mut c, "sceneTimeWarp(\"select\");");
    run(&mut c, "sceneTimeWarp(\"delete\");");
    run(&mut c, "scriptToolProperties(); scriptToolValues(\"scriptCtx1\");");
    run(&mut c, "sculptKeyProperties();");
    assert!(truthy(&mut c, "floatSliderGrp -exists sculptKeyBrushSize;"));
    run(&mut c, "popupMenu -edit -deleteAllItems aztekMenu; setParent -menu aztekMenu; sculptMeshCacheConvertMM();");
    assert!(int(&mut c, "popupMenu -query -numberOfItems aztekMenu;") > 10);
}

#[test]
fn selection_helpers() {
    let mut c = core();
    for file in ["selPriority", "selPriorityUI", "selectAllInputOutput", "selectAllLayer",
        "selectKeyRegionProperties", "selectKeyRegionValues", "selectMarkingMenuImpl", "selectReferenceObject",
        "selectToolOptionsPopup", "selectToolProperties", "selectToolValues", "selectUVBorderComponents",
        "selectUVFaceOrientationComponents", "selectUVOverlappingComponents", "selectUnmappedFaces",
        "selectVisibleIsoparms", "selectVisibleSurfaceIsoparms", "selectedChannels", "selectedHairSystemIndices",
        "selectedSurfaceFlows", "selectedSurfaceFlowsAndSurfaces", "selectiveCvsDisplay"] {
        ok(&mut c, &format!("source {file};"));
    }
    run(&mut c, "selPriority(\"model\");");
    assert_eq!(text(&mut c, "optionVar -query gSelectPriorityMode;"), "model");
    run(&mut c, "selPriorityUI();");
    assert!(truthy(&mut c, "window -exists selPriorityWin;"));
    ok(&mut c, "select -replace testCube;");
    run(&mut c, "selectAllInputOutput(0);");
    run(&mut c, "selectAllLayer();");
    run(&mut c, "selectKeyRegionProperties(); selectKeyRegionValues(\"dopeSheet\");");
    run(&mut c, "popupMenu -edit -deleteAllItems aztekMenu; setParent -menu aztekMenu; selectMarkingMenuImpl();");
    assert!(int(&mut c, "popupMenu -query -numberOfItems aztekMenu;") > 3);
    run(&mut c, "selectReferenceObject();");
    run(&mut c, "popupMenu -edit -deleteAllItems aztekMenu; setParent -menu aztekMenu; selectToolOptionsPopup();");
    assert!(int(&mut c, "popupMenu -query -numberOfItems aztekMenu;") > 2);
    run(&mut c, "selectToolProperties(); selectToolValues(\"selectSuperContext\");");
    ok(&mut c, "select -replace testCubeShape;");
    run(&mut c, "string $border[] = selectUVBorderComponents({\"testCubeShape\"}, \"polymeshUV\", 0);");
    run(&mut c, "string $oriented[] = selectUVFaceOrientationComponents({\"testCubeShape\"}, 4, 1, 0);");
    run(&mut c, "selectUVOverlappingComponents(1, 0);");
    run(&mut c, "selectUnmappedFaces();");
    ok(&mut c, "string $surfaces[] = `ls -type nurbsSurface`;");
    run(&mut c, "string $curves[] = {}; selectVisibleIsoparms($surfaces, $curves, 0, 2, 1);");
    run(&mut c, "string $more[] = {}; selectVisibleSurfaceIsoparms($surfaces, $more, 0, 2);");
    assert_eq!(int(&mut c, "selectedChannels();"), 0);
    ok(&mut c, "string $systems[] = {}; int $indices[] = selectedHairSystemIndices($systems);");
    assert_eq!(int(&mut c, "size($indices);"), 0);
    ok(&mut c, "string $flows[] = selectedSurfaceFlows();");
    ok(&mut c, "string $flows2[] = selectedSurfaceFlowsAndSurfaces();");
    run(&mut c, "selectiveCvsDisplay(1);");
}

#[test]
fn set_tools_keep_state() {
    let mut c = core();
    for file in ["setActiveLister", "setActiveTabLabel", "setAllMainWindowComponentsVisible", "setAttrEnumResource",
        "setAttrNiceNameResource", "setCacheEnable", "setCommandLineVisible", "setComponentMask",
        "setComponentPickMask", "setCurveLengthLock", "setCurveNormalization", "setCustomAttrEnumResource",
        "setCustomAttrNiceNameResource", "setCutViewVisible", "setDefaultManip", "setDisplaySmoothness",
        "setExrLayerOverride", "setFalloffSphere", "setFeedbackLineVisible", "setFilterScript",
        "setHelpLineVisible", "setImageSizePercent", "setKeyProperties", "setKeyValues",
        "setLineModifierFillObject", "setMainMenubarVisible", "setNClothMapType", "setNClothRestShape",
        "setNClothStartFromMesh", "setNComponentMapType", "setNewBoneFlexorJoint",
        "setNodeDefaultsForOldPresets", "setNodeNiceNameResource", "setObjectPickMask",
        "setPlaybackRangeVisible", "setPluginResource", "setPolyColorKeyframe", "setPresetTmpIcon"] {
        ok(&mut c, &format!("source {file};"));
    }
    run(&mut c, "setActiveLister(\"lister\", \"noSuchPanel\");");
    run(&mut c, "setActiveTabLabel(\"aztekTabs\");");
    run(&mut c, "setAllMainWindowComponentsVisible(1);");
    run(&mut c, "setAttrEnumResource(\"testNode\", \"attr\", 0, \"Zero\");");
    run(&mut c, "setAttrNiceNameResource(\"testNode\", \"attr\", \"Attribute\");");
    run(&mut c, "setCustomAttrEnumResource(\"testNode\", \"custom\", 0, \"Zero\");");
    run(&mut c, "setCustomAttrNiceNameResource(\"testNode\", \"custom\", \"Custom\");");
    run(&mut c, "setNodeNiceNameResource(\"testNode\", \"Node\");");
    assert_eq!(int(&mut c, "setCacheEnable(1, 1, {\"testCubeShape\"});"), 0);
    run(&mut c, "setCommandLineVisible(1); setHelpLineVisible(1); setPlaybackRangeVisible(1); setCutViewVisible(1);");
    run(&mut c, "setFeedbackLineVisible(0);");
    assert_eq!(int(&mut c, "optionVar -query feedbackLineVisible;"), 0);
    run(&mut c, "setComponentMask(\"polymeshVertex\");");
    run(&mut c, "setComponentPickMask(\"Facet\", 1);");
    run(&mut c, "setObjectPickMask(\"Surface\", 1);");
    ok(&mut c, "select -replace testCurve;");
    run(&mut c, "setCurveLengthLock(1);");
    ok(&mut c, "string $curveShapes[] = `listRelatives -shapes testCurve`;");
    assert!(truthy(&mut c, "attributeExists \"lockLength\" $curveShapes[0];"));
    run(&mut c, "setCurveNormalization(0, \"graphEditor1\");");
    ok(&mut c, "select -clear;");
    run(&mut c, "setDefaultManip(1);");
    ok(&mut c, "select -replace testCube;");
    assert_eq!(int(&mut c, "setDisplaySmoothness(2);"), 1);
    assert_eq!(int(&mut c, "optionVar -query displaySmoothness;"), 2);
    run(&mut c, "setExrLayerOverride(\"beauty\");");
    assert_eq!(text(&mut c, "optionVar -query gExrLayerOverride;"), "beauty");
    run(&mut c, "setFalloffSphere(\"testCube\", \"testCube\", 0.2, 1.0);");
    run(&mut c, "setFilterScript(\"testCube\");");
    assert_eq!(int(&mut c, "setFilterScript(\"testCube\");"), 0);
    ok(&mut c, "createNode objectSet -name testSet;");
    assert_eq!(int(&mut c, "setFilterScript(\"testSet\");"), 1);
    run(&mut c, "setImageSizePercent(50);");
    assert_eq!(ok(&mut c, "optionVar -query imageSizePercent;").as_f64(), Some(50.0));
    run(&mut c, "setKeyProperties(); setKeyValues(\"setKey\");");
    run(&mut c, "setLineModifierFillObject();");
    run(&mut c, "setMainMenubarVisible(1);");
    run(&mut c, "setNClothMapType(\"stretch\", \"testCube\", 1);");
    assert!(truthy(&mut c, "optionVar -exists setNClothMapTypeRequest;"));
    run(&mut c, "setNClothRestShape(\"mesh\");");
    run(&mut c, "setNClothStartFromMesh();");
    run(&mut c, "setNComponentMapType(\"bend\", 1);");
    assert!(truthy(&mut c, "optionVar -exists setNComponentMapTypeRequest;"));
    fails(&mut c, "setNewBoneFlexorJoint();", "Select one joint");
    run(&mut c, "setNodeDefaultsForOldPresets(\"testCube\");");
    run(&mut c, "setPluginResource(\"plugin\", \"key\", \"Value\");");
    run(&mut c, "setPolyColorKeyframe();");
    run(&mut c, "setPresetTmpIcon(\"commandButton.png\");");
}

#[test]
fn batch_check() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/batch/mel_reset_select_set.mel");
    let args: Vec<String> = ["aztek", "--batch", "--script", path].iter().map(|s| s.to_string()).collect();
    assert_eq!(aztek_host::batch_run(&args), 0);
}
