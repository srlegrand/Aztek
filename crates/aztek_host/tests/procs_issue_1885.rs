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

