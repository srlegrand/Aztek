//! Issue 1909: the startup/UI helper batch.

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
    ok(&mut c, "source ikHandleProperties;");
    if int(&mut c, "exists ikHandleHCallback;") != 1 { missing.push("ikHandleProperties: ikHandleHCallback"); }
    ok(&mut c, "source ikHandleProperties;");
    if int(&mut c, "exists ikHandleHOptionLayout;") != 1 { missing.push("ikHandleProperties: ikHandleHOptionLayout"); }
    ok(&mut c, "source ikHandleProperties;");
    if int(&mut c, "exists ikHandleHSetCallbacks;") != 1 { missing.push("ikHandleProperties: ikHandleHSetCallbacks"); }
    ok(&mut c, "source ikHandleProperties;");
    if int(&mut c, "exists ikHandleProperties;") != 1 { missing.push("ikHandleProperties: ikHandleProperties"); }
    ok(&mut c, "source initCommandLine;");
    if int(&mut c, "exists buttonWidthFromCommandSourceType;") != 1 { missing.push("initCommandLine: buttonWidthFromCommandSourceType"); }
    ok(&mut c, "source initCommandLine;");
    if int(&mut c, "exists commandLineVisibilityStateChange;") != 1 { missing.push("initCommandLine: commandLineVisibilityStateChange"); }
    ok(&mut c, "source initCommandLine;");
    if int(&mut c, "exists labelFromCommandSourceType;") != 1 { missing.push("initCommandLine: labelFromCommandSourceType"); }
    ok(&mut c, "source initCommandLine;");
    if int(&mut c, "exists toggleCommandLineInputSourceType;") != 1 { missing.push("initCommandLine: toggleCommandLineInputSourceType"); }
    ok(&mut c, "source initHelpLine;");
    if int(&mut c, "exists helpLineEnableAuxButton;") != 1 { missing.push("initHelpLine: helpLineEnableAuxButton"); }
    ok(&mut c, "source initHelpLine;");
    if int(&mut c, "exists helpLineSetAuxInfoField;") != 1 { missing.push("initHelpLine: helpLineSetAuxInfoField"); }
    ok(&mut c, "source initHelpLine;");
    if int(&mut c, "exists helpLineShowAuxWidgets;") != 1 { missing.push("initHelpLine: helpLineShowAuxWidgets"); }
    ok(&mut c, "source initHelpLine;");
    if int(&mut c, "exists helpLineVisibilityStateChange;") != 1 { missing.push("initHelpLine: helpLineVisibilityStateChange"); }
    ok(&mut c, "source initNurbsUI;");
    if int(&mut c, "exists setCreateNurbsPrimitiveAsTool;") != 1 { missing.push("initNurbsUI: setCreateNurbsPrimitiveAsTool"); }
    ok(&mut c, "source initNurbsUI;");
    if int(&mut c, "exists setNurbsPrimitiveAsToolExitOnComplete;") != 1 { missing.push("initNurbsUI: setNurbsPrimitiveAsToolExitOnComplete"); }
    ok(&mut c, "source initNurbsUI;");
    if int(&mut c, "exists toggleCreateNurbsPrimitiveAsTool;") != 1 { missing.push("initNurbsUI: toggleCreateNurbsPrimitiveAsTool"); }
    ok(&mut c, "source initNurbsUI;");
    if int(&mut c, "exists toggleNurbsPrimitiveAsToolExitOnComplete;") != 1 { missing.push("initNurbsUI: toggleNurbsPrimitiveAsToolExitOnComplete"); }
    ok(&mut c, "source keySetOptionBoxCommon;");
    if int(&mut c, "exists keySetOptionBoxCommon;") != 1 { missing.push("keySetOptionBoxCommon: keySetOptionBoxCommon"); }
    ok(&mut c, "source keySetOptionBoxCommon;");
    if int(&mut c, "exists keySetOptionPreviewInit;") != 1 { missing.push("keySetOptionBoxCommon: keySetOptionPreviewInit"); }
    ok(&mut c, "source keySetOptionBoxCommon;");
    if int(&mut c, "exists keySetOptionPreviewOnClose;") != 1 { missing.push("keySetOptionBoxCommon: keySetOptionPreviewOnClose"); }
    ok(&mut c, "source keySetOptionBoxCommon;");
    if int(&mut c, "exists keySetOptionPreviewSync;") != 1 { missing.push("keySetOptionBoxCommon: keySetOptionPreviewSync"); }
    ok(&mut c, "source manipMoveOrient;");
    if int(&mut c, "exists manipMoveAlignHandleToComponent;") != 1 { missing.push("manipMoveOrient: manipMoveAlignHandleToComponent"); }
    ok(&mut c, "source manipMoveOrient;");
    if int(&mut c, "exists manipMoveAlignHandleToObject;") != 1 { missing.push("manipMoveOrient: manipMoveAlignHandleToObject"); }
    ok(&mut c, "source manipMoveOrient;");
    if int(&mut c, "exists manipMoveAlignHandleWith;") != 1 { missing.push("manipMoveOrient: manipMoveAlignHandleWith"); }
    ok(&mut c, "source manipMoveOrient;");
    if int(&mut c, "exists manipMovePointHandleTowards;") != 1 { missing.push("manipMoveOrient: manipMovePointHandleTowards"); }
    ok(&mut c, "source manipRotateOrient;");
    if int(&mut c, "exists manipRotateAlignHandleToComponent;") != 1 { missing.push("manipRotateOrient: manipRotateAlignHandleToComponent"); }
    ok(&mut c, "source manipRotateOrient;");
    if int(&mut c, "exists manipRotateAlignHandleToObject;") != 1 { missing.push("manipRotateOrient: manipRotateAlignHandleToObject"); }
    ok(&mut c, "source manipRotateOrient;");
    if int(&mut c, "exists manipRotateAlignHandleWith;") != 1 { missing.push("manipRotateOrient: manipRotateAlignHandleWith"); }
    ok(&mut c, "source manipRotateOrient;");
    if int(&mut c, "exists manipRotatePointHandleTowards;") != 1 { missing.push("manipRotateOrient: manipRotatePointHandleTowards"); }
    ok(&mut c, "source manipScaleOrient;");
    if int(&mut c, "exists manipScaleAlignHandleToComponent;") != 1 { missing.push("manipScaleOrient: manipScaleAlignHandleToComponent"); }
    ok(&mut c, "source manipScaleOrient;");
    if int(&mut c, "exists manipScaleAlignHandleToObject;") != 1 { missing.push("manipScaleOrient: manipScaleAlignHandleToObject"); }
    ok(&mut c, "source manipScaleOrient;");
    if int(&mut c, "exists manipScaleAlignHandleWith;") != 1 { missing.push("manipScaleOrient: manipScaleAlignHandleWith"); }
    ok(&mut c, "source manipScaleOrient;");
    if int(&mut c, "exists manipScalePointHandleTowards;") != 1 { missing.push("manipScaleOrient: manipScalePointHandleTowards"); }
    ok(&mut c, "source missingReferenceDialog;");
    if int(&mut c, "exists copyTextToClipboard;") != 1 { missing.push("missingReferenceDialog: copyTextToClipboard"); }
    ok(&mut c, "source missingReferenceDialog;");
    if int(&mut c, "exists createMissingReferenceDialog;") != 1 { missing.push("missingReferenceDialog: createMissingReferenceDialog"); }
    ok(&mut c, "source missingReferenceDialog;");
    if int(&mut c, "exists missingReferenceDialog;") != 1 { missing.push("missingReferenceDialog: missingReferenceDialog"); }
    ok(&mut c, "source missingReferenceDialog;");
    if int(&mut c, "exists missingReferenceDialogDismissCmd;") != 1 { missing.push("missingReferenceDialog: missingReferenceDialogDismissCmd"); }
    ok(&mut c, "source movFileOptions;");
    if int(&mut c, "exists movFileOptions;") != 1 { missing.push("movFileOptions: movFileOptions"); }
    ok(&mut c, "source movFileOptions;");
    if int(&mut c, "exists movFileOptionsAdd;") != 1 { missing.push("movFileOptions: movFileOptionsAdd"); }
    ok(&mut c, "source movFileOptions;");
    if int(&mut c, "exists movFileOptionsGetChannels;") != 1 { missing.push("movFileOptions: movFileOptionsGetChannels"); }
    ok(&mut c, "source movFileOptions;");
    if int(&mut c, "exists movFileOptionsRemoveSelected;") != 1 { missing.push("movFileOptions: movFileOptionsRemoveSelected"); }
    ok(&mut c, "source multiListerPanel;");
    if int(&mut c, "exists addMultiListerPanel;") != 1 { missing.push("multiListerPanel: addMultiListerPanel"); }
    ok(&mut c, "source multiListerPanel;");
    if int(&mut c, "exists createMultiListerPanel;") != 1 { missing.push("multiListerPanel: createMultiListerPanel"); }
    ok(&mut c, "source multiListerPanel;");
    if int(&mut c, "exists removeMultiListerPanel;") != 1 { missing.push("multiListerPanel: removeMultiListerPanel"); }
    ok(&mut c, "source multiListerPanel;");
    if int(&mut c, "exists saveMultiListerPanel;") != 1 { missing.push("multiListerPanel: saveMultiListerPanel"); }
    ok(&mut c, "source nurbsCurveInformation;");
    if int(&mut c, "exists nurbsCurveInformation;") != 1 { missing.push("nurbsCurveInformation: nurbsCurveInformation"); }
    ok(&mut c, "source nurbsCurveInformation;");
    if int(&mut c, "exists printNurbsCurveCVs;") != 1 { missing.push("nurbsCurveInformation: printNurbsCurveCVs"); }
    ok(&mut c, "source nurbsCurveInformation;");
    if int(&mut c, "exists printNurbsCurveKnots;") != 1 { missing.push("nurbsCurveInformation: printNurbsCurveKnots"); }
    ok(&mut c, "source nurbsCurveInformation;");
    if int(&mut c, "exists printNurbsCurveMiscInfo;") != 1 { missing.push("nurbsCurveInformation: printNurbsCurveMiscInfo"); }
    ok(&mut c, "source performAddAnimationOffset;");
    if int(&mut c, "exists makeRedirectableCallback;") != 1 { missing.push("performAddAnimationOffset: makeRedirectableCallback"); }
    ok(&mut c, "source performAddAnimationOffset;");
    if int(&mut c, "exists makeRedirectableOptions;") != 1 { missing.push("performAddAnimationOffset: makeRedirectableOptions"); }
    ok(&mut c, "source performAddAnimationOffset;");
    if int(&mut c, "exists makeRedirectableSetup;") != 1 { missing.push("performAddAnimationOffset: makeRedirectableSetup"); }
    ok(&mut c, "source performAddAnimationOffset;");
    if int(&mut c, "exists performAddAnimationOffset;") != 1 { missing.push("performAddAnimationOffset: performAddAnimationOffset"); }
    ok(&mut c, "source performAddCombinationShape;");
    if int(&mut c, "exists CombinationShapeCallback;") != 1 { missing.push("performAddCombinationShape: CombinationShapeCallback"); }
    ok(&mut c, "source performAddCombinationShape;");
    if int(&mut c, "exists CombinationShapeSetup;") != 1 { missing.push("performAddCombinationShape: CombinationShapeSetup"); }
    ok(&mut c, "source performAddCombinationShape;");
    if int(&mut c, "exists performAddCombinationShape;") != 1 { missing.push("performAddCombinationShape: performAddCombinationShape"); }
    ok(&mut c, "source performAddCombinationShape;");
    if int(&mut c, "exists seAddCombShpOptions;") != 1 { missing.push("performAddCombinationShape: seAddCombShpOptions"); }
    ok(&mut c, "source performAnimSweep;");
    if int(&mut c, "exists animsweepCallback;") != 1 { missing.push("performAnimSweep: animsweepCallback"); }
    ok(&mut c, "source performAnimSweep;");
    if int(&mut c, "exists animsweepEnabling;") != 1 { missing.push("performAnimSweep: animsweepEnabling"); }
    ok(&mut c, "source performAnimSweep;");
    if int(&mut c, "exists animsweepSetup;") != 1 { missing.push("performAnimSweep: animsweepSetup"); }
    ok(&mut c, "source performAnimSweep;");
    if int(&mut c, "exists performAnimSweep;") != 1 { missing.push("performAnimSweep: performAnimSweep"); }
    ok(&mut c, "source performAnimTurntable;");
    if int(&mut c, "exists AnimTurntableCallback;") != 1 { missing.push("performAnimTurntable: AnimTurntableCallback"); }
    ok(&mut c, "source performAnimTurntable;");
    if int(&mut c, "exists AnimTurntableSetup;") != 1 { missing.push("performAnimTurntable: AnimTurntableSetup"); }
    ok(&mut c, "source performAnimTurntable;");
    if int(&mut c, "exists animTurntableCommand;") != 1 { missing.push("performAnimTurntable: animTurntableCommand"); }
    ok(&mut c, "source performAnimTurntable;");
    if int(&mut c, "exists performAnimTurntable;") != 1 { missing.push("performAnimTurntable: performAnimTurntable"); }
    assert!(missing.is_empty(), "{missing:?}");
}

#[test]
fn command_line_help_line_and_nurbs_toggles_work() {
    let mut c = Core::new();
    ok(&mut c, "source initCommandLine; source initHelpLine; source initNurbsUI;");
    assert_eq!(ok(&mut c, "labelFromCommandSourceType(\"mel\");"), json!("MEL"));
    assert_eq!(ok(&mut c, "labelFromCommandSourceType(\"python\");"), json!("Python"));
    assert_eq!(int(&mut c, "buttonWidthFromCommandSourceType(\"mel\");"), 34);
    assert_eq!(int(&mut c, "buttonWidthFromCommandSourceType(\"python\");"), 46);
    ok(&mut c, "window clWin; global string $gCommandLine; $gCommandLine = `commandLine`; global string $gCommandLineSourceButton; $gCommandLineSourceButton = `iconTextButton`; optionVar -sv commandLineSourceType \"mel\";");
    ok(&mut c, "toggleCommandLineInputSourceType();");
    assert_eq!(ok(&mut c, "commandLine -q -sourceType $gCommandLine;"), json!("python"));
    ok(&mut c, "toggleCommandLineInputSourceType();");
    assert_eq!(ok(&mut c, "commandLine -q -sourceType $gCommandLine;"), json!("mel"));

    ok(&mut c, "window helpWin; global string $gMainAuxButton; $gMainAuxButton = `button`; global string $gMainAuxText; $gMainAuxText = `textField`;");
    ok(&mut c, "helpLineEnableAuxButton(0); helpLineSetAuxInfoField(\"ready\"); helpLineShowAuxWidgets(1, \"Go\", \"print 1\", 90);");
    assert_eq!(ok(&mut c, "button -q -enable $gMainAuxButton;"), json!(false));
    assert_eq!(ok(&mut c, "button -q -label $gMainAuxButton;"), json!("Go"));
    assert_eq!(ok(&mut c, "textField -q -text $gMainAuxText;"), json!("ready"));
    assert_eq!(int(&mut c, "helpLineVisibilityStateChange(1, \"\");"), 1);

    ok(&mut c, "window nurbsWin; menu nurbsMenu; optionVar -iv createNurbsPrimitiveAsTool 0; optionVar -iv nurbsPrimitiveAsToolExitOnComplete 0;");
    ok(&mut c, "toggleCreateNurbsPrimitiveAsTool(); setCreateNurbsPrimitiveAsTool(0); toggleNurbsPrimitiveAsToolExitOnComplete(); setNurbsPrimitiveAsToolExitOnComplete(1);");
    assert_eq!(int(&mut c, "optionVar -q createNurbsPrimitiveAsTool;"), 0);
    assert_eq!(int(&mut c, "optionVar -q nurbsPrimitiveAsToolExitOnComplete;"), 1);
}

#[test]
fn key_set_common_options_and_preview_state_work() {
    let mut c = Core::new();
    ok(&mut c, "source keySetOptionBoxCommon; string $args[] = {\"batchKey\", \"highlightList\", \"setOptionVars\", \"1\", \"Batch.Keys\", \"0\", \"2\"}; keySetOptionBoxCommon($args);");
    assert_eq!(int(&mut c, "optionVar -q batchKeyWhichRange;"), 2);
    assert_eq!(ok(&mut c, "optionVar -q batchKeyHierarchy;"), json!("none"));
    ok(&mut c, "window keyWin; radioButtonGrp -numberOfRadioButtons 4 -data1 1 -data2 2 -data3 3 -data4 4 gTimeRangeWidget; floatFieldGrp -numberOfFields 1 gStartTimeWidget; floatFieldGrp -numberOfFields 1 gEndTimeWidget; checkBoxGrp -numberOfCheckBoxes 1 gPreviewCheckboxWidget;");
    ok(&mut c, "keySetOptionPreviewInit(\"batchKey\", 1); keySetOptionPreviewSync(\"batchKey\");");
}

#[test]
fn manipulator_orientation_aligns_the_move_rotate_and_scale_handles() {
    let mut c = Core::new();
    ok(&mut c, "source manipMoveOrient; source manipRotateOrient; source manipScaleOrient; polyCube -n orientCube; select orientCube.f[0]; string $sel[] = {}; string $hil[] = {};");
    ok(&mut c, "manipMoveAlignHandleWith(\"orientCube.f[0]\", $sel, $hil, \"none\", 0); manipMoveAlignHandleToComponent(\"orientCube.f[0]\", $sel, $hil, \"none\", 0); manipMoveAlignHandleToObject(\"orientCube\", $sel, $hil, \"none\", 0); manipMovePointHandleTowards(\"orientCube.vtx[0]\", $sel, $hil, \"none\", 0);");
    assert_eq!(int(&mut c, "manipMoveContext -q -mode Move;"), 6);
    ok(&mut c, "select orientCube.f[0]; manipRotateAlignHandleWith(\"orientCube.f[0]\", $sel, $hil, \"none\", 0); manipRotateAlignHandleToComponent(\"orientCube.f[0]\", $sel, $hil, \"none\", 0); manipRotateAlignHandleToObject(\"orientCube\", $sel, $hil, \"none\", 0); manipRotatePointHandleTowards(\"orientCube.vtx[0]\", $sel, $hil, \"none\", 0);");
    assert_eq!(int(&mut c, "manipRotateContext -q -mode Rotate;"), 3);
    ok(&mut c, "select orientCube.f[0]; manipScaleAlignHandleWith(\"orientCube.f[0]\", $sel, $hil, \"none\", 0); manipScaleAlignHandleToComponent(\"orientCube.f[0]\", $sel, $hil, \"none\", 0); manipScaleAlignHandleToObject(\"orientCube\", $sel, $hil, \"none\", 0); manipScalePointHandleTowards(\"orientCube.vtx[0]\", $sel, $hil, \"none\", 0);");
    assert_eq!(int(&mut c, "manipScaleContext -q -mode Scale;"), 6);
}

#[test]
fn missing_reference_and_mov_options_build_their_controls() {
    let mut c = Core::new();
    ok(&mut c, "source missingReferenceDialog;");
    let dlg = ok(&mut c, "missingReferenceDialog(\"/tmp/notThere.ma\");");
    assert!(!dlg.as_str().unwrap_or("").is_empty(), "{dlg}");
    ok(&mut c, "source movFileOptions; window movWin; columnLayout movParent;");
    assert_eq!(int(&mut c, "movFileOptions(\"movParent\", \"post\", \"precision=2;attrNames=tx ty\", \"\");"), 1);
    assert_eq!(ok(&mut c, "textScrollList -q -numberOfItems movFileAttrList;"), json!(2));
    ok(&mut c, "textField -e -text \"rx ry\" movFileAttrField; movFileOptionsAdd(0);");
    assert_eq!(ok(&mut c, "textScrollList -q -numberOfItems movFileAttrList;"), json!(4));
    ok(&mut c, "textScrollList -e -selectItem tx movFileAttrList; movFileOptionsRemoveSelected();");
    assert_eq!(ok(&mut c, "textScrollList -q -numberOfItems movFileAttrList;"), json!(3));
    ok(&mut c, "global proc movResult(string $s) { global string $gMovResult; $gMovResult = $s; } global string $gMovResult = \"\";");
    assert_eq!(int(&mut c, "movFileOptions(\"movParent\", \"query\", \"\", \"movResult\");"), 1);
    let result = ok(&mut c, "eval(\"$gMovResult\");");
    assert!(result.as_str().unwrap_or("").contains("precision="), "{result}");
    assert!(result.as_str().unwrap_or("").contains("attrNames="), "{result}");
}

#[test]
fn multilister_and_curve_information_run() {
    let mut c = Core::new();
    ok(&mut c, "source multiListerPanel; window mlWin; columnLayout mlCol; addMultiListerPanel(\"mlCol\");");
    assert_eq!(ok(&mut c, "saveMultiListerPanel(\"mlCol\");"), json!(""));
    ok(&mut c, "removeMultiListerPanel(\"mlCol\"); createMultiListerPanel(\"mlCol\");");
    ok(&mut c, "source nurbsCurveInformation; curve -d 1 -p 0 0 0 -p 1 0 0; string $crv[] = `ls -type nurbsCurve`;");
    ok(&mut c, "printNurbsCurveMiscInfo($crv[0]); printNurbsCurveKnots($crv[0]); printNurbsCurveCVs($crv[0]); select $crv[0]; nurbsCurveInformation();");
}

#[test]
fn animation_option_boxes_round_trip_their_commands() {
    let mut c = Core::new();
    ok(&mut c, "source performAddAnimationOffset; window offWin; columnLayout offCol; radioButtonGrp -numberOfRadioButtons 1 redirectRotationTranslationRB; radioButtonGrp -numberOfRadioButtons 1 -shareCollection redirectRotationTranslationRB redirectRotationRB; radioButtonGrp -numberOfRadioButtons 1 -shareCollection redirectRotationTranslationRB redirectTranslationRB;");
    ok(&mut c, "makeRedirectableSetup(\"offCol\", 1); makeRedirectableCallback(\"offCol\", 0); polyCube -n offsetBox; select offsetBox;");
    let offset = ok(&mut c, "performAddAnimationOffset(2);");
    assert!(offset.as_str().unwrap_or("").contains("doAddAnimationOffsetArgList"), "{offset}");

    ok(&mut c, "source performAddCombinationShape; window combWin; columnLayout combCol; optionMenuGrp seAddCombShpCombMtdGrp; menuItem; menuItem; menuItem;");
    ok(&mut c, "CombinationShapeSetup(\"combCol\", 1); CombinationShapeCallback(\"combCol\", 0);");
    let comb = ok(&mut c, "performAddCombinationShape(2);");
    assert!(comb.as_str().unwrap_or("").contains("doCombinationShapeCreate"), "{comb}");

    ok(&mut c, "source performAnimSweep; window sweepWin; columnLayout sweepCol; radioButtonGrp -numberOfRadioButtons 2 tsRange; floatFieldGrp -numberOfFields 1 startTime; floatFieldGrp -numberOfFields 1 endTime; floatFieldGrp -numberOfFields 1 byTime; frameLayout animsweepStartEndFrame; radioButtonGrp -numberOfRadioButtons 2 uniform; radioButtonGrp -numberOfRadioButtons 2 close; radioButtonGrp -numberOfRadioButtons 2 degree; radioButtonGrp -numberOfRadioButtons 2 polyset;");
    ok(&mut c, "animsweepSetup(\"sweepCol\", 1); animsweepCallback(\"sweepCol\", 0);");
    let sweep = ok(&mut c, "performAnimSweep(2);");
    assert!(sweep.as_str().unwrap_or("").starts_with("animSweep "), "{sweep}");

    ok(&mut c, "source performAnimTurntable; window turnWin; columnLayout turnCol; intSliderGrp animTurntableFrames; radioButtonGrp -numberOfRadioButtons 2 animTurntableDirectionBtn;");
    ok(&mut c, "AnimTurntableSetup(\"turnCol\", 1); AnimTurntableCallback(\"turnCol\", 0);");
    let turn = ok(&mut c, "performAnimTurntable(2);");
    assert!(turn.as_str().unwrap_or("").starts_with("animTurntableCommand "), "{turn}");
}

#[test]
fn the_ik_handle_tool_sheet_builds_and_updates_its_context() {
    let mut c = Core::new();
    ok(&mut c, "source toolPropertyWindow1; source ikHandleProperties; window ikWin; tabLayout ikTabs; columnLayout ikPage; setParent ..; tabLayout -e ikTabs; toolPropertyWindow -e -location ikTabs; ikHandleProperties();");
    assert_eq!(ok(&mut c, "optionMenuGrp -exists ikHandleHOptionMenu;"), json!(true));
    assert_eq!(ok(&mut c, "checkBoxGrp -exists autoPriorityGrp;"), json!(true));
    assert_eq!(ok(&mut c, "floatSliderGrp -exists handleWeight;"), json!(true));
    ok(&mut c, "ikHandleHSetCallbacks(\"ikHandleHOptions\");");
    ok(&mut c, "ikHandleCtx -n ikTool; setToolTo ikTool; ikHandleHCallback(\"ikHandleHOptions\", \"autoPriorityOn\");");
    assert_eq!(ok(&mut c, "ikHandleCtx -q -autoPriorityH ikTool;"), json!(true));
}
