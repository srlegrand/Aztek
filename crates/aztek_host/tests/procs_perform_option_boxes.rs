//! The option-box batch: every file loads, every procedure runs, and the setups, callbacks and actions keep their
//! option variables and build their controls.

use aztek_host::Core;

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
    ok(&mut c, "window aztekBoxWindow; columnLayout aztekBoxColumn;");
    ok(&mut c, "tabLayout aztekBoxTabs; columnLayout; setParent ..;");
    ok(&mut c, "polyCube -n testCube; polySphere -n testSphere;");
    c
}

fn rows() -> Vec<String> {
    include_str!("../../../parity/mel_procs.tsv")
        .lines().filter(|l| l.contains("procs_perform_option_boxes.rs")).map(str::to_owned).collect()
}

#[test]
fn every_row_is_done_and_its_procedure_exists() {
    let rows = rows();
    assert_eq!(rows.len(), 64, "the batch ledger rows");
    let mut c = Core::new();
    for row in &rows {
        let f: Vec<&str> = row.split('\t').collect();
        assert_eq!(f[4], "done", "{}: status", f[0]);
        ok(&mut c, &format!("source {};", f[3].trim_end_matches(".mel")));
        assert_eq!(int(&mut c, &format!("exists {};", f[0])), 1, "{}", f[0]);
    }
}

#[test]
fn cache_frame_option_boxes() {
    let mut c = core();
    for file in ["performDeleteGeometryCacheFrames", "performDeleteNclothCacheFrames"] {
        ok(&mut c, &format!("source {file};"));
    }
    run(&mut c, "deleteGeometryCacheFramesSetup(\"aztekBoxColumn\", 0);");
    run(&mut c, "deleteGeometryCacheFramesEnabling();");
    run(&mut c, "deleteGeometryCacheFramesCallback(\"aztekBoxColumn\", 0);");
    assert_eq!(int(&mut c, "optionVar -query deleteGeometryCacheFramesTimeRange;"), 1);
    run(&mut c, "performDeleteGeometryCacheFrames(0);");
    assert!(truthy(&mut c, "optionVar -exists performDeleteGeometryCacheFramesRequest;"));
    run(&mut c, "performDeleteGeometryCacheFrames(1);");
    run(&mut c, "deleteNclothCacheFramesSetup(\"aztekBoxColumn\", 0);");
    run(&mut c, "deleteNclothCacheFramesEnabling();");
    run(&mut c, "deleteNclothCacheFramesCallback(\"aztekBoxColumn\", 0);");
    assert_eq!(int(&mut c, "optionVar -query deleteNclothCacheFramesTimeRange;"), 1);
    run(&mut c, "performDeleteNclothCacheFrames(0);");
    run(&mut c, "performDeleteNclothCacheFrames(1);");
}

#[test]
fn character_map_and_sculpting_export() {
    let mut c = core();
    ok(&mut c, "source performExportCharacterMap; source performExportSelectedToMudbox;");
    run(&mut c, "characterMapSetup(\"aztekBoxColumn\", 0);");
    assert_eq!(int(&mut c, "optionVar -query characterMapMethod;"), 3);
    run(&mut c, "characterMapCallback(\"aztekBoxColumn\", 0);");
    assert!(truthy(&mut c, "optionVar -exists characterMapMethod;"));
    run(&mut c, "characterMapOptions();");
    assert_eq!(int(&mut c, "performExportCharacterMap(0);"), 0);
    run(&mut c, "performExportCharacterMap(1);");
    run(&mut c, "exportSelectedToMudboxSetup(\"aztekBoxColumn\", 0);");
    run(&mut c, "exportSelectedToMudboxCallback(\"aztekBoxColumn\", 0);");
    run(&mut c, "doPerformExportSelectedToMudbox();");
    assert!(truthy(&mut c, "optionVar -exists exportSelectedToMudboxRequest;"));
    run(&mut c, "performExportSelectedToMudbox(0);");
    run(&mut c, "performExportSelectedToMudbox(1);");
}

#[test]
fn extend_grid_and_file_actions() {
    let mut c = core();
    ok(&mut c, "source performExtendCosCurve; source performGridOptions; source performFileAction;");
    run(&mut c, "extendCosCurveSetup(\"aztekBoxColumn\", 0, \"\");");
    run(&mut c, "extendCosCurveCallback(\"aztekBoxColumn\", 0, \"\");");
    run(&mut c, "checkBoxGrp joinWidget; radioButtonGrp -numberOfRadioButtons 1 -label1 \"One\" methodWidget; radioButtonGrp -numberOfRadioButtons 3 -label1 \"One\" -label2 \"Two\" -label3 \"Three\" endWidget; checkBoxGrp knotsWidget; checkBoxGrp originalsWidget;");
    run(&mut c, "extendCosCurveEnableBoth(\"joinWidget\", \"methodWidget\", \"endWidget\", \"knotsWidget\", \"originalsWidget\", 1);");
    run(&mut c, "extendCosCurveEnableBoth(\"joinWidget\", \"methodWidget\", \"endWidget\", \"knotsWidget\", \"originalsWidget\", 0);");
    run(&mut c, "performExtendCosCurve(0, \"\");");
    run(&mut c, "performExtendCosCurve(1, \"\");");
    run(&mut c, "gridSetup(\"aztekBoxColumn\", 0);");
    run(&mut c, "gridCallback(\"aztekBoxColumn\", 0);");
    assert_eq!(int(&mut c, "optionVar -query gridDivisions;"), 10);
    run(&mut c, "performGridOptions(0);");
    run(&mut c, "performGridOptions(1);");
    run(&mut c, "updateUnitsForGridOptions(\"aztekBoxWindow\");");
    assert_eq!(int(&mut c, "areAllSelectedNodesReferenced();"), 0);
    fails(&mut c, "findRefNodeForExpEdits();", "Select a referenced node");
    assert_eq!(text(&mut c, "handleNamespaceBeforeFileAction();"), "");
    assert_eq!(int(&mut c, "performFileAction(\"\", 0, \"mayaBinary\");"), 0);
    run(&mut c, "performFileAction(\"temp.mb\", 2, \"mayaBinary\");");
}

#[test]
fn import_clip_skin_and_interpolator_boxes() {
    let mut c = core();
    ok(&mut c, "source performImportClipToChar; source performImportSkinMap; source performInterpolatorAdd; source performInterpolatorCreateGroup;");
    run(&mut c, "ImportClipToCharSetup(\"aztekBoxColumn\", 0);");
    run(&mut c, "ImportClipToCharCallback(\"aztekBoxColumn\", 0);");
    assert!(truthy(&mut c, "optionVar -exists ImportClipToTimeline;"));
    run(&mut c, "ImportClipToCharOptions();");
    run(&mut c, "performImportClipToChar(0);");
    run(&mut c, "importSkinMapSetup(\"aztekBoxColumn\", 0);");
    run(&mut c, "importSkinMapCallback(\"aztekBoxColumn\", 0);");
    assert_eq!(int(&mut c, "optionVar -query importSkinMapNormalize;"), 1);
    run(&mut c, "importSkinMapOptions();");
    run(&mut c, "performImportSkinMap(0);");
    run(&mut c, "interpolatorAddSetup(\"aztekBoxColumn\", 0);");
    run(&mut c, "interpolatorAddCallback(\"aztekBoxColumn\", 0);");
    assert_eq!(int(&mut c, "optionVar -query interpolatorAddNeutralPoses;"), 1);
    assert_eq!(text(&mut c, "assembleInterpolatorAddCmd();"), "performInterpolatorAdd 0");
    run(&mut c, "performInterpolatorAdd(0);");
    run(&mut c, "performInterpolatorAdd(1);");
    assert_eq!(int(&mut c, "unusedPoseInterpolatorDirectoryIndex();"), 0);
    assert_eq!(text(&mut c, "unusedPoseInterpolatorDirectoryName(\"0\");"), "Group0");
    run(&mut c, "setPoseInterpolatorDirectoryChildren(\"0\", {\"a\", \"b\"});");
    assert_eq!(text(&mut c, "optionVar -query poseInterpolatorDirectory0;"), "a,b");
    run(&mut c, "performInterpolatorCreateGroup({});");
}

#[test]
fn layer_light_paste_and_uv_boxes() {
    let mut c = core();
    ok(&mut c, "source performLayer; source performLightPoints; source performPasteClip; source performPixelSnapOptions; source performPolyDistributeUVs;");
    run(&mut c, "layerSamples(\"aztekBoxColumn\", 0);");
    run(&mut c, "layerCallback(\"aztekBoxColumn\", 0);");
    assert_eq!(int(&mut c, "optionVar -query layerSamples;"), 1);
    run(&mut c, "performLayer(0);");
    run(&mut c, "performLayer(1);");
    run(&mut c, "createLayerTabUI(\"aztekBoxTabs\");");
    run(&mut c, "fltLightPointsSetup(\"aztekBoxColumn\", 0);");
    run(&mut c, "fltLightPointsCallback(\"aztekBoxColumn\", 0);");
    assert_eq!(int(&mut c, "optionVar -query OFLP_NumberOfLightPoints;"), 2);
    run(&mut c, "performLightPoints(0);");
    assert_eq!(int(&mut c, "optionVar -query performLightPointsLast;"), 2);
    run(&mut c, "lightPointsUpdateType(\"\");");
    run(&mut c, "performLightPoints(1);");
    run(&mut c, "pasteClipSetup(\"aztekBoxColumn\", 0);");
    run(&mut c, "pasteClipCallback(\"aztekBoxColumn\", 0);");
    assert!(truthy(&mut c, "optionVar -exists pasteClipMethod;"));
    run(&mut c, "pasteClipOptions();");
    run(&mut c, "performPasteClip(0);");
    run(&mut c, "performPasteClip(1);");
    run(&mut c, "pixelSnapOptionsSetup(\"aztekBoxColumn\", 0);");
    run(&mut c, "pixelSnapOptionsCallback(\"aztekBoxColumn\", 0);");
    run(&mut c, "pixelSnapOptionsRefresh(\"aztekBoxColumn\");");
    run(&mut c, "performPixelSnapOptions(0);");
    run(&mut c, "performPixelSnapOptions(1);");
    run(&mut c, "DistributeUVsSetup(\"aztekBoxColumn\", 0);");
    run(&mut c, "DistributeUVsDistancePresets();");
    run(&mut c, "DistributeUVsCallback(\"aztekBoxColumn\", 0);");
    assert_eq!(int(&mut c, "optionVar -query distributeUVDistanceOption;"), 1);
    run(&mut c, "performPolyDistributeUVs(0);");
    run(&mut c, "performPolyDistributeUVs(1);");
}

#[test]
fn batch_check() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/batch/mel_perform_option_boxes.mel");
    let args: Vec<String> = ["aztek", "--batch", "--script", path].iter().map(|s| s.to_string()).collect();
    assert_eq!(aztek_host::batch_run(&args), 0);
}
