//! The first slice of issue 1882: the obsolete callbacks, the run-up wrappers, the graph-editor
//! option procedures, key scaling/snapping and the small UI helpers.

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

fn nums(c: &mut Core, src: &str) -> Vec<f64> {
    ok(c, src)
        .as_array()
        .map(|a| a.iter().filter_map(Value::as_f64).collect())
        .unwrap_or_default()
}

fn truth(v: Value) -> bool {
    v.as_bool().unwrap_or_else(|| v.as_i64() == Some(1))
}

fn int(c: &mut Core, src: &str) -> i64 {
    ok(c, src).as_i64().unwrap_or_else(|| panic!("{src} is not an int"))
}

#[test]
fn the_retired_birail_callbacks_warn_and_leave_the_scene_alone() {
    let mut c = Core::new();
    ok(&mut c, "source dpBirailProperties; source dpBirailValues; source dpBirailHistoryAttributes; source dpBirailHistoryLink; source dpBirailHistoryReset;");
    ok(&mut c, "dpBirailProperties();");
    ok(&mut c, "dpBirailValues(\"birailTool\");");
    ok(&mut c, "dpBirailHistoryAttributes(\"parent\", \"birail1\");");
    ok(&mut c, "dpBirailHistoryLink(\"parent\", \"birail1\");");
    assert_eq!(ok(&mut c, "dpBirailHistoryReset(\"parent\", \"birail1\", \"widget\");"), json!(""));
    assert_eq!(ok(&mut c, "objExists birail1;"), json!(false));
}

#[test]
fn the_drag_payload_names_the_deformer_reorder_callback() {
    let mut c = Core::new();
    ok(&mut c, "source dragDeformersReorder;");
    assert_eq!(strs(&mut c, "`dragDeformersReorder(\"node\", 10, 20, 0)`;"), vec!["deformersReorder".to_string()]);
}

#[test]
fn the_obsolete_runup_is_reported_and_the_two_runup_helpers_run() {
    let mut c = Core::new();
    ok(&mut c, "source dynRunupAndCache; source dynRunup; source dynRunupForBatchRender;");
    assert_eq!(int(&mut c, "dynRunupAndCache();"), 1);
    assert_eq!(int(&mut c, "dynRunup(12);"), 1);
    ok(&mut c, "polyCube -n runupCube; dynRunupForBatchRender();");
    assert_eq!(ok(&mut c, "objExists runupCube;"), json!(true));
}

#[test]
fn the_body_part_toggle_keeps_the_selection() {
    let mut c = Core::new();
    ok(&mut c, "source doToggleAutoActivateBodyPart; sphere -n body; select -r body;");
    ok(&mut c, "doToggleAutoActivateBodyPart();");
    assert_eq!(strs(&mut c, "`ls -sl`;"), vec!["body".to_string()]);
}

#[test]
fn the_custom_filter_flag_is_returned() {
    let mut c = Core::new();
    ok(&mut c, "source filterUICustomFiltersLoaded;");
    assert_eq!(int(&mut c, "filterUICustomFiltersLoaded();"), 0);
    ok(&mut c, "global int $gFilterUICustomFiltersLoaded; $gFilterUICustomFiltersLoaded = 1;");
    assert_eq!(int(&mut c, "filterUICustomFiltersLoaded();"), 1);
}

#[test]
fn the_max_distance_switch_enables_and_dims_the_slider() {
    let mut c = Core::new();
    ok(&mut c, "source dynMaxDistance;");
    ok(&mut c, "window maxDistWindow; columnLayout maxDistColumn; floatSliderGrp maxDistSlider;");
    ok(&mut c, "dynMaxDistance(\"maxDistColumn\", \"maxDistSlider\", 0);");
    assert_eq!(ok(&mut c, "floatSliderGrp -q -enable maxDistSlider;"), json!(false));
    ok(&mut c, "dynMaxDistance(\"maxDistColumn\", \"maxDistSlider\", 1);");
    assert_eq!(ok(&mut c, "floatSliderGrp -q -enable maxDistSlider;"), json!(true));
}

#[test]
fn scaling_keys_moves_the_keys_around_the_time_pivot() {
    let mut c = Core::new();
    ok(&mut c, "source doScaleKeyArgList;");
    ok(&mut c, "polyCube -n scaleBox; setKeyframe -t 1 -v 0 scaleBox.tx; setKeyframe -t 10 -v 4 scaleBox.tx; select -r scaleBox;");
    let args = "\"1\",\"\",\"1\",\"0\",\"20\",\"2\",\"0\",\"1\",\"0\",\"none\",\"0\",\"0\",\"0\",\"0\",\"animationList\",\"1\",\"noOptions\",\"0\",\"0\",\"0\",\"1\"";
    let rc = int(&mut c, &format!("doScaleKeyArgList(\"4\", {{{args}}});"));
    assert!(rc > 0, "scaleKey reported {rc}");
    assert_eq!(nums(&mut c, "`keyframe -q -tc scaleBox.tx`;"), vec![2.0, 20.0]);
    assert_eq!(int(&mut c, "`keyframe -q -kc scaleBox.tx`;"), 2);
}

#[test]
fn snapping_keys_uses_the_time_multiple() {
    let mut c = Core::new();
    ok(&mut c, "source doSnapKeyArgList;");
    ok(&mut c, "polyCube -n snapBox; setKeyframe -t 1 -v 0 snapBox.tx; setKeyframe -t 12 -v 4 snapBox.tx; select -r snapBox;");
    let args = "\"0\",\"none\",\"0\",\"0\",\"0\",\"0\",\"1\",\"\",\"1\",\"0\",\"5\",\"1\",\"0\",\"animationList\",\"noOptions\",\"0\",\"0\",\"1\"";
    ok(&mut c, &format!("doSnapKeyArgList(\"3\", {{{args}}});"));
    let times = nums(&mut c, "`keyframe -q -tc snapBox.tx`;");
    assert_eq!(times, vec![0.0, 10.0]);
}

#[test]
fn a_sound_import_returns_the_audio_node() {
    let mut c = Core::new();
    // A mono, 8-bit, 8 kHz WAV with one sample.
    let mut wav = Vec::new();
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&37u32.to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&8000u32.to_le_bytes());
    wav.extend_from_slice(&8000u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&8u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&1u32.to_le_bytes());
    wav.push(128);
    std::fs::write("/tmp/aztek_issue1882_sound.wav", wav).unwrap();
    ok(&mut c, "source doSoundImportArgList; global string $gPlayBackSlider; $gPlayBackSlider = \"\";");
    let node = ok(&mut c, "doSoundImportArgList(\"1\", {\"/tmp/aztek_issue1882_sound.wav\", \"0\"});");
    let name = node.as_str().unwrap_or("").to_string();
    assert!(!name.is_empty(), "no sound node: {node}");
    assert_eq!(ok(&mut c, &format!("objExists {name};")), json!(true));
    assert_eq!(ok(&mut c, "size(`ls -type audio`);"), json!(1));
}

#[test]
fn the_graph_editor_option_procedures_edit_an_editor() {
    let mut c = Core::new();
    ok(&mut c, "source doShowBufferCurvesArgList; source doShowResultsArgList; source doStackedCurvesArgList;");
    ok(&mut c, "window graphOptWindow; animCurveEditor graphOptEditor;");
    ok(&mut c, "doShowBufferCurvesArgList(\"1\", {\"1\", \"graphOptEditor\"});");
    assert_eq!(ok(&mut c, "animCurveEditor -q -showBufferCurves graphOptEditor;"), json!(true));
    ok(&mut c, "doShowResultsArgList(\"1\", {\"1\", \"8\", \"interactive\", \"graphOptEditor\"});");
    assert_eq!(ok(&mut c, "animCurveEditor -q -showResults graphOptEditor;"), json!(true));
    ok(&mut c, "doStackedCurvesArgList(\"1\", {\"0\", \"10\", \"2\", \"graphOptEditor\"});");
    assert_eq!(ok(&mut c, "animCurveEditor -q -stackedCurves graphOptEditor;"), json!(true));
}

#[test]
fn particle_render_attributes_are_added_with_their_defaults() {
    let mut c = Core::new();
    ok(&mut c, "source dynAddParticleAttr; particle -n dust;");
    ok(&mut c, "dynAddParticleAttr(\"dustShape\", \"mass:2.5:floatSlider:0:10\");");
    assert!(truth(ok(&mut c, "attributeExists \"mass\" dustShape;")));
    assert_eq!(ok(&mut c, "getAttr dustShape.mass;"), json!(2.5));
    assert!(truth(ok(&mut c, "getAttr -settable dustShape.mass;")));
    ok(&mut c, "dynAddParticleAttr(\"dustShape\", \"label:hello:textfield\");");
    assert_eq!(ok(&mut c, "getAttr dustShape.label;"), json!("hello"));
    ok(&mut c, "dynAddParticleAttr(\"dustShape\", \"glow:1:toggleBtn\");");
    assert!(truth(ok(&mut c, "getAttr dustShape.glow;")));
    ok(&mut c, "dynAddParticleAttr(\"dustShape\", \"history:0:vectorArray\");");
    assert!(truth(ok(&mut c, "attributeExists \"history\" dustShape;")));
    assert!(truth(ok(&mut c, "attributeExists \"history0\" dustShape;")));
}

#[test]
fn typing_a_float_past_the_slider_range_widens_the_range() {
    let mut c = Core::new();
    ok(&mut c, "source dynFloatMinMax;");
    ok(&mut c, "window floatRangeWindow; columnLayout floatRangeColumn; floatSliderGrp -min 0 -max 1 floatRangeSlider;");
    ok(&mut c, "floatSliderGrp -e -value 4 floatRangeSlider;");
    ok(&mut c, "string $fctx = `dollyCtx`; dynFloatMinMax($fctx, \"dollyCtx\", \"floatRangeSlider\", \"-scale\", 0, 100);");
    assert_eq!(ok(&mut c, "floatSliderGrp -q -max floatRangeSlider;"), json!(8.0));
    assert_eq!(ok(&mut c, "floatSliderGrp -q -min floatRangeSlider;"), json!(0.0));
    ok(&mut c, "floatSliderGrp -e -value -3 floatRangeSlider;");
    ok(&mut c, "string $fctx2 = `dollyCtx`; dynFloatMinMax($fctx2, \"dollyCtx\", \"floatRangeSlider\", \"-scale\", 0, 100);");
    assert_eq!(ok(&mut c, "floatSliderGrp -q -min floatRangeSlider;"), json!(-6.0));
}

#[test]
fn typing_an_int_past_the_slider_range_widens_the_range() {
    let mut c = Core::new();
    ok(&mut c, "source dynIntMinMax;");
    ok(&mut c, "window intRangeWindow; columnLayout intRangeColumn; intSliderGrp -min 0 -max 1 intRangeSlider;");
    ok(&mut c, "intSliderGrp -e -value 5 intRangeSlider;");
    ok(&mut c, "string $ictx = `dollyCtx`; dynIntMinMax($ictx, \"dollyCtx\", \"intRangeSlider\", \"-boxDollyType\", 0, 100);");
    assert_eq!(ok(&mut c, "intSliderGrp -q -max intRangeSlider;"), json!(10));
}

#[test]
fn the_attribute_window_updates_stop_their_jobs_once_closed() {
    let mut c = Core::new();
    ok(&mut c, "source dynUpdateAttrWin; source dynUpdateDeleteAttrWin; source dynUpdateRenameAttrWin;");
    ok(&mut c, "window AddAttrWin; global int $gDynAddAttrUpdateJob; $gDynAddAttrUpdateJob = 11;");
    ok(&mut c, "dynUpdateAttrWin();");
    assert_eq!(int(&mut c, "eval(\"$gDynAddAttrUpdateJob\") == 0;"), 1);
    ok(&mut c, "window DeleteAttrWin; global string $gDeleteAttrWin; $gDeleteAttrWin = \"DeleteAttrWin\"; global int $gDynDeleteAttrUpdateJob; $gDynDeleteAttrUpdateJob = 12;");
    ok(&mut c, "dynUpdateDeleteAttrWin();");
    assert_eq!(int(&mut c, "eval(\"$gDynDeleteAttrUpdateJob\") == 0;"), 1);
    ok(&mut c, "window RenameAttrWin; global string $gRenameAttrWin; $gRenameAttrWin = \"RenameAttrWin\"; global int $gDynRenameAttrUpdateJob; $gDynRenameAttrUpdateJob = 13;");
    ok(&mut c, "dynUpdateRenameAttrWin();");
    assert_eq!(int(&mut c, "eval(\"$gDynRenameAttrUpdateJob\") == 0;"), 1);
}

#[test]
fn a_bookmark_edit_rejects_unknown_names() {
    let mut c = Core::new();
    ok(&mut c, "source editBookmark;");
    assert_eq!(int(&mut c, "catch(editBookmark(\"noSuchBookmark\"));"), 1);
}

#[test]
fn the_dynamics_filters_are_rebuilt_with_the_particle_type() {
    let mut c = Core::new();
    ok(&mut c, "source dynamicsLoaded;");
    ok(&mut c, "itemFilter -byType mesh -classification builtIn renderableObjectShapeFilter; itemFilter -byType mesh -classification builtIn renderableObjectSetFilter; itemFilter -byType shadingEngine -classification builtIn DefaultShadingGroupsFilter;");
    ok(&mut c, "dynamicsLoaded();");
    assert_eq!(ok(&mut c, "itemFilter -exists renderableObjectsAndSetsFilter;"), json!(true));
    assert_eq!(ok(&mut c, "itemFilter -exists lightLinkingObjectFilter;"), json!(true));
    assert_eq!(ok(&mut c, "itemFilter -q -classification renderableObjectsAndSetsFilter;"), json!("builtIn"));
}

#[test]
fn placeholders_are_substituted_in_item_commands() {
    let mut c = Core::new();
    ok(&mut c, "source executeCmdOnItems; source executeForEachObject;");
    let made = strs(&mut c, "`executeCmdOnItems(\"polyCube -n %0\", {\"firstBox\"})`;");
    assert!(made.iter().any(|n| n == "firstBox"), "{made:?}");
    assert_eq!(ok(&mut c, "objExists firstBox;"), json!(true));
    let more = strs(&mut c, "`executeForEachObject({\"one\", \"two\"}, \"polySphere -n %s\")`;");
    assert!(more.iter().any(|n| n == "one") && more.iter().any(|n| n == "two"), "{more:?}");
    assert_eq!(ok(&mut c, "objExists one;"), json!(true));
    assert_eq!(ok(&mut c, "objExists two;"), json!(true));
}

#[test]
fn extending_a_selected_curve_keeps_the_result_selected() {
    let mut c = Core::new();
    ok(&mut c, "source extendCurvePresetArgList; curve -d 3 -p 0 0 0 -p 1 0 0 -p 2 0 0 -n baseCurve; select -r baseCurve;");
    ok(&mut c, "extendCurvePresetArgList(\"2\", {\"0\",\"1\",\"0\",\"0\",\"1.0\",\"0\",\"0\",\"0\",\"0\",\"1\",\"0\",\"1\"});");
    let selected = strs(&mut c, "`ls -sl`;");
    assert!(!selected.is_empty(), "nothing selected after the extend");
    assert!(ok(&mut c, "objExists baseCurve;").as_bool().unwrap_or(false));
}

#[test]
fn black_box_filtering_keeps_published_members_and_the_original() {
    let mut c = Core::new();
    ok(&mut c, "source filterBlackBoxNodes;");
    ok(&mut c, "polyCube -n visibleBox; polyCube -n hiddenBox;");
    let same = strs(&mut c, "`filterBlackBoxNodes({\"visibleBox\"}, 0)`;");
    assert_eq!(same, vec!["visibleBox".to_string()]);
    ok(&mut c, "container -n boxAsset visibleBox hiddenBox; setAttr boxAsset.blackBox 1;");
    let filtered = strs(&mut c, "`filterBlackBoxNodes({\"visibleBox\", \"hiddenBox\", \"visibleBox\"}, 0)`;");
    assert!(!filtered.is_empty());
    assert_eq!(filtered.last().map(String::as_str), Some("visibleBox"));
}

#[test]
fn deformer_sets_and_exportable_deformers_are_listed() {
    let mut c = Core::new();
    ok(&mut c, "source findDeformerSet; source findExportableDeformers;");
    ok(&mut c, "polySphere -n deformBall; cluster -n bend; select -r deformBall;");
    let sets = strs(&mut c, "`findDeformerSet()`;");
    assert!(!sets.is_empty(), "no deformer set found");
    assert_eq!(ok(&mut c, &format!("objExists {};", sets[0])), json!(true));
    let deformers = strs(&mut c, "`findExportableDeformers()`;");
    assert!(deformers.iter().any(|d| d.starts_with("cluster") || d == "bend"), "{deformers:?}");
}

#[test]
fn menus_are_found_by_label_and_menu_items_by_label() {
    let mut c = Core::new();
    ok(&mut c, "source findMenuSetFromLabel; source findMenuFromMenuSet; source findMenuItemFromLabel;");
    ok(&mut c, "window menuLabelWindow; menu -label \"Edit Things\" editThingsMenu; menuSet namedSet -label \"Labeled Set\"; menuSet -e -addMenu editThingsMenu namedSet;");
    let sets = strs(&mut c, "`menuSet -allMenuSets`;");
    if sets.is_empty() {
        assert_eq!(ok(&mut c, "findMenuSetFromLabel(\"Labeled Set\");"), json!(""));
    } else {
        let label = ok(&mut c, &format!("menuSet -q -label {};", sets[0]));
        assert_eq!(ok(&mut c, &format!("findMenuSetFromLabel(\"{}\");", label.as_str().unwrap_or(""))), json!(sets[0]));
    }
    let menu = ok(&mut c, "findMenuFromMenuSet(\"namedSet\", \"edit things\");");
    assert!(menu.as_str().unwrap_or("").ends_with("editThingsMenu"), "{menu}");

    ok(&mut c, "window itemLabelWindow; menu itemLabelMenu; menuItem -label \"Alpha\" alphaItem; menuItem -label \"Beta\" betaItem;");
    assert_eq!(ok(&mut c, "findMenuItemFromLabel(\"itemLabelMenu\", \"Alpha\", 0);"), json!("alphaItem"));
    assert_eq!(ok(&mut c, "findMenuItemFromLabel(\"itemLabelMenu\", \"Alpha\", 1);"), json!("betaItem"));
    assert_eq!(ok(&mut c, "findMenuItemFromLabel(\"itemLabelMenu\", \"Missing\", 0);"), json!(""));
}

#[test]
fn type_search_walks_the_connection_graph_and_stops_at_prune_types() {
    let mut c = Core::new();
    ok(&mut c, "source findTypePrune; polyCube -n pruneBox; cluster -n pruneCluster;");
    let found = ok(&mut c, "findTypePrune(\"pruneBox\", \"cluster\", {});");
    assert!(found.as_str().unwrap_or("").starts_with("pruneCluster"), "{found}");
    // A prune type on the only path hides the node behind it.
    assert_eq!(ok(&mut c, "findTypePrune(\"pruneBox\", \"cluster\", {\"cluster\"});"), json!(""));
}

#[test]
fn alias_names_avoid_the_names_already_taken() {
    let mut c = Core::new();
    ok(&mut c, "source findUniqueAliasName; polyCube -n aliasBox; aliasAttr(\"width\", \"aliasBox.tx\");");
    assert_eq!(ok(&mut c, "findUniqueAliasName(\"aliasBox\", \"width\", 0);"), json!("width1"));
    assert_eq!(ok(&mut c, "findUniqueAliasName(\"aliasBox\", \"height\", 0);"), json!("height"));
}

#[test]
fn panels_and_value_targets_fall_back_sensibly() {
    let mut c = Core::new();
    ok(&mut c, "source findNewCurrentModelView; source findPanelInConfiguration; source findSelectedCurveLocators;");
    let active = int(&mut c, "findNewCurrentModelView();");
    assert!(active == 0 || active == 1, "unexpected result {active}");
    assert!(c.mel_checked("findPanelInConfiguration(\"noSuchConfig\", \"graphEditor1\");").is_err());
    ok(&mut c, "panelConfiguration findConfig -addPanel false \"Graph\" \"scriptedPanel\" \"graphEditor -type graphEditor\" \"\";");
    assert_eq!(int(&mut c, "findPanelInConfiguration(\"findConfig\", \"graphEditor\");"), 0);
    assert_eq!(strs(&mut c, "`findSelectedCurveLocators()`;"), Vec::<String>::new());

    ok(&mut c, "source findTransferValueTargets; polyCube -n targetBox; select -r targetBox;");
    assert_eq!(strs(&mut c, "`findTransferValueTargets()`;"), vec!["targetBox".to_string()]);
}

#[test]
fn fitting_a_selection_uses_only_the_shapes() {
    let mut c = Core::new();
    ok(&mut c, "source fitPanelWithoutChildren; polyCube -n fitBox; select -r fitBox;");
    ok(&mut c, "fitPanelWithoutChildren(0, \"\", \"persp\", 1);");
    assert_eq!(strs(&mut c, "`ls -sl`;"), vec!["fitBox".to_string()]);
}

#[test]
fn shading_nodes_and_cache_names_are_reported() {
    let mut c = Core::new();
    ok(&mut c, "source getAllShadingNodes; source getAutomaticCacheName; source getAutomaticNclothCacheName;");
    ok(&mut c, "shadingNode -asShader lambert -n tidyMat; polyCube -n tidyBox;");
    ok(&mut c, "string $shading[] = {}; getAllShadingNodes($shading);");
    assert!(strs(&mut c, "`$shading`;").iter().any(|n| n == "tidyMat"), "{:?}", strs(&mut c, "`$shading`;"));
    ok(&mut c, "select -r tidyBox;");
    assert_eq!(ok(&mut c, "getAutomaticCacheName();"), json!("tidyBoxShape"));
    ok(&mut c, "nParticle -n clothBits; select -r clothBits;");
    let name = ok(&mut c, "getAutomaticNclothCacheName();");
    assert!(name.as_str().unwrap_or("").starts_with("clothBits"), "{name}");
}

#[test]
fn the_cache_command_carries_the_option_box_settings() {
    let mut c = Core::new();
    ok(&mut c, "source getCacheFileCmd;");
    let cmd = ok(&mut c, "getCacheFileCmd(2, \"/tmp/cache\", {\"0\",\"1\",\"10\",\"OneFilePerFrame\",\"1\",\"\",\"1\",\"\",\"1\"});");
    let text = cmd.as_str().unwrap_or("");
    assert!(text.starts_with("cacheFile"), "{text}");
    assert!(text.contains("-directory \"/tmp/cache\""), "{text}");
    assert!(text.contains("-format OneFilePerFrame"), "{text}");
    assert!(!text.contains("-singleCache"), "{text}");
    assert!(text.contains("-prefix"), "{text}");
}

#[test]
fn curve_intersections_report_parameters_on_both_curves() {
    let mut c = Core::new();
    ok(&mut c, "source findAllIntersections; curve -d 3 -p -2 0 0 -p -1 0 0 -p 1 0 0 -p 2 0 0 -n firstCrv; curve -d 3 -p 0 -2 0 -p 0 -1 0 -p 0 1 0 -p 0 2 0 -n secondCrv;");
    ok(&mut c, "global string $intersectionNodes[] = {};");
    let params = ok(&mut c, "findAllIntersections({\"firstCrv\", \"secondCrv\"}, 1, 0, 0, 0, 0, 0.01, 1, 1, $intersectionNodes);");
    let list = params.as_array().cloned().unwrap_or_default();
    assert!(!list.is_empty(), "no parameter list");
    assert_eq!(int(&mut c, "size(`ls -type curveIntersect`);"), 1);
    assert!(int(&mut c, "size($intersectionNodes);") > 0);
}

#[test]
fn the_dolly_sheet_builds_and_reads_its_context() {
    let mut c = Core::new();
    ok(&mut c, "source dollyProperties; source dollyValues; window dollyWindow; toolPropertyWindow -e -location dollyWindow;");
    ok(&mut c, "dollyProperties();");
    assert_eq!(ok(&mut c, "floatSliderGrp -exists dollyScale;"), json!(true));
    assert_eq!(ok(&mut c, "checkBoxGrp -exists dollyLocal;"), json!(true));
    assert_eq!(ok(&mut c, "radioButtonGrp -exists dollyOrtho;"), json!(true));
    ok(&mut c, "string $dctx = `dollyCtx`; dollyValues($dctx);");
    assert_eq!(ok(&mut c, "floatSliderGrp -q -max dollyScale;"), json!(10.0));
}

#[test]
fn nucleus_nodes_are_grouped_by_type_with_the_preference_last() {
    let mut c = Core::new();
    ok(&mut c, "source filterNucleusNodes;");
    ok(&mut c, "createNode nCloth -n clothOne; createNode nParticle -n particleTwo;");
    let sorted = strs(&mut c, "`filterNucleusNodes(\"preferredNode\", {\"particleTwo\", \"clothOne\"}, {\"nCloth\"}, 0)`;");
    assert_eq!(sorted.first().map(String::as_str), Some("clothOne"));
    assert_eq!(sorted.last().map(String::as_str), Some("preferredNode"));
}

#[test]
fn a_colour_attribute_takes_the_colour_editor_value() {
    let mut c = Core::new();
    ok(&mut c, "source editAttributeColor; polyCube -n colorBox;");
    ok(&mut c, "setAttr colorBox.overrideColorRGB -type double3 0.2 0.4 0.6;");
    ok(&mut c, "editAttributeColor(\"colorBox.overrideColorRGB\");");
    assert_eq!(nums(&mut c, "`getAttr colorBox.overrideColorRGB`;"), vec![0.2, 0.4, 0.6]);
    ok(&mut c, "editAttributeColor(\"colorBox.tx\");");
    assert_eq!(ok(&mut c, "getAttr colorBox.tx;"), json!(0.0));
}

#[test]
fn the_character_and_render_globals_entries_report_missing_targets() {
    let mut c = Core::new();
    ok(&mut c, "source editCurrentCharAttrs; source editRenderGlobalsRW; source editLayerName;");
    assert!(c.mel_checked("editCurrentCharAttrs();").is_err());
    ok(&mut c, "editRenderGlobalsRW();");
    assert!(int(&mut c, "size(`ls -type hwRenderGlobals`);") >= 1);
    ok(&mut c, "editLayerName();");
}

#[test]
fn duplicate_curve_and_surface_presets_copy_the_selection() {
    let mut c = Core::new();
    ok(&mut c, "source duplicateCurvePresetArgList; source duplicateSurfacePresetArgList;");
    ok(&mut c, "curve -d 3 -p 0 0 0 -p 1 0 0 -p 2 0 0 -n copyMe; select -r copyMe;");
    ok(&mut c, "duplicateCurvePresetArgList(\"2\", {\"1\",\"1\",\"0\",\"0\"});");
    let copies = strs(&mut c, "`ls -sl`;");
    assert!(!copies.is_empty(), "no copied curve selected");
    assert_eq!(int(&mut c, "size(`ls -type nurbsCurve`);"), 2);
    ok(&mut c, "nurbsPlane -n sourcePlane; select -r sourcePlane;");
    ok(&mut c, "duplicateSurfacePresetArgList(\"2\", {\"1\",\"0\"});");
    assert_eq!(int(&mut c, "size(`ls -type nurbsSurface`);"), 2);
    assert!(!strs(&mut c, "`ls -sl`;").is_empty());
}

#[test]
fn the_particle_tool_sheet_builds_its_controls() {
    let mut c = Core::new();
    ok(&mut c, "source dynParticleProperties; window particleToolWindow; toolPropertyWindow -e -location particleToolWindow;");
    ok(&mut c, "dynParticleProperties();");
    assert_eq!(ok(&mut c, "textFieldGrp -exists particleName;"), json!(true));
    assert_eq!(ok(&mut c, "floatSliderGrp -exists particleConserve;"), json!(true));
    assert_eq!(ok(&mut c, "intSliderGrp -exists pNumJitters;"), json!(true));
    assert_eq!(ok(&mut c, "checkBoxGrp -exists particleSketch;"), json!(true));
    assert_eq!(ok(&mut c, "radioButtonGrp -exists pGridPlacement2;"), json!(true));
    assert_eq!(ok(&mut c, "floatSliderGrp -exists pGridURZ;"), json!(true));
}

#[test]
fn the_popup_parent_falls_back_to_the_view_panes() {
    let mut c = Core::new();
    ok(&mut c, "source findPanelPopupParent;");
    assert_eq!(ok(&mut c, "findPanelPopupParent();"), json!("viewPanes"));
}

#[test]
fn the_flight_options_post_and_report_their_settings() {
    let mut c = Core::new();
    ok(&mut c, "source fltOptions; window flightWindow; formLayout optionsBoxForm; columnLayout flightColumn;");
    assert_eq!(int(&mut c, "fltOptions(\"flightColumn\", \"post\", \"\", \"\");"), 1);
    assert_eq!(ok(&mut c, "checkBox -exists fltConvertToMesh;"), json!(true));
    assert_eq!(ok(&mut c, "checkBox -exists fltImpReadStructReport;"), json!(true));
    ok(&mut c, "global string $gFlightOptions = \"\"; proc setFlightOptions(string $s) { global string $gFlightOptions; $gFlightOptions = $s; }");
    ok(&mut c, "checkBox -e -value true fltImpPostProcReport; checkBox -e -value false fltImpReadStructReport;");
    assert_eq!(int(&mut c, "fltOptions(\"flightColumn\", \"query\", \"prefix=\", \"setFlightOptions\");"), 1);
    let options = ok(&mut c, "eval(\"$gFlightOptions\")");
    assert!(options.as_str().unwrap_or("").contains("ImpProcRpt=1"), "{options}");
    assert!(options.as_str().unwrap_or("").starts_with("prefix="), "{options}");
}

#[test]
fn the_generic_effector_layout_reaches_every_effector() {
    let mut c = Core::new();
    ok(&mut c, "global int $gEffectorVisits = 0; proc visitEffector(string $name) { global int $gEffectorVisits; $gEffectorVisits++; }");
    ok(&mut c, "source genericEffectorLayout;");
    ok(&mut c, "genericEffectorLayout(\"visitEffector\");");
    assert_eq!(int(&mut c, "eval(\"$gEffectorVisits\");"), 44);
}

#[test]
fn a_surface_flow_is_created_from_a_nurbs_plane() {
    let mut c = Core::new();
    ok(&mut c, "source flowAlongSurface; source flowAlongSurfaces;");
    ok(&mut c, "nurbsPlane -n flowPlane;");
    let flow = ok(&mut c, "flowAlongSurface(\"flowOne\", \"flowPlane\", \"\", 1, 1.0, \"surface\", 2, 1, 1, 0.5, 10.0, 0.1, 0.9);");
    assert_eq!(flow, json!("flowOne"));
    assert_eq!(ok(&mut c, "objExists flowOne;"), json!(true));
    assert!(truth(ok(&mut c, "attributeExists \"particleList\" flowOne;")));
    ok(&mut c, "nurbsPlane -n flowPlane2; select -r flowPlane flowPlane2;");
    let flows = strs(&mut c, "`flowAlongSurfaces(\"multiFlow\", 1, 1.0, 0, \"surface\", 2, 1, 1, 0.5, 10.0, 0.1, 0.9)`;");
    assert_eq!(flows.len(), 2, "{flows:?}");
    assert_eq!(ok(&mut c, "objExists multiFlow;"), json!(true));
}

#[test]
fn switching_panes_applies_the_named_configuration() {
    let mut c = Core::new();
    ok(&mut c, "source doSwitchPanes; window paneSwitchWindow; paneLayout -cn quad mainPane; global string $gMainPane; $gMainPane = \"mainPane\";");
    ok(&mut c, "doSwitchPanes(1, {\"single\", \"\"});");
    assert_eq!(ok(&mut c, "paneLayout -q -cn mainPane;"), json!("single"));
    ok(&mut c, "doSwitchPanes(1, {\"quad\", \"\"});");
    assert_eq!(ok(&mut c, "paneLayout -q -cn mainPane;"), json!("quad"));
}

#[test]
fn the_plugin_string_helpers_are_available() {
    let mut c = Core::new();
    ok(&mut c, "source freezeInitStrings; source fltTranslatorInitStrings; source gameVertexCountInitStrings;");
    ok(&mut c, "freezeInitStrings(); fltTranslatorInitStrings(); gameVertexCountInitStrings();");
}
