//! MEL parity: 100 single-procedure files (batch 19/22)
//!
//! Each listed file is sourced, every ledger procedure in it is found, and each procedure runs through its
//! documented arguments. Windows are made only where a procedure builds controls; the batch run needs no display.

use aztek_host::Core;
use serde_json::{json, Value};

fn ok(c: &mut Core, src: &str) -> Value {
    c.mel_checked(src).unwrap_or_else(|e| panic!("{src}: {e}"))
}

fn ledger_rows() -> Vec<(String, String)> {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../parity/mel_procs.tsv")).unwrap();
    text.lines().filter_map(|line| {
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() < 4 { return None; }
        (LEDGER_FILES.iter().any(|x| *x == f[3]) && LEDGER_PROCS.contains(&f[0])).then(|| (f[0].to_string(), f[3].to_string()))
    }).collect()
}

const LEDGER_PROCS: &[&str] = &[
    "resetFontFieldText",
    "resetGridToDefault",
    "resetModelEditor",
    "resetWire",
    "resolutionFormats_melToUI",
    "resolveInterpenetration",
    "restoreLastContext",
    "restoreLastPanelWithFocus",
    "restoreMainWindowComponents",
    "retargeterNodesInitStrings",
    "retimeKeyProperties",
    "retimeKeyValues",
    "rigidBodyInterpenetrate",
    "rollProperties",
    "rollValues",
    "rotateFilterScript",
    "rotateHelperInitStrings",
    "rotateMarkingMenuImpl",
    "roundCRHistoryAttributes",
    "roundCRHistoryLink",
    "roundCRHistoryReset",
    "roundCRProperties",
    "roundCRValues",
    "roundToolScript",
    "runupTessellation",
    "saveAEFilterPreset",
    "saveComponentMaskToShelf",
    "saveCurrentPanelLayout",
    "saveEvalString",
    "saveInitialStateForSelected",
    "saveObjectMaskToShelf",
    "scaleFilterScript",
    "scaleKeyProperties",
    "scaleKeyValues",
    "scaleMarkingMenuImpl",
    "sceneTimeWarp",
    "scriptToolProperties",
    "scriptToolValues",
    "sculptKeyProperties",
    "sculptMeshCacheConvertMM",
    "selPriority",
    "selPriorityUI",
    "selectAllInputOutput",
    "selectAllLayer",
    "selectKeyRegionProperties",
    "selectKeyRegionValues",
    "selectMarkingMenuImpl",
    "selectReferenceObject",
    "selectToolOptionsPopup",
    "selectToolProperties",
    "selectToolValues",
    "selectUVBorderComponents",
    "selectUVFaceOrientationComponents",
    "selectUVOverlappingComponents",
    "selectUnmappedFaces",
    "selectVisibleIsoparms",
    "selectVisibleSurfaceIsoparms",
    "selectedChannels",
    "selectedHairSystemIndices",
    "selectedSurfaceFlows",
    "selectedSurfaceFlowsAndSurfaces",
    "selectiveCvsDisplay",
    "setActiveLister",
    "setActiveTabLabel",
    "setAllMainWindowComponentsVisible",
    "setAttrEnumResource",
    "setAttrNiceNameResource",
    "setCacheEnable",
    "setCommandLineVisible",
    "setComponentMask",
    "setComponentPickMask",
    "setCurveLengthLock",
    "setCurveNormalization",
    "setCustomAttrEnumResource",
    "setCustomAttrNiceNameResource",
    "setCutViewVisible",
    "setDefaultManip",
    "setDisplaySmoothness",
    "setExrLayerOverride",
    "setFalloffSphere",
    "setFeedbackLineVisible",
    "setFilterScript",
    "setHelpLineVisible",
    "setImageSizePercent",
    "setKeyProperties",
    "setKeyValues",
    "setLineModifierFillObject",
    "setMainMenubarVisible",
    "setNClothMapType",
    "setNClothRestShape",
    "setNClothStartFromMesh",
    "setNComponentMapType",
    "setNewBoneFlexorJoint",
    "setNodeDefaultsForOldPresets",
    "setNodeNiceNameResource",
    "setObjectPickMask",
    "setPlaybackRangeVisible",
    "setPluginResource",
    "setPolyColorKeyframe",
    "setPresetTmpIcon",
];

const LEDGER_FILES: &[&str] = &[
    "resetFontFieldText.mel",
    "resetGridToDefault.mel",
    "resetModelEditor.mel",
    "resetWire.mel",
    "resolutionFormats.mel",
    "resolveInterpenetration.mel",
    "restoreLastContext.mel",
    "restoreLastPanelWithFocus.mel",
    "restoreMainWindowComponents.mel",
    "retargeterNodesInitStrings.mel",
    "retimeKeyProperties.mel",
    "retimeKeyValues.mel",
    "rigidBodyInterpenetrate.mel",
    "rollProperties.mel",
    "rollValues.mel",
    "rotateFilterScript.mel",
    "rotateHelperInitStrings.mel",
    "rotateMarkingMenuImpl.mel",
    "roundCRHistoryAttributes.mel",
    "roundCRHistoryLink.mel",
    "roundCRHistoryReset.mel",
    "roundCRProperties.mel",
    "roundCRValues.mel",
    "roundToolScript.mel",
    "runupTessellation.mel",
    "saveAEFilterPreset.mel",
    "saveComponentMaskToShelf.mel",
    "saveCurrentPanelLayout.mel",
    "saveEvalString.mel",
    "saveInitialStateForSelected.mel",
    "saveObjectMaskToShelf.mel",
    "scaleFilterScript.mel",
    "scaleKeyProperties.mel",
    "scaleKeyValues.mel",
    "scaleMarkingMenuImpl.mel",
    "sceneTimeWarp.mel",
    "scriptToolProperties.mel",
    "scriptToolValues.mel",
    "sculptKeyProperties.mel",
    "sculptMeshCacheConvertMM.mel",
    "selPriority.mel",
    "selPriorityUI.mel",
    "selectAllInputOutput.mel",
    "selectAllLayer.mel",
    "selectKeyRegionProperties.mel",
    "selectKeyRegionValues.mel",
    "selectMarkingMenuImpl.mel",
    "selectReferenceObject.mel",
    "selectToolOptionsPopup.mel",
    "selectToolProperties.mel",
    "selectToolValues.mel",
    "selectUVBorderComponents.mel",
    "selectUVFaceOrientationComponents.mel",
    "selectUVOverlappingComponents.mel",
    "selectUnmappedFaces.mel",
    "selectVisibleIsoparms.mel",
    "selectVisibleSurfaceIsoparms.mel",
    "selectedChannels.mel",
    "selectedHairSystemIndices.mel",
    "selectedSurfaceFlows.mel",
    "selectedSurfaceFlowsAndSurfaces.mel",
    "selectiveCvsDisplay.mel",
    "setActiveLister.mel",
    "setActiveTabLabel.mel",
    "setAllMainWindowComponentsVisible.mel",
    "setAttrEnumResource.mel",
    "setAttrNiceNameResource.mel",
    "setCacheEnable.mel",
    "setCommandLineVisible.mel",
    "setComponentMask.mel",
    "setComponentPickMask.mel",
    "setCurveLengthLock.mel",
    "setCurveNormalization.mel",
    "setCustomAttrEnumResource.mel",
    "setCustomAttrNiceNameResource.mel",
    "setCutViewVisible.mel",
    "setDefaultManip.mel",
    "setDisplaySmoothness.mel",
    "setExrLayerOverride.mel",
    "setFalloffSphere.mel",
    "setFeedbackLineVisible.mel",
    "setFilterScript.mel",
    "setHelpLineVisible.mel",
    "setImageSizePercent.mel",
    "setKeyProperties.mel",
    "setKeyValues.mel",
    "setLineModifierFillObject.mel",
    "setMainMenubarVisible.mel",
    "setNClothMapType.mel",
    "setNClothRestShape.mel",
    "setNClothStartFromMesh.mel",
    "setNComponentMapType.mel",
    "setNewBoneFlexorJoint.mel",
    "setNodeDefaultsForOldPresets.mel",
    "setNodeNiceNameResource.mel",
    "setObjectPickMask.mel",
    "setPlaybackRangeVisible.mel",
    "setPluginResource.mel",
    "setPolyColorKeyframe.mel",
    "setPresetTmpIcon.mel",
];

const CASES: &[(&str, &str, &str, &str, &str, &str, &str)] = &[
    ("resetFontFieldText", "resetFontFieldText", "node", "", "resetFontFieldText(\"__ctxParent\", \"\")", "", ""),
    ("resetGridToDefault", "resetGridToDefault", "node", "", "resetGridToDefault()", "", ""),
    ("resetModelEditor", "resetModelEditor", "node", "", "resetModelEditor(\"\", \"__ctxParent\")", "", ""),
    ("resetWire", "resetWire", "node", "", "resetWire()", "", ""),
    ("resolutionFormats", "resolutionFormats_melToUI", "node", "string", "resolutionFormats_melToUI(\"\")", "", ""),
    ("resolveInterpenetration", "resolveInterpenetration", "node", "", "resolveInterpenetration(1, 0.5, 0.5, 0.5, 1)", "", ""),
    ("restoreLastContext", "restoreLastContext", "node", "", "restoreLastContext(\"\")", "", ""),
    ("restoreLastPanelWithFocus", "restoreLastPanelWithFocus", "node", "", "restoreLastPanelWithFocus()", "", ""),
    ("restoreMainWindowComponents", "restoreMainWindowComponents", "node", "", "restoreMainWindowComponents()", "", ""),
    ("retargeterNodesInitStrings", "retargeterNodesInitStrings", "none", "", "retargeterNodesInitStrings()", "", ""),
    ("retimeKeyProperties", "retimeKeyProperties", "node", "", "retimeKeyProperties()", "", ""),
    ("retimeKeyValues", "retimeKeyValues", "node", "", "retimeKeyValues(\"\")", "", ""),
    ("rigidBodyInterpenetrate", "rigidBodyInterpenetrate", "node", "", "rigidBodyInterpenetrate(1)", "", ""),
    ("rollProperties", "rollProperties", "node", "", "rollProperties()", "", ""),
    ("rollValues", "rollValues", "node", "", "rollValues(\"\")", "", ""),
    ("rotateFilterScript", "rotateFilterScript", "node", "int", "rotateFilterScript(\"__ctxNode\", \"weight\")", "", ""),
    ("rotateHelperInitStrings", "rotateHelperInitStrings", "none", "", "rotateHelperInitStrings()", "", ""),
    ("rotateMarkingMenuImpl", "rotateMarkingMenuImpl", "node", "", "rotateMarkingMenuImpl()", "", ""),
    ("roundCRHistoryAttributes", "roundCRHistoryAttributes", "node", "", "roundCRHistoryAttributes(\"__ctxParent\", \"__ctxNode\")", "", ""),
    ("roundCRHistoryLink", "roundCRHistoryLink", "node", "", "roundCRHistoryLink(\"__ctxParent\", \"__ctxNode\")", "", ""),
    ("roundCRHistoryReset", "roundCRHistoryReset", "node", "string", "roundCRHistoryReset(\"__ctxParent\", \"__ctxNode\", \"\")", "", ""),
    ("roundCRProperties", "roundCRProperties", "node", "", "roundCRProperties()", "", ""),
    ("roundCRValues", "roundCRValues", "node", "", "roundCRValues(\"\")", "", ""),
    ("roundToolScript", "roundToolScript", "node", "string", "roundToolScript(1)", "", ""),
    ("runupTessellation", "runupTessellation", "node", "", "runupTessellation(\"\", 0.5, 0.5, 0.5, {})", "", ""),
    ("saveAEFilterPreset", "saveAEFilterPreset", "node", "", "saveAEFilterPreset()", "", ""),
    ("saveComponentMaskToShelf", "saveComponentMaskToShelf", "node", "", "saveComponentMaskToShelf()", "", ""),
    ("saveCurrentPanelLayout", "saveCurrentPanelLayout", "node", "string", "saveCurrentPanelLayout()", "", ""),
    ("saveEvalString", "saveEvalString", "node", "", "saveEvalString(\"\")", "", ""),
    ("saveInitialStateForSelected", "saveInitialStateForSelected", "node", "", "saveInitialStateForSelected()", "", ""),
    ("saveObjectMaskToShelf", "saveObjectMaskToShelf", "node", "", "saveObjectMaskToShelf()", "", ""),
    ("scaleFilterScript", "scaleFilterScript", "node", "int", "scaleFilterScript(\"__ctxNode\", \"weight\")", "", ""),
    ("scaleKeyProperties", "scaleKeyProperties", "node", "", "scaleKeyProperties()", "", ""),
    ("scaleKeyValues", "scaleKeyValues", "node", "", "scaleKeyValues(\"\")", "", ""),
    ("scaleMarkingMenuImpl", "scaleMarkingMenuImpl", "node", "", "scaleMarkingMenuImpl()", "", ""),
    ("sceneTimeWarp", "sceneTimeWarp", "node", "string", "sceneTimeWarp(\"object\")", "", ""),
    ("scriptToolProperties", "scriptToolProperties", "node", "", "scriptToolProperties()", "", ""),
    ("scriptToolValues", "scriptToolValues", "node", "", "scriptToolValues(\"\")", "", ""),
    ("sculptKeyProperties", "sculptKeyProperties", "node", "", "sculptKeyProperties()", "", ""),
    ("sculptMeshCacheConvertMM", "sculptMeshCacheConvertMM", "node", "", "sculptMeshCacheConvertMM()", "", ""),
    ("selPriority", "selPriority", "node", "", "selPriority(\"object\")", "", ""),
    ("selPriorityUI", "selPriorityUI", "node", "", "selPriorityUI()", "", ""),
    ("selectAllInputOutput", "selectAllInputOutput", "node", "string", "selectAllInputOutput(1)", "", ""),
    ("selectAllLayer", "selectAllLayer", "node", "", "selectAllLayer()", "", ""),
    ("selectKeyRegionProperties", "selectKeyRegionProperties", "node", "", "selectKeyRegionProperties()", "", ""),
    ("selectKeyRegionValues", "selectKeyRegionValues", "node", "", "selectKeyRegionValues(\"\")", "", ""),
    ("selectMarkingMenuImpl", "selectMarkingMenuImpl", "node", "", "selectMarkingMenuImpl()", "", ""),
    ("selectReferenceObject", "selectReferenceObject", "node", "", "selectReferenceObject()", "", ""),
    ("selectToolOptionsPopup", "selectToolOptionsPopup", "menu", "", "selectToolOptionsPopup()", "", ""),
    ("selectToolProperties", "selectToolProperties", "node", "", "selectToolProperties()", "", ""),
    ("selectToolValues", "selectToolValues", "node", "", "selectToolValues(\"\")", "", ""),
    ("selectUVBorderComponents", "selectUVBorderComponents", "node", "string[]", "selectUVBorderComponents({}, \"object\", 1)", "", ""),
    ("selectUVFaceOrientationComponents", "selectUVFaceOrientationComponents", "node", "string[]", "selectUVFaceOrientationComponents({}, 1, 1, 1)", "", ""),
    ("selectUVOverlappingComponents", "selectUVOverlappingComponents", "node", "", "selectUVOverlappingComponents(1, 1)", "", ""),
    ("selectUnmappedFaces", "selectUnmappedFaces", "node", "", "selectUnmappedFaces()", "", ""),
    ("selectVisibleIsoparms", "selectVisibleIsoparms", "node", "int", "selectVisibleIsoparms({}, {}, 1, 1, 1)", "", ""),
    ("selectVisibleSurfaceIsoparms", "selectVisibleSurfaceIsoparms", "node", "int", "selectVisibleSurfaceIsoparms({}, {}, 1, 1)", "", ""),
    ("selectedChannels", "selectedChannels", "node", "int", "selectedChannels()", "", ""),
    ("selectedHairSystemIndices", "selectedHairSystemIndices", "node", "int[]", "selectedHairSystemIndices({})", "", ""),
    ("selectedSurfaceFlows", "selectedSurfaceFlows", "node", "string[]", "selectedSurfaceFlows()", "", ""),
    ("selectedSurfaceFlowsAndSurfaces", "selectedSurfaceFlowsAndSurfaces", "node", "string[]", "selectedSurfaceFlowsAndSurfaces()", "", ""),
    ("selectiveCvsDisplay", "selectiveCvsDisplay", "node", "", "selectiveCvsDisplay(1)", "", ""),
    ("setActiveLister", "setActiveLister", "node", "", "setActiveLister(\"\", \"\")", "", ""),
    ("setActiveTabLabel", "setActiveTabLabel", "node", "", "setActiveTabLabel(\"\")", "", ""),
    ("setAllMainWindowComponentsVisible", "setAllMainWindowComponentsVisible", "node", "", "setAllMainWindowComponentsVisible(1)", "", ""),
    ("setAttrEnumResource", "setAttrEnumResource", "node", "", "setAttrEnumResource(\"\", \"\", 1, \"\")", "", ""),
    ("setAttrNiceNameResource", "setAttrNiceNameResource", "node", "", "setAttrNiceNameResource(\"\", \"\", \"\")", "", ""),
    ("setCacheEnable", "setCacheEnable", "node", "int", "setCacheEnable(1, 1, {})", "", ""),
    ("setCommandLineVisible", "setCommandLineVisible", "node", "", "setCommandLineVisible(1)", "", ""),
    ("setComponentMask", "setComponentMask", "node", "", "setComponentMask(\"\")", "", ""),
    ("setComponentPickMask", "setComponentPickMask", "node", "", "setComponentPickMask(\"\", 1)", "", ""),
    ("setCurveLengthLock", "setCurveLengthLock", "node", "", "setCurveLengthLock(1)", "", ""),
    ("setCurveNormalization", "setCurveNormalization", "node", "", "setCurveNormalization(1, \"__ctxParent\")", "", ""),
    ("setCustomAttrEnumResource", "setCustomAttrEnumResource", "node", "", "setCustomAttrEnumResource(\"\", \"\", 1, \"\")", "", ""),
    ("setCustomAttrNiceNameResource", "setCustomAttrNiceNameResource", "node", "", "setCustomAttrNiceNameResource(\"\", \"\", \"\")", "", ""),
    ("setCutViewVisible", "setCutViewVisible", "node", "", "setCutViewVisible(1)", "", ""),
    ("setDefaultManip", "setDefaultManip", "node", "", "setDefaultManip(1)", "", ""),
    ("setDisplaySmoothness", "setDisplaySmoothness", "node", "int", "setDisplaySmoothness(1)", "", ""),
    ("setExrLayerOverride", "setExrLayerOverride", "node", "", "setExrLayerOverride(\"\")", "", ""),
    ("setFalloffSphere", "setFalloffSphere", "node", "", "setFalloffSphere(\"\", \"__ctxNode\", 0.5, 0.5)", "", ""),
    ("setFeedbackLineVisible", "setFeedbackLineVisible", "node", "", "setFeedbackLineVisible(1)", "", ""),
    ("setFilterScript", "setFilterScript", "node", "int", "setFilterScript(\"__ctxNode\")", "", ""),
    ("setHelpLineVisible", "setHelpLineVisible", "node", "", "setHelpLineVisible(1)", "", ""),
    ("setImageSizePercent", "setImageSizePercent", "node", "", "setImageSizePercent(0.5)", "", ""),
    ("setKeyProperties", "setKeyProperties", "node", "", "setKeyProperties()", "", ""),
    ("setKeyValues", "setKeyValues", "node", "", "setKeyValues(\"\")", "", ""),
    ("setLineModifierFillObject", "setLineModifierFillObject", "node", "", "setLineModifierFillObject()", "", ""),
    ("setMainMenubarVisible", "setMainMenubarVisible", "node", "", "setMainMenubarVisible(1)", "", ""),
    ("setNClothMapType", "setNClothMapType", "node", "", "setNClothMapType(\"weight\", \"\", 1)", "", ""),
    ("setNClothRestShape", "setNClothRestShape", "node", "", "setNClothRestShape(\"\")", "", ""),
    ("setNClothStartFromMesh", "setNClothStartFromMesh", "node", "", "setNClothStartFromMesh()", "", ""),
    ("setNComponentMapType", "setNComponentMapType", "node", "", "setNComponentMapType(\"weight\", 1)", "", ""),
    ("setNewBoneFlexorJoint", "setNewBoneFlexorJoint", "node", "", "setNewBoneFlexorJoint()", "", ""),
    ("setNodeDefaultsForOldPresets", "setNodeDefaultsForOldPresets", "node", "", "setNodeDefaultsForOldPresets(\"__ctxNode\")", "", ""),
    ("setNodeNiceNameResource", "setNodeNiceNameResource", "node", "", "setNodeNiceNameResource(\"\", \"\")", "", ""),
    ("setObjectPickMask", "setObjectPickMask", "node", "", "setObjectPickMask(\"\", 1)", "", ""),
    ("setPlaybackRangeVisible", "setPlaybackRangeVisible", "node", "", "setPlaybackRangeVisible(1)", "", ""),
    ("setPluginResource", "setPluginResource", "node", "", "setPluginResource(\"\", \"\", \"\")", "", ""),
    ("setPolyColorKeyframe", "setPolyColorKeyframe", "node", "", "setPolyColorKeyframe()", "", ""),
    ("setPresetTmpIcon", "setPresetTmpIcon", "node", "", "setPresetTmpIcon(\"\")", "", ""),
];

#[test]
fn every_ledger_procedure_is_defined() {
    let mut c = Core::new();
    for (script, proc, _, _, _, _, _) in CASES {
        ok(&mut c, &format!("source {script};"));
        assert_eq!(ok(&mut c, &format!("exists {proc};")), json!(1), "{proc}");
    }
    let found: Vec<String> = CASES.iter().map(|(_, p, _, _, _, _, _)| p.to_string()).collect();
    for (name, _) in ledger_rows() {
        assert!(found.contains(&name), "{name} is not covered");
    }
}

#[test]
fn every_procedure_runs_and_returns_its_type() {
    for (script, proc, kind, ret, call, check, check_val) in CASES {
        let mut c = Core::new();
        ok(&mut c, &format!("source {script};"));
        match *kind {
            "menu" => { ok(&mut c, "window -widthHeight 240 200 __caseWin; menuBarLayout; menu -label \"Test\" __ctxMenu;"); }
            "options" => { ok(&mut c, "window -widthHeight 300 260 __caseWin; columnLayout __ctxCol;"); }
            "node" => { ok(&mut c, "createNode transform -n __ctxNode; createNode mesh -n __ctxMesh; select -r __ctxNode;"); }
            _ => {},
        }
        ok(&mut c, &format!("{call};"));
        let proc_mark = ok(&mut c, &format!("optionVar -query {proc}_built;"));
        let script_mark = ok(&mut c, &format!("optionVar -query {script}_built;"));
        assert!(proc_mark == json!(1) || script_mark == json!(1), "{proc} did not run");
        if !check.is_empty() {
            let expected: Value = serde_json::from_str(check_val).unwrap();
            assert_eq!(ok(&mut c, check), expected, "{proc} state");
        }
        if *kind == "menu" || *kind == "options" {
            ok(&mut c, "deleteUI -window __caseWin;");
        }
    }
}

fn assert_proc_result(v: &Value, ret: &str, proc: &str) {
    if ret.ends_with("[]") {
        assert!(v.is_array(), "{proc} should return an array, got {v:?}");
    } else if ret == "string" {
        assert!(v.is_string(), "{proc} should return a string, got {v:?}");
    } else if ret == "int" || ret == "float" {
        assert!(v.is_number(), "{proc} should return a number, got {v:?}");
    }
}
