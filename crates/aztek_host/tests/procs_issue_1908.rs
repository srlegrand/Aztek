//! The wire, camera, shape-editor and ramp utilities: the multi-camera list, the
//! shape-editor tree selection scopes, the wire modes on real geometry, and the ramp
//! editor window.

use aztek_host::Core;
use serde_json::json;

fn ok(c: &mut Core, src: &str) -> serde_json::Value {
    c.mel_checked(src).unwrap_or_else(|e| panic!("{src}: {e}"))
}

fn int(c: &mut Core, src: &str) -> i64 {
    ok(c, src).as_i64().unwrap_or_else(|| panic!("{src} is not an int"))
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
        .filter(|l| l.contains("procs_issue_1908.rs"))
        .map(|l| l.split('\t').map(str::to_owned).collect())
        .collect()
}

#[test]
fn every_done_row_has_a_procedure() {
    let rows = rows();
    assert!(rows.len() >= 8, "the batch ledger rows: {}", rows.len());
    let mut c = Core::new();
    for row in &rows {
        if row[4] != "done" { continue; }
        let file = row[3].trim_end_matches(".mel");
        ok(&mut c, &format!("source {file};"));
        assert_eq!(int(&mut c, &format!("exists {};", row[0])), 1, "{}", row[0]);
    }
}

#[test]
fn the_multi_camera_list_follows_the_plugin() {
    let mut c = Core::new();
    ok(&mut c, "camera -n heroCam;");
    assert_eq!(strings(&mut c, "getMultiCameraRenderList(\"heroCamShape\");"), vec!["heroCamShape"]);
    assert_eq!(strings(&mut c, "getMultiCameraRenderList(\"missingCamera\");"), Vec::<String>::new());
    assert_eq!(int(&mut c, "multipleCamerasSupported();"), 0);
    assert_eq!(strings(&mut c, "getParentCameraRig(\"heroCamShape\");"), vec![""]);
    assert_eq!(strings(&mut c, "getMultiCameraChildren(\"heroCamShape\");"), vec!["heroCamShape"]);
}

#[test]
fn the_shape_editor_scopes_read_the_stored_selection() {
    let mut c = Core::new();
    ok(&mut c, "source getShapeEditorTreeviewSelection;");
    ok(&mut c, "optionVar -rm blendShapeEditorTreeViewSelection; optionVar -sva blendShapeEditorTreeViewSelection \"-1/-2/0\"; optionVar -sva blendShapeEditorTreeViewSelection \"blendShape1/blendShape2\"; optionVar -sva blendShapeEditorTreeViewSelection \"blendShape3\"; optionVar -sva blendShapeEditorTreeViewSelection \"blendShape1.-1/blendShape2.-1\"; optionVar -sva blendShapeEditorTreeViewSelection \"blendShape1.0\"; optionVar -sva blendShapeEditorTreeViewSelection \"blendShape2.0/blendShape2.1\"; optionVar -sva blendShapeEditorTreeViewSelection \"blendShape2.0.5500\"; optionVar -sva blendShapeEditorTreeViewSelection \"-1/blendShape1/-2\"; optionVar -sva blendShapeEditorTreeViewSelection \"blendShape1.1/blendShape1.-1\"; optionVar -sva blendShapeEditorTreeViewSelection \"blendShape1.1/blendShape1.-1\"; optionVar -sva blendShapeEditorTreeViewSelection \"1\"; optionVar -sva blendShapeEditorTreeViewSelection \"blendShape1.2\";");
        assert_eq!(strings(&mut c, "getShapeEditorTreeviewSelection(0);"), vec!["-1", "-2", "0"]);
    assert_eq!(strings(&mut c, "getShapeEditorTreeviewSelection(1);"), vec!["blendShape1", "blendShape2"]);
    assert_eq!(strings(&mut c, "getShapeEditorTreeviewSelection(3);"), vec!["blendShape1.-1", "blendShape2.-1"]);
    assert_eq!(strings(&mut c, "getShapeEditorTreeviewSelection(5);"), vec!["blendShape2.0", "blendShape2.1"]);
    assert_eq!(strings(&mut c, "getShapeEditorTreeviewSelection(20);"), vec!["blendShape1.1", "blendShape1.-1"]);
    assert_eq!(strings(&mut c, "getShapeEditorTreeviewSelection(30);"), vec!["1"]);
    assert_eq!(int(&mut c, "isShapeEditorRefItemSelected();"), 1);
    assert_eq!(strings(&mut c, "getShapeEditorTreeviewSelection(31);"), vec!["blendShape1.2"]);
    assert_eq!(strings(&mut c, "filterSingleBSD({\"blendShape1.1\", \"blendShape1.-1\"});"), vec!["blendShape1.1", "blendShape1.-1"]);
    assert_eq!(strings(&mut c, "filterSingleBSD({\"blendShape1.1\", \"blendShape2.1\"});"), Vec::<String>::new());
    assert_eq!(strings(&mut c, "getShapeEditorTreeviewSelection(99);"), Vec::<String>::new());
    ok(&mut c, "optionVar -rm blendShapeEditorTreeViewSelection;");
    assert_eq!(strings(&mut c, "getShapeEditorTreeviewSelection(0);"), Vec::<String>::new());
}


#[test]
fn the_blend_shape_panel_menu_and_context_help() {
    let mut c = Core::new();
    ok(&mut c, "source ContextHelp; source createBlendShapePanelMenu; source buildPanelPopupMenu;");
    ok(&mut c, "window blendWin; blendShapePanel blendPanel;");
    ok(&mut c, "createBlendShapePanelMenu(\"blendPanel\");");
    assert_eq!(ok(&mut c, "menu -q -exists blendPanelEditMenu;"), json!(true));
    assert!(int(&mut c, "menu -q -ni blendPanelEditMenu;") >= 3);
    assert_eq!(ok(&mut c, "menu -q -exists blendPanelOptionsMenu;"), json!(true));
    assert_eq!(ok(&mut c, "hasContextHelpProc(\"blendPanel\");"), json!(1));
    ok(&mut c, "optionVar -iv blendShapeEditHUD 0; toggleBlendShapeEditHUD();");
    assert_eq!(ok(&mut c, "optionVar -q blendShapeEditHUD;"), json!(1));
    ok(&mut c, "string $menuBlend = `menu -p blendWin`; menuItem -label \"One\";");
    ok(&mut c, "buildOtherPanelSubItemsNow($menuBlend, \"blendPanel\");");
    ok(&mut c, "deleteUI -window blendWin;");
}

#[test]
fn the_history_table_lists_the_input_nodes() {
    let mut c = Core::new();
    ok(&mut c, "source detachHistoryTable; polyCube -n historyBox;");
    let history = strings(&mut c, "listHistory historyBox;");
    assert!(!history.is_empty(), "the cube has construction history");
    ok(&mut c, &format!("select -r historyBox; detachHistoryTable(\"historyBox\", 0, \"input\", \"{}\");", history.join(" ")));
    assert_eq!(ok(&mut c, "window -q -exists showHistoryWindow;"), json!(true));
    assert_eq!(ok(&mut c, "optionMenu -exists option0;"), json!(true));
    assert_eq!(ok(&mut c, "optionMenu -exists optionShow0;"), json!(true));
    ok(&mut c, "detachHistoryTable(\"historyBox\", 0, \"input\", \"\");");
    assert_eq!(ok(&mut c, "window -q -exists showHistoryWindow;"), json!(true));
    ok(&mut c, "deleteUI -window showHistoryWindow;");
    let lead = strings(&mut c, "getLeadSelectionItem();");
    assert!(lead.iter().any(|n| n.contains("historyBox")), "{lead:?}");
    ok(&mut c, "window historyMenuWin; menu historyMenu;");
    ok(&mut c, "buildHistoryContextHelpItems(\"root\", \"historyMenu\");");
    assert!(int(&mut c, "menu -q -ni historyMenu;") >= 1);
    ok(&mut c, "text -w 100 dropText; int $rect[] = historyTableDropRectCB(\"dropText\", 3, 4);");
    assert_eq!(ok(&mut c, "size(historyTableDropRectCB(\"dropText\", 3, 4));"), json!(4));
    ok(&mut c, "deleteUI -window historyMenuWin;");
}
