//! Issue 1895: the spot and volume light pages, the tangent constraint page, the create menu,
//! panel popup menu, select menu retirement and colour-per-vertex callbacks.

use aztek_host::Core;
use serde_json::Value;

fn ok(c: &mut Core, src: &str) -> Value { c.mel_checked(src).unwrap_or_else(|e| panic!("{src}: {e}")) }
fn int(c: &mut Core, src: &str) -> i64 { ok(c, src).as_i64().unwrap_or_else(|| panic!("{src} is not an int")) }
fn text(c: &mut Core, src: &str) -> String { ok(c, src).as_str().unwrap_or_else(|| panic!("{src} is not a string")).to_string() }
fn strs(c: &mut Core, src: &str) -> Vec<String> {
    ok(c, src).as_array().unwrap_or_else(|| panic!("{src} is not an array"))
        .iter().filter_map(|v| v.as_str().map(str::to_string)).collect()
}
fn controls(t: &Value) -> Vec<String> {
    t.as_array().unwrap().iter().filter(|v| v["kind"] == "control")
        .filter_map(|v| v["attr"].as_str().map(str::to_string)).collect()
}
fn rows() -> Vec<Vec<String>> {
    include_str!("../../../parity/mel_procs.tsv").lines()
        .filter(|l| l.contains("procs_issue_1895.rs"))
        .map(|l| l.split('\t').map(str::to_owned).collect()).collect()
}

#[test]
fn every_ledger_procedure_is_defined() {
    let rows = rows();
    assert_eq!(rows.len(), 53, "ledger rows");
    let mut c = Core::new();
    ok(&mut c, "source uiRes;");
    for row in &rows {
        assert_eq!(row[4], "done", "{}", row[0]);
        ok(&mut c, &format!("source {};", row[3].trim_end_matches(".mel")));
        assert_eq!(int(&mut c, &format!("exists {};", row[0])), 1, "{}", row[0]);
    }
}

#[test]
fn the_spot_light_page_lists_its_cone_and_decay_controls() {
    let mut c = Core::new();
    ok(&mut c, "source AEspotLightTemplate;");
    let t = aztek_host::script_objects::ae_template(&mut c, "spotLight spot1");
    let ctl = controls(&t);
    for wanted in ["penumbraAngle", "dropoff", "barnDoors", "startDistance1", "endDistance3", "shadowColor"] {
        assert!(ctl.contains(&wanted.to_string()), "missing {wanted}: {ctl:?}");
    }
    let customs: Vec<String> = t.as_array().unwrap().iter().filter(|v| v["kind"] == "custom")
        .filter_map(|v| v["newProc"].as_str().map(str::to_string)).collect();
    assert!(customs.iter().any(|p| p.starts_with("AEspotLightPreviewPortNew")), "{customs:?}");
    let titles: Vec<String> = t.as_array().unwrap().iter().filter(|v| v["kind"] == "beginLayout")
        .filter_map(|v| v["title"].as_str().map(str::to_string)).collect();
    assert!(titles.iter().any(|x| x == "Decay Regions"), "{titles:?}");
}

#[test]
fn the_tangent_constraint_page_lists_aim_and_rest_controls() {
    let mut c = Core::new();
    ok(&mut c, "source AEtangentConstraintTemplate;");
    let t = aztek_host::script_objects::ae_template(&mut c, "tangentConstraint tangent1");
    let ctl = controls(&t);
    for wanted in ["aimVector", "upVector", "worldUpType", "worldUpVector", "enableRestPosition", "restRotate"] {
        assert!(ctl.contains(&wanted.to_string()), "missing {wanted}: {ctl:?}");
    }
}

#[test]
fn the_volume_light_page_lists_shape_fog_and_shadow_controls() {
    let mut c = Core::new();
    ok(&mut c, "source AEvolumeLightTemplate;");
    let t = aztek_host::script_objects::ae_template(&mut c, "volumeLight volume1");
    let ctl = controls(&t);
    for wanted in ["lightShape", "arc", "coneEndRadius", "fogIntensity", "shadowColor", "useRayTraceShadows"] {
        assert!(ctl.contains(&wanted.to_string()), "missing {wanted}: {ctl:?}");
    }
}

#[test]
fn the_create_menu_holds_primitives_lights_and_cameras() {
    let mut c = Core::new();
    ok(&mut c, "source azMenuHelpers; source ModCreateMenu;");
    ok(&mut c, "window createWin; menu -parent createWin createMenu; ModCreateMenu(\"createMenu\");");
    let labels: Vec<String> = strs(&mut c, "menu -q -itemArray createMenu;").iter()
        .map(|i| text(&mut c, &format!("menuItem -q -label {i};"))).collect();
    for wanted in ["Polygon Primitives", "NURBS Primitives", "Lights", "Cameras", "Curve Tools"] {
        assert!(labels.iter().any(|l| l == wanted), "missing {wanted}: {labels:?}");
    }
}

#[test]
fn the_select_menu_entries_are_retired() {
    let mut c = Core::new();
    ok(&mut c, "source SelectMenu;");
    ok(&mut c, "updateSelectionUI(); objectMaskSave(); selObjectMasksAllOn(1); selObjectMasksToggleAll(); selComponentMasksAllOn(0); selComponentMasksToggleAll(); compMaskSave(); updateSelectMasks(); updateMenuMappings(); updateSelectMenu(); SelectMenu(\"anything\");");
    assert_eq!(int(&mut c, "1;"), 1);
}

#[test]
fn the_panel_popup_menu_builds_lookthrough_and_layout_entries() {
    let mut c = Core::new();
    ok(&mut c, "source buildPanelPopupMenu;");
    ok(&mut c, "window panelWin; modelPanel -l \"Persp\" panelUnderMenu; menu -parent panelWin bundlePanelMenu; buildPanelItemsNow(\"panelUnderMenu\", \"bundlePanelMenu\");");
    let labels: Vec<String> = strs(&mut c, "menu -q -itemArray bundlePanelMenu;").iter()
        .map(|i| text(&mut c, &format!("menuItem -q -label {i};"))).collect();
    for wanted in ["Perspective", "Orthographic", "Other Panels", "Panel Layouts", "Tear Off Panel"] {
        assert!(labels.iter().any(|l| l == wanted), "missing {wanted}: {labels:?}");
    }
}

#[test]
fn the_colour_channel_callback_sets_the_paint_channel() {
    let mut c = Core::new();
    ok(&mut c, "source artAttrColorPerVertexCallback;");
    ok(&mut c, "window cpvWin; columnLayout cpvCol; radioButtonGrp -nrb 6 -sl 2 artAttrColorChannelChoices; colorSliderGrp colorPerVertexColor; floatSliderGrp colorPerVertexAlpha;");
    ok(&mut c, "artAttrColorPerVertexChannels(\"artAttrPaintVertexCtx\");");
    assert_eq!(text(&mut c, "optionVar -q artAttrColorPaintChannel;"), "RGBA");
    ok(&mut c, "radioButtonGrp -e -sl 3 artAttrColorChannelChoices; artAttrColorPerVertexChannels(\"artAttrPaintVertexCtx\");");
    assert_eq!(text(&mut c, "optionVar -q artAttrColorPaintChannel;"), "A");
    assert_eq!(int(&mut c, "artAttrSelectedColorChannel();"), 3);
    ok(&mut c, "artAttrColorPerVertexPaintCallback(\"artAttrPaintVertexCtx\"); artAttrColorPerVertexCallback(\"artAttrPaintVertexCtx\");");
}
