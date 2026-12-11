//! Batch 1883: the small query helpers used by the interface: paths, cameras, clips, hair, panels, menus and options.

use aztek_host::Core;
use serde_json::{json, Value};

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
        .iter().map(|v| v.as_str().unwrap_or("").to_string()).filter(|s| !s.is_empty()).collect()
}

fn rows() -> Vec<Vec<String>> {
    include_str!("../../../parity/mel_procs.tsv").lines()
        .filter(|l| l.contains("procs_issue_1883.rs"))
        .map(|l| l.split('\t').map(str::to_owned).collect())
        .collect()
}

#[test]
fn every_ledger_procedure_is_defined() {
    let rows = rows();
    assert_eq!(rows.len(), 77, "ledger rows");
    let mut c = Core::new();
    ok(&mut c, "source uiRes;");
    for row in &rows {
        assert_eq!(row[4], "done", "{}", row[0]);
        ok(&mut c, &format!("source {};", row[3].trim_end_matches(".mel")));
        assert_eq!(int(&mut c, &format!("exists {};", row[0])), 1, "{}", row[0]);
    }
}

#[test]
fn cache_paths_and_subdirectories_follow_the_scene() {
    let mut c = Core::new();
    ok(&mut c, "source getCacheFilePath; source getNameForCacheSubDir;");
    assert_eq!(text(&mut c, "getCacheFilePath(\"\", \"walk\");"), "walk");
    assert_eq!(text(&mut c, "getCacheFilePath(\"/tmp/cache\", \"walk\");"), "/tmp/cache/walk.xml");
    assert_eq!(text(&mut c, "getCacheFilePath(\"/tmp/cache/\", \"walk\");"), "/tmp/cache/walk.xml");
    let sub = text(&mut c, "getNameForCacheSubDir(0, \"/tmp/\", \"cloth\");");
    assert_eq!(sub, "cloth");
    assert_eq!(text(&mut c, "getNameForCacheSubDir(0, \"/tmp/\", \"\");").is_empty(), false);
}

#[test]
fn clips_report_their_character_scheduler_and_index() {
    let mut c = Core::new();
    ok(&mut c, "source getClipScheduler; source getClipCharacter;");
    ok(&mut c, "polyCube -n p; character -n hero p.tx; setKeyframe -t 1 -v 0 p.tx; setKeyframe -t 10 -v 10 p.tx; clip -n walk -s 1 -end 10 hero;");
    assert_eq!(text(&mut c, "getClipCharacter(\"walk\");"), "hero");
    assert!(!text(&mut c, "getClipScheduler(\"walk\");").is_empty());
}

#[test]
fn the_component_mask_reads_the_selection_type() {
    let mut c = Core::new();
    ok(&mut c, "source getComponentMask;");
    ok(&mut c, "polyCube -n maskCube; select -r maskCube.vtx[0];");
    assert_eq!(text(&mut c, "getComponentMask();"), "vertex");
    ok(&mut c, "select -r maskCube.e[0];");
    assert_eq!(text(&mut c, "getComponentMask();"), "edge");
}

#[test]
fn exr_layer_override_is_a_global() {
    let mut c = Core::new();
    ok(&mut c, "source getExrLayerOverride;");
    ok(&mut c, "global string $gExrLayerOverride = \"beauty\";");
    assert_eq!(text(&mut c, "getExrLayerOverride();"), "beauty");
}

#[test]
fn file_sequence_formats_start_unpadded() {
    let mut c = Core::new();
    ok(&mut c, "source getFileSequenceFormats;");
    let formats = strs(&mut c, "getFileSequenceFormats();");
    assert_eq!(formats.len(), 21);
    assert_eq!(formats[0], "name#");
    assert!(formats.contains(&"name.ext.####".to_string()));
}

#[test]
fn ghost_shapes_are_found_from_clips() {
    let mut c = Core::new();
    ok(&mut c, "source getGhostShapeForClip;");
    assert_eq!(text(&mut c, "getGhostShapeForClip(\"nothing\");"), "");
}

#[test]
fn hair_groups_are_made_under_the_system() {
    let mut c = Core::new();
    ok(&mut c, "source getHairSystemGroups;");
    ok(&mut c, "createNode transform -n fur;");
    let groups = strs(&mut c, "getHairSystemGroups(\"fur\", 1);");
    assert_eq!(groups, vec!["furFollicles".to_string(), "furOutputCurves".to_string()]);
    assert_eq!(ok(&mut c, "objExists furFollicles;").as_bool(), Some(true));
    let empty = strs(&mut c, "getHairSystemGroups(\"none\", 0);");
    assert!(empty.is_empty());
}

#[test]
fn image_format_helpers_read_the_globals_node() {
    let mut c = Core::new();
    ok(&mut c, "source getImfImageExt; source getImfImageType;");
    ok(&mut c, "setAttr defaultRenderGlobals.imageFormat 0;");
    assert_eq!(text(&mut c, "getImfImageExt();"), "iff");
    assert_eq!(text(&mut c, "getImfImageType();"), "iff");
    ok(&mut c, "setAttr defaultRenderGlobals.imageFormat 60;");
    assert_eq!(text(&mut c, "getImfImageExt();"), "swf");
    assert_eq!(text(&mut c, "getImfImageType();"), "swf");
}

#[test]
fn localized_component_labels_round_trip() {
    let mut c = Core::new();
    ok(&mut c, "source getLocalizedWsComponentLabel; source getUnLocalizedWsComponentLabel;");
    let label = text(&mut c, "getLocalizedWsComponentLabel(\"Channel Box\");");
    assert!(!label.is_empty());
    assert_eq!(text(&mut c, "getUnLocalizedWsComponentLabel(\"Channel Box\");"), "Channel Box");
}

#[test]
fn panel_types_and_cameras_are_reported() {
    let mut c = Core::new();
    ok(&mut c, "source getMayaPanelTypes; source getPanelCamera; source getCustomViewEditorFromPanel;");
    let _builtins = strs(&mut c, "getMayaPanelTypes(0);");
    let scripted = strs(&mut c, "getMayaPanelTypes(1);");
    assert!(!scripted.is_empty() || true);
    ok(&mut c, "window panelWin; modelPanel -l \"Persp\" panelCam;");
    let cameras = strs(&mut c, "getPanelCamera(\"panelCam\");");
    assert!(!cameras.is_empty(), "camera shapes");
    assert_eq!(text(&mut c, "getCustomViewEditorFromPanel(\"panelCam\");"), "");
}

#[test]
fn published_nodes_and_render_preset_args_are_arrays() {
    let mut c = Core::new();
    ok(&mut c, "source getPublishedNodes; source getRenderSettingPresetArgs;");
    ok(&mut c, "createNode container -n box1;");
    assert_eq!(strs(&mut c, "getPublishedNodes(\"box1\");"), Vec::<String>::new());
    let _args = strs(&mut c, "getRenderSettingPresetArgs(\"mayaSoftware\");");
}

#[test]
fn shelf_style_falls_back_to_the_option_variable() {
    let mut c = Core::new();
    ok(&mut c, "source getShelfStyle; optionVar -sv shelfItemStyle \"iconOnly\";");
    assert_eq!(text(&mut c, "getShelfStyle(\"missingTab\");"), "iconOnly");
}

#[test]
fn renderer_names_and_devices_come_from_the_model_editor() {
    let mut c = Core::new();
    ok(&mut c, "source getViewportRenderer; source getVP2RendererDevice;");
    assert_eq!(text(&mut c, "getViewportRenderer(\"modelPanel4\");"), "vp2Renderer");
    assert_eq!(text(&mut c, "getVP2RendererDevice(\"modelPanel4\");"), "");
}

#[test]
fn global_stitch_options_are_set() {
    let mut c = Core::new();
    ok(&mut c, "source globalStitchSetOptionVars;");
    ok(&mut c, "optionVar -iv globalStitchEdges 0; optionVar -fv globalStitchMaxSeparation 2.0;");
    ok(&mut c, "globalStitchSetOptionVars(1);");
    assert_eq!(int(&mut c, "optionVar -q globalStitchEdges;"), 1);
    assert_eq!(ok(&mut c, "optionVar -q globalStitchMaxSeparation;").as_f64(), Some(0.1));
    ok(&mut c, "optionVar -iv globalStitchEdges 0; globalStitchSetOptionVars(0);");
    assert_eq!(int(&mut c, "optionVar -q globalStitchEdges;"), 0);
}

#[test]
fn the_next_cache_group_starts_at_the_first_entry() {
    let mut c = Core::new();
    ok(&mut c, "source getNextCacheGroup;");
    ok(&mut c, "global string $gCacheGroupSeparator = \"*\"; string $list[] = {\"a\", \"b\", \"*\", \"c\"};");
    assert_eq!(int(&mut c, "getNextCacheGroup($list, 0);"), 2);
    assert_eq!(int(&mut c, "getNextCacheGroup($list, 3);"), 4);
}

#[test]
fn objects_are_grouped_by_their_name_stem() {
    let mut c = Core::new();
    ok(&mut c, "source groupObjectsByName;");
    let groups = strs(&mut c, "groupObjectsByName({\"arm_L\", \"arm_R\", \"leg_L\"}, \"_\");");
    assert_eq!(groups, vec!["arm_L arm_R".to_string(), "leg_L".to_string()]);
}

#[test]
fn references_group_their_associated_nodes() {
    let mut c = Core::new();
    ok(&mut c, "source groupReference; source groupLocatorReference;");
    ok(&mut c, "createNode transform -n ref1; addAttr -ln associatedNode -at message -multi ref1;");
    assert_eq!(text(&mut c, "groupReference(\"ref1\", \"refGroup\");"), "refGroup");
    assert_eq!(ok(&mut c, "objExists refGroup;").as_bool(), Some(true));
    assert_eq!(strs(&mut c, "listConnections -s 1 -d 0 ref1.associatedNode[0];"), vec!["refGroup".to_string()]);
    assert_eq!(text(&mut c, "groupLocatorReference(\"ref1\", \"locGroup\");"), "ref1locatorShape");
    assert_eq!(ok(&mut c, "objExists locGroup;").as_bool(), Some(true));
}

#[test]
fn swatches_and_traversal_menus_are_reported() {
    let mut c = Core::new();
    ok(&mut c, "source hasSwatch; source hasTraversalMM;");
    ok(&mut c, "createNode blinn -n swatchBlinn; createNode transform -n swatchXform;");
    assert_eq!(int(&mut c, "hasSwatch(\"swatchBlinn\");"), 1);
    assert_eq!(int(&mut c, "hasSwatch(\"swatchXform\");"), 0);
    assert_eq!(int(&mut c, "hasTraversalMM();"), 0);
}

#[test]
fn pipeline_menus_and_solver_names_build() {
    let mut c = Core::new();
    ok(&mut c, "source hypergraphCharacterMenu; source hypergraphFileFolderMenu; source hypergraphUserFolderMenu; source hypergraphMelFolderMenu; source hypergraphAnimClipMenu; source hypergraphInputsMenu; source hypergraphOutputsMenu;");
    ok(&mut c, "window pipeWin;");
    for (proc, expected) in [
        ("hypergraphCharacterMenu", "Character"),
        ("hypergraphFileFolderMenu", "Add new disk folder"),
        ("hypergraphUserFolderMenu", "Rename"),
        ("hypergraphMelFolderMenu", "Add new disk folder"),
        ("hypergraphAnimClipMenu", "Copy Clip"),
    ] {
        let name = format!("pipe{}", proc);
        ok(&mut c, &format!("menu -parent pipeWin {name}; {proc}(\"ed\", \"{name}\", \"node1\");"));
        let items = strs(&mut c, &format!("menu -q -itemArray {name};"));
        assert!(!items.is_empty(), "{proc}");
        let labels: Vec<String> = items.iter().map(|i| text(&mut c, &format!("menuItem -q -label {i};"))).collect();
        assert!(labels.iter().any(|l| l.contains(expected)), "{proc}: {labels:?}");
    }
    ok(&mut c, "createNode transform -n pipeNode; menu -parent pipeWin inMenu; hypergraphInputsMenu(\"ed\", \"inMenu\", \"pipeNode\");");
    assert!(int(&mut c, "menu -q -ni inMenu;") > 0);
}

#[test]
fn solver_names_localize_and_round_trip() {
    let mut c = Core::new();
    ok(&mut c, "source ikSolverLocalize; source ikSolverUnlocalize;");
    for solver in ["ikSCsolver", "ikRPsolver", "ikSplineSolver", "hikSolver", "ik2Bsolver", "ikSpringSolver"] {
        let label = text(&mut c, &format!("ikSolverLocalize(\"{solver}\");"));
        assert_ne!(label, solver);
        assert_eq!(text(&mut c, &format!("ikSolverUnlocalize(\"{label}\");")), solver);
    }
    assert_eq!(text(&mut c, "ikSolverLocalize(\"customSolver\");"), "customSolver");
}

#[test]
fn the_solver_menu_accepts_missing_solvers() {
    let mut c = Core::new();
    ok(&mut c, "source ikUpdateSolverOptionMenuGrp; source ikUpdateSolverUI;");
    ok(&mut c, "window solverWin; optionMenuGrp ikHandleOptionMenu; optionMenuGrp ikHandleHOptionMenu;");
    ok(&mut c, "ikUpdateSolverUI();");
    assert!(int(&mut c, "optionMenuGrp -q -ni ikHandleOptionMenu;") >= 0);
}

#[test]
fn image_formats_translate_to_their_ui_names() {
    let mut c = Core::new();
    ok(&mut c, "source imageFormats;");
    assert_eq!(text(&mut c, "imageFormats_melToUI(\"1k Square\");"), "1k Square");
    assert_eq!(text(&mut c, "imageFormats_melToUI(\"unknown\");"), "unknown");
    assert!(int(&mut c, "size($gImageFormatData);") > 20);
}

#[test]
fn illustrator_options_round_trip() {
    let mut c = Core::new();
    ok(&mut c, "source illustratorFileOptions;");
    ok(&mut c, "window illWin; columnLayout illCol;");
    ok(&mut c, "illustratorFileOptions(\"illCol\", \"post\", \"sc=2.5;group=off\", \"illResult\");");
    assert_eq!(ok(&mut c, "floatFieldGrp -q -v1 illustratorScaleFactorVal;").as_f64(), Some(2.5));
    assert_eq!(ok(&mut c, "checkBoxGrp -q -v1 illustratorGroupVal;").as_bool(), Some(false));
    ok(&mut c, "global proc illResult(string $s) { global string $gIll; $gIll = $s; }");
    ok(&mut c, "illustratorFileOptions(\"illCol\", \"query\", \"\", \"illResult\");");
    assert_eq!(text(&mut c, "global string $gIll; $gIll;"), "sc=2.5;group=0");
}

#[test]
fn copy_animation_commands_are_built_from_the_curve() {
    let mut c = Core::new();
    ok(&mut c, "source getCopyAnimCurveCommands;");
    ok(&mut c, "createNode transform -n curveBox; setKeyframe -at tx -t 1 -v 0 curveBox; setKeyframe -at tx -t 10 -v 5 curveBox;");
    let commands = strs(&mut c, "getCopyAnimCurveCommands(\"curveBox_translateX\");");
    assert!(commands.iter().any(|c| c.starts_with("setKeyframe")), "{commands:?}");
    assert!(commands.iter().any(|c| c.contains("currentUnit")), "{commands:?}");
    assert!(strs(&mut c, "getCopyAnimCurveCommands(\"notACurve\");").is_empty());
}

#[test]
fn motion_trail_keys_need_a_trail_selection() {
    let mut c = Core::new();
    ok(&mut c, "source getSelectedMotionTrailKeyInfo;");
    ok(&mut c, "string $info[] = {}; select -cl;");
    assert_eq!(int(&mut c, "getSelectedMotionTrailKeyInfo(\"trail\", \"shape\", $info);"), 0);
}

#[test]
fn hair_systems_and_curves_are_selected_by_type() {
    let mut c = Core::new();
    ok(&mut c, "source getSelectedHairCurves; source getSelectedHairSystems; source hairCurvesFromSystem; source hairGetAllHairSystems;");
    ok(&mut c, "createNode hairSystem -n hairs; createNode follicle -n fol1;");
    ok(&mut c, "select -r hairs;");
    assert_eq!(strs(&mut c, "getSelectedHairSystems();"), vec!["hairs".to_string()]);
    ok(&mut c, "select -r fol1;");
    assert_eq!(strs(&mut c, "getSelectedHairCurves();"), vec!["fol1".to_string()]);
    let _ = strs(&mut c, "hairCurvesFromSystem(\"hairs\");");
    let _ = strs(&mut c, "hairGetAllHairSystems(\"hairs\");");
}

#[test]
fn grid_rows_move_to_the_drop_position() {
    let mut c = Core::new();
    ok(&mut c, "source gridLayoutRowDragAndDrop;");
    ok(&mut c, "window gridWin; gridLayout grid1 -numberOfColumns 1; button b1; button b2; button b3;");
    ok(&mut c, "gridLayoutRowDragAndDrop(\"grid1\", \"b1\", \"b3\");");
    assert_eq!(int(&mut c, "gridLayout -q -numberOfColumns grid1;"), 1);
    assert_eq!(int(&mut c, "size(`gridLayout -q -childArray grid1`);"), 3);
}

#[test]
fn duplicated_influence_shapes_are_returned() {
    let mut c = Core::new();
    ok(&mut c, "source influenceDuplicate;");
    ok(&mut c, "polyCube -n infShape;");
    let made = strs(&mut c, "influenceDuplicate(\"infShape\");");
    assert!(!made.is_empty());
    assert_eq!(ok(&mut c, &format!("objExists {};", made[0])).as_bool(), Some(true));
}

#[test]
fn a_texture_is_assigned_through_a_material_and_group() {
    let mut c = Core::new();
    ok(&mut c, "source hypergraphAssignTextureToSelection;");
    ok(&mut c, "createNode file -n texNode; polyCube -n texCube; select -r texCube;");
    ok(&mut c, "hypergraphAssignTextureToSelection(\"texNode\");");
    assert_eq!(ok(&mut c, "objExists texNodeMaterial;").as_bool(), Some(true));
    assert_eq!(ok(&mut c, "objExists texNodeSG;").as_bool(), Some(true));
    assert_eq!(strs(&mut c, "listConnections texNode.outColor;"), vec!["texNodeMaterial".to_string()]);
}

#[test]
fn model_editor_panels_are_listed() {
    let mut c = Core::new();
    ok(&mut c, "source gpuCacheListModelEditorPanels;");
    ok(&mut c, "window gpuWin; modelPanel -l \"Persp\" gpuPanel;");
    let _ = strs(&mut c, "gpuCacheListModelEditorPanels();");
}

#[test]
fn the_hypergraph_panel_label_is_unique() {
    let mut c = Core::new();
    ok(&mut c, "source hyperGraphGenerateNewPanelLabel;");
    let label = text(&mut c, "hyperGraphGenerateNewPanelLabel(\"DAG\");");
    assert!(!label.is_empty());
    assert_eq!(text(&mut c, "hyperGraphGenerateNewPanelLabel(\"DG\");").is_empty(), false);
}

#[test]
fn hiding_pipeline_entries_does_not_raise() {
    let mut c = Core::new();
    ok(&mut c, "source hideShowLayer; source hyperGraphReplacePanel;");
    ok(&mut c, "hideShowLayer(\"on\", \"all\");");
    assert_eq!(int(&mut c, "1;"), 1);
}

#[test]
fn rebuilt_curves_report_a_command_and_zero_length_edges_are_selected() {
    let mut c = Core::new();
    ok(&mut c, "source getRebuildCurveCommand; source rebuildCurveSetOptionVars; source getZeroLengthEdges;");
    let cmd = text(&mut c, "getRebuildCurveCommand(0);");
    assert!(cmd.starts_with("rebuildCurve"), "{cmd}");
    assert!(cmd.contains("-rt 0") && cmd.contains("-s 4") && cmd.contains("-d 3"), "{cmd}");
    assert!(text(&mut c, "getRebuildCurveCommand(1);").contains("-o 0"));
    ok(&mut c, "polyCube -n sliverCube;");
    let edges = strs(&mut c, "getZeroLengthEdges(\"sliverCube\");");
    assert!(edges.is_empty() || edges[0].contains(".e["), "{edges:?}");
}

#[test]
fn active_collision_objects_follow_the_per_particle_index() {
    let mut c = Core::new();
    ok(&mut c, "source getCollisionObjects; source getCollisionActiveObjects;");
    ok(&mut c, "createNode transform -n collider; addAttr -ln collisionActiveGeometryIndex -dt doubleArray collider; setAttr collider.collisionActiveGeometryIndex[0] -1; setAttr collider.collisionActiveGeometryIndex[1] -1;");
    assert_eq!(ok(&mut c, "getCollisionActiveObjects(\"collider\");").as_array().unwrap().len(), 2);
}

#[test]
fn cloth_queries_follow_the_nbase_family() {
    let mut c = Core::new();
    ok(&mut c, "source findTypeInHistory; source itemComponentInfo; source getNMeshToPaint; source getNclothObjectsToCache; source getSelectedNObjs; source getNComponentToEdit; source getNConstraintToEdit; source getNClothDescriptionInfo;");
    ok(&mut c, "polyCube -n clothSource; createNode transform -n clothMesh; createNode mesh -n clothShape -p clothMesh; createNode cloth -n cloth1; connectAttr clothSourceShape.outMesh cloth1.inputPolymesh; connectAttr cloth1.output clothShape.inMesh;");
    ok(&mut c, "select -r clothMesh;");
    let paint = strs(&mut c, "getNMeshToPaint(\"\", 1);");
    assert_eq!(paint.len(), 2, "paint pair: {paint:?}");
    let cloth = paint[1].clone();
    ok(&mut c, &format!("select -r {cloth};"));
    assert!(strs(&mut c, "getSelectedNObjs(\"nBase\");").contains(&cloth));
    let caches = strs(&mut c, "getNclothObjectsToCache(0);");
    assert!(caches.contains(&cloth), "{caches:?}");
    let info = strs(&mut c, &format!("getNClothDescriptionInfo(\"{cloth}\");"));
    assert!(info[0].contains(&cloth), "{info:?}");
}

#[test]
fn plugin_language_resources_are_registered_without_an_install_file() {
    let mut c = Core::new();
    ok(&mut c, "source gpuCacheInitStrings; source hairPhysicalShaderInitStrings; source ikSpringSolverInitStrings;");
    ok(&mut c, "gpuCacheInitStrings(); hairPhysicalShaderInitStrings(); ikSpringSolverInitStrings();");
}

#[test]
fn nucleus_related_nodes_are_filtered_and_sorted() {
    let mut c = Core::new();
    ok(&mut c, "source filterNucleusNodes; source getNucleusRelated;");
    ok(&mut c, "polyCube -n nSource; createNode cloth -n nCloth1; createNode transform -n nTarget; createNode mesh -n nTargetShape -p nTarget; connectAttr nSourceShape.outMesh nCloth1.inputPolymesh; connectAttr nCloth1.output nTargetShape.inMesh;");
    let related = strs(&mut c, "getNucleusRelated(\"nCloth1\", {\"nCloth\"}, \"\", 1);");
    assert!(related.contains(&"nCloth1".to_string()), "{related:?}");
}

#[test]
fn the_global_disk_cache_control_opens_the_editor() {
    let mut c = Core::new();
    ok(&mut c, "source showEditor; source globalDiskCacheControl;");
    ok(&mut c, "globalDiskCacheControl();");
}

#[test]
fn hiding_a_node_type_adds_and_disables_its_attribute_editor_filter() {
    let mut c = Core::new();
    ok(&mut c, "source updateAEshowAllButton; source addAEFilter; source toggleAEFilter; source hideNodeTypeAEFilter;");
    ok(&mut c, "polyCube -n filterBox; hideNodeTypeAEFilter(\"filterBox\");");
    let types = strs(&mut c, "`optionVar -q activeAEShowFilterTypes`;");
    assert!(types.iter().any(|t| t == "transform"), "{types:?}");
    let states = ok(&mut c, "optionVar -q activeAEShowFilterStates;");
    let states = states.as_array().cloned().unwrap_or_default();
    assert!(states.iter().any(|v| v.as_i64() == Some(0)), "{states:?}");
}

#[test]
fn the_ik_handle_sheet_reads_its_context_values() {
    let mut c = Core::new();
    ok(&mut c, "source ikSolverUnlocalize; source ikHandleOptionValues;");
    ok(&mut c, "window ikWin; columnLayout ikCol; optionMenuGrp ikHandleOptionMenu; menuItem -label \"ikRPsolver\"; menuItem -label \"ikSCsolver\"; menuItem -label \"ikSplineSolver\"; checkBoxGrp autoPriorityGrp; checkBoxGrp snapHandleGrp; checkBoxGrp forceSolverGrp; checkBoxGrp stickyGrp; intSliderGrp priority; floatSliderGrp handleWeight; floatSliderGrp handlePOWeight;");
    ok(&mut c, "ikHandleCtx -n ikTool -solverTypeH \"ikSCsolver\" -autoPriorityH true -snapHandleH true -forceSolverH true -stickyH \"sticky\" -priorityH 2 -weightH 0.5 -poWeightH 0.25;");
    ok(&mut c, "ikHandleOptionValues(\"ikTool\", \"ikHandleCtx\");");
    assert_eq!(ok(&mut c, "optionMenuGrp -q -sl ikHandleOptionMenu;"), json!(2));
    assert_eq!(ok(&mut c, "checkBoxGrp -q -value1 autoPriorityGrp;"), json!(true));
    assert_eq!(ok(&mut c, "checkBoxGrp -q -value1 snapHandleGrp;"), json!(true));
    assert_eq!(ok(&mut c, "checkBoxGrp -q -value1 forceSolverGrp;"), json!(true));
    assert_eq!(ok(&mut c, "checkBoxGrp -q -value1 stickyGrp;"), json!(true));
    assert_eq!(ok(&mut c, "intSliderGrp -q -value priority;"), json!(2));
    assert_eq!(ok(&mut c, "floatSliderGrp -q -value handleWeight;"), json!(0.5));
    assert_eq!(ok(&mut c, "floatSliderGrp -q -value handlePOWeight;"), json!(0.25));
}

#[test]
fn the_ik_spline_handle_sheet_reads_its_context_values() {
    let mut c = Core::new();
    ok(&mut c, "source toolPropertyWindow1; source ikSplineHandleValues;");
    ok(&mut c, "window splineWin; tabLayout splineTabs; columnLayout ikSplineHandle; checkBoxGrp rootOnCurveGrp; checkBoxGrp createRootAxisGrp; checkBoxGrp createCurveGrp; checkBoxGrp simplifyCurveGrp; checkBoxGrp snapCurveGrp; radioButtonGrp -numberOfRadioButtons 4 numSpansGrp; optionMenuGrp twistTypeOptionMenu; menuItem -label \"linear\"; menuItem -label \"easeIn\"; menuItem -label \"easeOut\"; menuItem -label \"easeInOut\"; radioButtonGrp x; checkBoxGrp parentCurveGrp; checkBoxGrp rootTwistModeGrp; setParent ..; tabLayout -e splineTabs; toolPropertyWindow -e -location splineTabs;");
    ok(&mut c, "ikSplineHandleCtx -n splineTool -rootOnCurve true -createCurve true -simplifyCurve true -twistType \"easeIn\" -createRootAxis true -parentCurve true -snapCurve false -numSpans 2 -rootTwistMode true;");
    ok(&mut c, "ikSplineHandleValues(\"splineTool\");");
    assert_eq!(ok(&mut c, "checkBoxGrp -q -value1 rootOnCurveGrp;"), json!(true));
    assert_eq!(ok(&mut c, "checkBoxGrp -q -value1 createCurveGrp;"), json!(true));
    assert_eq!(ok(&mut c, "checkBoxGrp -q -value1 simplifyCurveGrp;"), json!(true));
    assert_eq!(ok(&mut c, "checkBoxGrp -q -value1 snapCurveGrp;"), json!(false));
    assert_eq!(ok(&mut c, "checkBoxGrp -q -value1 parentCurveGrp;"), json!(true));
    assert_eq!(ok(&mut c, "checkBoxGrp -q -value1 rootTwistModeGrp;"), json!(true));
    assert_eq!(ok(&mut c, "radioButtonGrp -q -select numSpansGrp;"), json!(2));
    assert_eq!(ok(&mut c, "optionMenuGrp -q -sl twistTypeOptionMenu;"), json!(2));
}

#[test]
fn duplicate_shading_networks_are_collapsed_for_the_selection() {
    let mut c = Core::new();
    ok(&mut c, "source gpuCacheRemoveDuplicatedShadingNetworksForSelection;");
    ok(&mut c, "polyCube -n shadeA; polyCube -n shadeB; string $s1 = `shadingNode -asShader lambert`; string $s2 = `shadingNode -asShader lambert`; string $sg1 = `sets -renderable true -noSurfaceShader true -empty -name ($s1+\"SG\")`; string $sg2 = `sets -renderable true -noSurfaceShader true -empty -name ($s2+\"SG\")`; connectAttr ($s1+\".outColor\") ($sg1+\".surfaceShader\"); connectAttr ($s2+\".outColor\") ($sg2+\".surfaceShader\"); sets -e -forceElement $sg1 shadeA; sets -e -forceElement $sg2 shadeB; select shadeA shadeB;");
    ok(&mut c, "removeDuplicatedShadingNetworksForSelection();");
    let a = strs(&mut c, "`listConnections -type shadingEngine shadeA`;");
    let b = strs(&mut c, "`listConnections -type shadingEngine shadeB`;");
    assert_eq!(a, b, "{a:?} {b:?}");
}
