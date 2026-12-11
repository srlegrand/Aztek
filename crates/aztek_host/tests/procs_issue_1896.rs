//! Batch 1896: console formatting, the hypershade tab filters and the marking menu registrations.

use aztek_host::Core;
use serde_json::Value;

fn ok(c: &mut Core, src: &str) -> Value {
    c.mel_checked(src).unwrap_or_else(|e| panic!("{src}: {e}"))
}

fn int(c: &mut Core, src: &str) -> i64 {
    ok(c, src).as_i64().unwrap_or_else(|| panic!("{src} is not an int"))
}

fn text(c: &mut Core, src: &str) -> String {
    ok(c, src).as_str().unwrap_or_else(|| panic!("{src} is not a string")).to_string()
}

fn strs(c: &mut Core, src: &str) -> Vec<String> {
    ok(c, src).as_array().unwrap_or_else(|| panic!("{src} is not an array"))
        .iter().map(|v| v.as_str().unwrap_or("").to_string()).collect()
}

fn rows() -> Vec<Vec<String>> {
    include_str!("../../../parity/mel_procs.tsv").lines()
        .filter(|l| l.contains("procs_issue_1896.rs"))
        .map(|l| l.split('\t').map(str::to_owned).collect())
        .collect()
}

#[test]
fn every_ledger_procedure_is_defined() {
    let rows = rows();
    assert_eq!(rows.len(), 21, "ledger rows");
    let mut c = Core::new();
    ok(&mut c, "source uiRes;");
    for row in &rows {
        assert_eq!(row[4], "done", "{}", row[0]);
        ok(&mut c, &format!("source {};", row[3].trim_end_matches(".mel")));
        assert_eq!(int(&mut c, &format!("exists {};", row[0])), 1, "{}", row[0]);
    }
}

#[test]
fn console_indentation_has_levels_and_a_reset() {
    let mut c = Core::new();
    ok(&mut c, "source formatPrint;");
    assert_eq!(int(&mut c, "FP_reset();"), 0);
    assert_eq!(int(&mut c, "FP_startLevel();"), 1);
    assert_eq!(int(&mut c, "FP_startLevel();"), 2);
    assert_eq!(int(&mut c, "FP_endLevel();"), 1);
    assert_eq!(int(&mut c, "FP_endLevel();"), 0);
    assert_eq!(int(&mut c, "FP_endLevel();"), 0);
    ok(&mut c, "FP_setComment(1); FP_setComment(1); FP_setComment(0);");
    ok(&mut c, "FP_setHighlight(1); FP_setHighlight(0);");
    assert_eq!(int(&mut c, "FP_reset();"), 0);
}

#[test]
fn multiple_blank_lines_are_separated_by_one_space() {
    let mut c = Core::new();
    ok(&mut c, "source formatPrint;");
    assert_eq!(text(&mut c, "FP_expandMultipleNewLines(\"a\\n\\nb\");"), "a\n \nb");
    assert_eq!(text(&mut c, "FP_expandMultipleNewLines(\"\\na\");"), " \na");
    ok(&mut c, "formatPrint(\"one\\ntwo\"); FP_startLevel(); formatPrint(\"three\\n\");");
}

#[test]
fn the_tab_filter_table_maps_names_and_filters() {
    let mut c = Core::new();
    ok(&mut c, "source filteredCollection;");
    let types = strs(&mut c, "filteredCollection_ListTypes();");
    assert!(types.contains(&"Materials".to_string()), "{types:?}");
    assert!(types.contains(&"All Nodes".to_string()), "{types:?}");
    assert_eq!(text(&mut c, "filteredCollection_InternalName(\"Materials\");"), "Materials");
    assert_eq!(text(&mut c, "filteredCollection_InternalName(\"Textures\");"), "Textures");
    assert_eq!(text(&mut c, "filteredCollection_RealFilterName(\"Materials\");"), "DefaultMaterialsFilter");
    assert_eq!(text(&mut c, "filteredCollection_InternalFromFilter(\"DefaultTexturesFilter\");"), "Textures");
    assert_eq!(text(&mut c, "filteredCollection_InternalName(\"no such tab\");"), "");
}

#[test]
fn related_filters_name_their_group() {
    let mut c = Core::new();
    ok(&mut c, "source filteredCollection;");
    assert_eq!(strs(&mut c, "filteredCollection_RelatedFilters(\"AllNodes\");"), vec!["ALL".to_string()]);
    assert_eq!(strs(&mut c, "filteredCollection_RelatedFilters(\"Textures\");"), vec!["Texture".to_string(), "".to_string()]);
    assert_eq!(strs(&mut c, "filteredCollection_RelatedFilters(\"ShadingGroups\");"), vec!["ShadingGroup".to_string(), "".to_string()]);
    assert_eq!(strs(&mut c, "filteredCollection_RelatedFilters(\"mrLens\");"), vec!["".to_string()]);
    ok(&mut c, "filteredCollection(); initializeHyperShadeTabFilterTypes();");
}

#[test]
fn marking_menu_files_and_registrations_are_named() {
    let mut c = Core::new();
    ok(&mut c, "source menuEditorSetup;");
    assert_eq!(text(&mut c, "generateMarkingMenuEditorFilenameFromAnnotation(\"My Menu\");"), "menu_My Menu");
    assert_eq!(int(&mut c, "isMenuRegisteredWithMenuEditor(\"My Menu\");"), 0);
    assert_eq!(int(&mut c, "registerMenuWithMenuEditor(\"wrong.mel\", \"My Menu\");"), 0);
    assert_eq!(int(&mut c, "registerMenuWithMenuEditor(\"menu_My Menu\", \"My Menu\");"), 0);
}

#[test]
fn hotbox_option_variable_names_and_lookups() {
    let mut c = Core::new();
    ok(&mut c, "source menuEditorSetup;");
    assert_eq!(text(&mut c, "generateNameOfHotBoxOptionVar(\"North\", 1);"), "nameOfHotBoxNorth1MarkingMenu");
    assert_eq!(int(&mut c, "isHotBoxMenuDefined(\"North\", 1);"), 0);
    ok(&mut c, "optionVar -sv nameOfHotBoxNorth1MarkingMenu \"Fancy\";");
    assert_eq!(text(&mut c, "getScriptNameForHotBoxMenu(\"North\", 1);"), "");
    assert_eq!(int(&mut c, "isHotBoxMenuDefined(\"North\", 1);"), 0);
    ok(&mut c, "registerHotBoxMenuWithMenuEditor(\"menu_Fancy\", \"Fancy\", \"North\", 1, 0, 0);");
    assert_eq!(text(&mut c, "optionVar -q nameOfHotBoxNorth1MarkingMenu;"), "Fancy");
}
