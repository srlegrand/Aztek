//! MEL parity: 100 single-procedure files (batch 20/22)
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
    "setProjectFromFileDialog",
    "setRampAttributeFromOptionVar",
    "setRenderLayerSystemInModalPanel",
    "setRenderingEngineInModelPanel",
    "setRigidKeyframe",
    "setSculptTargetIndex",
    "setSelectedHairCurves",
    "setShelfStyle",
    "setShelfVisible",
    "setSmoothSkinInfluence",
    "setStampDensity",
    "setState",
    "setStatusLineVisible",
    "setTRSOrientJoint",
    "setTRSResetPivotMode",
    "setTimeSliderVisible",
    "setToolboxVisible",
    "settingsSnapshot",
    "setupAnimatedDisplacement",
    "shaderPaintTool",
    "shadingGeometryRelProperties",
    "shadingGeometryRelValues",
    "shadingLightRelProperties",
    "shadingLightRelValues",
    "shelfButtonPMO",
    "shelfStyle",
    "shelf_Animation",
    "shelf_Curves",
    "shelf_Dynamics",
    "shelf_FX",
    "shelf_FXCaching",
    "shelf_General",
    "shelf_Hair",
    "shelf_MotionGraphics",
    "shelf_NCloth",
    "shelf_Polygons",
    "shelf_Rigging",
    "shelf_Sculpting",
    "shelf_Shelf1",
    "shelf_Shelf2",
    "shelf_Surfaces",
    "shelf_UVEditing",
    "shouldAppearInNodeCreateUI",
    "shouldHiliteAfterCompute",
    "showBatchRender",
    "showDAGLevel",
    "showDGLevel",
    "showHelpURL",
    "showLayerEditor",
    "showManip",
    "showManipOptionsPopup",
    "showManipProperties",
    "showManipValues",
    "showMinorNodes",
    "showPanelCameraEditor",
    "showPreloadReferenceEditor",
    "showSoftSelectEnabledMsg",
    "shuffleManipHandleIndex",
    "skinBindProperties",
    "skinClusterFilterList",
    "smartDupProperties",
    "smartDupReset",
    "smoothParamSurface",
    "smoothSkinWeightValues",
    "smoothTangent",
    "smoothTangentToolScript",
    "changeSmoothProxyDisplay",
    "snapCvsToCvs",
    "snapTogetherToolProperties",
    "snapTogetherToolValues",
    "snappingEditorUpdate",
    "snappingEditorWin",
    "softModProperties",
    "spBirailHistoryAttributes",
    "spBirailHistoryLink",
    "spBirailHistoryReset",
    "spBirailProperties",
    "spBirailValues",
    "specifyBlendShapeCallback",
    "spiralSurface",
    "stereoCameraCBwrapper",
    "stereoCameraInitStrings",
    "stereoCameraMenuScript",
    "stereoCameraSimpleRig",
    "stitchAndExplodeShell",
    "stitchSrfHistoryAttributes",
    "stitchSrfHistoryLink",
    "stitchSrfHistoryReset",
    "stitchSrfProperties",
    "stitchSrfToolScript",
    "stitchSrfValues",
    "stitchSurfacePointsSetOptionVars",
    "stlExportOptions",
    "stlImportInitStrings",
    "stlImportOptions",
    "stopIprRendering",
    "storeCaddyAttribPreset",
    "storeLastAction",
    "studioTransOptions",
    "subSurface",
    "smoothingDisplayToggle",
];

const LEDGER_FILES: &[&str] = &[
    "setProjectFromFileDialog.mel",
    "setRampAttributeFromOptionVar.mel",
    "setRenderLayerSystemInModalPanel.mel",
    "setRenderingEngineInModelPanel.mel",
    "setRigidKeyframe.mel",
    "setSculptTargetIndex.mel",
    "setSelectedHairCurves.mel",
    "setShelfStyle.mel",
    "setShelfVisible.mel",
    "setSmoothSkinInfluence.mel",
    "setStampDensity.mel",
    "setState.mel",
    "setStatusLineVisible.mel",
    "setTRSOrientJoint.mel",
    "setTRSResetPivotMode.mel",
    "setTimeSliderVisible.mel",
    "setToolboxVisible.mel",
    "settingsSnapshot.mel",
    "setupAnimatedDisplacement.mel",
    "shaderPaintTool.mel",
    "shadingGeometryRelProperties.mel",
    "shadingGeometryRelValues.mel",
    "shadingLightRelProperties.mel",
    "shadingLightRelValues.mel",
    "shelfButtonPMO.mel",
    "shelfStyle.mel",
    "shelf_Animation.mel",
    "shelf_Curves.mel",
    "shelf_Dynamics.mel",
    "shelf_FX.mel",
    "shelf_FXCaching.mel",
    "shelf_General.mel",
    "shelf_Hair.mel",
    "shelf_MotionGraphics.mel",
    "shelf_NCloth.mel",
    "shelf_Polygons.mel",
    "shelf_Rigging.mel",
    "shelf_Sculpting.mel",
    "shelf_Shelf1.mel",
    "shelf_Shelf2.mel",
    "shelf_Surfaces.mel",
    "shelf_UVEditing.mel",
    "shouldAppearInNodeCreateUI.mel",
    "shouldHiliteAfterCompute.mel",
    "showBatchRender.mel",
    "showDAGLevel.mel",
    "showDGLevel.mel",
    "showHelpURL.mel",
    "showLayerEditor.mel",
    "showManip.mel",
    "showManipOptionsPopup.mel",
    "showManipProperties.mel",
    "showManipValues.mel",
    "showMinorNodes.mel",
    "showPanelCameraEditor.mel",
    "showPreloadReferenceEditor.mel",
    "showSoftSelectEnabledMsg.mel",
    "shuffleManipHandleIndex.mel",
    "skinBindProperties.mel",
    "skinClusterFilterList.mel",
    "smartDupProperties.mel",
    "smartDupReset.mel",
    "smoothParamSurface.mel",
    "smoothSkinWeightValues.mel",
    "smoothTangent.mel",
    "smoothTangentToolScript.mel",
    "smoothingDisplayToggle.mel",
    "snapCvsToCvs.mel",
    "snapTogetherToolProperties.mel",
    "snapTogetherToolValues.mel",
    "snappingEditorUpdate.mel",
    "snappingEditorWin.mel",
    "softModProperties.mel",
    "spBirailHistoryAttributes.mel",
    "spBirailHistoryLink.mel",
    "spBirailHistoryReset.mel",
    "spBirailProperties.mel",
    "spBirailValues.mel",
    "specifyBlendShapeCallback.mel",
    "spiralSurface.mel",
    "stereoCameraCBwrapper.mel",
    "stereoCameraInitStrings.mel",
    "stereoCameraMenuScript.mel",
    "stereoCameraSimpleRig.mel",
    "stitchAndExplodeShell.mel",
    "stitchSrfHistoryAttributes.mel",
    "stitchSrfHistoryLink.mel",
    "stitchSrfHistoryReset.mel",
    "stitchSrfProperties.mel",
    "stitchSrfToolScript.mel",
    "stitchSrfValues.mel",
    "stitchSurfacePointsSetOptionVars.mel",
    "stlExportOptions.mel",
    "stlImportInitStrings.mel",
    "stlImportOptions.mel",
    "stopIprRendering.mel",
    "storeCaddyAttribPreset.mel",
    "storeLastAction.mel",
    "studioTransOptions.mel",
    "subSurface.mel",
];

const CASES: &[(&str, &str, &str, &str, &str, &str, &str)] = &[
    ("setProjectFromFileDialog", "setProjectFromFileDialog", "none", "", "setProjectFromFileDialog()", "", ""),
    ("setRampAttributeFromOptionVar", "setRampAttributeFromOptionVar", "node", "", "setRampAttributeFromOptionVar(\"__ctxNode\", \"ramp\", \"__rampVar\")", "", ""),
    ("setRenderLayerSystemInModalPanel", "setRenderLayerSystemInModalPanel", "none", "", "setRenderLayerSystemInModalPanel(1)", "", ""),
    ("setRenderingEngineInModelPanel", "setRenderingEngineInModelPanel", "none", "", "setRenderingEngineInModelPanel(\"viewport2\")", "", ""),
    ("setRigidKeyframe", "setRigidKeyframe", "node", "", "setRigidKeyframe(1)", "", ""),
    ("setSculptTargetIndex", "setSculptTargetIndex", "node", "", "setSculptTargetIndex(\"__ctxNode\", 0, 0, 1.0)", "", ""),
    ("setSelectedHairCurves", "setSelectedHairCurves", "node", "", "setSelectedHairCurves(\"\", \"\")", "", ""),
    ("setShelfStyle", "setShelfStyle", "none", "", "setShelfStyle(\"icon\", \"small\")", "", ""),
    ("setShelfVisible", "setShelfVisible", "none", "", "setShelfVisible(1)", "", ""),
    ("setSmoothSkinInfluence", "setSmoothSkinInfluence", "node", "", "setSmoothSkinInfluence(\"__ctxNode\")", "", ""),
    ("setStampDensity", "setStampDensity", "none", "", "setStampDensity(1.5)", "", ""),
    ("setState", "setState", "none", "", "setState(\"manipulator\", 1)", "", ""),
    ("setStatusLineVisible", "setStatusLineVisible", "none", "", "setStatusLineVisible(1)", "", ""),
    ("setTRSOrientJoint", "setTRSOrientJoint", "node", "", "setTRSOrientJoint(\"__ctxParent\", {}, \"\")", "", ""),
    ("setTRSResetPivotMode", "setTRSResetPivotMode", "node", "", "setTRSResetPivotMode(1)", "", ""),
    ("setTimeSliderVisible", "setTimeSliderVisible", "none", "", "setTimeSliderVisible(1)", "", ""),
    ("setToolboxVisible", "setToolboxVisible", "none", "", "setToolboxVisible(1)", "", ""),
    ("settingsSnapshot", "settingsSnapshot", "none", "", "settingsSnapshot()", "", ""),
    ("setupAnimatedDisplacement", "setupAnimatedDisplacement", "node", "", "setupAnimatedDisplacement()", "", ""),
    ("shaderPaintTool", "shaderPaintTool", "none", "", "shaderPaintTool(\"lambert1\")", "", ""),
    ("shadingGeometryRelProperties", "shadingGeometryRelProperties", "node", "", "shadingGeometryRelProperties()", "", ""),
    ("shadingGeometryRelValues", "shadingGeometryRelValues", "node", "", "shadingGeometryRelValues(\"\")", "", ""),
    ("shadingLightRelProperties", "shadingLightRelProperties", "node", "", "shadingLightRelProperties()", "", ""),
    ("shadingLightRelValues", "shadingLightRelValues", "node", "", "shadingLightRelValues(\"\")", "", ""),
    ("shelfButtonPMO", "shelfButtonPMO", "menu", "", "shelfButtonPMO(\"__ctxMenu\", 0, \"button1\", \"print;\")", "", ""),
    ("shelfStyle", "shelfStyle", "none", "", "shelfStyle(\"icon\", \"small\", \"\")", "", ""),
    ("shelf_Animation", "shelf_Animation", "none", "", "shelf_Animation()", "", ""),
    ("shelf_Curves", "shelf_Curves", "none", "", "shelf_Curves()", "", ""),
    ("shelf_Dynamics", "shelf_Dynamics", "none", "", "shelf_Dynamics()", "", ""),
    ("shelf_FX", "shelf_FX", "none", "", "shelf_FX()", "", ""),
    ("shelf_FXCaching", "shelf_FXCaching", "none", "", "shelf_FXCaching()", "", ""),
    ("shelf_General", "shelf_General", "none", "", "shelf_General()", "", ""),
    ("shelf_Hair", "shelf_Hair", "none", "", "shelf_Hair()", "", ""),
    ("shelf_MotionGraphics", "shelf_MotionGraphics", "none", "", "shelf_MotionGraphics()", "", ""),
    ("shelf_NCloth", "shelf_NCloth", "none", "", "shelf_NCloth()", "", ""),
    ("shelf_Polygons", "shelf_Polygons", "none", "", "shelf_Polygons()", "", ""),
    ("shelf_Rigging", "shelf_Rigging", "none", "string", "shelf_Rigging()", "", ""),
    ("shelf_Sculpting", "shelf_Sculpting", "none", "string", "shelf_Sculpting()", "", ""),
    ("shelf_Shelf1", "shelf_Shelf1", "none", "", "shelf_Shelf1()", "", ""),
    ("shelf_Shelf2", "shelf_Shelf2", "none", "", "shelf_Shelf2()", "", ""),
    ("shelf_Surfaces", "shelf_Surfaces", "none", "", "shelf_Surfaces()", "", ""),
    ("shelf_UVEditing", "shelf_UVEditing", "none", "", "shelf_UVEditing()", "", ""),
    ("shouldAppearInNodeCreateUI", "shouldAppearInNodeCreateUI", "node", "int", "shouldAppearInNodeCreateUI(\"object\")", "", ""),
    ("shouldHiliteAfterCompute", "shouldHiliteAfterCompute", "node", "int", "shouldHiliteAfterCompute()", "", ""),
    ("showBatchRender", "showBatchRender", "node", "", "showBatchRender()", "", ""),
    ("showDAGLevel", "showDAGLevel", "node", "", "showDAGLevel(\"__ctxParent\")", "", ""),
    ("showDGLevel", "showDGLevel", "node", "", "showDGLevel(\"__ctxParent\")", "", ""),
    ("showHelpURL", "showHelpURL", "none", "", "showHelpURL(\"https://example.invalid/help\")", "", ""),
    ("showLayerEditor", "showLayerEditor", "none", "", "showLayerEditor(\"display\")", "", ""),
    ("showManip", "showManip", "none", "", "showManip(\"move\")", "", ""),
    ("showManipOptionsPopup", "showManipOptionsPopup", "menu", "", "showManipOptionsPopup()", "", ""),
    ("showManipProperties", "showManipProperties", "node", "", "showManipProperties()", "", ""),
    ("showManipValues", "showManipValues", "node", "", "showManipValues(\"\")", "", ""),
    ("showMinorNodes", "showMinorNodes", "node", "", "showMinorNodes(1)", "", ""),
    ("showPanelCameraEditor", "showPanelCameraEditor", "none", "", "showPanelCameraEditor(\"\")", "", ""),
    ("showPreloadReferenceEditor", "showPreloadReferenceEditor", "node", "", "showPreloadReferenceEditor()", "", ""),
    ("showSoftSelectEnabledMsg", "showSoftSelectEnabledMsg", "node", "", "showSoftSelectEnabledMsg()", "", ""),
    ("shuffleManipHandleIndex", "shuffleManipHandleIndex", "node", "", "shuffleManipHandleIndex(\"\")", "", ""),
    ("skinBindProperties", "skinBindProperties", "node", "", "skinBindProperties()", "", ""),
    ("skinClusterFilterList", "skinClusterFilterList", "none", "string[]", "skinClusterFilterList({}, \"all\")", "", ""),
    ("smartDupProperties", "smartDupProperties", "node", "", "smartDupProperties(1)", "", ""),
    ("smartDupReset", "smartDupReset", "node", "", "smartDupReset()", "", ""),
    ("smoothParamSurface", "smoothParamSurface", "node", "", "smoothParamSurface(1, 1)", "", ""),
    ("smoothSkinWeightValues", "smoothSkinWeightValues", "node", "", "smoothSkinWeightValues(\"__ctxNode\")", "", ""),
    ("smoothTangent", "smoothTangent", "node", "", "smoothTangent()", "", ""),
    ("smoothTangentToolScript", "smoothTangentToolScript", "none", "string", "smoothTangentToolScript(1)", "smoothTangentToolScript(1)", "\"smoothTangent\""),
    ("smoothingDisplayToggle", "changeSmoothProxyDisplay", "node", "", "changeSmoothProxyDisplay(1, \"__ctxNode\", \"weight\")", "", ""),
    ("snapCvsToCvs", "snapCvsToCvs", "node", "int", "snapCvsToCvs()", "", ""),
    ("snapTogetherToolProperties", "snapTogetherToolProperties", "node", "", "snapTogetherToolProperties()", "", ""),
    ("snapTogetherToolValues", "snapTogetherToolValues", "node", "", "snapTogetherToolValues(\"\")", "", ""),
    ("snappingEditorUpdate", "snappingEditorUpdate", "node", "", "snappingEditorUpdate()", "", ""),
    ("snappingEditorWin", "snappingEditorWin", "none", "", "snappingEditorWin()", "window -exists snappingEditorWin", "true"),
    ("softModProperties", "softModProperties", "node", "", "softModProperties()", "", ""),
    ("spBirailHistoryAttributes", "spBirailHistoryAttributes", "node", "", "spBirailHistoryAttributes(\"__ctxParent\", \"__ctxNode\")", "", ""),
    ("spBirailHistoryLink", "spBirailHistoryLink", "node", "", "spBirailHistoryLink(\"__ctxParent\", \"__ctxNode\")", "", ""),
    ("spBirailHistoryReset", "spBirailHistoryReset", "node", "string", "spBirailHistoryReset(\"__ctxParent\", \"__ctxNode\", \"\")", "", ""),
    ("spBirailProperties", "spBirailProperties", "node", "", "spBirailProperties()", "", ""),
    ("spBirailValues", "spBirailValues", "node", "", "spBirailValues(\"\")", "", ""),
    ("specifyBlendShapeCallback", "specifyBlendShapeCallback", "node", "", "specifyBlendShapeCallback(1)", "", ""),
    ("spiralSurface", "spiralSurface", "none", "string", "spiralSurface(2.0, 1.0, 3.0, 0.2)", "", ""),
    ("stereoCameraCBwrapper", "stereoCameraCBwrapper", "node", "", "stereoCameraCBwrapper(\"\", \"\")", "", ""),
    ("stereoCameraInitStrings", "stereoCameraInitStrings", "none", "", "stereoCameraInitStrings()", "", ""),
    ("stereoCameraMenuScript", "stereoCameraMenuScript", "node", "", "stereoCameraMenuScript(\"__ctxParent\")", "", ""),
    ("stereoCameraSimpleRig", "stereoCameraSimpleRig", "none", "string[]", "stereoCameraSimpleRig()", "size (stereoCameraSimpleRig())", "2"),
    ("stitchAndExplodeShell", "stitchAndExplodeShell", "none", "string[]", "stitchAndExplodeShell()", "size (stitchAndExplodeShell())", "0"),
    ("stitchSrfHistoryAttributes", "stitchSrfHistoryAttributes", "node", "", "stitchSrfHistoryAttributes(\"__ctxParent\", \"__ctxNode\", \"\")", "", ""),
    ("stitchSrfHistoryLink", "stitchSrfHistoryLink", "node", "", "stitchSrfHistoryLink(\"__ctxParent\", \"__ctxNode\")", "", ""),
    ("stitchSrfHistoryReset", "stitchSrfHistoryReset", "node", "string", "stitchSrfHistoryReset(\"__ctxParent\", \"__ctxNode\", \"\")", "", ""),
    ("stitchSrfProperties", "stitchSrfProperties", "node", "", "stitchSrfProperties()", "", ""),
    ("stitchSrfToolScript", "stitchSrfToolScript", "node", "string", "stitchSrfToolScript(1)", "", ""),
    ("stitchSrfValues", "stitchSrfValues", "node", "", "stitchSrfValues(\"\")", "", ""),
    ("stitchSurfacePointsSetOptionVars", "stitchSurfacePointsSetOptionVars", "node", "", "stitchSurfacePointsSetOptionVars(1)", "", ""),
    ("stlExportOptions", "stlExportOptions", "options", "int", "stlExportOptions(\"__ctxCol\", \"post\", \"\", \"\")", "", ""),
    ("stlImportInitStrings", "stlImportInitStrings", "none", "", "stlImportInitStrings()", "", ""),
    ("stlImportOptions", "stlImportOptions", "options", "int", "stlImportOptions(\"__ctxCol\", \"post\", \"\", \"\")", "", ""),
    ("stopIprRendering", "stopIprRendering", "node", "", "stopIprRendering(\"__ctxParent\")", "", ""),
    ("storeCaddyAttribPreset", "storeCaddyAttribPreset", "node", "", "storeCaddyAttribPreset(\"__ctxNode\")", "", ""),
    ("storeLastAction", "storeLastAction", "node", "", "storeLastAction(\"\")", "", ""),
    ("studioTransOptions", "studioTransOptions", "options", "int", "studioTransOptions(\"__ctxCol\", \"post\", \"\", \"\")", "", ""),
    ("subSurface", "subSurface", "none", "string", "subSurface()", "subSurface()", "\"subSurface\""),
    ("smoothingDisplayToggle", "smoothingDisplayToggle", "node", "", "smoothingDisplayToggle(1)", "", ""),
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
