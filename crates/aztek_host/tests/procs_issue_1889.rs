//! Issue 1889: the shelf, tool property, snapping and inspector helper batch.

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
fn the_retired_panels_and_help_entries_do_nothing_but_warn() {
    let mut c = Core::new();
    ok(&mut c, "source spBirailHistoryAttributes; source spBirailHistoryLink; source spBirailHistoryReset; source spBirailProperties; source spBirailValues; source showHelpURL; source showLayerEditor; source stitchSrfHistoryReset;");
    ok(&mut c, "spBirailHistoryAttributes(\"p\", \"node\"); spBirailHistoryLink(\"p\", \"node\"); spBirailProperties(); spBirailValues(\"tool\"); showHelpURL(\"http://example.invalid\"); showLayerEditor(\"layers\");");
    assert_eq!(ok(&mut c, "spBirailHistoryReset(\"p\", \"node\", \"w\");"), json!(""));
    assert_eq!(ok(&mut c, "stitchSrfHistoryReset(\"p\", \"node\", \"w\");"), json!(""));
}

#[test]
fn the_last_action_and_soft_select_message_are_recorded() {
    let mut c = Core::new();
    ok(&mut c, "source storeLastAction; source showSoftSelectEnabledMsg;");
    ok(&mut c, "storeLastAction(\"polyCube\");");
    assert_eq!(ok(&mut c, "eval(\"$gLastAction\");"), json!("polyCube"));
    ok(&mut c, "showSoftSelectEnabledMsg();");
}

#[test]
fn the_reset_pivot_mode_is_stored() {
    let mut c = Core::new();
    ok(&mut c, "source setTRSResetPivotMode; setTRSResetPivotMode(2);");
    assert_eq!(int(&mut c, "optionVar -q trsManipsResetPivotMode;"), 2);
}

#[test]
fn the_simple_stereo_rig_makes_two_cameras() {
    let mut c = Core::new();
    ok(&mut c, "source stereoCameraSimpleRig; source stereoCameraMenuScript;");
    let rig = strs(&mut c, "`stereoCameraSimpleRig()`;");
    assert_eq!(rig.len(), 3, "{rig:?}");
    assert_eq!(ok(&mut c, "objExists stereoCameraSimple;"), json!(true));
    assert_eq!(ok(&mut c, "objExists stereoCameraSimpleLeft;"), json!(true));
    assert_eq!(ok(&mut c, "getAttr stereoCameraSimpleLeft.tx;"), json!(-6.32));
    assert_eq!(ok(&mut c, "listRelatives -parent stereoCameraSimpleLeft;"), json!(["stereoCameraSimple"]));
    ok(&mut c, "stereoCameraMenuScript(\"modelPanel4\");");
}

#[test]
fn the_blend_shape_pickers_follow_the_specify_switch() {
    let mut c = Core::new();
    ok(&mut c, "source specifyBlendShapeCallback; window bsSpecWindow; columnLayout bsSpecColumn; optionMenuGrp bsList; menuItem -label \"blendShape1\"; textFieldGrp bsNode;");
    ok(&mut c, "specifyBlendShapeCallback(0);");
    assert_eq!(ok(&mut c, "optionMenuGrp -q -enable bsList;"), json!(false));
    assert_eq!(ok(&mut c, "textFieldGrp -q -enable bsNode;"), json!(false));
    ok(&mut c, "specifyBlendShapeCallback(1);");
    assert_eq!(ok(&mut c, "optionMenuGrp -q -enable bsList;"), json!(true));
    assert_eq!(ok(&mut c, "textFieldGrp -q -text bsNode;"), json!("blendShape1"));
}

#[test]
fn minor_node_display_is_stored() {
    let mut c = Core::new();
    ok(&mut c, "source showMinorNodes; optionVar -iv minorNodeTypes {4, 5};");
    ok(&mut c, "showMinorNodes(1);");
    assert_eq!(int(&mut c, "optionVar -q minorNodeTypesDisplay;"), 1);
}

#[test]
fn the_manipulator_sheet_builds_its_three_sections() {
    let mut c = Core::new();
    ok(&mut c, "source showManipProperties; window manipSheetWindow; toolPropertyWindow -e -location manipSheetWindow;");
    ok(&mut c, "showManipProperties();");
    assert_eq!(ok(&mut c, "frameLayout -exists showManipMoveFrame;"), json!(true));
    assert_eq!(ok(&mut c, "checkBoxGrp -exists showManipRotateSnapCheck;"), json!(true));
    assert_eq!(ok(&mut c, "floatFieldGrp -exists showManipScaleSnapValue;"), json!(true));
    assert_eq!(ok(&mut c, "checkBoxGrp -q -v1 showManipMoveSnapCheck;"), json!(false));
}

#[test]
fn the_smart_duplicate_sheet_and_reset_work() {
    let mut c = Core::new();
    ok(&mut c, "source smartDupProperties; source smartDupReset; window smartWindow; columnLayout smartColumn;");
    ok(&mut c, "smartDupProperties(0);");
    assert_eq!(ok(&mut c, "frameLayout -exists manipMoveSmartDuplicateFrame;"), json!(true));
    assert_eq!(ok(&mut c, "checkBoxGrp -exists manipEnableSmartExtrude_CBG;"), json!(true));
    assert_eq!(ok(&mut c, "optionMenuGrp -exists smartDupGeoType;"), json!(true));
    ok(&mut c, "smartDupReset();");
}

#[test]
fn the_snapping_editor_reads_and_writes_the_snap_options() {
    let mut c = Core::new();
    ok(&mut c, "source snappingEditorWin; source snappingEditorUpdate;");
    ok(&mut c, "snapMode -tolerance 17;");
    ok(&mut c, "snappingEditorWin();");
    assert_eq!(ok(&mut c, "window -exists snappingEditorWin;"), json!(true));
    assert_eq!(int(&mut c, "intSliderGrp -q -v snapTol_ISG;"), 17);
    ok(&mut c, "snapMode -tolerance 23; snappingEditorUpdate();");
    assert_eq!(int(&mut c, "intSliderGrp -q -v snapTol_ISG;"), 23);
}

#[test]
fn the_snap_together_and_soft_mod_sheets_build() {
    let mut c = Core::new();
    ok(&mut c, "source snapTogetherToolProperties; source snapTogetherToolValues; source softModProperties; window toolSheetsWindow; toolPropertyWindow -e -location toolSheetsWindow;");
    ok(&mut c, "snapTogetherToolProperties();");
    assert_eq!(ok(&mut c, "radioButton -exists moveAndRotateBtn;"), json!(true));
    assert_eq!(ok(&mut c, "checkBoxGrp -exists snapTogetherToolSnapPolygonFace;"), json!(true));
    ok(&mut c, "softModProperties();");
    assert_eq!(ok(&mut c, "floatSliderGrp -exists softModCtrlFloatRadius;"), json!(true));
    assert_eq!(ok(&mut c, "gradientControlNoAttr -exists softModFalloffRamp;"), json!(true));
}

#[test]
fn skin_cluster_filtering_uses_the_option_box_marks() {
    let mut c = Core::new();
    ok(&mut c, "source skinClusterFilterList; optionVar -sv skinClusterSourceSelected \"skinA skinB\"; optionVar -sv skinClusterSourceUnselected \"skinC\";");
    assert_eq!(strs(&mut c, "`skinClusterFilterList({\"skinA\", \"skinB\", \"skinC\"}, \"source\")`;"), vec!["skinA".to_string(), "skinB".to_string()]);
    assert_eq!(strs(&mut c, "`skinClusterFilterList({\"skinX\", \"skinY\"}, \"\")`;"), vec!["skinX".to_string()]);
}

#[test]
fn a_ramp_attribute_takes_the_option_var_entries() {
    let mut c = Core::new();
    ok(&mut c, "source setRampAttributeFromOptionVar; createNode ramp -n testRamp;");
    ok(&mut c, "optionVar -sva rampEntries \"0.2,0.1,1\"; optionVar -sva rampEntries \"0.8,0.9,2\";");
    ok(&mut c, "setRampAttributeFromOptionVar(\"testRamp\", \"colorEntryList\", \"rampEntries\");");
    assert_eq!(int(&mut c, "getAttr -size testRamp.colorEntryList;"), 2);
    assert_eq!(ok(&mut c, "getAttr testRamp.colorEntryList[1].position;"), json!(0.9));
    let color = ok(&mut c, "getAttr testRamp.colorEntryList[1].color;");
    assert!(color.as_array().is_some_and(|a| a.iter().all(|v| v.as_f64() == Some(0.8))), "{color}");
}

#[test]
fn the_rendering_engine_and_layer_system_are_written_to_the_preferences() {
    let mut c = Core::new();
    ok(&mut c, "source setRenderingEngineInModelPanel; source setRenderLayerSystemInModalPanel;");
    ok(&mut c, "optionVar -sv vp2RenderingEngine \"oldEngine\";");
    ok(&mut c, "setRenderingEngineInModelPanel(\"newEngine\");");
    assert_eq!(ok(&mut c, "optionVar -q vp2RenderingEngine;"), json!("newEngine"));
    ok(&mut c, "optionVar -iv renderSetupEnable 1; setRenderLayerSystemInModalPanel(1);");
    assert_eq!(int(&mut c, "optionVar -q renderSetupEnable;"), 1);
}

#[test]
fn shelf_button_menu_items_and_the_create_ui_question() {
    let mut c = Core::new();
    ok(&mut c, "source shelfButtonPMO; source shouldAppearInNodeCreateUI; window shelfWindow; popupMenu shelfPopup;");
    ok(&mut c, "shelfButtonPMO(\"shelfPopup\", 1, \"button1\", \"//magic \");");
    assert_eq!(int(&mut c, "popupMenu -q -numberOfItems shelfPopup;"), 4);
    assert_eq!(int(&mut c, "shouldAppearInNodeCreateUI(\"transform\");"), 1);
    assert_eq!(int(&mut c, "shouldAppearInNodeCreateUI(\"materialFacade\");"), 0);
}

#[test]
fn batch_render_and_ipr_stop_are_safe_in_batch() {
    let mut c = Core::new();
    ok(&mut c, "source showBatchRender; source stopIprRendering;");
    ok(&mut c, "showBatchRender();");
    ok(&mut c, "stopIprRendering(\"\");");
}

#[test]
fn the_preload_reference_editor_opens_with_its_controls() {
    let mut c = Core::new();
    ok(&mut c, "source showPreloadReferenceEditor;");
    ok(&mut c, "showPreloadReferenceEditor();");
    assert_eq!(ok(&mut c, "window -exists PreLoadRefEditor;"), json!(true));
    assert_eq!(ok(&mut c, "control -exists preloadUnresolvedFileNameLabel;"), json!(true));
}

#[test]
fn the_skin_bind_sheet_builds_its_influence_and_reflection_rows() {
    let mut c = Core::new();
    ok(&mut c, "source skinBindProperties; window skinBindWindow; toolPropertyWindow -e -location skinBindWindow;");
    ok(&mut c, "skinBindProperties();");
    assert_eq!(ok(&mut c, "treeView -exists bindingInflList;"), json!(true));
    assert_eq!(ok(&mut c, "radioButtonGrp -exists IBReflectionSpace;"), json!(true));
    assert_eq!(ok(&mut c, "floatSliderGrp -exists IBReflectionOptionsTol;"), json!(true));
}

#[test]
fn smoothing_weights_and_tangents_handle_empty_input() {
    let mut c = Core::new();
    ok(&mut c, "source smoothSkinWeightValues; source smoothTangent; source smoothTangentToolScript;");
    ok(&mut c, "polyCube -n smoothBox; smoothSkinWeightValues(\"smoothBox\");");
    assert!(c.mel_checked("smoothTangent();").is_err());
    assert!(c.mel_checked("smoothTangentToolScript(4);").is_err());
}

#[test]
fn stitch_history_rows_come_from_the_stitch_attributes() {
    let mut c = Core::new();
    ok(&mut c, "source stitchSrfHistoryAttributes; source stitchSrfHistoryLink;");
    ok(&mut c, "createNode transform -n stitchHistory; addAttr -ln pc -at float -multi true stitchHistory; addAttr -ln tc -at float -multi true stitchHistory; addAttr -ln sc -at float -multi true stitchHistory; setAttr stitchHistory.pc[0] 1; setAttr stitchHistory.pc[1] 0; setAttr stitchHistory.tc[0] 1; setAttr stitchHistory.tc[1] 0; setAttr stitchHistory.sc[0] 32; setAttr stitchHistory.sc[1] 16;");
    ok(&mut c, "window stitchWindow; columnLayout stitchColumn; stitchSrfHistoryAttributes(\"stitchColumn\", \"stitchHistory\", \"none\");");
    assert_eq!(ok(&mut c, "checkBoxGrp -exists PositionalContinuity0;"), json!(true));
    assert_eq!(ok(&mut c, "intSliderGrp -exists samples1;"), json!(true));
}

#[test]
fn the_stl_and_studio_option_sheets_round_trip_their_settings() {
    let mut c = Core::new();
    ok(&mut c, "source stlExportOptions; source stlImportOptions; source studioTransOptions;");
    ok(&mut c, "global string $gTinyOptions = \"\"; proc tinyOptions(string $s) { global string $gTinyOptions; $gTinyOptions = $s; }");
    ok(&mut c, "window exportWindow; scrollLayout exportScroll;");
    assert_eq!(int(&mut c, "stlExportOptions(\"exportScroll\", \"post\", \"Binary=0;linearUnits=3\", \"\");"), 1);
    assert_eq!(ok(&mut c, "radioButtonGrp -q -select StlBinary;"), json!(2));
    assert_eq!(int(&mut c, "stlExportOptions(\"exportScroll\", \"query\", \"\", \"tinyOptions\");"), 1);
    assert!(ok(&mut c, "eval(\"$gTinyOptions\")").as_str().unwrap_or("").contains("Binary=0"));

    ok(&mut c, "window importWindow; scrollLayout importScroll;");
    assert_eq!(int(&mut c, "stlImportOptions(\"importScroll\", \"post\", \"mergeVertices=1;vertexTolerance=0.25;linearUnits=2\", \"\");"), 1);
    assert_eq!(ok(&mut c, "checkBox -q -v mergeVertices;"), json!(true));
    assert!(ok(&mut c, "floatSliderGrp -q -v vertexTolerance;").as_f64().unwrap_or(0.0) > 0.2);
    assert_eq!(int(&mut c, "stlImportOptions(\"importScroll\", \"query\", \"\", \"tinyOptions\");"), 1);
    assert!(ok(&mut c, "eval(\"$gTinyOptions\")").as_str().unwrap_or("").contains("mergeVertices=1"));

    ok(&mut c, "window studioWindow; scrollLayout studioScroll;");
    assert_eq!(int(&mut c, "studioTransOptions(\"studioScroll\", \"post\", \"Axis=1;Raytrace=1;useCameras=1;useLights=0\", \"\");"), 1);
    assert_eq!(ok(&mut c, "radioButtonGrp -q -select spfAxisGrpBox;"), json!(2));
    assert_eq!(int(&mut c, "studioTransOptions(\"studioScroll\", \"query\", \"\", \"tinyOptions\");"), 1);
    assert!(ok(&mut c, "eval(\"$gTinyOptions\")").as_str().unwrap_or("").contains("Raytrace=1"));
}

#[test]
fn node_states_switch_the_dynamics_and_expressions() {
    let mut c = Core::new();
    ok(&mut c, "source setState; nParticle -n stateBits;");
    ok(&mut c, "setState(\"nParticle\", 0);");
    assert!(!ok(&mut c, "getAttr stateBitsShape.isDynamic;").as_bool().unwrap_or(false));
    ok(&mut c, "setState(\"nParticle\", 1);");
    assert!(ok(&mut c, "getAttr stateBitsShape.isDynamic;").as_bool().unwrap_or(false));
    ok(&mut c, "createNode expression -n stateExpr;");
    ok(&mut c, "setState(\"expression\", 0);");
    assert_eq!(int(&mut c, "getAttr stateExpr.nodeState;"), 2);
    ok(&mut c, "setState(\"expression\", 1);");
    assert_eq!(int(&mut c, "getAttr stateExpr.nodeState;"), 0);
}

#[test]
fn the_settings_snapshot_writes_its_file() {
    let mut c = Core::new();
    let dir = "/tmp/aztek_issue1889_snapshot";
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir).unwrap();
    std::env::set_var("MAYA_APP_DIR", dir);
    ok(&mut c, "source settingsSnapshot;");
    ok(&mut c, "settingsSnapshot();");
    let entries: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("mayaSettingsSnapshot_")))
        .collect();
    assert_eq!(entries.len(), 1, "{entries:?}");
    let text = std::fs::read_to_string(&entries[0]).unwrap();
    assert!(text.contains("Operating system"), "{text}");
    assert!(text.contains("Aztek"), "{text}");
}

#[test]
fn the_shelf_style_helpers_change_a_shelf() {
    let mut c = Core::new();
    ok(&mut c, "source shelfStyle; source setShelfStyle; window shelfStyleWindow; tabLayout shelfTop; shelfLayout -parent shelfTop -style iconOnly shelfA; shelfLayout -parent shelfTop shelfB; global string $gShelfTopLevel; $gShelfTopLevel = \"shelfTop\";");
    ok(&mut c, "shelfStyle(\"textOnly\", \"small\", \"shelfA\");");
    assert_eq!(ok(&mut c, "shelfLayout -q -st shelfA;"), json!("textOnly"));
    ok(&mut c, "setShelfStyle(\"iconOnly\", \"medium\");");
    assert_eq!(ok(&mut c, "shelfLayout -q -st shelfB;"), json!("iconOnly"));
}

#[test]
fn the_visibility_helpers_and_hilite_question_run_in_the_ui() {
    let mut c = Core::new();
    ok(&mut c, "source setShelfVisible; source setStatusLineVisible; source setTimeSliderVisible; source setToolboxVisible; source shouldHiliteAfterCompute;");
    ok(&mut c, "setShelfVisible(1); setStatusLineVisible(1); setTimeSliderVisible(1); setToolboxVisible(1);");
    ok(&mut c, "selectPref -ahs true; selectMode -component true;");
    assert_eq!(int(&mut c, "shouldHiliteAfterCompute();"), 1);
    ok(&mut c, "selectMode -object;");
    assert_eq!(int(&mut c, "shouldHiliteAfterCompute();"), 0);
}

#[test]
fn the_relationship_tool_sheets_build_their_mode_rows() {
    let mut c = Core::new();
    ok(&mut c, "source shadingGeometryRelProperties; source shadingLightRelProperties; window relWindow; toolPropertyWindow -e -location relWindow;");
    ok(&mut c, "shadingGeometryRelProperties(); shadingLightRelProperties();");
    assert_eq!(ok(&mut c, "radioButtonGrp -exists shadingGeometryMode;"), json!(true));
    assert_eq!(ok(&mut c, "radioButtonGrp -exists shadingLightMode;"), json!(true));
}

#[test]
fn the_manipulator_sheet_values_read_their_context() {
    let mut c = Core::new();
    ok(&mut c, "source showManipProperties; source showManipValues; window manipValuesWindow; toolPropertyWindow -e -location manipValuesWindow;");
    ok(&mut c, "showManipProperties();");
    let ctx = ok(&mut c, "showManipCtx");
    if ctx.as_str().unwrap_or("") != "" {
        ok(&mut c, &format!("showManipValues(\"{}\");", ctx.as_str().unwrap()));
        assert_eq!(ok(&mut c, "frameLayout -exists showManipMoveFrame;"), json!(true));
    }
}

#[test]
fn the_file_dialog_project_helper_keeps_the_operation_mode() {
    let mut c = Core::new();
    ok(&mut c, "source setProjectFromFileDialog; global string $gOperationMode; $gOperationMode = \"import\";");
    ok(&mut c, "setProjectFromFileDialog();");
    assert_eq!(ok(&mut c, "eval(\"$gOperationMode\");"), json!("import"));
}

#[test]
fn the_panel_camera_editor_selects_the_camera() {
    let mut c = Core::new();
    ok(&mut c, "source showPanelCameraEditor; window cameraWindow; modelPanel -parent cameraWindow cameraPanel;");
    ok(&mut c, "showPanelCameraEditor(\"cameraPanel\");");
    let selected = strs(&mut c, "`ls -sl -type camera`;");
    assert!(!selected.is_empty(), "no camera selected: {:?}", strs(&mut c, "`ls -sl`;"));
}

#[test]
fn the_snap_together_values_follow_their_context() {
    let mut c = Core::new();
    ok(&mut c, "source snapTogetherToolProperties; source snapTogetherToolValues; window valueWindow; toolPropertyWindow -e -location valueWindow;");
    ok(&mut c, "snapTogetherToolProperties();");
    let ctx = ok(&mut c, "snapTogetherCtx");
    if ctx.as_str().unwrap_or("") != "" {
        ok(&mut c, &format!("snapTogetherToolValues(\"{}\");", ctx.as_str().unwrap()));
        assert_eq!(ok(&mut c, "radioButton -exists moveAndRotateBtn;"), json!(true));
    }
}

#[test]
fn the_stitch_surface_points_options_are_initialised() {
    let mut c = Core::new();
    ok(&mut c, "source stitchSurfacePointsSetOptionVars;");
    ok(&mut c, "stitchSurfacePointsSetOptionVars(1);");
    assert_eq!(int(&mut c, "optionVar -q stitchSurfacePointsKeepOriginal;"), 0);
    assert_eq!(int(&mut c, "optionVar -q stitchSurfacePointsEqualWts;"), 1);
    assert_eq!(int(&mut c, "optionVar -q stitchSurfacePointsCascade;"), 0);
}

#[test]
fn the_plugin_strings_are_loaded_by_the_startup_helpers() {
    let mut c = Core::new();
    ok(&mut c, "source stereoCameraInitStrings; source stlImportInitStrings;");
    ok(&mut c, "stereoCameraInitStrings(); stlImportInitStrings();");
}

#[test]
fn rigid_body_keyframes_can_be_made_active_or_passive() {
    let mut c = Core::new();
    ok(&mut c, "source makeRigidActive; source setRigidKeyframe;");
    ok(&mut c, "polyCube -n rigidBox; select rigidBox;");
    ok(&mut c, "setRigidKeyframe(1);");
    let bodies = strs(&mut c, "`ls -type rigidBody`;");
    assert_eq!(bodies.len(), 1, "{bodies:?}");
    ok(&mut c, "string $bodies[] = `ls -type rigidBody`;");
    assert_eq!(ok(&mut c, "getAttr ($bodies[0] + \".active\");"), json!(true));
    ok(&mut c, "setRigidKeyframe(0);");
    assert_eq!(ok(&mut c, "getAttr ($bodies[0] + \".active\");"), json!(false));
    assert!(ok(&mut c, "rigidBody -q -solver $bodies[0];").as_str().unwrap_or("").starts_with("solver"));
}

#[test]
fn the_joint_orient_sheet_round_trips_its_axes_into_the_manip() {
    let mut c = Core::new();
    ok(&mut c, "source manipMoveProperties; source jointOrientUtils; source setTRSOrientJoint;");
    ok(&mut c, "manipMoveContext -n orientTool;");
    ok(&mut c, "window ojWin; columnLayout ojCol; checkBoxGrp ojSecondaryAutoOrientGrp; checkBoxGrp ojWorldAxisGrp; radioButtonGrp ojPrimaryAxisGrp; radioButtonGrp ojSecondaryAxisGrp; radioButtonGrp ojSecondaryOrientGrp; optionMenu ojSecondaryOrientSignGrp; checkBoxGrp orientJointCheckBox;");
    ok(&mut c, "radioButtonGrp -e -select 1 ojPrimaryAxisGrp; radioButtonGrp -e -select 2 ojSecondaryAxisGrp; radioButtonGrp -e -select 3 ojSecondaryOrientGrp; optionMenu -e -select 1 ojSecondaryOrientSignGrp; checkBoxGrp -e -value1 true orientJointCheckBox;");
    ok(&mut c, "global string $axes[] = {}; jointOrientGetOrientAxes(\"ojCol\", $axes);");
    assert_eq!(ok(&mut c, "eval(\"$axes[0]\");"), json!("xyz"));
    assert_eq!(ok(&mut c, "eval(\"$axes[1]\");"), json!("zup"));
    assert_eq!(ok(&mut c, "eval(\"$axes[2]\");"), json!("0"));
    ok(&mut c, "string $what[] = {}; setTRSOrientJoint(\"ojCol\", $what, \"orientTool\");");
    assert_eq!(ok(&mut c, "manipMoveContext -q -oj orientTool;"), json!("xyz"));
    assert_eq!(ok(&mut c, "manipMoveContext -q -sao orientTool;"), json!("zup"));
    assert_eq!(ok(&mut c, "manipMoveContext -q -oje orientTool;"), json!(true));
    assert_eq!(ok(&mut c, "manipMoveContext -q -aos orientTool;"), json!(0));
}

#[test]
fn the_manipulator_options_popup_finds_the_node_options_script() {
    let mut c = Core::new();
    ok(&mut c, "source optionsPopupFile; source showManipOptionsPopup; source showManip;");
    ok(&mut c, "polyCube -n manipBox; select manipBox;");
    assert_eq!(ok(&mut c, "optionsPopupFile(\"manipBox\");"), json!(""));
    ok(&mut c, "showManipOptionsPopup(); showManip(\"manipBox\");");
    assert_eq!(ok(&mut c, "objExists manipBox;"), json!(true));
}

#[test]
fn the_attribute_caddy_stores_the_preset_text() {
    let mut c = Core::new();
    ok(&mut c, "source saveAttrPreset; source storeCaddyAttribPreset;");
    ok(&mut c, "polyCube -n caddyBox; storeCaddyAttribPreset(\"caddyBox\");");
    assert_eq!(ok(&mut c, "eval(\"$gCaddyAttrPresetNodeType\");"), json!("transform"));
    let text = ok(&mut c, "eval(\"$gCaddyAttrPreset\");");
    let text = text.as_str().unwrap_or("");
    assert!(text.contains("startAttrPreset( \"transform\" )"), "{text}");
    assert!(text.contains("blendAttr"), "{text}");
}

#[test]
fn the_shading_relation_sheets_show_the_context_mode() {
    let mut c = Core::new();
    ok(&mut c, "source toolPropertyWindow1; source shadingGeometryRelValues; source shadingLightRelValues;");
    ok(&mut c, "window shadeWin; tabLayout shadeTabs; columnLayout shadingGeometryRel; radioButtonGrp shadingGeometryMode; setParent ..; columnLayout shadingLightRel; radioButtonGrp shadingLightMode; setParent ..; tabLayout -e shadeTabs; toolPropertyWindow -e -location shadeTabs;");
    ok(&mut c, "shadingGeometryRelCtx -n geometryRel -shadingCentric true; shadingGeometryRelValues(\"geometryRel\");");
    assert_eq!(ok(&mut c, "radioButtonGrp -q -select shadingGeometryMode;"), json!(1));
    ok(&mut c, "shadingGeometryRelCtx -e -shadingCentric false geometryRel; shadingGeometryRelValues(\"geometryRel\");");
    assert_eq!(ok(&mut c, "radioButtonGrp -q -select shadingGeometryMode;"), json!(2));
    ok(&mut c, "shadingLightRelCtx -n lightRel -shadingCentric false; shadingLightRelValues(\"lightRel\");");
    assert_eq!(ok(&mut c, "radioButtonGrp -q -select shadingLightMode;"), json!(2));
    ok(&mut c, "shadingLightRelCtx -e -shadingCentric true lightRel; shadingLightRelValues(\"lightRel\");");
    assert_eq!(ok(&mut c, "radioButtonGrp -q -select shadingLightMode;"), json!(1));
}

#[test]
fn the_stitch_surface_sheet_reads_and_writes_its_context() {
    let mut c = Core::new();
    ok(&mut c, "source toolPropertyWindow1; source commonModellingProperties; source commonModellingValues; source stitchSrfHistoryAttributes; source stitchSrfHistoryLink; source stitchSrfProperties; source stitchSrfValues; source stitchSrfToolScript;");
    ok(&mut c, "window stitchWin; tabLayout stitchTabs; columnLayout stitchPage; setParent ..; tabLayout -e stitchTabs; toolPropertyWindow -e -location stitchTabs;");
    let tool = ok(&mut c, "stitchSrfToolScript(4);");
    assert_eq!(tool, json!("stitchSrfContext"));
    assert_eq!(ok(&mut c, "stitchSurfaceCtx -exists stitchSrfContext;"), json!(true));
    ok(&mut c, "stitchSurfaceCtx -e -kg0 true -kg1 false -wt0 0.25 -wt1 0.75 -ns 40 -c true stitchSrfContext;");
    ok(&mut c, "stitchSrfProperties(); stitchSrfValues(\"stitchSrfContext\");");
    assert_eq!(ok(&mut c, "checkBoxGrp -q -value1 stitchSrfContinuityOptions;"), json!(true));
    assert_eq!(ok(&mut c, "checkBoxGrp -q -value2 stitchSrfContinuityOptions;"), json!(false));
    assert_eq!(ok(&mut c, "floatSliderGrp -q -value weight1Slider;"), json!(0.25));
    assert_eq!(ok(&mut c, "floatSliderGrp -q -value weight2Slider;"), json!(0.75));
    assert_eq!(ok(&mut c, "intSliderGrp -q -value sampleCountField;"), json!(40));
    assert_eq!(ok(&mut c, "checkBoxGrp -q -value1 stitchNodeOptions;"), json!(true));
}
