//! Issue 1913: the UV, reflection, soft-mod and performance option sheets.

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

#[test]
fn the_move_uv_shell_sheet_reads_and_writes_its_context() {
    let mut c = Core::new();
    ok(&mut c, "source texMoveUVShellValues; window texShellWindow; columnLayout texShellColumn; checkBoxGrp textureMoveShellMaskButton; floatSliderGrp textureMoveShellSpacing; intSliderGrp textureMoveIteration; toolPropertyWindow -e -location texShellWindow;");
    let context = ok(&mut c, "texMoveUVShellContext");
    ok(&mut c, &format!("texMoveUVShellValues(\"{}\");", context.as_str().unwrap()));
    assert_eq!(ok(&mut c, "checkBoxGrp -exists textureMoveShellMaskButton;"), json!(true));
    assert_eq!(ok(&mut c, "floatSliderGrp -exists textureMoveShellSpacing;"), json!(true));
    ok(&mut c, &format!("texMoveShellMaskButtonCB(\"texShellWindow\", \"{}\");", context.as_str().unwrap()));
    assert_eq!(ok(&mut c, "floatSliderGrp -q -enable textureMoveShellSpacing;"), json!(false));
    ok(&mut c, "checkBoxGrp -e -value1 true textureMoveShellMaskButton;", );
    ok(&mut c, &format!("texMoveShellMaskButtonCB(\"texShellWindow\", \"{}\");", context.as_str().unwrap()));
    assert_eq!(ok(&mut c, "floatSliderGrp -q -enable textureMoveShellSpacing;"), json!(true));
    ok(&mut c, "floatSliderGrp -e -value 0.25 textureMoveShellSpacing; intSliderGrp -e -value 3 textureMoveIteration;");
    ok(&mut c, &format!("texMoveShellSpacingCB(\"texShellWindow\", \"{}\"); texMoveIterationCB(\"texShellWindow\", \"{}\");", context.as_str().unwrap(), context.as_str().unwrap()));
}

#[test]
fn reflection_modes_and_menus_switch_the_symmetry() {
    let mut c = Core::new();
    ok(&mut c, "source reflectionProperties; window reflectionWindow; popupMenu reflectionMenu;");
    ok(&mut c, "reflectionSetMode(\"objectx\");");
    assert_eq!(ok(&mut c, "symmetricModelling -q -about;"), json!("object"));
    assert_eq!(ok(&mut c, "symmetricModelling -q -axis;"), json!("x"));
    assert!(ok(&mut c, "symmetricModelling -q -symmetry;").as_bool().unwrap_or(false));
    ok(&mut c, "reflectionSetMode(\"worldy\");");
    assert_eq!(ok(&mut c, "symmetricModelling -q -about;"), json!("world"));
    assert_eq!(ok(&mut c, "symmetricModelling -q -axis;"), json!("y"));
    ok(&mut c, "reflectionToggle();");
    assert!(!ok(&mut c, "symmetricModelling -q -symmetry;").as_bool().unwrap_or(true));
    ok(&mut c, "reflectionSetMode(\"objectz\"); reflectionBuildMenu(\"reflectionMenu\");");
    assert_eq!(int(&mut c, "popupMenu -q -numberOfItems reflectionMenu;"), 8);
    ok(&mut c, "window reflectionSheet; toolPropertyWindow -e -location reflectionSheet;");
    ok(&mut c, "reflectionProperties(0, 0);");
    assert_eq!(ok(&mut c, "floatSliderGrp -exists CommonReflectionOptionsTol_FS;"), json!(true));
    assert_eq!(ok(&mut c, "checkBoxGrp -exists CommonReflectionOptionsSeam_CB;"), json!(true));
    ok(&mut c, "reflectionProperties(0, 1);");
}

#[test]
fn preset_files_are_found_and_become_a_menu() {
    let mut c = Core::new();
    let dir = "/tmp/aztek_issue1913_presets";
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(format!("{dir}/softPreset.mel"), "// preset\n").unwrap();
    std::fs::write(format!("{dir}/readme.txt"), "not a preset\n").unwrap();
    ok(&mut c, "source presetMenuForDir; window presetWindow; menu presetMenuParent;");
    ok(&mut c, &format!("global string $presetFiles[] = {{}}; global int $presetItems = 0; getPresetFiles($presetFiles, \"{dir}\");"));
    assert_eq!(int(&mut c, "size($presetFiles);"), 2);
    ok(&mut c, &format!("global int $presetUsed[] = {{0}}; $presetItems = presetMenuForDir($presetUsed, \"{dir}\", \"polyCube1\", 0, \"\", \"\");"));
    assert_eq!(int(&mut c, "eval(\"$presetItems\");"), 1);
    assert_eq!(int(&mut c, "popupMenu -q -numberOfItems presetMenuParent;"), 1);
    ok(&mut c, "window presetApplyWindow; polyCube -n presetBox; applyPresetToNode(\"presetBox\", \"\", \"\", \"missingPreset\", 1.0); applyPresetToSelectedNodes(\"presetBox\", \"\", \"\", \"missingPreset\", 1.0);");
}

#[test]
fn the_soft_mod_sheet_follows_the_stored_preferences() {
    let mut c = Core::new();
    ok(&mut c, "source softModValues; window softModWin; columnLayout softMod; frameLayout softModFrame; columnLayout softModCtrlOptions; floatSliderGrp softModCtrlFloatRadius; optionMenuGrp softModCtrlFalloffMode; checkBoxGrp softModCtrlFalloffIn; checkBoxGrp softModColorFeedback; checkBoxGrp softModCtrlPreserveHistory; checkBoxGrp softModCtrlFalloffMasking; checkBoxGrp softModCtrlFalloffAroundSelection; gradientControlNoAttr softModFalloffRamp; toolPropertyWindow -e -location softModWin;");
    ok(&mut c, "optionVar -floatValue softModFalloffRadius 7.5; optionVar -intValue softModFalloffMasking 1; optionVar -intValue softModFalloffMode 2;");
    ok(&mut c, "softModValues(\"softModContext\");");
    assert_eq!(ok(&mut c, "floatSliderGrp -q -value softModCtrlFloatRadius;"), json!(7.5));
    assert_eq!(ok(&mut c, "checkBoxGrp -q -value1 softModCtrlFalloffMasking;").as_bool(), Some(true));
    ok(&mut c, "softModColorFeedback(1); setSoftModFalloffMode(\"plane\");");
    ok(&mut c, "softModToolReset();");
}

#[test]
fn the_performance_window_builds_and_writes_its_options() {
    let mut c = Core::new();
    ok(&mut c, "source performanceSettingsWin;");
    ok(&mut c, "performanceSettingsWin();");
    assert_eq!(ok(&mut c, "window -exists performanceSettingsWin;"), json!(true));
    assert_eq!(ok(&mut c, "radioButtonGrp -exists refreshRBG;"), json!(true));
    assert_eq!(ok(&mut c, "radioButtonGrp -exists stitchGroup;"), json!(true));
    assert_eq!(ok(&mut c, "optionMenuGrp -exists clusterResMenuGrp;"), json!(true));
    ok(&mut c, "radioButtonGrp -e -select 2 stitchGroup; performanceSettingsRadioCallback(\"stitchGroup\", \"-disableStitch\");");
    assert_eq!(ok(&mut c, "optionVar -q performanceSettingStitchSurfaces;"), json!("1"));
    ok(&mut c, "optionMenuGrp -e -select 2 latticeResMenuGrp; performanceSettingsMenuCallback(\"latticeResMenuGrp\", \"-latticeResolution\");");
    assert_eq!(ok(&mut c, "optionVar -q performanceSettingGlobalLatticeResolution;"), json!(0.01));
    ok(&mut c, "performanceSettingsWinUpdate(\"perfCol\");");
}

#[test]
fn the_tweak_uv_options_build_and_report_their_snap_size() {
    let mut c = Core::new();
    ok(&mut c, "source performTweakUVOptions; window tweakWin; columnLayout tweakColumn; floatSliderGrp txTweakToolSnap; texTweakUVContext -name texTweakContext;");
    let command = ok(&mut c, "performTweakUVOptions(2);");
    assert!(command.as_str().unwrap_or("").contains("texTweakUVContext -edit -tolerance"), "{command}");
    ok(&mut c, "txTweakUVToolSetup(\"tweakWin\", 0);");
    assert_eq!(ok(&mut c, "floatSliderGrp -exists txTweakToolSnap;"), json!(true));
    ok(&mut c, "floatSliderGrp -e -value 4 txTweakToolSnap; txTweakUVToolCallback(\"tweakWin\", 1); txTweakUVToolRefresh(\"tweakWin\");");
}

#[test]
fn the_uv_distortion_and_wireframe_sheets_report_commands() {
    let mut c = Core::new();
    ok(&mut c, "source performUVDistortionOptions; source performUVWireframeOptions; window uvWin; columnLayout uvColumn; radioButtonGrp uvDistortionModeOption; floatSliderGrp uvDistortionAlpha; checkBoxGrp uvDistortionActiveSelectionOnTop; colorSliderGrp uvWireframeObjectColor; floatSliderGrp uvWireframeObjectAlpha; colorSliderGrp uvWireframeComponentColor; floatSliderGrp uvWireframeComponentAlpha;");
    let distortion = ok(&mut c, "performUVDistortionOptions(2);");
    assert!(distortion.as_str().unwrap_or("").starts_with("textureWindow -edit -distortionPerObject"), "{distortion}");
    ok(&mut c, "uvDistortionOptionsCallback(\"uvColumn\", 0); uvDistortionOptionsSetup(\"uvColumn\", 1);");
    let wire = ok(&mut c, "performUVWireframeOptions(2);");
    assert!(wire.as_str().unwrap_or("").starts_with("textureWindow -edit -wireframeObjectColor"), "{wire}");
    ok(&mut c, "uvWireframeOptionsCallback(\"uvColumn\", 0); uvWireframeOptionsSetup(\"uvColumn\", 1);");
}
