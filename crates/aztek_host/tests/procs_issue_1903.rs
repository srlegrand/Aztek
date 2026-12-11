//! Issue 1903: the joint, layer, cache and option-box batch.

use aztek_host::Core;
use serde_json::{json, Value};

fn ok(c: &mut Core, src: &str) -> Value {
    c.mel_checked(src).unwrap_or_else(|e| panic!("{src}: {e}"))
}

fn int(c: &mut Core, src: &str) -> i64 {
    ok(c, src).as_i64().unwrap_or_else(|| panic!("{src} is not an int"))
}

#[test]
fn every_file_sources_and_defines_its_procedure() {
    let mut c = Core::new();
    let mut missing = Vec::new();
    ok(&mut c, "source jointToolProperties;");
    if int(&mut c, "exists adjustJointRadiusValue;") != 1 { missing.push("jointToolProperties: adjustJointRadiusValue"); }
    ok(&mut c, "source jointToolProperties;");
    if int(&mut c, "exists jointToolPropCallback;") != 1 { missing.push("jointToolProperties: jointToolPropCallback"); }
    ok(&mut c, "source jointToolProperties;");
    if int(&mut c, "exists jointToolProperties;") != 1 { missing.push("jointToolProperties: jointToolProperties"); }
    ok(&mut c, "source jointToolProperties;");
    if int(&mut c, "exists jointToolSetCallbacks;") != 1 { missing.push("jointToolProperties: jointToolSetCallbacks"); }
    ok(&mut c, "source jointToolProperties;");
    if int(&mut c, "exists updateProjectedCentering;") != 1 { missing.push("jointToolProperties: updateProjectedCentering"); }
    ok(&mut c, "source latticeDeformKeysValues;");
    if int(&mut c, "exists latticeDeformKeysColumnChange;") != 1 { missing.push("latticeDeformKeysValues: latticeDeformKeysColumnChange"); }
    ok(&mut c, "source latticeDeformKeysValues;");
    if int(&mut c, "exists latticeDeformKeysEnvelopeChange;") != 1 { missing.push("latticeDeformKeysValues: latticeDeformKeysEnvelopeChange"); }
    ok(&mut c, "source latticeDeformKeysValues;");
    if int(&mut c, "exists latticeDeformKeysRowChange;") != 1 { missing.push("latticeDeformKeysValues: latticeDeformKeysRowChange"); }
    ok(&mut c, "source latticeDeformKeysValues;");
    if int(&mut c, "exists latticeDeformKeysScaleChange;") != 1 { missing.push("latticeDeformKeysValues: latticeDeformKeysScaleChange"); }
    ok(&mut c, "source latticeDeformKeysValues;");
    if int(&mut c, "exists latticeDeformKeysValues;") != 1 { missing.push("latticeDeformKeysValues: latticeDeformKeysValues"); }
    ok(&mut c, "source layerEditorWin;");
    if int(&mut c, "exists layerCmd;") != 1 { missing.push("layerEditorWin: layerCmd"); }
    ok(&mut c, "source layerEditorWin;");
    if int(&mut c, "exists layerEditorWin;") != 1 { missing.push("layerEditorWin: layerEditorWin"); }
    ok(&mut c, "source layerEditorWin;");
    if int(&mut c, "exists renameLayer;") != 1 { missing.push("layerEditorWin: renameLayer"); }
    ok(&mut c, "source layerEditorWin;");
    if int(&mut c, "exists updateLayerEditorButtons;") != 1 { missing.push("layerEditorWin: updateLayerEditorButtons"); }
    ok(&mut c, "source layerEditorWin;");
    if int(&mut c, "exists updateLayerEditorWnd;") != 1 { missing.push("layerEditorWin: updateLayerEditorWnd"); }
    ok(&mut c, "source performButterworth;");
    if int(&mut c, "exists butterworthPreviewDisable;") != 1 { missing.push("performButterworth: butterworthPreviewDisable"); }
    ok(&mut c, "source performButterworth;");
    if int(&mut c, "exists butterworthPreviewEnable;") != 1 { missing.push("performButterworth: butterworthPreviewEnable"); }
    ok(&mut c, "source performButterworth;");
    if int(&mut c, "exists butterworthPreviewInit;") != 1 { missing.push("performButterworth: butterworthPreviewInit"); }
    ok(&mut c, "source performButterworth;");
    if int(&mut c, "exists butterworthPreviewToolActive;") != 1 { missing.push("performButterworth: butterworthPreviewToolActive"); }
    ok(&mut c, "source performButterworth;");
    if int(&mut c, "exists butterworthPreviewUpdate;") != 1 { missing.push("performButterworth: butterworthPreviewUpdate"); }
    ok(&mut c, "source performCombinationTargetAdd;");
    if int(&mut c, "exists BlendShapeAddCombinationTargetCallback;") != 1 { missing.push("performCombinationTargetAdd: BlendShapeAddCombinationTargetCallback"); }
    ok(&mut c, "source performCombinationTargetAdd;");
    if int(&mut c, "exists BlendShapeAddCombinationTargetSetup;") != 1 { missing.push("performCombinationTargetAdd: BlendShapeAddCombinationTargetSetup"); }
    ok(&mut c, "source performCombinationTargetAdd;");
    if int(&mut c, "exists performCombinationTargetAdd;") != 1 { missing.push("performCombinationTargetAdd: performCombinationTargetAdd"); }
    ok(&mut c, "source performCombinationTargetAdd;");
    if int(&mut c, "exists seAddCombTgtDeformerModeCallBack;") != 1 { missing.push("performCombinationTargetAdd: seAddCombTgtDeformerModeCallBack"); }
    ok(&mut c, "source performCombinationTargetAdd;");
    if int(&mut c, "exists seAddCombTgtTransformCallBack;") != 1 { missing.push("performCombinationTargetAdd: seAddCombTgtTransformCallBack"); }
    ok(&mut c, "source performCombinationTargetAddSelection;");
    if int(&mut c, "exists BlendShapeAddSelectionAsCombinationTargetCallback;") != 1 { missing.push("performCombinationTargetAddSelection: BlendShapeAddSelectionAsCombinationTargetCallback"); }
    ok(&mut c, "source performCombinationTargetAddSelection;");
    if int(&mut c, "exists BlendShapeAddSelectionAsCombinationTargetSetup;") != 1 { missing.push("performCombinationTargetAddSelection: BlendShapeAddSelectionAsCombinationTargetSetup"); }
    ok(&mut c, "source performCombinationTargetAddSelection;");
    if int(&mut c, "exists performCombinationTargetAddSelection;") != 1 { missing.push("performCombinationTargetAddSelection: performCombinationTargetAddSelection"); }
    ok(&mut c, "source performCombinationTargetAddSelection;");
    if int(&mut c, "exists seAddSelAsCombTgtDeformerModeCallBack;") != 1 { missing.push("performCombinationTargetAddSelection: seAddSelAsCombTgtDeformerModeCallBack"); }
    ok(&mut c, "source performCombinationTargetAddSelection;");
    if int(&mut c, "exists seAddSelAsCombTgtTransformCallBack;") != 1 { missing.push("performCombinationTargetAddSelection: seAddSelAsCombTgtTransformCallBack"); }
    ok(&mut c, "source performCreateCameraLayer;");
    if int(&mut c, "exists createCameraLayerCallback;") != 1 { missing.push("performCreateCameraLayer: createCameraLayerCallback"); }
    ok(&mut c, "source performCreateCameraLayer;");
    if int(&mut c, "exists createCameraLayerCmd;") != 1 { missing.push("performCreateCameraLayer: createCameraLayerCmd"); }
    ok(&mut c, "source performCreateCameraLayer;");
    if int(&mut c, "exists createCameraLayerDialog;") != 1 { missing.push("performCreateCameraLayer: createCameraLayerDialog"); }
    ok(&mut c, "source performCreateCameraLayer;");
    if int(&mut c, "exists createCameraLayerSetup;") != 1 { missing.push("performCreateCameraLayer: createCameraLayerSetup"); }
    ok(&mut c, "source performCreateCameraLayer;");
    if int(&mut c, "exists performCreateCameraLayer;") != 1 { missing.push("performCreateCameraLayer: performCreateCameraLayer"); }
    ok(&mut c, "source performCreateLambert;");
    if int(&mut c, "exists createLambertCallback;") != 1 { missing.push("performCreateLambert: createLambertCallback"); }
    ok(&mut c, "source performCreateLambert;");
    if int(&mut c, "exists createLambertOptions;") != 1 { missing.push("performCreateLambert: createLambertOptions"); }
    ok(&mut c, "source performCreateLambert;");
    if int(&mut c, "exists createLambertSetup;") != 1 { missing.push("performCreateLambert: createLambertSetup"); }
    ok(&mut c, "source performCreateLambert;");
    if int(&mut c, "exists enableCreateLambertOptions;") != 1 { missing.push("performCreateLambert: enableCreateLambertOptions"); }
    ok(&mut c, "source performCreateLambert;");
    if int(&mut c, "exists performCreateLambert;") != 1 { missing.push("performCreateLambert: performCreateLambert"); }
    ok(&mut c, "source performDiskCache;");
    if int(&mut c, "exists createDiskCacheCallback;") != 1 { missing.push("performDiskCache: createDiskCacheCallback"); }
    ok(&mut c, "source performDiskCache;");
    if int(&mut c, "exists createDiskCacheSetup;") != 1 { missing.push("performDiskCache: createDiskCacheSetup"); }
    ok(&mut c, "source performDiskCache;");
    if int(&mut c, "exists createDiskCachemcjCallback;") != 1 { missing.push("performDiskCache: createDiskCachemcjCallback"); }
    ok(&mut c, "source performDiskCache;");
    if int(&mut c, "exists disableDiskCacheAttrs;") != 1 { missing.push("performDiskCache: disableDiskCacheAttrs"); }
    ok(&mut c, "source performDiskCache;");
    if int(&mut c, "exists performDiskCache;") != 1 { missing.push("performDiskCache: performDiskCache"); }
    ok(&mut c, "source performHairDiskCache;");
    if int(&mut c, "exists disableHairDiskCacheAttrs;") != 1 { missing.push("performHairDiskCache: disableHairDiskCacheAttrs"); }
    ok(&mut c, "source performHairDiskCache;");
    if int(&mut c, "exists hairDiskCacheCallback;") != 1 { missing.push("performHairDiskCache: hairDiskCacheCallback"); }
    ok(&mut c, "source performHairDiskCache;");
    if int(&mut c, "exists hairDiskCacheSetup;") != 1 { missing.push("performHairDiskCache: hairDiskCacheSetup"); }
    ok(&mut c, "source performHairDiskCache;");
    if int(&mut c, "exists hairDiskCacheUICallback;") != 1 { missing.push("performHairDiskCache: hairDiskCacheUICallback"); }
    ok(&mut c, "source performHairDiskCache;");
    if int(&mut c, "exists performHairDiskCache;") != 1 { missing.push("performHairDiskCache: performHairDiskCache"); }
    ok(&mut c, "source performKeyReducer;");
    if int(&mut c, "exists keyReducerPreviewDisable;") != 1 { missing.push("performKeyReducer: keyReducerPreviewDisable"); }
    ok(&mut c, "source performKeyReducer;");
    if int(&mut c, "exists keyReducerPreviewEnable;") != 1 { missing.push("performKeyReducer: keyReducerPreviewEnable"); }
    ok(&mut c, "source performKeyReducer;");
    if int(&mut c, "exists keyReducerPreviewInit;") != 1 { missing.push("performKeyReducer: keyReducerPreviewInit"); }
    ok(&mut c, "source performKeyReducer;");
    if int(&mut c, "exists keyReducerPreviewToolActive;") != 1 { missing.push("performKeyReducer: keyReducerPreviewToolActive"); }
    ok(&mut c, "source performKeyReducer;");
    if int(&mut c, "exists keyReducerPreviewUpdate;") != 1 { missing.push("performKeyReducer: keyReducerPreviewUpdate"); }
    ok(&mut c, "source performMakeCurvesDynamic;");
    if int(&mut c, "exists attachToSurfaceDimControl;") != 1 { missing.push("performMakeCurvesDynamic: attachToSurfaceDimControl"); }
    ok(&mut c, "source performMakeCurvesDynamic;");
    if int(&mut c, "exists makeCurvesDynamicOptions;") != 1 { missing.push("performMakeCurvesDynamic: makeCurvesDynamicOptions"); }
    ok(&mut c, "source performMakeCurvesDynamic;");
    if int(&mut c, "exists performMakeCurvesDynamic;") != 1 { missing.push("performMakeCurvesDynamic: performMakeCurvesDynamic"); }
    ok(&mut c, "source performMakeCurvesDynamic;");
    if int(&mut c, "exists performMakeCurvesDynamicCallback;") != 1 { missing.push("performMakeCurvesDynamic: performMakeCurvesDynamicCallback"); }
    ok(&mut c, "source performMakeCurvesDynamic;");
    if int(&mut c, "exists performMakeCurvesDynamicSetup;") != 1 { missing.push("performMakeCurvesDynamic: performMakeCurvesDynamicSetup"); }
    ok(&mut c, "source performMatchClip;");
    if int(&mut c, "exists matchClipAssignCallback;") != 1 { missing.push("performMatchClip: matchClipAssignCallback"); }
    ok(&mut c, "source performMatchClip;");
    if int(&mut c, "exists matchClipCallback;") != 1 { missing.push("performMatchClip: matchClipCallback"); }
    ok(&mut c, "source performMatchClip;");
    if int(&mut c, "exists matchClipOptions;") != 1 { missing.push("performMatchClip: matchClipOptions"); }
    ok(&mut c, "source performMatchClip;");
    if int(&mut c, "exists matchClipSetup;") != 1 { missing.push("performMatchClip: matchClipSetup"); }
    ok(&mut c, "source performMatchClip;");
    if int(&mut c, "exists performMatchClip;") != 1 { missing.push("performMatchClip: performMatchClip"); }
    ok(&mut c, "source performOverlayUVOptions;");
    if int(&mut c, "exists mapShadeOptionsCallback;") != 1 { missing.push("performOverlayUVOptions: mapShadeOptionsCallback"); }
    ok(&mut c, "source performOverlayUVOptions;");
    if int(&mut c, "exists mapShadeOptionsRefresh;") != 1 { missing.push("performOverlayUVOptions: mapShadeOptionsRefresh"); }
    ok(&mut c, "source performOverlayUVOptions;");
    if int(&mut c, "exists mapShadeOptionsSetup;") != 1 { missing.push("performOverlayUVOptions: mapShadeOptionsSetup"); }
    ok(&mut c, "source performOverlayUVOptions;");
    if int(&mut c, "exists mapShaderColorModePresets;") != 1 { missing.push("performOverlayUVOptions: mapShaderColorModePresets"); }
    ok(&mut c, "source performOverlayUVOptions;");
    if int(&mut c, "exists performOverlayUVOptions;") != 1 { missing.push("performOverlayUVOptions: performOverlayUVOptions"); }
    ok(&mut c, "source performPeakRemover;");
    if int(&mut c, "exists peakRemoverPreviewDisable;") != 1 { missing.push("performPeakRemover: peakRemoverPreviewDisable"); }
    ok(&mut c, "source performPeakRemover;");
    if int(&mut c, "exists peakRemoverPreviewEnable;") != 1 { missing.push("performPeakRemover: peakRemoverPreviewEnable"); }
    ok(&mut c, "source performPeakRemover;");
    if int(&mut c, "exists peakRemoverPreviewInit;") != 1 { missing.push("performPeakRemover: peakRemoverPreviewInit"); }
    ok(&mut c, "source performPeakRemover;");
    if int(&mut c, "exists peakRemoverPreviewToolActive;") != 1 { missing.push("performPeakRemover: peakRemoverPreviewToolActive"); }
    ok(&mut c, "source performPeakRemover;");
    if int(&mut c, "exists peakRemoverPreviewUpdate;") != 1 { missing.push("performPeakRemover: peakRemoverPreviewUpdate"); }
    ok(&mut c, "source performPolyAutoSeamUV;");
    if int(&mut c, "exists Unfold3DFixNonManifoldBeforeAutoSeamDialog;") != 1 { missing.push("performPolyAutoSeamUV: Unfold3DFixNonManifoldBeforeAutoSeamDialog"); }
    ok(&mut c, "source performPolyAutoSeamUV;");
    if int(&mut c, "exists performPolyAutoSeamUV;") != 1 { missing.push("performPolyAutoSeamUV: performPolyAutoSeamUV"); }
    ok(&mut c, "source performPolyAutoSeamUV;");
    if int(&mut c, "exists performPolyAutoSeamUVCallback;") != 1 { missing.push("performPolyAutoSeamUV: performPolyAutoSeamUVCallback"); }
    ok(&mut c, "source performPolyAutoSeamUV;");
    if int(&mut c, "exists performPolyAutoSeamUVMethodToggle;") != 1 { missing.push("performPolyAutoSeamUV: performPolyAutoSeamUVMethodToggle"); }
    ok(&mut c, "source performPolyAutoSeamUV;");
    if int(&mut c, "exists performPolyAutoSeamUVSetup;") != 1 { missing.push("performPolyAutoSeamUV: performPolyAutoSeamUVSetup"); }
    assert!(missing.is_empty(), "{missing:?}");
}

#[test]
fn the_obsolete_layer_editor_procedures_report_themselves_obsolete() {
    let mut c = Core::new();
    ok(&mut c, "source obsoleteProc; source layerEditorWin;");
    for call in ["layerCmd(\"x\")", "renameLayer(\"layer1\")", "updateLayerEditorButtons()", "updateLayerEditorWnd()", "layerEditorWin()"] {
        assert!(c.mel_checked(call).is_err(), "{call} should report the obsolete procedure");
    }
}

#[test]
fn the_lattice_deform_sheet_reads_and_writes_its_context() {
    let mut c = Core::new();
    ok(&mut c, "source toolPropertyWindow1; source latticeDeformKeysValues; window latWin; columnLayout latCol; intSliderGrp latticeDeformRows; intSliderGrp latticeDeformColumns; floatSliderGrp latticeDeformEnvelope; checkBoxGrp -numberOfCheckBoxes 1 latticeDeformScale; toolPropertyWindow -e -location latCol;");
    ok(&mut c, "latticeDeformKeyCtx -n latTool -latticeRows 4 -latticeColumns 5 -envelope 0.75 -slp true;");
    ok(&mut c, "latticeDeformKeysValues(\"latTool\");");
    assert_eq!(int(&mut c, "intSliderGrp -q -value latticeDeformRows;"), 4);
    assert_eq!(int(&mut c, "intSliderGrp -q -value latticeDeformColumns;"), 5);
    assert_eq!(ok(&mut c, "floatSliderGrp -q -value latticeDeformEnvelope;"), json!(0.75));
    assert_eq!(ok(&mut c, "checkBoxGrp -q -value1 latticeDeformScale;"), json!(true));
    ok(&mut c, "intSliderGrp -e -value 8 latticeDeformRows; latticeDeformKeysRowChange(\"latCol\", \"latTool\"); intSliderGrp -e -value 9 latticeDeformColumns; latticeDeformKeysColumnChange(\"latCol\", \"latTool\"); floatSliderGrp -e -value 0.5 latticeDeformEnvelope; latticeDeformKeysEnvelopeChange(\"latCol\", \"latTool\"); checkBoxGrp -e -value1 false latticeDeformScale; latticeDeformKeysScaleChange(\"latCol\", \"latTool\");");
    assert_eq!(int(&mut c, "latticeDeformKeyCtx -q -latticeRows latTool;"), 8);
    assert_eq!(int(&mut c, "latticeDeformKeyCtx -q -latticeColumns latTool;"), 9);
    assert_eq!(ok(&mut c, "latticeDeformKeyCtx -q -envelope latTool;"), json!(0.5));
    assert_eq!(ok(&mut c, "latticeDeformKeyCtx -q -slp latTool;"), json!(false));
}

#[test]
fn the_joint_tool_sheet_builds_and_updates_the_joint_context() {
    let mut c = Core::new();
    ok(&mut c, "source toolPropertyWindow1; source jointOrientUtils; source jointToolProperties; window jointWin; tabLayout jointTabs; columnLayout jointPage; setParent ..; tabLayout -e jointTabs; toolPropertyWindow -e -location jointTabs; jointCtx -n jointTool; setToolTo jointTool;");
    ok(&mut c, "jointToolProperties();");
    assert_eq!(ok(&mut c, "checkBoxGrp -exists jpDofCheckBoxGrp;"), json!(true));
    assert_eq!(ok(&mut c, "optionMenuGrp -exists jointSymmetrySettings;"), json!(true));
    ok(&mut c, "jointToolSetCallbacks(\"jointOptions\"); updateProjectedCentering();");
    ok(&mut c, "checkBoxGrp -e -value1 true variableBoneSettings; floatSliderGrp -e -value 2.5 smallBoneLengthSlider; adjustJointRadiusValue(\"smallBoneLength\", \"jointTool\"); adjustJointRadiusValue(\"smallBoneRadius\", \"jointTool\"); adjustJointRadiusValue(\"largeBoneLength\", \"jointTool\"); adjustJointRadiusValue(\"largeBoneRadius\", \"jointTool\");");
    assert_eq!(ok(&mut c, "optionVar -q smallBoneLength;"), json!(2.5));
    ok(&mut c, "checkBoxGrp -e -value1 true jpDofCheckBoxGrp; jointToolPropCallback(\"jointOptions\", \"dofOption\"); jointToolPropCallback(\"jointOptions\", \"scaleCompensateOn\"); jointToolPropCallback(\"jointOptions\", \"autoLimitsOn\"); jointToolPropCallback(\"jointOptions\", \"projectedCenteringOn\");");
    assert_eq!(ok(&mut c, "jointCtx -q -scJ jointTool;"), json!(true));
    assert_eq!(ok(&mut c, "jointCtx -q -jal jointTool;"), json!(true));
}

#[test]
fn preview_callbacks_read_and_update_the_filter_tools() {
    let mut c = Core::new();
    ok(&mut c, "source getOptionBox; source keySetOptionBoxCommon; source filterButterworthTool; source filterKeyReducerTool; source filterPeakRemoverTool; source performButterworth; source performKeyReducer; source performPeakRemover; string $layout = `getOptionBox`;");
    for (tool, perform) in [("butterworth", "performButterworth"), ("keyReducer", "performKeyReducer"), ("peakRemover", "performPeakRemover")] {
        ok(&mut c, &format!("{perform}(1, \"unknown\");"));
        assert_eq!(int(&mut c, &format!("{tool}PreviewToolActive();")), 0);
        ok(&mut c, &format!("{tool}PreviewInit(0);"));
        ok(&mut c, &format!("{tool}PreviewUpdate();"));
        ok(&mut c, &format!("{tool}PreviewEnable();"));
        assert_eq!(int(&mut c, &format!("{tool}PreviewToolActive();")), 1);
        ok(&mut c, &format!("{tool}PreviewDisable();"));
        assert_eq!(int(&mut c, &format!("{tool}PreviewToolActive();")), 0);
    }
}

#[test]
fn the_lambert_and_camera_layer_option_boxes_build() {
    let mut c = Core::new();
    ok(&mut c, "source getOptionBox; source performCreateLambert; source performCreateCameraLayer; string $layout = `getOptionBox`;");
    assert_eq!(ok(&mut c, "performCreateLambert(1);"), json!(""));
    assert_eq!(ok(&mut c, "colorSliderGrp -exists lambertRGB;"), json!(true));
    ok(&mut c, "createLambertSetup($layout, 1); createLambertCallback($layout, 0); enableCreateLambertOptions();");
    let command = ok(&mut c, "performCreateLambert(2);");
    assert!(command.as_str().unwrap_or("").contains("shadingNode"), "{command}");
    ok(&mut c, "performCreateCameraLayer(\"camSet1\", 1);");
    let layer = ok(&mut c, "performCreateCameraLayer(\"camSet1\", 2);");
    assert!(layer.as_str().unwrap_or("").contains("camSet1"), "{layer}");
}

#[test]
fn the_uv_and_dynamic_option_boxes_build() {
    let mut c = Core::new();
    ok(&mut c, "source getOptionBox; source performOverlayUVOptions; source performMakeCurvesDynamic; source performPolyAutoSeamUV; scriptedPanelType -createCallback \"\" -label \"UV Editor\" polyTexturePlacementPanel; scriptedPanel -type polyTexturePlacementPanel -label \"UV Editor\" uvBatchPanel; string $layout = `getOptionBox`;");

    assert_eq!(ok(&mut c, "performMakeCurvesDynamic(1);"), json!(""));
    ok(&mut c, "performMakeCurvesDynamicSetup($layout, 1); performMakeCurvesDynamicCallback($layout, 0); attachToSurfaceDimControl();");
    let curves = ok(&mut c, "performMakeCurvesDynamic(2);");
    assert!(!curves.as_str().unwrap_or("").is_empty(), "{curves}");


}

#[test]
fn the_combination_target_option_boxes_build() {
    let mut c = Core::new();
    ok(&mut c, "source getOptionBox; source performCombinationTargetAdd; source performCombinationTargetAddSelection; string $layout = `getOptionBox`;");
    assert_eq!(ok(&mut c, "performCombinationTargetAdd(1);"), json!(""));
    ok(&mut c, "BlendShapeAddCombinationTargetSetup($layout, 1); BlendShapeAddCombinationTargetCallback($layout, 0); seAddCombTgtDeformerModeCallBack(); seAddCombTgtTransformCallBack(\"seAddCombTgtTransform\");");
    let target = ok(&mut c, "performCombinationTargetAdd(2);");
    assert!(target.as_str().unwrap_or("").contains("doCombinationShapeCreate"), "{target}");
    assert_eq!(ok(&mut c, "performCombinationTargetAddSelection(1);"), json!(""));
    ok(&mut c, "BlendShapeAddSelectionAsCombinationTargetSetup($layout, 1); BlendShapeAddSelectionAsCombinationTargetCallback($layout, 0); seAddSelAsCombTgtDeformerModeCallBack(); seAddSelAsCombTgtTransformCallBack(\"seAddSelAsCombTgtTransform\");");
    let selection = ok(&mut c, "performCombinationTargetAddSelection(2);");
    assert!(selection.as_str().unwrap_or("").contains("CombinationTarget"), "{selection}");
}

#[test]
fn the_cache_option_boxes_build_their_commands() {
    let mut c = Core::new();
    ok(&mut c, "source getOptionBox; source performDiskCache; source performHairDiskCache; string $layout = `getOptionBox`;");
    assert_eq!(ok(&mut c, "performDiskCache(1, 1, \"mcj\");"), json!(""));
    ok(&mut c, "createDiskCacheSetup($layout, 1); disableDiskCacheAttrs($layout);");
    assert_eq!(ok(&mut c, "performHairDiskCache(1);"), json!(""));
    ok(&mut c, "hairDiskCacheSetup($layout, 1); hairDiskCacheUICallback($layout); disableHairDiskCacheAttrs($layout);");
    let hair = ok(&mut c, "performHairDiskCache(2);");
    assert!(hair.as_str().unwrap_or("").contains("doHairDiskCache"), "{hair}");
}

#[test]
fn the_match_clip_option_box_builds() {
    let mut c = Core::new();
    ok(&mut c, "source getOptionBox; source performMatchClip; string $layout = `getOptionBox`;");
    ok(&mut c, "performMatchClip(1);");
    ok(&mut c, "matchClipSetup($layout, 1); matchClipCallback($layout, 0); matchClipAssignCallback($layout);");
}
