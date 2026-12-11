//! The M–O utility batch: format and rotate-order tables, the shared modelling
//! preferences, the project file rules, the pivot and orientation commands, and the
//! NURBS helpers that act on real nodes.

use aztek_host::Core;
use serde_json::json;

fn ok(c: &mut Core, src: &str) -> serde_json::Value {
    c.mel_checked(src).unwrap_or_else(|e| panic!("{src}: {e}"))
}

fn int(c: &mut Core, src: &str) -> i64 {
    ok(c, src).as_i64().unwrap_or_else(|| panic!("{src} is not an int"))
}

fn err(c: &mut Core, src: &str) -> String {
    match c.mel_checked(src) {
        Ok(v) => panic!("{src}: expected an error, got {v}"),
        Err(e) => e,
    }
}

fn strings(c: &mut Core, src: &str) -> Vec<String> {
    match ok(c, src) {
        serde_json::Value::Array(a) => a.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect(),
        serde_json::Value::String(s) => vec![s],
        _ => vec![],
    }
}

fn rows() -> Vec<Vec<String>> {
    include_str!("../../../parity/mel_procs.tsv")
        .lines()
        .filter(|l| l.contains("procs_issue_1885.rs"))
        .map(|l| l.split('\t').map(str::to_owned).collect())
        .collect()
}

#[test]
fn every_done_row_has_a_procedure() {
    let rows = rows();
    assert!(rows.len() >= 25, "the batch ledger rows: {}", rows.len());
    let mut c = Core::new();
    for row in &rows {
        assert_eq!(row[4], "done", "{}: status", row[0]);
        assert!(row[5].ends_with("procs_issue_1885.rs"), "{}: evidence", row[0]);
        let file = row[3].trim_end_matches(".mel");
        ok(&mut c, &format!("source {file};"));
        assert_eq!(int(&mut c, &format!("exists {};", row[0])), 1, "{}", row[0]);
    }
}

#[test]
fn format_and_rotate_order_tables() {
    let mut c = Core::new();
    for (format, movie) in [("qt", 1), ("avi", 1), ("swf", 1), ("tif", 0), ("jpg", 0)] {
        assert_eq!(int(&mut c, &format!("multiframeFormat(\"{format}\");")), movie, "{format}");
    }
    for i in 0..6 {
        let old = int(&mut c, &format!("newToOldRotateOrder({i});"));
        assert_eq!(int(&mut c, &format!("oldToNewRotateOrder({old});")), i);
    }
    assert_eq!(int(&mut c, "newToOldRotateOrder(99);"), 7895418);
    assert_eq!(int(&mut c, "oldToNewRotateOrder(1);"), 0);
}

#[test]
fn the_environment_switch_for_material_templates() {
    let mut c = Core::new();
    ok(&mut c, "putenv \"MAYA_MTL_ASSIGN_ENABLE\" \"1\";");
    assert_eq!(int(&mut c, "materialTemplatesEnabled();"), 1);
    ok(&mut c, "putenv \"MAYA_MTL_ASSIGN_ENABLE\" \"0\";");
    assert_eq!(int(&mut c, "materialTemplatesEnabled();"), 0);
    ok(&mut c, "putenv \"MAYA_MTL_ASSIGN_ENABLE\" \"\";");
    assert_eq!(int(&mut c, "materialTemplatesEnabled();"), 0);
}

#[test]
fn modelling_preferences_and_context_detection() {
    let mut c = Core::new();
    assert_eq!(int(&mut c, "modelWithToolsAll(1);"), 1);
    assert_eq!(int(&mut c, "modelWithToolsAll(-1);"), 1);
    ok(&mut c, "optionVar -iv modelWithToolBevel 0;");
    assert_eq!(int(&mut c, "modelWithToolsAll(-1);"), -1);
    assert_eq!(int(&mut c, "modelWithToolsAll(0);"), 0);
    assert_eq!(int(&mut c, "modelWithToolsAll(-1);"), 0);

    assert_eq!(int(&mut c, "modelWithType(2);"), 2);
    assert_eq!(int(&mut c, "modelWithType(-1);"), 2);
    ok(&mut c, "optionVar -iv loftPolys 1;");
    assert_eq!(int(&mut c, "modelWithType(-1);"), -1);

    let current = strings(&mut c, "currentCtx;");
    assert_eq!(int(&mut c, &format!("global string $gMTSuperContext = \"{}\"; global string $gQDContext = \"q\"; global string $gMultiCutContext = \"m\"; global string $gConnectContext = \"c\"; modelingTookitActive();", current[0])), 1);
    assert_eq!(int(&mut c, "global string $gMTSuperContext; $gMTSuperContext = \"not-a-context\"; modelingTookitActive();"), 0);
}

#[test]
fn the_project_file_rule_tables() {
    let mut c = Core::new();
    let primary = strings(&mut c, "np_getPrimaryProjectFileRules(1);");
    assert_eq!(primary.len() % 3, 0);
    assert_eq!(primary.len(), 14 * 3);
    assert_eq!(&primary[0..3], ["Scenes", "scene", "scenes"]);
    let secondary = strings(&mut c, "np_getSecondaryProjectFileRules(1);");
    assert!(secondary.len() > 30);
    assert!(secondary.chunks(3).any(|r| r == ["MEL", "mel", "scripts"]));
    let widgets = strings(&mut c, "np_getDefaultFileRuleWidgets();");
    assert_eq!(widgets.len() % 2, 0);
    assert!(widgets.chunks(2).any(|r| r == ["scene", "scenes"]));
    let ignore = strings(&mut c, "np_getTranslatorIgnoreList();");
    assert!(ignore.contains(&"mel".to_string()));
    assert!(ignore.contains(&"mayaAscii".to_string()));
}

#[test]
fn pivot_orientation_and_browser_preferences() {
    let mut c = Core::new();
    ok(&mut c, "polyCube -n target; polyCube -n source;");
    ok(&mut c, "xform -ws -ro 0 45 0 target;");
    ok(&mut c, "select -r source target;");
    ok(&mut c, "matchPivotOrient();");
    assert_eq!(ok(&mut c, "xform -q -ws -ro source;"), json!([0.0, 45.0, 0.0]));

    ok(&mut c, "xform -piv 2 3 4 source;");
    let msg = err(&mut c, "select -r source; matchPivotOrient();");
    assert!(msg.contains("Select at least two") || msg.contains("object"), "{msg}");

    ok(&mut c, "optionVar -sv browserLocationScene \"/tmp\"; optionVar -iv browserLocationKeep 1; optionVar -iv unrelatedPref 3;");
    ok(&mut c, "np_resetBrowserPrefs();");
    assert_eq!(ok(&mut c, "optionVar -exists browserLocationScene;"), json!(false));
    assert_eq!(ok(&mut c, "optionVar -exists browserLocationKeep;"), json!(false));
    assert_eq!(ok(&mut c, "optionVar -exists unrelatedPref;"), json!(true));
}

#[test]
fn obsolete_and_birail_procedures_stop_with_a_message() {
    let mut c = Core::new();
    for call in [
        "obsoleteProc(\"oldThing\", \"oldThing.mel\");",
        "modelNodeNameScheme(1);",
        "mpBirailProperties();",
        "mpBirailValues(\"birail\");",
        "mpBirailHistoryAttributes(\"parent\", \"node\");",
        "mpBirailHistoryLink(\"parent\", \"node\");",
        "mpBirailHistoryReset(\"parent\", \"node\", \"widget\");",
        "modellingProperties(\"ctx\", \"name\", \"p\", \"r\", \"a\", \"l\", 1, 1, 1, 1);",
    ] {
        let msg = err(&mut c, call);
        assert!(msg.to_lowercase().contains("obsolete") || msg.contains("oldThing"), "{call}: {msg}");
    }
    ok(&mut c, "melCallbackAddRecentFile(\"/tmp/scene.mb\");");
}

#[test]
fn the_nurbs_menu_and_view_vector() {
    let mut c = Core::new();
    ok(&mut c, "window nurbsMenuWin; popupMenu nurbsMenu;");
    ok(&mut c, "nurbsConvertMM(\"nurbsMenu\");");
    assert_eq!(int(&mut c, "popupMenu -q -numberOfItems nurbsMenu;"), 5);
    ok(&mut c, "nurbsConvertMM(\"nurbsMenu\");");
    assert_eq!(int(&mut c, "popupMenu -q -numberOfItems nurbsMenu;"), 5);
    ok(&mut c, "deleteUI -window nurbsMenuWin;");

    ok(&mut c, "camera -n viewCam;");
    ok(&mut c, "lookThru viewCamShape;");
    let v = ok(&mut c, "nurbsViewDirectionVector(0);").as_array().unwrap().clone();
    assert_eq!(v.len(), 3);
    let length: f64 = v.iter().map(|x| x.as_f64().unwrap().powi(2)).sum::<f64>().sqrt();
    assert!((length - 1.0).abs() < 1e-4, "{v:?}");
}

#[test]
fn the_options_popup_name_and_flight_menu() {
    let mut c = Core::new();
    ok(&mut c, "createNode polyCube -n procedural;");
    let helpers = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/batch/issue_1885_helpers.mel");
    ok(&mut c, &format!("source \"{helpers}\";"));
    assert_eq!(strings(&mut c, "optionsPopupFile(\"procedural\");"), vec!["polyCubeOptionsPopup"]);
    ok(&mut c, "createNode transform -n plainNode;");
    assert_eq!(strings(&mut c, "optionsPopupFile(\"plainNode\");"), vec![""]);
    assert_eq!(strings(&mut c, "optionsPopupFile(\"missingNode\");"), vec![""]);

    ok(&mut c, "window flightWin; global string $gMainOpenFlightMenu = `menu -p flightWin`; menuItem -label \"One\";");
    ok(&mut c, "openFlightDeleteUI();");
    assert_eq!(ok(&mut c, "menu -q -exists $gMainOpenFlightMenu;"), json!(false));
}


#[test]
fn the_file_and_obj_option_pages_build_and_report() {
    let mut c = Core::new();
    ok(&mut c, "global proc issue1885Capture(string $s) { global string $gIssue1885Options; $gIssue1885Options = $s; }");
    ok(&mut c, "window optWin; columnLayout optCol;");
    assert_eq!(int(&mut c, "mayaFileOptions(\"optCol\", \"post\", \"v=1;\", \"issue1885Capture\");"), 1);
    assert_eq!(int(&mut c, "mayaFileOptions(\"optCol\", \"query\", \"\", \"issue1885Capture\");"), 1);
    assert_eq!(strings(&mut c, "global string $gIssue1885Options; $gIssue1885Options;"), vec!["v=1;"]);
    assert_eq!(int(&mut c, "mayaFileOptions(\"optCol\", \"other\", \"\", \"issue1885Capture\");"), 0);

    ok(&mut c, "checkBoxGrp -e -v1 0 mayaVerboseGrp; mayaFileOptions(\"optCol\", \"query\", \"\", \"issue1885Capture\");");
    assert_eq!(strings(&mut c, "global string $gIssue1885Options; $gIssue1885Options;"), vec!["v=0;"]);

    assert_eq!(int(&mut c, "objExportOptions(\"optCol\", \"post\", \"groups=0;ptgroups=1;materials=1;smoothing=0;normals=1;\", \"issue1885Capture\");"), 1);
    assert_eq!(int(&mut c, "objExportOptions(\"optCol\", \"query\", \"\", \"issue1885Capture\");"), 1);
    assert_eq!(strings(&mut c, "global string $gIssue1885Options; $gIssue1885Options;"), vec!["groups=0;ptgroups=1;materials=1;smoothing=0;normals=1"]);
    assert_eq!(int(&mut c, "radioButtonGrp -q -sl objGroups;"), 2);

    assert_eq!(int(&mut c, "objFileOptions(\"optCol\", \"post\", \"mo=1;lo=1;\", \"issue1885Capture\");"), 1);
    assert_eq!(int(&mut c, "radioButtonGrp -q -select objMultiObjGrp;"), 2);
    assert_eq!(ok(&mut c, "checkBoxGrp -q -value1 objLegacyVtxOrderGrp;"), json!(true));
    assert_eq!(int(&mut c, "objFileOptions(\"optCol\", \"query\", \"\", \"issue1885Capture\");"), 1);
    assert_eq!(strings(&mut c, "global string $gIssue1885Options; $gIssue1885Options;"), vec!["mo=1;lo=1"]);
    ok(&mut c, "radioButtonGrp -e -select 1 objMultiObjGrp; checkBoxGrp -e -value1 0 objLegacyVtxOrderGrp;");
    assert_eq!(int(&mut c, "objFileOptions(\"optCol\", \"query\", \"\", \"issue1885Capture\");"), 1);
    assert_eq!(strings(&mut c, "global string $gIssue1885Options; $gIssue1885Options;"), vec!["mo=0"]);
    assert_eq!(int(&mut c, "objFileOptions(\"optCol\", \"nope\", \"\", \"issue1885Capture\");"), 0);
    ok(&mut c, "deleteUI -window optWin;");
}

#[test]
fn characters_merge_into_the_last_selected() {
    let mut c = Core::new();
    ok(&mut c, "polyCube -n a; polyCube -n b; character -n first a.tx a.ty; character -n second b.tx b.ty;");
    ok(&mut c, "select -r first second;");
    assert_eq!(strings(&mut c, "mergeCharacters();"), vec!["second"]);
    assert_eq!(ok(&mut c, "objExists first;"), json!(false));
    assert_eq!(ok(&mut c, "objExists second;"), json!(true));
    let members = strings(&mut c, "character -q second;");
    assert!(members.contains(&"b.translateX".to_string()), "{members:?}");
    assert!(members.contains(&"a.translateX".to_string()), "{members:?}");
    let _ = err(&mut c, "select -cl; mergeCharacters();");
}

#[test]
fn a_curve_can_be_straightened() {
    let mut c = Core::new();
    ok(&mut c, "curve -d 1 -p 0 0 0 -p 1 1 0 -p 2 0 0 -p 3 1 0 -n wavy;");
    let flat = ok(&mut c, "getAttr wavy.cv[0:4096];").as_array().unwrap().len();
    let count = flat / 3;
    assert!(count >= 4, "{count}");
    let mut before = Vec::new();
    for i in 0..count {
        before.push(ok(&mut c, &format!("xform -q -ws -t wavy.cv[{i}];")).as_array().unwrap().clone());
    }
    ok(&mut c, "select -r wavy;");
    ok(&mut c, "modifySelectedCurves(\"straighten\", 1.0, 0.0);");
    let mut after = Vec::new();
    for i in 0..count {
        after.push(ok(&mut c, &format!("xform -q -ws -t wavy.cv[{i}];")).as_array().unwrap().clone());
    }
    assert_ne!(before, after, "the control points moved");
    for point in &after {
        assert!(point[2].as_f64().unwrap().abs() < 1e-6, "{after:?}");
    }

}

#[test]
fn component_sets_survive_the_cache_move() {
    let mut c = Core::new();
    ok(&mut c, "polyCube -n cached; sets -n cacheSet cached.f[0];");
    ok(&mut c, "moveSetsPostCache(\"cached\");");
    assert_eq!(strings(&mut c, "sets -q cacheSet;"), vec!["cached.f[0]"]);
    assert_eq!(ok(&mut c, "objExists cacheSet;"), json!(true));
}



#[test]
fn a_periodic_curve_reports_its_knots() {
    let mut c = Core::new();
    ok(&mut c, "source moveNurbsCurveSeam;");
    ok(&mut c, "circle -r 2 -n ring;");
    let curve = strings(&mut c, "ls -shapes -dag ring;")[0].clone();
    let knots = ok(&mut c, &format!("getNurbsCurveKnots(\"{curve}\");"));
    assert!(knots.as_array().unwrap().len() > 8, "{knots:?}");
    assert_eq!(int(&mut c, &format!("getAttr {curve}.form;")), 2);
}

#[test]
fn newly_created_objects_follow_the_placement_rule() {
    let mut c = Core::new();
    ok(&mut c, "optionVar -sv primitivePlacementRule \"AtOrigin\"; polyCube -n placed; move 5 6 7 placed; select -r placed;");
    ok(&mut c, "objectMoveCommand();");
    assert_eq!(ok(&mut c, "xform -q -ws -t placed;"), json!([0.0, 0.0, 0.0]));
    ok(&mut c, "move 5 6 7 placed; select -r placed; optionVar -sv primitivePlacementRule \"ViewCenter\"; objectMoveCommand();");
    let centre = ok(&mut c, "xform -q -ws -t placed;").as_array().unwrap().clone();
    assert!(centre.iter().any(|v| v.as_f64().unwrap() != 0.0), "{centre:?}");
}

#[test]
fn the_skin_joint_move_context_is_created_and_selected() {
    let mut c = Core::new();
    ok(&mut c, "moveJointsToolScript(0);");
    assert_eq!(strings(&mut c, "currentCtx;"), vec!["moveSkinJointsToolCtx"]);
    assert_eq!(ok(&mut c, "manipMoveContext -q -exists moveSkinJointsToolCtx;"), json!(true));
    assert_eq!(ok(&mut c, "manipMoveContext -q -preserveChildPosition moveSkinJointsToolCtx;"), json!(true));
}

#[test]
fn a_periodic_surface_reports_its_knots() {
    let mut c = Core::new();
    ok(&mut c, "source moveNurbsSurfaceSeam;");
    ok(&mut c, "cylinder -n tube;");
    let surface = strings(&mut c, "ls -shapes -dag tube;")[0].clone();
    let knots = ok(&mut c, &format!("getNurbsSurfaceKnots(\"{surface}\", 0);"));
    assert!(knots.as_array().unwrap().len() > 4, "{knots:?}");
}

#[test]
fn the_tool_property_sheets_build_headless() {
    let mut c = Core::new();
    ok(&mut c, "window sheetWin; columnLayout sheetCol;");
    for proc in ["orbitProperties()", "modelCurrentTimeProperties()", "meshRemapToolProperties()", "meshReorderToolProperties()"] {
        ok(&mut c, &format!("{proc};"));
    }
    assert_eq!(ok(&mut c, "floatSliderGrp -exists orbitScale;"), json!(true));
    assert_eq!(ok(&mut c, "radioButtonGrp -exists localOrbit;"), json!(true));
    assert_eq!(ok(&mut c, "text -exists text1;"), json!(true));
    assert_eq!(ok(&mut c, "columnLayout -exists meshRemapTool;"), json!(true));
    assert_eq!(ok(&mut c, "columnLayout -exists meshReorderTool;"), json!(true));
    ok(&mut c, "source toolPropertyWindow1; orbitCtx -lo false orbit; orbitValues(\"orbit\");");
    assert_eq!(ok(&mut c, "floatSliderGrp -exists orbitScale;"), json!(true));
    ok(&mut c, "modelCurrentTimeValues(\"modelCurrentTime\"); meshRemapToolValues(\"meshRemap\"); meshReorderToolValues(\"meshReorder\");");
    ok(&mut c, "deleteUI -window sheetWin;");
}

#[test]
fn the_modelling_values_follow_a_context() {
    let mut c = Core::new();
    ok(&mut c, "source toolPropertyWindow1; source modellingValues; window modelWin; columnLayout modelCol;");
    ok(&mut c, "radioButtonGrp -nrb 2 baseModellingOutputOptions; checkBoxGrp baseModellingReplaceOptions; radioButtonGrp -nrb 2 baseModellingCurveRangeOptions;");
    ok(&mut c, "global proc fakeModellingCtx(string $flag, string $option, string $tool) { return 1; }");
    ok(&mut c, "modellingValues(\"fakeTool\", \"fakeModellingCtx\", \"job\", \"icon.png\", \"help\", 1, 1, 1, 1);");
    assert_eq!(ok(&mut c, "checkBoxGrp -q -v1 baseModellingReplaceOptions;"), json!(true));
    ok(&mut c, "deleteUI -window modelWin;");
}

#[test]
fn the_nurbs_boolean_preset_joins_two_surfaces() {
    let mut c = Core::new();
    ok(&mut c, "source nurbsBooleanPreset; sphere -n a; sphere -n b; select -r a b;");
    ok(&mut c, "nurbsBooleanPreset(\"2\", {\"1\",\"1\",\"1\",\"0\"});");
    assert!(ok(&mut c, "ls -sl;").as_array().unwrap().len() >= 1);
}

#[test]
fn the_plugin_string_initializers_load_their_resources() {
    let mut c = Core::new();
    for proc in ["matrixNodesInitStrings", "mayaHIKInitStrings", "melProfilerInitStrings",
        "meshCompareInitStrings", "meshReorderInitStrings", "mlDeformerInitStrings",
        "motionMakerInitStrings", "nearestPointOnMeshInitStrings"] {
        ok(&mut c, &format!("source {proc};"));
        assert_eq!(int(&mut c, &format!("exists {proc};")), 1, "{proc}");
        ok(&mut c, &format!("{proc}();"));
    }
}

#[test]
fn the_renderable_object_filter_finds_meshes() {
    let mut c = Core::new();
    ok(&mut c, "source objectMaterialDiagnostics; polyCube -n shaded;");
    ok(&mut c, "objectMaterialDiagnostics();");
    assert_eq!(ok(&mut c, "itemFilter -exists renderableObjectShapeFilter;"), json!(true));
    let found = strings(&mut c, "lsThroughFilter renderableObjectShapeFilter;");
    assert!(found.iter().any(|n| n.contains("shaded")), "{found:?}");
}

#[test]
fn the_manipulator_value_sheets_follow_their_contexts() {
    let mut c = Core::new();
    ok(&mut c, "source toolPropertyWindow1; source manipMoveValues; source manipRotateValues; source manipScaleValues; window valuesWin; columnLayout valuesCol;");
    ok(&mut c, "textField axisOrientField; textField manipMoveSnapModeLabel; textField manipRotateSnapModeLabel; textField manipScaleSnapModeLabel; textField manipMoveXformConstraintModeLabel; textField manipRotateXformConstraintModeLabel; textField manipScaleXformConstraintModeLabel;");
    ok(&mut c, "floatField manipMoveOrientFieldX; floatField manipMoveOrientFieldY; floatField manipMoveOrientFieldZ; floatField manipRotateOrientFieldX; floatField manipRotateOrientFieldY; floatField manipRotateOrientFieldZ; floatField manipScaleOrientFieldX; floatField manipScaleOrientFieldY; floatField manipScaleOrientFieldZ; floatField manipMoveSnapValue; floatField manipRotateSnapValue; floatField manipScaleSnapValue;");
    ok(&mut c, "iconTextButton editPivotButton; iconTextButton resetPivotButton; iconTextButton manipMoveXformConstraintButton; iconTextButton manipRotateXformConstraintButton; iconTextButton manipScaleXformConstraintButton;");
    ok(&mut c, "checkBoxGrp preserveChildCheckBx; checkBoxGrp preserveUVCheckBx; checkBoxGrp pinComponentPivotCheckBx; checkBoxGrp snapPivotPosCheckBx; checkBoxGrp snapPivotOriCheckBx; checkBoxGrp bakePivotOriCheckBx; checkBoxGrp manipSnapCompRelative; checkBoxGrp manipSnapFaceVertex; checkBoxGrp UVNtriadUpdateCheckBox; checkBoxGrp TweakModeCheckBox; checkBoxGrp manipCenterTrackball; checkBoxGrp rotatePreserveChildCheckBx; checkBoxGrp rotatePreserveUVCheckBx; checkBoxGrp rotateModifyTranslationCheckBx; checkBoxGrp tweakModeCheckBox; checkBoxGrp scalePreserveChildCheckBx; checkBoxGrp scalePreserveUVCheckBx; checkBoxGrp preventNegativeScale;");
    ok(&mut c, "radioButtonGrp -nrb 2 pivotResetRadioGrp; radioButtonGrp -nrb 2 manipMoveXformConstraintAlongNormalRadioBtn; radioButtonGrp -nrb 2 manipRotateXformConstraintAlongNormalRadioBtn; radioButtonGrp -nrb 2 manipScaleXformConstraintAlongNormalRadioBtn; radioButtonGrp -nrb 4 manipPivotRadio;");
    ok(&mut c, "manipMoveValues(\"Move\");");
    assert_eq!(ok(&mut c, "textField -q -tx manipMoveSnapModeLabel;"), json!("Off"));
    ok(&mut c, "manipRotateValues(\"Rotate\");");
    assert_eq!(ok(&mut c, "textField -q -tx manipRotateSnapModeLabel;"), json!("Off"));
    ok(&mut c, "manipScaleValues(\"Scale\");");
    assert_eq!(ok(&mut c, "textField -q -tx manipScaleSnapModeLabel;"), json!("Off"));
    ok(&mut c, "deleteUI -window valuesWin;");
}

#[test]
fn the_pivot_reset_uses_the_manipulator_reset_mode() {
    let mut c = Core::new();
    ok(&mut c, "source manipPivotReset; polyCube -n pivotCube; move 2 3 4 pivotCube; select -r pivotCube;");
    ok(&mut c, "manipPivot -e -resetMode 0; manipPivotReset(1, 0);");
    let pivot = ok(&mut c, "xform -q -piv pivotCube;");
    assert!(pivot.as_array().unwrap().iter().all(|v| v.as_f64().unwrap() == 0.0), "{pivot:?}");
    ok(&mut c, "xform -piv 2 3 4 pivotCube; manipPivot -e -resetMode 1; manipPivotReset(1, 0);");
    let pivot = ok(&mut c, "xform -q -piv pivotCube;");
    assert!(pivot.as_array().unwrap().iter().all(|v| v.as_f64().unwrap() == 0.0), "{pivot:?}");
}

#[test]
fn the_move_key_and_nurbs_uv_pages_work() {
    let mut c = Core::new();
    ok(&mut c, "source toolPropertyWindow1; source moveKeyProperties; window moveKeyWin; columnLayout moveKeyCol;");
    ok(&mut c, "moveKeyProperties();");
    assert_eq!(ok(&mut c, "radioButtonGrp -q -numberOfRadioButtons moveKeyOption;"), json!(3));
    assert_eq!(ok(&mut c, "optionMenuGrp -q -numberOfItems moveKeyFunction;"), json!(3));
    ok(&mut c, "createMoveKeysRadioOptions();");
    ok(&mut c, "deleteUI -window moveKeyWin;");

    ok(&mut c, "source nurbsToggleEditUVMode; nurbsPlane -n uvPlane; select -r uvPlane;");
    ok(&mut c, "nurbsToggleEditUVMode();");
    let shape = strings(&mut c, "listRelatives -shapes uvPlane;")[0].clone();
    assert_eq!(ok(&mut c, &format!("nurbsUVSet -q -ue {shape};")), json!(true));
    ok(&mut c, "nurbsToggleEditUVMode();");
    assert_eq!(ok(&mut c, &format!("nurbsUVSet -q -ue {shape};")), json!(false));
}
