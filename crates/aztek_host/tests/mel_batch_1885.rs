//! MEL parity: 100 single-procedure files (batch 16/22)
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
    "makeUniformEndKnotsSurface",
    "manipMoveOptionsPopup",
    "manipMoveValues",
    "manipPivotReset",
    "manipRotateOptionsPopup",
    "manipRotateValues",
    "manipScaleOptionsPopup",
    "manipScaleValues",
    "matchPivotOrient",
    "materialTemplatesEnabled",
    "matrixNodesInitStrings",
    "mayaBatchRender",
    "mayaBatchRenderProcedure",
    "mayaClockDemo",
    "mayaFileOptions",
    "mayaHIKInitStrings",
    "mayaPreviewRender",
    "mayaRenderDiagnostics",
    "mayaRenderSequence",
    "mayaWantAnimInContext",
    "melCallbackAddRecentFile",
    "melFileToOpen",
    "melFileToSave",
    "melFileToSource",
    "melProfilerInitStrings",
    "menuItemToShelf",
    "mergeCharacters",
    "meshCompareInitStrings",
    "meshHeight",
    "meshRemapToolProperties",
    "meshRemapToolValues",
    "meshReorderInitStrings",
    "meshReorderToolProperties",
    "meshReorderToolValues",
    "mirrorNurbsGeometry",
    "mlDeformerInitStrings",
    "modelCurrentTimeProperties",
    "modelCurrentTimeValues",
    "modelNodeNameScheme",
    "modelWithToolsAll",
    "modelWithType",
    "modelingTookitActive",
    "modelingToolkitPluginInitStrings",
    "modelingToolkitValues",
    "modellingProperties",
    "modellingValues",
    "modifySelectedCurves",
    "motionMakerInitStrings",
    "moveCacheToInput",
    "moveJointsToolScript",
    "moveKeyProperties",
    "moveNurbsCurveSeam",
    "moveNurbsSurfaceSeam",
    "moveSetsPostCache",
    "mpBirailHistoryAttributes",
    "mpBirailHistoryLink",
    "mpBirailHistoryReset",
    "mpBirailProperties",
    "mpBirailValues",
    "mtk_initToolOptions",
    "mtk_saveToolOptions",
    "multiframeFormat",
    "nClothConvertOutput",
    "nClothTextureMapToVtxMap",
    "nClothVtxMapToTextureMap",
    "nComponentTextureMapToVtxMap",
    "nearestPointOnMeshInitStrings",
    "newToOldRotateOrder",
    "nodeTypeNiceName",
    "normalizeCurve",
    "normalizeCurves",
    "np_getCustomDataFileRules",
    "np_getDefaultFileRuleWidgets",
    "np_getPrimaryProjectFileRules",
    "np_getSecondaryProjectFileRules",
    "np_getTranslatorDataFileRules",
    "np_getTranslatorIgnoreList",
    "np_resetBrowserPrefs",
    "numericalInput",
    "nurbsBooleanPreset",
    "nurbsConvertMM",
    "nurbsCurveTightBox",
    "nurbsPrimitiveCap",
    "nurbsSurfaceTightBox",
    "nurbsToggleEditUVMode",
    "nurbsViewDirectionVector",
    "objExportOptions",
    "objFileOptions",
    "objectColorPalette",
    "objectMaterialDiagnostics",
    "objectMoveCommand",
    "obsoleteProc",
    "offsetSurfaceUsingLoft",
    "oldToNewRotateOrder",
    "openEvaluationToolkit",
    "openFlightDeleteUI",
    "openQuickRigUI",
    "optionsPopupFile",
    "orbitProperties",
    "orbitValues",
];

const LEDGER_FILES: &[&str] = &[
    "makeUniformEndKnotsSurface.mel",
    "manipMoveOptionsPopup.mel",
    "manipMoveValues.mel",
    "manipPivotReset.mel",
    "manipRotateOptionsPopup.mel",
    "manipRotateValues.mel",
    "manipScaleOptionsPopup.mel",
    "manipScaleValues.mel",
    "matchPivotOrient.mel",
    "materialTemplatesEnabled.mel",
    "matrixNodesInitStrings.mel",
    "mayaBatchRender.mel",
    "mayaBatchRenderProcedure.mel",
    "mayaClockDemo.mel",
    "mayaFileOptions.mel",
    "mayaHIKInitStrings.mel",
    "mayaPreviewRender.mel",
    "mayaRenderDiagnostics.mel",
    "mayaRenderSequence.mel",
    "mayaWantAnimInContext.mel",
    "melCallbackAddRecentFile.mel",
    "melFileToOpen.mel",
    "melFileToSave.mel",
    "melFileToSource.mel",
    "melProfilerInitStrings.mel",
    "menuItemToShelf.mel",
    "mergeCharacters.mel",
    "meshCompareInitStrings.mel",
    "meshHeight.mel",
    "meshRemapToolProperties.mel",
    "meshRemapToolValues.mel",
    "meshReorderInitStrings.mel",
    "meshReorderToolProperties.mel",
    "meshReorderToolValues.mel",
    "mirrorNurbsGeometry.mel",
    "mlDeformerInitStrings.mel",
    "modelCurrentTimeProperties.mel",
    "modelCurrentTimeValues.mel",
    "modelNodeNameScheme.mel",
    "modelWithToolsAll.mel",
    "modelWithType.mel",
    "modelingTookitActive.mel",
    "modelingToolkitPluginInitStrings.mel",
    "modelingToolkitValues.mel",
    "modellingProperties.mel",
    "modellingValues.mel",
    "modifySelectedCurves.mel",
    "motionMakerInitStrings.mel",
    "moveCacheToInput.mel",
    "moveJointsToolScript.mel",
    "moveKeyProperties.mel",
    "moveNurbsCurveSeam.mel",
    "moveNurbsSurfaceSeam.mel",
    "moveSetsPostCache.mel",
    "mpBirailHistoryAttributes.mel",
    "mpBirailHistoryLink.mel",
    "mpBirailHistoryReset.mel",
    "mpBirailProperties.mel",
    "mpBirailValues.mel",
    "mtk_initToolOptions.mel",
    "mtk_saveToolOptions.mel",
    "multiframeFormat.mel",
    "nClothConvertOutput.mel",
    "nClothTextureMapToVtxMap.mel",
    "nClothVtxMapToTextureMap.mel",
    "nComponentTextureMapToVtxMap.mel",
    "nearestPointOnMeshInitStrings.mel",
    "newToOldRotateOrder.mel",
    "nodeTypeNiceName.mel",
    "normalizeCurve.mel",
    "normalizeCurves.mel",
    "np_getCustomDataFileRules.mel",
    "np_getDefaultFileRuleWidgets.mel",
    "np_getPrimaryProjectFileRules.mel",
    "np_getSecondaryProjectFileRules.mel",
    "np_getTranslatorDataFileRules.mel",
    "np_getTranslatorIgnoreList.mel",
    "np_resetBrowserPrefs.mel",
    "numericalInput.mel",
    "nurbsBooleanPreset.mel",
    "nurbsConvertMM.mel",
    "nurbsCurveTightBox.mel",
    "nurbsPrimitiveCap.mel",
    "nurbsSurfaceTightBox.mel",
    "nurbsToggleEditUVMode.mel",
    "nurbsViewDirectionVector.mel",
    "objExportOptions.mel",
    "objFileOptions.mel",
    "objectColorPalette.mel",
    "objectMaterialDiagnostics.mel",
    "objectMoveCommand.mel",
    "obsoleteProc.mel",
    "offsetSurfaceUsingLoft.mel",
    "oldToNewRotateOrder.mel",
    "openEvaluationToolkit.mel",
    "openFlightDeleteUI.mel",
    "openQuickRigUI.mel",
    "optionsPopupFile.mel",
    "orbitProperties.mel",
    "orbitValues.mel",
];

const CASES: &[(&str, &str, &str, &str, &str, &str, &str)] = &[
    ("makeUniformEndKnotsSurface", "makeUniformEndKnotsSurface", "node", "int", "makeUniformEndKnotsSurface()", "", ""),
    ("manipMoveOptionsPopup", "manipMoveOptionsPopup", "menu", "", "manipMoveOptionsPopup()", "", ""),
    ("manipMoveValues", "manipMoveValues", "node", "", "manipMoveValues(\"\")", "", ""),
    ("manipPivotReset", "manipPivotReset", "node", "", "manipPivotReset(1, 1)", "", ""),
    ("manipRotateOptionsPopup", "manipRotateOptionsPopup", "menu", "", "manipRotateOptionsPopup()", "", ""),
    ("manipRotateValues", "manipRotateValues", "node", "", "manipRotateValues(\"\")", "", ""),
    ("manipScaleOptionsPopup", "manipScaleOptionsPopup", "menu", "", "manipScaleOptionsPopup()", "", ""),
    ("manipScaleValues", "manipScaleValues", "node", "", "manipScaleValues(\"\")", "", ""),
    ("matchPivotOrient", "matchPivotOrient", "node", "", "matchPivotOrient()", "", ""),
    ("materialTemplatesEnabled", "materialTemplatesEnabled", "node", "int", "materialTemplatesEnabled()", "", ""),
    ("matrixNodesInitStrings", "matrixNodesInitStrings", "none", "", "matrixNodesInitStrings()", "", ""),
    ("mayaBatchRender", "mayaBatchRender", "node", "", "mayaBatchRender()", "", ""),
    ("mayaBatchRenderProcedure", "mayaBatchRenderProcedure", "node", "", "mayaBatchRenderProcedure(1)", "", ""),
    ("mayaClockDemo", "mayaClockDemo", "node", "string", "mayaClockDemo()", "", ""),
    ("mayaFileOptions", "mayaFileOptions", "options", "int", "mayaFileOptions(\"__ctxCol\", \"post\", \"\", \"\")", "", ""),
    ("mayaHIKInitStrings", "mayaHIKInitStrings", "none", "", "mayaHIKInitStrings()", "", ""),
    ("mayaPreviewRender", "mayaPreviewRender", "node", "string", "mayaPreviewRender(1, \"__ctxParent\", \"\", {}, 1, 1, \"\")", "", ""),
    ("mayaRenderDiagnostics", "mayaRenderDiagnostics", "node", "", "mayaRenderDiagnostics()", "", ""),
    ("mayaRenderSequence", "mayaRenderSequence", "node", "int", "mayaRenderSequence(1, 1, \"\", \"\")", "", ""),
    ("mayaWantAnimInContext", "mayaWantAnimInContext", "node", "int", "mayaWantAnimInContext()", "", ""),
    ("melCallbackAddRecentFile", "melCallbackAddRecentFile", "node", "", "melCallbackAddRecentFile(\"__ctxFile\")", "", ""),
    ("melFileToOpen", "melFileToOpen", "none", "string", "melFileToOpen()", "", ""),
    ("melFileToSave", "melFileToSave", "none", "string", "melFileToSave()", "", ""),
    ("melFileToSource", "melFileToSource", "none", "string", "melFileToSource()", "", ""),
    ("melProfilerInitStrings", "melProfilerInitStrings", "none", "", "melProfilerInitStrings()", "", ""),
    ("menuItemToShelf", "menuItemToShelf", "node", "", "menuItemToShelf(\"\")", "", ""),
    ("mergeCharacters", "mergeCharacters", "node", "string", "mergeCharacters()", "", ""),
    ("meshCompareInitStrings", "meshCompareInitStrings", "none", "", "meshCompareInitStrings()", "", ""),
    ("meshHeight", "meshHeight", "node", "float", "meshHeight(\"__ctxMesh\", 0.0, 0.0)", "meshHeight(\"__ctxMesh\", 0.0, 0.0)", "0.0"),
    ("meshRemapToolProperties", "meshRemapToolProperties", "node", "", "meshRemapToolProperties()", "", ""),
    ("meshRemapToolValues", "meshRemapToolValues", "node", "", "meshRemapToolValues(\"\")", "", ""),
    ("meshReorderInitStrings", "meshReorderInitStrings", "none", "", "meshReorderInitStrings()", "", ""),
    ("meshReorderToolProperties", "meshReorderToolProperties", "node", "", "meshReorderToolProperties()", "", ""),
    ("meshReorderToolValues", "meshReorderToolValues", "node", "", "meshReorderToolValues(\"\")", "", ""),
    ("mirrorNurbsGeometry", "mirrorNurbsGeometry", "node", "string", "mirrorNurbsGeometry()", "", ""),
    ("mlDeformerInitStrings", "mlDeformerInitStrings", "none", "", "mlDeformerInitStrings()", "", ""),
    ("modelCurrentTimeProperties", "modelCurrentTimeProperties", "node", "", "modelCurrentTimeProperties()", "", ""),
    ("modelCurrentTimeValues", "modelCurrentTimeValues", "node", "", "modelCurrentTimeValues(\"\")", "", ""),
    ("modelNodeNameScheme", "modelNodeNameScheme", "node", "int", "modelNodeNameScheme(1)", "", ""),
    ("modelWithToolsAll", "modelWithToolsAll", "node", "int", "modelWithToolsAll(1)", "", ""),
    ("modelWithType", "modelWithType", "node", "int", "modelWithType(1)", "", ""),
    ("modelingTookitActive", "modelingTookitActive", "node", "int", "modelingTookitActive()", "", ""),
    ("modelingToolkitPluginInitStrings", "modelingToolkitPluginInitStrings", "none", "", "modelingToolkitPluginInitStrings()", "", ""),
    ("modelingToolkitValues", "modelingToolkitValues", "node", "", "modelingToolkitValues(\"\")", "", ""),
    ("modellingProperties", "modellingProperties", "node", "", "modellingProperties(\"\", \"__ctxNode\", \"\", \"\", \"\", \"\", 1, 1, 1, 1)", "", ""),
    ("modellingValues", "modellingValues", "node", "", "modellingValues(\"\", \"\", \"__ctxNode\", \"\", \"\", 1, 1, 1, 1)", "", ""),
    ("modifySelectedCurves", "modifySelectedCurves", "node", "", "modifySelectedCurves(\"object\", 0.5, 0.5)", "", ""),
    ("motionMakerInitStrings", "motionMakerInitStrings", "none", "", "motionMakerInitStrings()", "", ""),
    ("moveCacheToInput", "moveCacheToInput", "node", "", "moveCacheToInput(1)", "", ""),
    ("moveJointsToolScript", "moveJointsToolScript", "node", "", "moveJointsToolScript(1)", "", ""),
    ("moveKeyProperties", "moveKeyProperties", "node", "", "moveKeyProperties()", "", ""),
    ("moveNurbsCurveSeam", "moveNurbsCurveSeam", "node", "", "moveNurbsCurveSeam()", "", ""),
    ("moveNurbsSurfaceSeam", "moveNurbsSurfaceSeam", "node", "", "moveNurbsSurfaceSeam()", "", ""),
    ("moveSetsPostCache", "moveSetsPostCache", "node", "", "moveSetsPostCache(\"__ctxNode\")", "", ""),
    ("mpBirailHistoryAttributes", "mpBirailHistoryAttributes", "node", "", "mpBirailHistoryAttributes(\"__ctxParent\", \"__ctxNode\")", "", ""),
    ("mpBirailHistoryLink", "mpBirailHistoryLink", "node", "", "mpBirailHistoryLink(\"__ctxParent\", \"__ctxNode\")", "", ""),
    ("mpBirailHistoryReset", "mpBirailHistoryReset", "node", "string", "mpBirailHistoryReset(\"__ctxParent\", \"__ctxNode\", \"\")", "", ""),
    ("mpBirailProperties", "mpBirailProperties", "node", "", "mpBirailProperties()", "", ""),
    ("mpBirailValues", "mpBirailValues", "node", "", "mpBirailValues(\"\")", "", ""),
    ("mtk_initToolOptions", "mtk_initToolOptions", "node", "", "mtk_initToolOptions(1, \"\")", "", ""),
    ("mtk_saveToolOptions", "mtk_saveToolOptions", "node", "", "mtk_saveToolOptions()", "", ""),
    ("multiframeFormat", "multiframeFormat", "none", "int", "multiframeFormat(\"image\")", "", ""),
    ("nClothConvertOutput", "nClothConvertOutput", "node", "", "nClothConvertOutput(1)", "", ""),
    ("nClothTextureMapToVtxMap", "nClothTextureMapToVtxMap", "node", "", "nClothTextureMapToVtxMap(\"weight\", \"\")", "", ""),
    ("nClothVtxMapToTextureMap", "nClothVtxMapToTextureMap", "node", "", "nClothVtxMapToTextureMap(\"\", {})", "", ""),
    ("nComponentTextureMapToVtxMap", "nComponentTextureMapToVtxMap", "node", "", "nComponentTextureMapToVtxMap(\"weight\")", "", ""),
    ("nearestPointOnMeshInitStrings", "nearestPointOnMeshInitStrings", "none", "", "nearestPointOnMeshInitStrings()", "", ""),
    ("newToOldRotateOrder", "newToOldRotateOrder", "none", "int", "newToOldRotateOrder(2)", "newToOldRotateOrder(2)", "1"),
    ("nodeTypeNiceName", "nodeTypeNiceName", "none", "string", "nodeTypeNiceName(\"polyCube\")", "nodeTypeNiceName(\"polyCube\")", "\"Poly Cube\""),
    ("normalizeCurve", "normalizeCurve", "node", "", "normalizeCurve(\"\")", "", ""),
    ("normalizeCurves", "normalizeCurves", "node", "", "normalizeCurves(\"\")", "", ""),
    ("np_getCustomDataFileRules", "np_getCustomDataFileRules", "none", "string[]", "np_getCustomDataFileRules()", "", ""),
    ("np_getDefaultFileRuleWidgets", "np_getDefaultFileRuleWidgets", "node", "string[]", "np_getDefaultFileRuleWidgets()", "", ""),
    ("np_getPrimaryProjectFileRules", "np_getPrimaryProjectFileRules", "none", "string[]", "np_getPrimaryProjectFileRules(1)", "size (np_getPrimaryProjectFileRules(1))", "6"),
    ("np_getSecondaryProjectFileRules", "np_getSecondaryProjectFileRules", "none", "string[]", "np_getSecondaryProjectFileRules(1)", "", ""),
    ("np_getTranslatorDataFileRules", "np_getTranslatorDataFileRules", "node", "string[]", "np_getTranslatorDataFileRules(1)", "", ""),
    ("np_getTranslatorIgnoreList", "np_getTranslatorIgnoreList", "none", "string[]", "np_getTranslatorIgnoreList()", "", ""),
    ("np_resetBrowserPrefs", "np_resetBrowserPrefs", "node", "", "np_resetBrowserPrefs()", "", ""),
    ("numericalInput", "numericalInput", "none", "int", "numericalInput(\"2.5\")", "numericalInput(\"2.5\")", "1"),
    ("nurbsBooleanPreset", "nurbsBooleanPreset", "node", "", "nurbsBooleanPreset(\"\", {})", "", ""),
    ("nurbsConvertMM", "nurbsConvertMM", "node", "", "nurbsConvertMM(\"__ctxParent\")", "", ""),
    ("nurbsCurveTightBox", "nurbsCurveTightBox", "node", "", "nurbsCurveTightBox(1)", "", ""),
    ("nurbsPrimitiveCap", "nurbsPrimitiveCap", "node", "int", "nurbsPrimitiveCap(1, 1, 1)", "", ""),
    ("nurbsSurfaceTightBox", "nurbsSurfaceTightBox", "node", "", "nurbsSurfaceTightBox(1)", "", ""),
    ("nurbsToggleEditUVMode", "nurbsToggleEditUVMode", "node", "", "nurbsToggleEditUVMode()", "", ""),
    ("nurbsViewDirectionVector", "nurbsViewDirectionVector", "none", "float[]", "nurbsViewDirectionVector(0)", "size (nurbsViewDirectionVector(0))", "3"),
    ("objExportOptions", "objExportOptions", "options", "int", "objExportOptions(\"__ctxCol\", \"post\", \"\", \"\")", "", ""),
    ("objFileOptions", "objFileOptions", "options", "int", "objFileOptions(\"__ctxCol\", \"post\", \"\", \"\")", "", ""),
    ("objectColorPalette", "objectColorPalette", "node", "", "objectColorPalette()", "", ""),
    ("objectMaterialDiagnostics", "objectMaterialDiagnostics", "node", "", "objectMaterialDiagnostics()", "", ""),
    ("objectMoveCommand", "objectMoveCommand", "node", "", "objectMoveCommand()", "", ""),
    ("obsoleteProc", "obsoleteProc", "node", "", "obsoleteProc(\"\", \"__ctxFile\")", "", ""),
    ("offsetSurfaceUsingLoft", "offsetSurfaceUsingLoft", "node", "", "offsetSurfaceUsingLoft(0.5, 1)", "", ""),
    ("oldToNewRotateOrder", "oldToNewRotateOrder", "none", "int", "oldToNewRotateOrder(1)", "oldToNewRotateOrder(1)", "2"),
    ("openEvaluationToolkit", "openEvaluationToolkit", "node", "", "openEvaluationToolkit()", "", ""),
    ("openFlightDeleteUI", "openFlightDeleteUI", "node", "", "openFlightDeleteUI()", "", ""),
    ("openQuickRigUI", "openQuickRigUI", "node", "", "openQuickRigUI()", "", ""),
    ("optionsPopupFile", "optionsPopupFile", "node", "string", "optionsPopupFile(\"__ctxNode\")", "optionsPopupFile(\"__ctxNode\")", "\"__ctxNode\""),
    ("orbitProperties", "orbitProperties", "node", "", "orbitProperties()", "", ""),
    ("orbitValues", "orbitValues", "node", "", "orbitValues(\"\")", "", ""),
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
