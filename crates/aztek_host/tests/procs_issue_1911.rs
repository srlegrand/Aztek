//! Batch 1911: the frame deletion, character map, Mudbox export, curve extend, file action helpers, clip import and
//! paste, skin map import, pose interpolator add, layer, light points, grid, pixel snap and UV distribute boxes.

use aztek_host::Core;
use serde_json::Value;

fn ok(c: &mut Core, src: &str) -> Value {
    c.mel_checked(src).unwrap_or_else(|e| panic!("{src}: {e}"))
}

fn int(c: &mut Core, src: &str) -> i64 {
    ok(c, src).as_i64().unwrap_or_else(|| panic!("{src} is not an int"))
}

fn text(c: &mut Core, src: &str) -> String {
    ok(c, src).as_str().unwrap_or_else(|| panic!("{src} is not a string")).to_string()
}

fn rows() -> Vec<Vec<String>> {
    include_str!("../../../parity/mel_procs.tsv").lines()
        .filter(|l| l.contains("procs_issue_1911.rs"))
        .map(|l| l.split('\t').map(str::to_owned).collect())
        .collect()
}

fn core() -> Core {
    let mut c = Core::new();
    ok(&mut c, "source getOptionBox; source uiRes; source initAuxiliary;");
    c
}

#[test]
fn ledger_rows_are_done_and_defined() {
    let rows = rows();
    assert_eq!(rows.len(), 59, "the batch's done ledger rows");
    let mut c = core();
    for row in &rows {
        assert_eq!(row[4], "done", "{}", row[0]);
        ok(&mut c, &format!("source {};", row[3].trim_end_matches(".mel")));
        assert_eq!(int(&mut c, &format!("exists {};", row[0])), 1, "{}", row[0]);
    }
}

#[test]
fn delete_geometry_cache_frames() {
    let mut c = core();
    ok(&mut c, "source performDeleteGeometryCacheFrames; createNode mesh -n delGeoShape; select -r delGeoShape;");
    ok(&mut c, "performDeleteGeometryCacheFrames(1);");
    assert_eq!(text(&mut c, "window -query -title OptionBoxWindow;"), "Delete Geometry Cache Frames Options");
    assert_eq!(int(&mut c, "radioButtonGrp -query -select deleteGeometryCacheFramesTimeRange1;"), 1);
    assert_eq!(ok(&mut c, "floatFieldGrp -query -enable deleteGeometryCacheFramesDeleteStart;").as_bool(), Some(false));

    ok(&mut c, "radioButtonGrp -edit -select 1 deleteGeometryCacheFramesTimeRange2; floatFieldGrp -edit -value1 3 deleteGeometryCacheFramesDeleteStart; floatFieldGrp -edit -value1 6 deleteGeometryCacheFramesDeleteEnd; radioButtonGrp -edit -select 1 deleteGeometryCacheFramesRenameType2; textFieldGrp -edit -text keep deleteGeometryCacheFramesFilename; deleteGeometryCacheFramesCallback(\"\", 0);");
    assert_eq!(int(&mut c, "optionVar -query deleteGeometryCacheFramesTimeRange;"), 2);
    assert_eq!(text(&mut c, "optionVar -query deleteGeometryCacheFramesRename;"), "keep");

    let cmd = text(&mut c, "performDeleteGeometryCacheFrames(2);");
    assert!(cmd.starts_with("cacheFile -refresh -deleteCachedFrame -points"), "{cmd}");
    assert!(cmd.contains("delGeoShape") && cmd.contains("-fileName \"keep\"") && cmd.contains("-startTime 3"), "{cmd}");
}

#[test]
fn delete_ncloth_cache_frames() {
    let mut c = core();
    ok(&mut c, "source performDeleteNclothCacheFrames;");
    ok(&mut c, "performDeleteNclothCacheFrames(1);");
    assert_eq!(text(&mut c, "window -query -title OptionBoxWindow;"), "Delete nCloth Cache Frames Options");
    ok(&mut c, "radioButtonGrp -edit -select 1 deleteNclothCacheFramesRenameType2; textFieldGrp -edit -text old deleteNclothCacheFramesFilename;");
    ok(&mut c, "deleteNclothCacheFramesCallback(\"\", 0);");
    assert_eq!(text(&mut c, "optionVar -query deleteNclothCacheFramesRename;"), "old");
    assert_eq!(text(&mut c, "performDeleteNclothCacheFrames(2);"), "doDeleteNclothCacheFrames 1 1 10 \"old\" 0");
}

#[test]
fn export_character_map() {
    let mut c = core();
    ok(&mut c, "source performExportCharacterMap;");
    ok(&mut c, "performExportCharacterMap(1);");
    assert_eq!(text(&mut c, "window -query -title OptionBoxWindow;"), "Export Character Map Options");
    assert_eq!(int(&mut c, "radioButtonGrp -query -select byNodeNameMethod;"), 1);
    ok(&mut c, "radioButtonGrp -edit -select 1 byAttrOrderMethod; characterMapCallback(\"\", 0);");
    assert_eq!(int(&mut c, "optionVar -query characterMapMethod;"), 2);
    assert_eq!(text(&mut c, "performExportCharacterMap(2);"), "doExportCharacterMapArgList 2 { \"byAttrOrder\" };");
}

#[test]
fn export_selected_to_mudbox() {
    let mut c = core();
    ok(&mut c, "source performExportSelectedToMudbox;");
    ok(&mut c, "performExportSelectedToMudbox(1);");
    assert_eq!(text(&mut c, "window -query -title OptionBoxWindow;"), "Export Selected to Mudbox Options");
    assert_eq!(text(&mut c, "performExportSelectedToMudbox(2);"), "doPerformExportSelectedToMudbox");
    ok(&mut c, "exportSelectedToMudboxCallback(\"\", 0); exportSelectedToMudboxSetup(\"\", 1);");
}

#[test]
fn extend_cos_curve() {
    let mut c = core();
    ok(&mut c, "source performExtendCosCurve; scriptCtx extCtx;");
    ok(&mut c, "performExtendCosCurve(1, \"extCtx\");");
    assert_eq!(text(&mut c, "window -query -title OptionBoxWindow;"), "Extend Curve On Surface Options");
    assert_eq!(int(&mut c, "radioButtonGrp -query -select extendCosCurveMethodBtn;"), 1);
    ok(&mut c, "radioButtonGrp -edit -select 2 extendCosCurveMethodBtn; radioButtonGrp -edit -select 1 extendCosCurveStartBtn; floatFieldGrp -edit -value1 0.25 extendCosCurveToPointFloatFieldGrp; extendCosCurveCallback(\"\", 0, \"extCtx\");");
    assert_eq!(int(&mut c, "optionVar -query extendCosCurveMethod;"), 1);
    assert_eq!(ok(&mut c, "optionVar -query extendCosCurveToPointU;").as_f64(), Some(0.25));
    let cmd = text(&mut c, "performExtendCosCurve(2, \"extCtx\");");
    assert!(cmd.starts_with("extendCurvePresetArgList( \"2\""), "{cmd}");
    assert!(cmd.contains("\"1\"") && cmd.contains("\"0.25\""), "{cmd}");
    ok(&mut c, "extendCosCurveEnableBoth(\"extendCosCurveJoinBox\", \"extendCosCurveMethodBtn\", \"extendCosCurveStartBtn\", \"extendCosCurveRemoveMultKnotsBox\", \"extendCosCurveKeepOriginalBox\", 0);");
}

#[test]
fn file_action_helpers() {
    let mut c = core();
    ok(&mut c, "source performFileAction; polyCube -n fileBox; select -r fileBox;");
    assert_eq!(int(&mut c, "areAllSelectedNodesReferenced();"), 0);

    ok(&mut c, "namespace -add workNs; optionVar -stringValue fileWorkingNamespaceName workNs;");
    let previous = text(&mut c, "handleNamespaceBeforeFileAction();");
    assert!(previous.starts_with(':'), "{previous}");
    assert_eq!(text(&mut c, "namespaceInfo -currentNamespace;"), "workNs");
    ok(&mut c, "namespace -set :;");

    assert!(c.mel_checked("findRefNodeForExpEdits();").is_err());
}

#[test]
fn import_clip_to_character() {
    let mut c = core();
    ok(&mut c, "source performImportClipToChar;");
    ok(&mut c, "performImportClipToChar(1);");
    assert_eq!(text(&mut c, "window -query -title OptionBoxWindow;"), "Import Clip to Character Options");
    assert_eq!(int(&mut c, "radioButtonGrp -query -select scheduleMethod;"), 1);
    ok(&mut c, "radioButtonGrp -edit -select 1 moveToLibraryMethod; ImportClipToCharCallback(\"\", 0);");
    assert_eq!(int(&mut c, "optionVar -query ImportClipToTimeline;"), 0);
    assert_eq!(text(&mut c, "performImportClipToChar(2);"), "doImportClipArgList 4 { \"1\",\"0\" };");
}

#[test]
fn import_skin_map() {
    let mut c = core();
    ok(&mut c, "source performImportSkinMap; source setSkinClusterOptionVars; source skinClusterList;");
    ok(&mut c, "performImportSkinMap(1);");
    assert_eq!(text(&mut c, "window -query -title OptionBoxWindow;"), "Import Skin Weight Map Options");
    assert_eq!(text(&mut c, "performImportSkinMap(2);"), "importSkinMap 2 { \"1\" };");
    ok(&mut c, "importSkinMapCallback(\"\", 0); importSkinMapSetup(\"\", 1);");
}

#[test]
fn interpolator_add() {
    let mut c = core();
    ok(&mut c, "source performInterpolatorAdd; polyCube -n interpBox; select -r interpBox;");
    ok(&mut c, "performInterpolatorAdd(1);");
    assert_eq!(text(&mut c, "window -query -title OptionBoxWindow;"), "Add Interpolator Options");
    ok(&mut c, "checkBoxGrp -edit -value1 false interpolatorAddNeutralPosesWidget; optionMenuGrp -edit -select 3 interpolatorDriverTwistAxisWidget; interpolatorAddCallback(\"\", 0);");
    assert_eq!(int(&mut c, "optionVar -query interpolatorAddNeutralPoses;"), 0);
    assert_eq!(int(&mut c, "optionVar -query interpolatorDriverTwistAxis;"), 3);
    let cmd = text(&mut c, "assembleInterpolatorAddCmd();");
    assert!(cmd.starts_with("createPoseInterpolatorNode interpBox_poseInterpolator 0 2;"), "{cmd}");
    assert!(cmd.contains("select -add interpBox;"), "{cmd}");
}

#[test]
fn layer_option_box() {
    let mut c = core();
    ok(&mut c, "source performLayer;");
    ok(&mut c, "performLayer(1);");
    assert_eq!(text(&mut c, "window -query -title OptionBoxWindow;"), "Create Options");
    ok(&mut c, "layerSamples(\"\", 1);");
    assert_eq!(int(&mut c, "optionVar -query layerSamples;"), 1);
    ok(&mut c, "optionVar -intValue layerSamples 4; layerCallback(\"\", 0);");
    assert_eq!(int(&mut c, "optionVar -query layerSamples;"), 4);
    assert_eq!(text(&mut c, "performLayer(2);"), "layer -add");
}

#[test]
fn light_points() {
    let mut c = core();
    ok(&mut c, "source performLightPoints;");
    ok(&mut c, "performLightPoints(1);");
    assert_eq!(text(&mut c, "window -query -title OptionBoxWindow;"), "Light Points Options");
    ok(&mut c, "intFieldGrp -edit -value1 5 OFLP_NumberOfLightPoints; colorSliderGrp -edit -rgb 0 1 0 OFLP_LightColor; fltLightPointsCallback(\"\", 0);");
    assert_eq!(int(&mut c, "optionVar -query OFLP_NumberOfLightPoints;"), 5);
    let cmd = text(&mut c, "performLightPoints(2);");
    assert!(cmd.starts_with("fltLightPoints -c 5"), "{cmd}");
    assert!(cmd.contains("-clr 0 1 0"), "{cmd}");
    assert!(cmd.ends_with(";objectMoveCommand"), "{cmd}");
}

#[test]
fn paste_clip() {
    let mut c = core();
    ok(&mut c, "source performPasteClip;");
    ok(&mut c, "performPasteClip(1);");
    assert_eq!(text(&mut c, "window -query -title OptionBoxWindow;"), "Paste Clip Options");
    assert_eq!(int(&mut c, "radioButtonGrp -query -select byCharMapMethod;"), 1);
    ok(&mut c, "radioButtonGrp -edit -select 1 currentTimeMethod; radioButtonGrp -edit -select 1 byAttrNameMethod; pasteClipCallback(\"\", 0);");
    assert_eq!(int(&mut c, "optionVar -query pasteClipMethod;"), 1);
    assert_eq!(int(&mut c, "optionVar -query pasteClipTimeMethod;"), 1);
    assert_eq!(text(&mut c, "performPasteClip(2);"), "doPasteClipArgList 2 { \"byAttrName\",\"currentTime\" };");
}

#[test]
fn poly_distribute_uvs() {
    let mut c = core();
    ok(&mut c, "source performPolyDistributeUVs;");
    ok(&mut c, "performPolyDistributeUVs(1);");
    assert_eq!(text(&mut c, "window -query -title OptionBoxWindow;"), "Distribute UVs Options");
    assert_eq!(int(&mut c, "radioButtonGrp -query -select polyDistributeUVsDirectionRadio;"), 1);
    ok(&mut c, "radioButtonGrp -edit -select 2 polyDistributeUVsDistanceRadio; floatSliderGrp -edit -value 0.75 polyDistributeUVsDistanceField; radioButtonGrp -edit -select 2 polyDistributeUVsDirectionRadio; DistributeUVsCallback(\"\", 0);");
    assert_eq!(int(&mut c, "optionVar -query distributeUVDistanceOption;"), 2);
    assert_eq!(ok(&mut c, "optionVar -query distributeUVDistance;").as_f64(), Some(0.75));
    assert_eq!(text(&mut c, "performPolyDistributeUVs(2);"), "texDistributeUVs \"V\" 0.75");
}

#[test]
fn grid_options() {
    let mut c = Core::new();
    ok(&mut c, "source performGridOptions;");
    ok(&mut c, "window gridWin; columnLayout gridCol;");
    ok(&mut c, "floatFieldGrp GridOptionsSize; floatFieldGrp GridOptionsDistance; intSliderGrp -min 1 -max 20 GridOptionsDivisions;");
    ok(&mut c, "colorIndexSliderGrp -min 2 -max 24 GridOptionsAxesColor; colorIndexSliderGrp -min 2 -max 24 GridOptionsGridLineColor; colorIndexSliderGrp -min 2 -max 24 GridOptionsDivisionLineColor;");
    ok(&mut c, "checkBoxGrp GridOptionsDisplayAxes; checkBoxGrp GridOptionsDisplayAxesAccented; checkBoxGrp GridOptionsDisplayGridLines; checkBoxGrp GridOptionsDisplayDivisionLines;");
    ok(&mut c, "radioButtonGrp -nrb 3 GridOptionsPerspLabelPosition; radioButtonGrp -nrb 3 GridOptionsOrthoLabelPosition;");
    ok(&mut c, "gridSetup(\"gridCol\", 1);");
    assert_eq!(ok(&mut c, "optionVar -q gridSize;").as_f64(), Some(12.0));
    ok(&mut c, "floatFieldGrp -e -value1 30 GridOptionsSize; floatFieldGrp -e -value1 6 GridOptionsDistance; intSliderGrp -e -value 3 GridOptionsDivisions;");
    ok(&mut c, "checkBoxGrp -e -value1 0 GridOptionsDisplayAxes; radioButtonGrp -e -select 2 GridOptionsPerspLabelPosition;");
    ok(&mut c, "gridCallback(\"gridCol\", 0);");
    assert_eq!(ok(&mut c, "optionVar -q gridSize;").as_f64(), Some(30.0));
    assert_eq!(ok(&mut c, "optionVar -q gridSpacing;").as_f64(), Some(6.0));
    assert_eq!(ok(&mut c, "optionVar -q displayGridPerspLabels;").as_i64(), Some(1));
    let cmd = text(&mut c, "performGridOptions(2);");
    assert!(cmd.contains("grid -spacing 6") && cmd.contains("-size 30"), "{cmd}");
    ok(&mut c, "performGridOptions(0);");
    assert_eq!(ok(&mut c, "grid -q -size;").as_f64(), Some(30.0));
    ok(&mut c, "deleteUI -window gridWin;");
}

#[test]
fn pixel_snap_option_box() {
    let mut c = Core::new();
    ok(&mut c, "source performPixelSnapOptions;");
    ok(&mut c, "performPixelSnapOptions(1);");
    assert_eq!(ok(&mut c, "radioButtonGrp -exists pixelSnapModeOption;").as_bool(), Some(true));
    assert_eq!(ok(&mut c, "window -q -exists OptionBoxWindow;").as_bool(), Some(true));
    ok(&mut c, "radioButtonGrp -e -sl 2 pixelSnapModeOption; performPixelSnapOptions(0);");
    assert_eq!(ok(&mut c, "snapMode -q -pixelCenter;").as_bool(), Some(true));
    ok(&mut c, "radioButtonGrp -e -sl 1 pixelSnapModeOption;");
    assert_eq!(text(&mut c, "performPixelSnapOptions(2);"), "snapMode -pixelCenter 0");
}
