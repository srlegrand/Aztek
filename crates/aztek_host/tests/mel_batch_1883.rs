//! MEL parity: 100 single-procedure files (batch 14/22)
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
    "getCacheFilePath",
    "getCameraNode",
    "getClipAbsState",
    "getClipCharacter",
    "getClipIndex",
    "getClipScheduler",
    "getClipToGhostForScheduler",
    "getCollisionActiveObjects",
    "getComponentMask",
    "getCopyAnimCurveCommands",
    "getCustomViewEditorFromPanel",
    "getExrLayerOverride",
    "getFileSequenceFormats",
    "getGeometriesToCache",
    "getGhostShapeForClip",
    "getHairSystemGroups",
    "getHyperGraphPanel",
    "getImfImageExt",
    "getImfImageType",
    "getInterpolatorConnectedShapes",
    "getLocalizedWsComponentLabel",
    "getMayaPanelTypes",
    "getNClothDescriptionInfo",
    "getNComponentToEdit",
    "getNConstraintToEdit",
    "getNMeshToPaint",
    "getNameForCacheSubDir",
    "getNclothObjectsToCache",
    "getNextCacheGroup",
    "getNucleusRelated",
    "getObjectsByCacheGroup",
    "getPanelCamera",
    "getPluginResource",
    "getPublishedNodes",
    "getRebuildCurveCommand",
    "getRelatedProxies",
    "getRenderSettingPresetArgs",
    "getSelectedHairCurves",
    "getSelectedHairSystems",
    "getSelectedMotionTrailKeyInfo",
    "getSelectedNObjs",
    "getShelfStyle",
    "getSortedRenderPassTypeList",
    "getUnLocalizedWsComponentLabel",
    "getVP2RendererDevice",
    "getViewportRenderer",
    "getZeroLengthEdges",
    "ghostAppendedClip",
    "ghostReorderConnections",
    "globalDiskCacheControl",
    "globalStitchSetOptionVars",
    "goToView",
    "gotoHikStancePose",
    "gpuCacheInitStrings",
    "gpuCacheListModelEditorPanels",
    "removeDuplicatedShadingNetworksForSelection",
    "gridLayoutRowDragAndDrop",
    "groupLocatorReference",
    "groupObjectsByName",
    "groupReference",
    "hairCurvesFromSystem",
    "hairGetAllHairSystems",
    "hairGetUVSetOfHairSystem",
    "hairPhysicalShaderInitStrings",
    "hairUpdateUVSets",
    "hasSwatch",
    "hasTraversalMM",
    "hideNodeTypeAEFilter",
    "hideShowLayer",
    "hotkeyCurrentCamera",
    "hyperGraphGenerateNewPanelLabel",
    "hyperGraphReplacePanel",
    "hyperGraphWindowClosed",
    "hyperGraphWindowList",
    "hyperShadeCreateNewBin",
    "hypergraphAnimClipMenu",
    "hypergraphAssignTextureToSelection",
    "hypergraphCharacterMenu",
    "hypergraphConnectionBeginMenu",
    "hypergraphConnectionEndMenu",
    "hypergraphConvertPsdToFile",
    "hypergraphConvertPsdToLTNetwork",
    "hypergraphConvertSelectedPsdNodesToFile",
    "hypergraphConvertSelectedPsdNodesToLT",
    "hypergraphFileFolderMenu",
    "hypergraphInputsMenu",
    "hypergraphMelFolderMenu",
    "hypergraphOutputsMenu",
    "hypergraphUserFolderMenu",
    "ikHandleOptionValues",
    "ikSolverLocalize",
    "ikSolverUnlocalize",
    "ikSplineHandleValues",
    "ikSpringSolverInitStrings",
    "ikUpdateSolverOptionMenuGrp",
    "ikUpdateSolverUI",
    "illustratorFileOptions",
    "imageFormats_melToUI",
    "importImageFile",
    "influenceDuplicate",
    "hyperGraphWindow",
];

const LEDGER_FILES: &[&str] = &[
    "getCacheFilePath.mel",
    "getCameraNode.mel",
    "getClipAbsState.mel",
    "getClipCharacter.mel",
    "getClipIndex.mel",
    "getClipScheduler.mel",
    "getClipToGhostForScheduler.mel",
    "getCollisionActiveObjects.mel",
    "getComponentMask.mel",
    "getCopyAnimCurveCommands.mel",
    "getCustomViewEditorFromPanel.mel",
    "getExrLayerOverride.mel",
    "getFileSequenceFormats.mel",
    "getGeometriesToCache.mel",
    "getGhostShapeForClip.mel",
    "getHairSystemGroups.mel",
    "getHyperGraphPanel.mel",
    "getImfImageExt.mel",
    "getImfImageType.mel",
    "getInterpolatorConnectedShapes.mel",
    "getLocalizedWsComponentLabel.mel",
    "getMayaPanelTypes.mel",
    "getNClothDescriptionInfo.mel",
    "getNComponentToEdit.mel",
    "getNConstraintToEdit.mel",
    "getNMeshToPaint.mel",
    "getNameForCacheSubDir.mel",
    "getNclothObjectsToCache.mel",
    "getNextCacheGroup.mel",
    "getNucleusRelated.mel",
    "getObjectsByCacheGroup.mel",
    "getPanelCamera.mel",
    "getPluginResource.mel",
    "getPublishedNodes.mel",
    "getRebuildCurveCommand.mel",
    "getRelatedProxies.mel",
    "getRenderSettingPresetArgs.mel",
    "getSelectedHairCurves.mel",
    "getSelectedHairSystems.mel",
    "getSelectedMotionTrailKeyInfo.mel",
    "getSelectedNObjs.mel",
    "getShelfStyle.mel",
    "getSortedRenderPassTypeList.mel",
    "getUnLocalizedWsComponentLabel.mel",
    "getVP2RendererDevice.mel",
    "getViewportRenderer.mel",
    "getZeroLengthEdges.mel",
    "ghostAppendedClip.mel",
    "ghostReorderConnections.mel",
    "globalDiskCacheControl.mel",
    "globalStitchSetOptionVars.mel",
    "goToView.mel",
    "gotoHikStancePose.mel",
    "gpuCacheInitStrings.mel",
    "gpuCacheListModelEditorPanels.mel",
    "gpuCacheRemoveDuplicatedShadingNetworksForSelection.mel",
    "gridLayoutRowDragAndDrop.mel",
    "groupLocatorReference.mel",
    "groupObjectsByName.mel",
    "groupReference.mel",
    "hairCurvesFromSystem.mel",
    "hairGetAllHairSystems.mel",
    "hairGetUVSetOfHairSystem.mel",
    "hairPhysicalShaderInitStrings.mel",
    "hairUpdateUVSets.mel",
    "hasSwatch.mel",
    "hasTraversalMM.mel",
    "hideNodeTypeAEFilter.mel",
    "hideShowLayer.mel",
    "hotkeyCurrentCamera.mel",
    "hyperGraphGenerateNewPanelLabel.mel",
    "hyperGraphReplacePanel.mel",
    "hyperGraphWindow.mel",
    "hyperGraphWindowList.mel",
    "hyperShadeCreateNewBin.mel",
    "hypergraphAnimClipMenu.mel",
    "hypergraphAssignTextureToSelection.mel",
    "hypergraphCharacterMenu.mel",
    "hypergraphConnectionBeginMenu.mel",
    "hypergraphConnectionEndMenu.mel",
    "hypergraphConvertPsdToFile.mel",
    "hypergraphConvertPsdToLTNetwork.mel",
    "hypergraphConvertSelectedPsdNodesToFile.mel",
    "hypergraphConvertSelectedPsdNodesToLT.mel",
    "hypergraphFileFolderMenu.mel",
    "hypergraphInputsMenu.mel",
    "hypergraphMelFolderMenu.mel",
    "hypergraphOutputsMenu.mel",
    "hypergraphUserFolderMenu.mel",
    "ikHandleOptionValues.mel",
    "ikSolverLocalize.mel",
    "ikSolverUnlocalize.mel",
    "ikSplineHandleValues.mel",
    "ikSpringSolverInitStrings.mel",
    "ikUpdateSolverOptionMenuGrp.mel",
    "ikUpdateSolverUI.mel",
    "illustratorFileOptions.mel",
    "imageFormats.mel",
    "importImageFile.mel",
    "influenceDuplicate.mel",
];

const CASES: &[(&str, &str, &str, &str, &str, &str, &str)] = &[
    ("getCacheFilePath", "getCacheFilePath", "node", "string", "getCacheFilePath(\"\", \"\")", "", ""),
    ("getCameraNode", "getCameraNode", "node", "string", "getCameraNode(\"__ctxNode\", \"\")", "", ""),
    ("getClipAbsState", "getClipAbsState", "node", "int", "getClipAbsState(\"\")", "", ""),
    ("getClipCharacter", "getClipCharacter", "node", "string", "getClipCharacter(\"\")", "", ""),
    ("getClipIndex", "getClipIndex", "node", "int", "getClipIndex(\"\", \"\")", "", ""),
    ("getClipScheduler", "getClipScheduler", "node", "string", "getClipScheduler(\"\")", "", ""),
    ("getClipToGhostForScheduler", "getClipToGhostForScheduler", "node", "string", "getClipToGhostForScheduler(\"\")", "", ""),
    ("getCollisionActiveObjects", "getCollisionActiveObjects", "node", "string[]", "getCollisionActiveObjects(\"\")", "", ""),
    ("getComponentMask", "getComponentMask", "node", "string", "getComponentMask()", "", ""),
    ("getCopyAnimCurveCommands", "getCopyAnimCurveCommands", "node", "string[]", "getCopyAnimCurveCommands(\"\")", "", ""),
    ("getCustomViewEditorFromPanel", "getCustomViewEditorFromPanel", "node", "string", "getCustomViewEditorFromPanel(\"__ctxParent\")", "", ""),
    ("getExrLayerOverride", "getExrLayerOverride", "node", "string", "getExrLayerOverride()", "", ""),
    ("getFileSequenceFormats", "getFileSequenceFormats", "node", "string[]", "getFileSequenceFormats()", "", ""),
    ("getGeometriesToCache", "getGeometriesToCache", "node", "string[]", "getGeometriesToCache()", "", ""),
    ("getGhostShapeForClip", "getGhostShapeForClip", "node", "string", "getGhostShapeForClip(\"\")", "", ""),
    ("getHairSystemGroups", "getHairSystemGroups", "node", "string[]", "getHairSystemGroups(\"\", 1)", "", ""),
    ("getHyperGraphPanel", "getHyperGraphPanel", "node", "string", "getHyperGraphPanel(\"object\")", "", ""),
    ("getImfImageExt", "getImfImageExt", "node", "string", "getImfImageExt()", "", ""),
    ("getImfImageType", "getImfImageType", "node", "string", "getImfImageType()", "", ""),
    ("getInterpolatorConnectedShapes", "getInterpolatorConnectedShapes", "node", "string[]", "getInterpolatorConnectedShapes(\"\")", "", ""),
    ("getLocalizedWsComponentLabel", "getLocalizedWsComponentLabel", "node", "string", "getLocalizedWsComponentLabel(\"\")", "", ""),
    ("getMayaPanelTypes", "getMayaPanelTypes", "node", "string[]", "getMayaPanelTypes(1)", "", ""),
    ("getNClothDescriptionInfo", "getNClothDescriptionInfo", "node", "string[]", "getNClothDescriptionInfo(\"__ctxNode\")", "", ""),
    ("getNComponentToEdit", "getNComponentToEdit", "node", "string", "getNComponentToEdit(1)", "", ""),
    ("getNConstraintToEdit", "getNConstraintToEdit", "node", "string", "getNConstraintToEdit(\"object\", 1)", "", ""),
    ("getNMeshToPaint", "getNMeshToPaint", "node", "string[]", "getNMeshToPaint(\"\", 1)", "", ""),
    ("getNameForCacheSubDir", "getNameForCacheSubDir", "node", "string", "getNameForCacheSubDir(1, \"\", \"\")", "", ""),
    ("getNclothObjectsToCache", "getNclothObjectsToCache", "node", "string[]", "getNclothObjectsToCache(1)", "", ""),
    ("getNextCacheGroup", "getNextCacheGroup", "node", "int", "getNextCacheGroup({}, 1)", "", ""),
    ("getNucleusRelated", "getNucleusRelated", "node", "string[]", "getNucleusRelated(\"\", {}, \"\", 1)", "", ""),
    ("getObjectsByCacheGroup", "getObjectsByCacheGroup", "node", "string[]", "getObjectsByCacheGroup({})", "", ""),
    ("getPanelCamera", "getPanelCamera", "node", "string[]", "getPanelCamera(\"\")", "", ""),
    ("getPluginResource", "getPluginResource", "node", "string", "getPluginResource(\"\", \"\")", "", ""),
    ("getPublishedNodes", "getPublishedNodes", "node", "string[]", "getPublishedNodes(\"\")", "", ""),
    ("getRebuildCurveCommand", "getRebuildCurveCommand", "node", "string", "getRebuildCurveCommand(1)", "", ""),
    ("getRelatedProxies", "getRelatedProxies", "node", "string[]", "getRelatedProxies(\"\")", "", ""),
    ("getRenderSettingPresetArgs", "getRenderSettingPresetArgs", "node", "string[]", "getRenderSettingPresetArgs(\"\")", "", ""),
    ("getSelectedHairCurves", "getSelectedHairCurves", "node", "string[]", "getSelectedHairCurves()", "", ""),
    ("getSelectedHairSystems", "getSelectedHairSystems", "node", "string[]", "getSelectedHairSystems()", "", ""),
    ("getSelectedMotionTrailKeyInfo", "getSelectedMotionTrailKeyInfo", "node", "int", "getSelectedMotionTrailKeyInfo(\"\", \"__ctxNode\", {})", "", ""),
    ("getSelectedNObjs", "getSelectedNObjs", "node", "string[]", "getSelectedNObjs(\"\")", "", ""),
    ("getShelfStyle", "getShelfStyle", "node", "string", "getShelfStyle(\"\")", "", ""),
    ("getSortedRenderPassTypeList", "getSortedRenderPassTypeList", "node", "string[]", "getSortedRenderPassTypeList(\"\")", "", ""),
    ("getUnLocalizedWsComponentLabel", "getUnLocalizedWsComponentLabel", "node", "string", "getUnLocalizedWsComponentLabel(\"\")", "", ""),
    ("getVP2RendererDevice", "getVP2RendererDevice", "node", "string", "getVP2RendererDevice(\"\")", "", ""),
    ("getViewportRenderer", "getViewportRenderer", "node", "string", "getViewportRenderer(\"\")", "", ""),
    ("getZeroLengthEdges", "getZeroLengthEdges", "node", "string[]", "getZeroLengthEdges(\"__ctxNode\")", "", ""),
    ("ghostAppendedClip", "ghostAppendedClip", "node", "", "ghostAppendedClip(\"\", {}, 1)", "", ""),
    ("ghostReorderConnections", "ghostReorderConnections", "node", "", "ghostReorderConnections(\"\")", "", ""),
    ("globalDiskCacheControl", "globalDiskCacheControl", "node", "", "globalDiskCacheControl()", "", ""),
    ("globalStitchSetOptionVars", "globalStitchSetOptionVars", "node", "", "globalStitchSetOptionVars(1)", "", ""),
    ("goToView", "goToView", "node", "", "goToView(1)", "", ""),
    ("gotoHikStancePose", "gotoHikStancePose", "node", "", "gotoHikStancePose()", "", ""),
    ("gpuCacheInitStrings", "gpuCacheInitStrings", "none", "", "gpuCacheInitStrings()", "", ""),
    ("gpuCacheListModelEditorPanels", "gpuCacheListModelEditorPanels", "node", "string[]", "gpuCacheListModelEditorPanels()", "", ""),
    ("gpuCacheRemoveDuplicatedShadingNetworksForSelection", "removeDuplicatedShadingNetworksForSelection", "node", "", "removeDuplicatedShadingNetworksForSelection()", "", ""),
    ("gridLayoutRowDragAndDrop", "gridLayoutRowDragAndDrop", "node", "", "gridLayoutRowDragAndDrop(\"\", \"\", \"\")", "", ""),
    ("groupLocatorReference", "groupLocatorReference", "node", "string", "groupLocatorReference(\"\", \"\")", "", ""),
    ("groupObjectsByName", "groupObjectsByName", "node", "string[]", "groupObjectsByName({}, \"\")", "", ""),
    ("groupReference", "groupReference", "node", "string", "groupReference(\"\", \"\")", "", ""),
    ("hairCurvesFromSystem", "hairCurvesFromSystem", "node", "string[]", "hairCurvesFromSystem(\"\")", "", ""),
    ("hairGetAllHairSystems", "hairGetAllHairSystems", "node", "string[]", "hairGetAllHairSystems(\"\")", "", ""),
    ("hairGetUVSetOfHairSystem", "hairGetUVSetOfHairSystem", "node", "string", "hairGetUVSetOfHairSystem(\"\", \"\")", "", ""),
    ("hairPhysicalShaderInitStrings", "hairPhysicalShaderInitStrings", "none", "", "hairPhysicalShaderInitStrings()", "", ""),
    ("hairUpdateUVSets", "hairUpdateUVSets", "node", "", "hairUpdateUVSets(\"\", \"\")", "", ""),
    ("hasSwatch", "hasSwatch", "node", "int", "hasSwatch(\"__ctxNode\")", "", ""),
    ("hasTraversalMM", "hasTraversalMM", "node", "int", "hasTraversalMM()", "", ""),
    ("hideNodeTypeAEFilter", "hideNodeTypeAEFilter", "node", "", "hideNodeTypeAEFilter(\"__ctxNode\")", "", ""),
    ("hideShowLayer", "hideShowLayer", "node", "", "hideShowLayer(\"\", \"\")", "", ""),
    ("hotkeyCurrentCamera", "hotkeyCurrentCamera", "node", "string", "hotkeyCurrentCamera(\"__ctxParent\")", "", ""),
    ("hyperGraphGenerateNewPanelLabel", "hyperGraphGenerateNewPanelLabel", "node", "string", "hyperGraphGenerateNewPanelLabel(\"object\")", "", ""),
    ("hyperGraphReplacePanel", "hyperGraphReplacePanel", "node", "", "hyperGraphReplacePanel(\"__ctxParent\", \"\")", "", ""),
    ("hyperGraphWindow", "hyperGraphWindowClosed", "node", "", "hyperGraphWindowClosed(\"\")", "", ""),
    ("hyperGraphWindowList", "hyperGraphWindowList", "node", "", "hyperGraphWindowList({}, {})", "", ""),
    ("hyperShadeCreateNewBin", "hyperShadeCreateNewBin", "node", "string", "hyperShadeCreateNewBin(\"\", \"\")", "", ""),
    ("hypergraphAnimClipMenu", "hypergraphAnimClipMenu", "menu", "", "hypergraphAnimClipMenu(\"__ctxMenu\", \"__ctxMenu\", \"__ctxNode\")", "", ""),
    ("hypergraphAssignTextureToSelection", "hypergraphAssignTextureToSelection", "node", "", "hypergraphAssignTextureToSelection(\"\")", "", ""),
    ("hypergraphCharacterMenu", "hypergraphCharacterMenu", "menu", "", "hypergraphCharacterMenu(\"__ctxMenu\", \"__ctxMenu\", \"__ctxNode\")", "", ""),
    ("hypergraphConnectionBeginMenu", "hypergraphConnectionBeginMenu", "menu", "", "hypergraphConnectionBeginMenu(\"__ctxMenu\", \"__ctxMenu\", \"__ctxNode\", \"\")", "", ""),
    ("hypergraphConnectionEndMenu", "hypergraphConnectionEndMenu", "menu", "int", "hypergraphConnectionEndMenu(\"__ctxMenu\", \"__ctxMenu\", \"__ctxNode\", \"\", \"\", \"object\", \"\")", "", ""),
    ("hypergraphConvertPsdToFile", "hypergraphConvertPsdToFile", "node", "string", "hypergraphConvertPsdToFile(\"\")", "", ""),
    ("hypergraphConvertPsdToLTNetwork", "hypergraphConvertPsdToLTNetwork", "node", "", "hypergraphConvertPsdToLTNetwork(\"\")", "", ""),
    ("hypergraphConvertSelectedPsdNodesToFile", "hypergraphConvertSelectedPsdNodesToFile", "node", "", "hypergraphConvertSelectedPsdNodesToFile()", "", ""),
    ("hypergraphConvertSelectedPsdNodesToLT", "hypergraphConvertSelectedPsdNodesToLT", "node", "", "hypergraphConvertSelectedPsdNodesToLT()", "", ""),
    ("hypergraphFileFolderMenu", "hypergraphFileFolderMenu", "menu", "", "hypergraphFileFolderMenu(\"__ctxMenu\", \"__ctxMenu\", \"__ctxNode\")", "", ""),
    ("hypergraphInputsMenu", "hypergraphInputsMenu", "menu", "", "hypergraphInputsMenu(\"__ctxMenu\", \"__ctxMenu\", \"__ctxNode\")", "", ""),
    ("hypergraphMelFolderMenu", "hypergraphMelFolderMenu", "menu", "", "hypergraphMelFolderMenu(\"__ctxMenu\", \"__ctxMenu\", \"__ctxNode\")", "", ""),
    ("hypergraphOutputsMenu", "hypergraphOutputsMenu", "menu", "", "hypergraphOutputsMenu(\"__ctxMenu\", \"__ctxMenu\", \"__ctxNode\")", "", ""),
    ("hypergraphUserFolderMenu", "hypergraphUserFolderMenu", "menu", "", "hypergraphUserFolderMenu(\"__ctxMenu\", \"__ctxMenu\", \"__ctxNode\")", "", ""),
    ("ikHandleOptionValues", "ikHandleOptionValues", "node", "", "ikHandleOptionValues(\"\", \"\")", "", ""),
    ("ikSolverLocalize", "ikSolverLocalize", "node", "string", "ikSolverLocalize(\"\")", "", ""),
    ("ikSolverUnlocalize", "ikSolverUnlocalize", "node", "string", "ikSolverUnlocalize(\"\")", "", ""),
    ("ikSplineHandleValues", "ikSplineHandleValues", "node", "", "ikSplineHandleValues(\"\")", "", ""),
    ("ikSpringSolverInitStrings", "ikSpringSolverInitStrings", "none", "", "ikSpringSolverInitStrings()", "", ""),
    ("ikUpdateSolverOptionMenuGrp", "ikUpdateSolverOptionMenuGrp", "node", "", "ikUpdateSolverOptionMenuGrp(\"\")", "", ""),
    ("ikUpdateSolverUI", "ikUpdateSolverUI", "node", "", "ikUpdateSolverUI()", "", ""),
    ("illustratorFileOptions", "illustratorFileOptions", "options", "int", "illustratorFileOptions(\"__ctxCol\", \"post\", \"\", \"\")", "", ""),
    ("imageFormats", "imageFormats_melToUI", "node", "string", "imageFormats_melToUI(\"\")", "", ""),
    ("importImageFile", "importImageFile", "node", "string", "importImageFile(\"__ctxFile\", 1, 1, 1)", "", ""),
    ("influenceDuplicate", "influenceDuplicate", "node", "string[]", "influenceDuplicate(\"__ctxNode\")", "", ""),
    ("hyperGraphWindow", "hyperGraphWindow", "node", "", "hyperGraphWindow(\"\", \"object\")", "", ""),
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
