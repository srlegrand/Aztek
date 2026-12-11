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

#[test]
fn the_poly_soft_edge_window_applies_its_angle() {
    let mut c = Core::new();
    ok(&mut c, "source getOptionBox; source polySoftEdgeWin;");
    ok(&mut c, "polyCube -n softBox; select softBox;");
    ok(&mut c, "polySoftEdgeWin();");
    assert_eq!(ok(&mut c, "window -exists OptionBoxWindow;"), json!(true));
    assert_eq!(ok(&mut c, "floatSliderGrp -exists polySoftEdgeFltSlider;"), json!(true));
    ok(&mut c, "floatSliderGrp -e -value 45 polySoftEdgeFltSlider; setPolySoftEdgeCallback(\"polySoftEdgeFltSlider\");");
    assert_eq!(ok(&mut c, "optionVar -q polySoftEdge;"), json!(45.0));
    let history = strs(&mut c, "`listHistory softBox`;");
    assert!(history.iter().any(|n| n.starts_with("polySoftEdge")), "{history:?}");
    ok(&mut c, "polySoftEdgeReset();");
    assert_eq!(ok(&mut c, "optionVar -q polySoftEdge;"), json!(30.0));
    ok(&mut c, "hideOptionBoxNow();");
    assert_eq!(ok(&mut c, "window -exists OptionBoxWindow;"), json!(false));
}

#[test]
fn the_save_image_option_box_writes_the_render_view_mode() {
    let mut c = Core::new();
    ok(&mut c, "source getOptionBox; source saveImageOptBox;");
    ok(&mut c, "saveImageOptBox();");
    assert_eq!(ok(&mut c, "window -exists OptionBoxWindow;"), json!(true));
    assert_eq!(ok(&mut c, "radioButtonGrp -exists renderViewSaveModeRadio;"), json!(true));
    assert_eq!(ok(&mut c, "radioButtonGrp -exists renderViewSaveModeRadio3;"), json!(true));
    ok(&mut c, "radioButtonGrp -e -select 1 renderViewSaveModeRadio2; setRenderViewSaveMode(`getOptionBox`);");
    assert_eq!(ok(&mut c, "optionVar -q renderViewSaveMode;"), json!(1));
    ok(&mut c, "resetRenderViewSaveMode(`getOptionBox`);");
    assert_eq!(ok(&mut c, "optionVar -q renderViewSaveMode;"), json!(0));
    assert_eq!(ok(&mut c, "radioButtonGrp -q -select renderViewSaveModeRadio;"), json!(1));
    ok(&mut c, "hideOptionBoxNow();");
}

#[test]
fn the_volume_bind_sheet_assembles_the_skin_cluster_command() {
    let mut c = Core::new();
    ok(&mut c, "source getOptionBox; source canAddMultiSkinClustersDialog; source performVolumeBind;");
    ok(&mut c, "window vbWin; columnLayout vbCol; optionMenuGrp bindVolTo; menuItem; menuItem; menuItem; optionMenuGrp bindVolMethod; menuItem; menuItem; radioButtonGrp -nrb 2 bindVolIncludeMethod; floatSliderGrp bindVolMinWeight; optionMenuGrp bindVolType; menuItem; menuItem; optionMenuGrp bindVolSkinMethod; menuItem; menuItem; menuItem; intSliderGrp bindVolMaxInfl; checkBoxGrp bindVolObeyMaxInfl; checkBoxGrp bindVolIncludeHiddenSelections;");
    ok(&mut c, "volumeBindSetup(\"vbCol\", 0);");
    ok(&mut c, "optionMenuGrp -e -sl 2 bindVolTo; optionMenuGrp -e -sl 2 bindVolMethod; optionMenuGrp -e -sl 2 bindVolType; optionMenuGrp -e -sl 1 bindVolSkinMethod; radioButtonGrp -e -sl 2 bindVolIncludeMethod; floatSliderGrp -e -value 0.5 bindVolMinWeight; intSliderGrp -e -value 3 bindVolMaxInfl;");
    ok(&mut c, "volumeBindCallback(\"vbCol\", 0);");
    assert_eq!(ok(&mut c, "optionVar -q bindVolMinWeight;"), json!(0.5));
    assert_eq!(ok(&mut c, "optionVar -q bindVolTo;"), json!(2));
    let command = ok(&mut c, "performVolumeBind(2);");
    let command = command.as_str().unwrap_or("");
    assert!(command.starts_with("skinCluster"), "{command}");
    assert!(command.contains("-volumeBind 0.5"), "{command}");
    assert!(command.contains("-toSelectedBones"), "{command}");
    assert!(command.contains("-volumeType 2"), "{command}");
    assert!(command.contains("-mi 3"), "{command}");
}

#[test]
fn the_volume_light_sheet_creates_the_light_from_its_values() {
    let mut c = Core::new();
    ok(&mut c, "source getOptionBox; source defaultVolumeLight; source performVolumeLight;");
    ok(&mut c, "window vlWin; tabLayout vlTabs; columnLayout -adj true; setParent ..; tabLayout -e vlTabs;");
    ok(&mut c, "createVolumeLightTabUI(\"vlTabs\");");
    assert_eq!(ok(&mut c, "floatSliderGrp -exists volumeLightIntensity;"), json!(true));
    assert_eq!(ok(&mut c, "colorSliderGrp -exists volumeLightColor;"), json!(true));
    assert_eq!(ok(&mut c, "checkBoxGrp -exists volumeLightShadows;"), json!(true));
    ok(&mut c, "floatSliderGrp -e -value 2.5 volumeLightIntensity; colorSliderGrp -e -rgb 0.2 0.3 0.4 volumeLightColor; checkBoxGrp -e -value1 true volumeLightShadows;");
    ok(&mut c, "volumeLightCallback(\"vlTabs\", 0);");
    let command = ok(&mut c, "performVolumeLight(2);");
    assert!(command.as_str().unwrap_or("").starts_with("defaultVolumeLight(2.5, 0.2,0.3,0.4"), "{command}");
    ok(&mut c, "performVolumeLight(0);");
    let lights = strs(&mut c, "`ls -type volumeLight`;");
    assert_eq!(lights.len(), 1, "{lights:?}");
    ok(&mut c, "string $lights[] = `ls -type volumeLight`;");
    assert_eq!(ok(&mut c, "getAttr ($lights[0] + \".intensity\");"), json!(2.5));
    assert_eq!(ok(&mut c, "getAttr ($lights[0] + \".useDepthMapShadows\");"), json!(true));
}

#[test]
fn attribute_presets_are_created_saved_and_blended() {
    let mut c = Core::new();
    ok(&mut c, "source validNodeTypeAttrForCurrentPreset; source validAttrForCurrentPreset; source setNodeDefaultsForOldPresets; source saveAttrPreset; source startAttrPreset;");
    ok(&mut c, "polyCube -n presetBox; setAttr presetBox.translateX 4.5;");
    let text = ok(&mut c, "createAttrPreset(\"presetBox\");");
    let text = text.as_str().unwrap_or("");
    assert!(text.contains("startAttrPreset( \"transform\" )"), "{text}");
    assert!(text.contains("blendAttr"), "{text}");
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_micros();
    let name = format!("aztekProbe1913_{stamp}");
    let path = ok(&mut c, &format!("saveAttrPreset(\"presetBox\", \"{name}\", 1);"));
    let path = path.as_str().unwrap_or("").to_string();
    assert!(path.ends_with(&format!("/transform/{name}.mel")), "{path}");
    let saved = std::fs::read_to_string(&path).unwrap();
    assert!(saved.contains("blendAttr"), "{saved}");
    ok(&mut c, "global string $gAEAttrPresetCurrentTarget = \"presetBox\"; global float $gAEAttrPresetBlend = 1.0;");
    ok(&mut c, "startAttrPreset(\"transform\"); blendAttr(\"translateX\", 9.0); endAttrPreset();");
    assert_eq!(ok(&mut c, "getAttr presetBox.translateX;"), json!(9.0));
    ok(&mut c, "addAttr -dt \"string\" -ln \"notes\" -sn \"nts\" presetBox; blendAttrStr(\"notes\", \"hello\");");
    assert_eq!(ok(&mut c, "getAttr presetBox.notes;"), json!("hello"));
    assert_eq!(ok(&mut c, "container -q -isContainer presetBox;"), json!(false));
    let _ = std::fs::remove_file(path);
}

#[test]
fn the_save_attribute_preset_window_names_and_saves_the_node() {
    let mut c = Core::new();
    ok(&mut c, "source saveAttrPreset; source startAttrPreset; source saveAttrPresetWin;");
    ok(&mut c, "polyCube -n presetBox; window presetWin; columnLayout presetCol; textFieldGrp presetNameField;");
    ok(&mut c, "global string $gTmpAttrPresetNameField = \"presetNameField\"; global string $gTmpAttrPresetNodeName = \"presetBox\";");
    ok(&mut c, "saveAttrPresetWin(\"presetBox\");");
    assert_eq!(ok(&mut c, "window -exists attrPresetWin;"), json!(true));
    assert_eq!(ok(&mut c, "textFieldGrp -q -text presetNameField;"), json!("presetBox"));
    ok(&mut c, "psWinSavePreset();");
    let prefs = ok(&mut c, "internalVar -userPrefDir;");
    let root = prefs.as_str().unwrap_or("").replace("/prefs", "");
    let path = format!("{}/presets/attrPresets/transform/presetBox.mel", root.trim_end_matches('/')).replace("//", "/");
    assert!(std::path::Path::new(&path).exists(), "{path}");
    let _ = std::fs::remove_file(path);
}

#[test]
fn the_sculpt_key_sheet_reads_and_writes_its_context() {
    let mut c = Core::new();
    ok(&mut c, "source toolPropertyWindow1; source sculptKeyValues; window sculptWin; columnLayout sculptKey; toolPropertyWindow -e -location sculptWin; floatSliderGrp sculptKeyBrushSize; floatSliderGrp sculptKeyBrushStrength; checkBoxGrp sculptKeyAffectsTime; frameLayout sculptKeyFalloffSettings;");
    let context = ok(&mut c, "sculptKeyCtx -mode 0 -radius 2.0 -strength 3.0 -affectsTime 1;");
    let context = context.as_str().unwrap_or("");
    ok(&mut c, &format!("sculptKeyValues(\"{context}\");"));
    assert_eq!(ok(&mut c, "floatSliderGrp -q -value sculptKeyBrushSize;"), json!(2.0));
    assert_eq!(ok(&mut c, "floatSliderGrp -q -value sculptKeyBrushStrength;"), json!(3.0));
    assert_eq!(ok(&mut c, "checkBoxGrp -q -value1 sculptKeyAffectsTime;"), json!(true));
    ok(&mut c, &format!("floatSliderGrp -e -value 5.0 sculptKeyBrushSize; sculptKeysSizeChange(\"sculptWin\", \"{context}\");"));
    assert_eq!(ok(&mut c, &format!("sculptKeyCtx -q -radius {context};")), json!(5.0));
    ok(&mut c, &format!("floatSliderGrp -e -value 7.0 sculptKeyBrushStrength; sculptKeysStrengthChange(\"sculptWin\", \"{context}\");"));
    assert_eq!(ok(&mut c, &format!("sculptKeyCtx -q -strength {context};")), json!(7.0));
    ok(&mut c, &format!("checkBoxGrp -e -value1 false sculptKeyAffectsTime; sculptKeyAffectsTimeChanged(\"sculptWin\", \"{context}\");"));
    assert_eq!(ok(&mut c, &format!("sculptKeyCtx -q -affectsTime {context};")), json!(false));
}
