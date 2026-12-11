//! Issue 1937: the IGES options, IK display windows, IK handle sheet and the startup helpers.

use aztek_host::Core;
use serde_json::{json, Value};

fn ok(c: &mut Core, src: &str) -> Value {
    c.mel_checked(src).unwrap_or_else(|e| panic!("{src}: {e}"))
}

fn int(c: &mut Core, src: &str) -> i64 {
    ok(c, src).as_i64().unwrap_or_else(|| panic!("{src} is not an int"))
}

#[test]
fn the_iges_options_round_trip() {
    let mut c = Core::new();
    ok(&mut c, "source iges_export_options; source iges_import_options;");
    ok(&mut c, "global string $gIges = \"\"; proc igesDone(string $s) { global string $gIges; $gIges = $s; } window igesWindow; scrollLayout igesScroll;");
    assert_eq!(int(&mut c, "iges_export_options(\"igesScroll\", \"post\", \"\", \"\");"), 1);
    ok(&mut c, "floatSliderGrp -e -value 2.5 iges_expScaleFactor;");
    assert_eq!(int(&mut c, "iges_export_options(\"igesScroll\", \"query\", \"\", \"igesDone\");"), 1);
    assert!(ok(&mut c, "eval(\"$gIges\")").as_str().unwrap_or("").contains("scaleFactor=2.5"));
    ok(&mut c, "restoreIgesExportDefaultOptions();");
    assert_eq!(ok(&mut c, "floatSliderGrp -q -v iges_expScaleFactor;"), json!(1.0));

    assert_eq!(int(&mut c, "iges_import_options(\"igesScroll\", \"post\", \"\", \"\");"), 1);
    ok(&mut c, "optionMenuGrp -e -select 3 igesDefaultTrimCurvesCollection; floatSliderGrp -e -v 0.5 igesImportScaleFactor; checkBox -e -v false igesLevelMappingOn;");
    assert_eq!(int(&mut c, "iges_import_options(\"igesScroll\", \"query\", \"\", \"igesDone\");"), 1);
    let options = ok(&mut c, "eval(\"$gIges\")");
    let text = options.as_str().unwrap_or("");
    assert!(text.contains("defaultTrimCurves=3") && text.contains("scaleFactor=0.5") && text.contains("levelMapping=0"), "{text}");
    ok(&mut c, "restoreIgesImportDefaultOptions();");
    assert!(ok(&mut c, "checkBox -q -v igesLevelMappingOn;").as_bool().unwrap_or(false));
}

#[test]
fn the_ik_display_windows_change_their_scales() {
    let mut c = Core::new();
    ok(&mut c, "source ikfkjdsWin; source ikHdsWin; source jdsWin;");
    ok(&mut c, "ikfkjdsWin();");
    assert_eq!(ok(&mut c, "floatSliderGrp -exists ikfkjdswidget;"), json!(true));
    ok(&mut c, "floatSliderGrp -e -v 3.5 ikfkjdswidget; ikfkjdsReset();");
    assert_eq!(ok(&mut c, "floatSliderGrp -q -v ikfkjdswidget;"), json!(1.0));
    ok(&mut c, "ikHdsWin();");
    assert_eq!(ok(&mut c, "floatSliderGrp -exists ikHdswidget;"), json!(true));
    ok(&mut c, "ikHdsReset();");
    assert_eq!(ok(&mut c, "floatSliderGrp -q -v ikHdswidget;"), json!(1.0));
    ok(&mut c, "jdsWin(); jdsReset();");
    assert_eq!(ok(&mut c, "window -exists jdsWnd;"), json!(true));
}

#[test]
fn the_ik_handle_sheet_reads_its_context() {
    let mut c = Core::new();
    ok(&mut c, "source ikHandleValues; window ikSheetWindow; columnLayout ikSheetColumn; frameLayout ikHandleHFrame; optionMenuGrp ikHandleHOptionMenu; menuItem -label \"ik2B\"; checkBoxGrp autoPriorityGrp; checkBoxGrp snapHandleGrp; checkBoxGrp forceSolverGrp; checkBoxGrp stickyGrp; intSliderGrp priority; floatSliderGrp handleWeight; floatSliderGrp handlePOWeight; toolPropertyWindow -e -location ikSheetWindow; string $ikCtx = `ikHandleCtx`;");
    ok(&mut c, "ikHandleHOptionValues($ikCtx, \"ikHandleCtx\");");
    assert_eq!(ok(&mut c, "checkBoxGrp -exists autoPriorityGrp;"), json!(true));
    ok(&mut c, "ikHandleValues($ikCtx);");
}

#[test]
fn the_create_node_option_vars_and_refresh_are_quiet() {
    let mut c = Core::new();
    ok(&mut c, "source initCreateNodeOptionVars;");
    ok(&mut c, "initCreateNodeOptionVars(); refreshCreateNodeUI();");
    assert_eq!(int(&mut c, "optionVar -q createTexturesWithPlacement;"), 1);
    assert_eq!(ok(&mut c, "optionVar -q create2dTextureType;"), json!("normal"));
    assert_eq!(int(&mut c, "optionVar -q createMaterialsWithShadingGroup;"), 1);
}

#[test]
fn the_cache_submenu_is_inserted_and_deleted_in_order() {
    let mut c = Core::new();
    ok(&mut c, "source insertPipelineSubMenu; global string $gMainWindow; $gMainWindow = `window mainLikeWindow`; menu -label \"Cache\" -tearOff true mainPipelineCacheMenu;");
    ok(&mut c, "insertPipelineSubMenu(\"aaaMenu\", \"Aaa\", \"buildAaa\"); insertPipelineSubMenu(\"zzzMenu\", \"Zzz\", \"buildZzz\"); insertPipelineSubMenu(\"mmmMenu\", \"Mmm\", \"buildMmm\");");
    assert_eq!(int(&mut c, "menu -q -numberOfItems mainPipelineCacheMenu;"), 3);
    ok(&mut c, "deletePipelineSubMenu(\"mmmMenu\");");
    assert_eq!(int(&mut c, "menu -q -numberOfItems mainPipelineCacheMenu;"), 2);
}

#[test]
fn the_render_sequence_and_window_state_helpers_use_option_vars() {
    let mut c = Core::new();
    ok(&mut c, "source initRenderSequence; source initMainWindow; source initToolSettings;");
    ok(&mut c, "optionVar -sv OverrideFileOutputDirectory \"/tmp/out\"; optionVar -sv RenderSequenceAlternateOutputFileLocation \"/tmp/alt\"; initRenderSequence();");
    assert_eq!(ok(&mut c, "optionVar -exists OverrideFileOutputDirectory;"), json!(false));
    ok(&mut c, "window stateWindow; optionVar -sv (\"stateWindow\" + \"State\") \"normal\"; storeWindowStates();");
    assert_eq!(ok(&mut c, "optionVar -exists (\"stateWindow\" + \"State\");"), json!(true));
    ok(&mut c, "restoreWindowStates();");
    ok(&mut c, "global string $gToolSettingsMainWindowLocation; $gToolSettingsMainWindowLocation = \"settingsLayout\"; redirectToolSettings(\"Main Window\"); redirectToolSettings(\"\");");
    assert_eq!(int(&mut c, "toolSettingsVisibilityStateChange(1, \"settingsLayout\");"), 1);
    ok(&mut c, "removeRenderSequenceAlternateOutputFileLocation();");
    assert_eq!(ok(&mut c, "optionVar -exists RenderSequenceAlternateOutputFileLocation;"), json!(false));
}
