//! The UV, hair, volume, preset and utility option-box batch: every file loads, every procedure runs, and the
//! setups, callbacks and actions keep their option variables.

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

fn run(c: &mut Core, src: &str) {
    let v = c.mel(src);
    let errors: Vec<String> = c.take_log().as_array().unwrap().iter()
        .filter(|l| l["kind"] == 2).map(|l| l["text"].as_str().unwrap_or("").to_string()).collect();
    assert!(errors.is_empty(), "{src}: {errors:?} ({v})");
}

fn core() -> Core {
    let mut c = Core::new();
    ok(&mut c, "window aztekUvWindow; columnLayout aztekUvColumn;");
    ok(&mut c, "tabLayout aztekUvTabs; columnLayout; setParent ..;");
    ok(&mut c, "polyCube -n testCube;");
    ok(&mut c, "popupMenu aztekMenu;");
    c
}

fn rows() -> Vec<String> {
    include_str!("../../../parity/mel_procs.tsv")
        .lines().filter(|l| l.contains("procs_uv_hair_option_boxes.rs")).map(str::to_owned).collect()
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
fn hair_and_tweak_boxes() {
    let mut c = core();
    ok(&mut c, "source performTransplantHair; source performTweakUVOptions;");
    run(&mut c, "performTransplantHairSetup(\"aztekUvColumn\", 0);");
    run(&mut c, "updateHSTPlaceMenu();");
    run(&mut c, "performTransplantHairCallback(\"aztekUvColumn\", 0);");
    assert_eq!(int(&mut c, "optionVar -query transplantHairMethod;"), 2);
    run(&mut c, "performTransplantHair(0);");
    assert!(truthy(&mut c, "optionVar -exists performTransplantHairRequest;"));
    run(&mut c, "performTransplantHair(1);");
    run(&mut c, "txTweakUVToolSetup(\"aztekUvColumn\", 0);");
    run(&mut c, "txTweakUVToolRefresh(\"aztekUvColumn\");");
    run(&mut c, "txTweakUVToolCallback(\"aztekUvColumn\", 0);");
    run(&mut c, "performTweakUVOptions(0);");
    run(&mut c, "performTweakUVOptions(1);");
}

#[test]
fn uv_display_boxes() {
    let mut c = core();
    ok(&mut c, "source performUVDistortionOptions; source performUVWireframeOptions;");
    run(&mut c, "uvDistortionOptionsSetup(\"aztekUvColumn\", 0);");
    run(&mut c, "uvDistortionOptionsCallback(\"aztekUvColumn\", 0);");
    run(&mut c, "uvDistortionOptionsRefresh(\"aztekUvColumn\");");
    run(&mut c, "performUVDistortionOptions(0);");
    run(&mut c, "performUVDistortionOptions(1);");
    run(&mut c, "uvWireframeOptionsSetup(\"aztekUvColumn\", 0);");
    run(&mut c, "uvWireframeOptionsCallback(\"aztekUvColumn\", 0);");
    run(&mut c, "uvWireframeOptionsRefresh(\"aztekUvColumn\");");
    run(&mut c, "performUVWireframeOptions(0);");
    run(&mut c, "performUVWireframeOptions(1);");
}

#[test]
fn volume_and_performance_boxes() {
    let mut c = core();
    ok(&mut c, "source performVolumeBind; source performVolumeLight; source performanceSettingsWin;");
    run(&mut c, "volumeBindSetup(\"aztekUvColumn\", 0);");
    run(&mut c, "volumeBindCallback(\"aztekUvColumn\", 0);");
    assert_eq!(int(&mut c, "optionVar -query bindVolTo;"), 1);
    run(&mut c, "performVolumeBind(0); performVolumeBind(1); volumBindOptions();");
    run(&mut c, "createVolumeLightTabUI(\"aztekUvTabs\");");
    run(&mut c, "volumeLightSetup(\"aztekUvColumn\", 0);");
    run(&mut c, "volumeLightCallback(\"aztekUvColumn\", 0);");
    run(&mut c, "performVolumeLight(0);");
    assert!(truthy(&mut c, "optionVar -exists performVolumeLightRequest;"));
    run(&mut c, "performVolumeLight(1);");
    run(&mut c, "performanceSettingsWin();");
    assert!(truthy(&mut c, "window -exists performanceSettingsWindow;"));
    run(&mut c, "performanceSettingsWinUpdate(\"\");");
    run(&mut c, "performanceSettingsRadioCallback(\"performanceStitchRadio\", \"-disableStitch\");");
    run(&mut c, "performanceSettingsMenuCallback(\"performanceStitchRadio\", \"-disableStitch\");");
}

#[test]
fn soft_edge_presets_and_windows() {
    let mut c = core();
    ok(&mut c, "source polySoftEdgeWin; source presetMenuForDir; source reflectionProperties;");
    run(&mut c, "polySoftEdgeReset();");
    assert_eq!(ok(&mut c, "optionVar -query polySoftEdge;").as_f64(), Some(30.0));
    run(&mut c, "setPolySoftEdge(45.0);");
    assert_eq!(ok(&mut c, "optionVar -query polySoftEdge;").as_f64(), Some(45.0));
    run(&mut c, "floatSliderGrp polySoftEdgeTemp; setPolySoftEdgeCallback(\"polySoftEdgeTemp\");");
    run(&mut c, "polySoftEdgeWin();");
    ok(&mut c, "string $files[] = {};");
    assert_eq!(int(&mut c, "getPresetFiles($files, \"/no/such/dir\");"), 0);
    ok(&mut c, "int $counts[] = {};");
    assert_eq!(int(&mut c, "presetMenuForDir($counts, \"/no/such/dir\", \"testCube\", 0, \"\", \"\");"), 0);
    run(&mut c, "applyPresetToNode(\"testCube\", \"\", \"\", \"preset\", 1.0);");
    run(&mut c, "applyPresetToSelectedNodes(\"testCube\", \"\", \"\", \"preset\", 1.0);");
    run(&mut c, "reflectionSetMode(\"none\");");
    assert_eq!(ok(&mut c, "optionVar -query reflectionMode;").as_str(), Some("none"));
    run(&mut c, "reflectionToggle();");
    run(&mut c, "popupMenu -edit -deleteAllItems aztekMenu; reflectionBuildMenu(\"aztekMenu\");");
    assert!(int(&mut c, "popupMenu -query -numberOfItems aztekMenu;") > 5);
}

#[test]
fn preset_save_image_and_values() {
    let mut c = core();
    ok(&mut c, "source saveAttrPresetWin; source saveImageOptBox; source sculptKeyValues; source softModValues; source startAttrPreset; source texMoveUVShellValues;");
    run(&mut c, "saveAttrPresetWin(\"testCube\");");
    run(&mut c, "updateSaveAttrPresetWin();");
    run(&mut c, "psWinSavePreset();");
    assert!(truthy(&mut c, "optionVar -exists saveAttrPresetWinRequest;"));
    run(&mut c, "attrPresetWinCallback();");
    run(&mut c, "saveImageOptionsCreate(\"aztekUvColumn\");");
    run(&mut c, "setRenderViewSaveMode(\"aztekUvColumn\");");
    run(&mut c, "resetRenderViewSaveMode(\"aztekUvColumn\");");
    run(&mut c, "saveImageOptBox();");
    run(&mut c, "floatSliderGrp sculptKeyBrushSize; floatSliderGrp sculptKeyBrushStrength; checkBoxGrp sculptKeyAffectsTime;");
    run(&mut c, "sculptKeyValues(\"sculptKeyContext\");");
    run(&mut c, "sculptKeysSizeChange(\"aztekUvColumn\", \"sculptKeyContext\");");
    run(&mut c, "sculptKeysStrengthChange(\"aztekUvColumn\", \"sculptKeyContext\");");
    run(&mut c, "sculptKeyAffectsTimeChanged(\"aztekUvColumn\", \"sculptKeyContext\");");
    run(&mut c, "setSoftModFalloffMode(\"Surface\");");
    assert_eq!(int(&mut c, "optionVar -query softModFalloffMode;"), 1);
    run(&mut c, "softModColorFeedback(1);");
    run(&mut c, "softModToolReset();");
    run(&mut c, "softModValues(\"softModContext\");");
    run(&mut c, "startAttrPreset(\"testCube\");");
    run(&mut c, "blendAttr(\"translateX\", 2.0);");
    run(&mut c, "blendAttrStr(\"notes\", \"from a preset\");");
    run(&mut c, "endAttrPreset();");
    run(&mut c, "checkBoxGrp textureMoveShellMaskButton; floatSliderGrp textureMoveShellSpacing; intSliderGrp textureMoveIteration;");
    run(&mut c, "texMoveUVShellValues(\"texMoveUVShellContext\");");
    run(&mut c, "texMoveShellMaskButtonCB(\"aztekUvColumn\", \"texMoveUVShellContext\");");
    run(&mut c, "texMoveShellSpacingCB(\"aztekUvColumn\", \"texMoveUVShellContext\");");
    run(&mut c, "texMoveIterationCB(\"aztekUvColumn\", \"texMoveUVShellContext\");");
}

#[test]
fn batch_check() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/batch/mel_uv_hair_option_boxes.mel");
    let args: Vec<String> = ["aztek", "--batch", "--script", path].iter().map(|s| s.to_string()).collect();
    assert_eq!(aztek_host::batch_run(&args), 0);
}
