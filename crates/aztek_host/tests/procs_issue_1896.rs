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
    assert_eq!(rows.len(), 70, "ledger rows");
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

#[test]
fn the_hair_option_box_and_command_are_built() {
    let mut c = Core::new();
    ok(&mut c, "source performCreateHair;");
    let cmd = text(&mut c, "performCreateHair(2);");
    assert!(cmd.starts_with("doCreateHair "), "{cmd}");
    ok(&mut c, "window hairWin; columnLayout hairCol; intSliderGrp createHairUCount; intSliderGrp createHairVCount; intSliderGrp createHairPointsPerHair; checkBoxGrp createHairCreateRestCurves; checkBoxGrp createHairEdgeBounded; checkBoxGrp createHairEqualize; intSliderGrp createHairPassiveFill; radioButtonGrp -nrb 2 createHairSimulationType; radioButtonGrp -nrb 2 createHairGridPoints; floatSliderGrp createHairLength; floatSliderGrp createHairRandomization; intSliderGrp createHairHairsPerClump; optionMenuGrp createHairOutput; checkBoxGrp createHairCollideWithMesh; optionMenuGrp hsPlaceMenu;");
    ok(&mut c, "performCreateHairSetup(\"hairCol\", 0);");
    assert_eq!(int(&mut c, "optionVar -q createHairUCount;"), 8);
    ok(&mut c, "intSliderGrp -e -v 12 createHairUCount; performCreateHairCallback(\"hairCol\", 0);");
    assert_eq!(int(&mut c, "optionVar -q createHairUCount;"), 12);
    ok(&mut c, "createHairOutputDimControl(); createHairOptionsDimControl(); simulationTypeDimControl(); updateHSPlaceMenu(0);");
}

#[test]
fn the_animation_export_option_box_builds_its_command() {
    let mut c = Core::new();
    ok(&mut c, "source performExportAnim;");
    ok(&mut c, "window animWin; columnLayout animCol; textFieldGrp -tx \"/tmp/hero.atom\" exportFileWidget;");
    ok(&mut c, "animExportSetFile(\"/tmp/hero.atom\", \"atom\");");
    assert_eq!(text(&mut c, "optionVar -q animExportFileName;"), "hero.atom");
    assert!(text(&mut c, "animExportGetCurrentDir();").ends_with("/"));
    let cmd = text(&mut c, "performExportAnim(2);");
    assert!(cmd.starts_with("doExportAtom(1,"), "{cmd}");
    assert!(cmd.contains("hero.atom"), "{cmd}");
    ok(&mut c, "atomExportCallback(\"animCol\", 0);");
}

#[test]
fn auxiliary_nodes_show_and_hide() {
    let mut c = Core::new();
    ok(&mut c, "source showMinorNodes; source minorNodesWindow;");
    ok(&mut c, "showMinorNodes(1);");
    assert_eq!(int(&mut c, "optionVar -q minorNodeTypesDisplay;"), 1);
    ok(&mut c, "minorNodesWindow();");
    assert_eq!(ok(&mut c, "window -exists AuxiliaryNodeWindow;").as_bool(), Some(true));
    assert_eq!(int(&mut c, "minorNodeWinNeedRevert();"), 0);
    ok(&mut c, "minorNodesWindowEnable(0); minorNodesWinPopulate();");
}

#[test]
fn the_channel_control_window_and_names_build() {
    let mut c = Core::new();
    ok(&mut c, "source lockingKeyableWnd;");
    ok(&mut c, "polyCube -n lockCube;");
    let names = strs(&mut c, "lockingKeyableWnd_uiNames({\"translateX\", \"translateY\"}, \"lockCube\");");
    assert_eq!(names.len(), 2);
    ok(&mut c, "select -r lockCube; lockingKeyableWnd();");
    assert_eq!(ok(&mut c, "window -exists LockingKeyable;").as_bool(), Some(true));
    ok(&mut c, "setParent -m Object; menuItem -label \"Probe\"; buildChannelControlContextHelpItems(\"LockingKeyable\", \"Object\"); autoUpdateCC(); rebuildMenu(\"LKtabs\", \"LockingKeyable\");");
}

#[test]
fn lod_groups_are_built_with_thresholds() {
    let mut c = Core::new();
    ok(&mut c, "source lodUtils;");
    ok(&mut c, "polyCube -n lodHigh; polyCube -n lodLow; select -r lodHigh lodLow;");
    let made = strs(&mut c, "createLodGroup(0, 0);");
    assert_eq!(made.len(), 2);
    assert_eq!(ok(&mut c, &format!("objExists {};", made[1])).as_bool(), Some(true));
    assert_eq!(text(&mut c, &format!("nodeType {};", made[1])), "lodGroup");
    ok(&mut c, &format!("setBaseDistanceThreshold(1, \"{}\");", made[1]));
    assert_eq!(ok(&mut c, &format!("getAttr {}.threshold[0];", made[1])).as_f64().is_some(), true);
    assert_eq!(int(&mut c, &format!("needsBaseThreshold(\"{}\");", made[1]), ), 0);
    ok(&mut c, &format!("setDistanceThreshold(1, \"{}\"); setPercentageThreshold(1, \"{}\", 0);", made[1], made[1]));
    assert_eq!(text(&mut c, "lodRoot();"), "LOD_");
}

#[test]
fn deformer_tabs_and_common_options_build() {
    let mut c = Core::new();
    ok(&mut c, "source deformerOptionsTemplate;");
    ok(&mut c, "window deformerWin; tabLayout deformerTabs; columnLayout tabAdvanced; setParent ..; tabLayout -e -tt tabAdvanced \"Advanced\" deformerTabs;");
    ok(&mut c, "deformerSetOptionVars(\"cluster\", 1); deformerCommonUISetup(\"deformerWin\", 0, 2); deformerCommonUICallback(\"deformerWin\");");
    assert_eq!(int(&mut c, "optionVar -q deformerPositioning;"), 1);
    ok(&mut c, "tabLayout -e -selectTabIndex 2 deformerTabs; createTabUI(\"cluster\", \"deformerTabs\");");
    assert_eq!(int(&mut c, "optionVar -q deformerPositioning;"), 1);
    ok(&mut c, "deformerUICallback(\"cluster\", \"deformerWin\", 0);");
}

#[test]
fn the_illustrator_option_box_builds_its_tabs() {
    let mut c = Core::new();
    ok(&mut c, "source performCreateIllustratorCurves;");
    ok(&mut c, "window illWin; columnLayout illCol;");
    ok(&mut c, "performCreateIllustratorCurvesOptions();");
    assert_eq!(ok(&mut c, "radioButtonGrp -exists illustratorCreateTypeBtn;").as_bool(), Some(true));
    ok(&mut c, "makeIllustratorCurvesSetup(\"illCol\", 1); performCreateIllustratorCurves(0);");
}
