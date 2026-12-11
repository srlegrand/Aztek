//! The NURBS and light Attribute Editor batch, the selector menu and the remaining
//! light page callbacks: the pages build their rows, the barn-door, decay-region,
//! shape and shadow callbacks dim the rows they govern, and the obsolete selector
//! procedures stop with the obsolete message.

use aztek_host::Core;
use serde_json::json;

fn ok(c: &mut Core, src: &str) -> serde_json::Value {
    c.mel_checked(src).unwrap_or_else(|e| panic!("{src}: {e}"))
}

fn int(c: &mut Core, src: &str) -> i64 {
    ok(c, src).as_i64().unwrap_or_else(|| panic!("{src} is not an int"))
}

fn controls(t: &serde_json::Value) -> Vec<String> {
    t.as_array()
        .unwrap()
        .iter()
        .filter(|v| v["kind"] == "control")
        .filter_map(|v| v["attr"].as_str().map(str::to_owned))
        .collect()
}

fn titles(t: &serde_json::Value) -> Vec<String> {
    t.as_array()
        .unwrap()
        .iter()
        .filter(|v| v["kind"] == "beginLayout")
        .filter_map(|v| v["title"].as_str().map(str::to_owned))
        .collect()
}

fn rows() -> Vec<Vec<String>> {
    include_str!("../../../parity/mel_procs.tsv")
        .lines()
        .filter(|l| l.contains("procs_issue_1895.rs"))
        .map(|l| l.split('\t').map(str::to_owned).collect())
        .collect()
}

#[test]
fn every_done_row_has_a_procedure() {
    let rows = rows();
    assert_eq!(rows.len(), 46, "the batch ledger rows");
    let mut c = Core::new();
    for row in &rows {
        assert_eq!(row[4], "done", "{}: status", row[0]);
        let file = row[3].trim_end_matches(".mel");
        ok(&mut c, &format!("source {file};"));
        assert_eq!(int(&mut c, &format!("exists {};", row[0])), 1, "{}", row[0]);
    }
}

#[test]
fn the_spot_light_page_and_its_rows() {
    let mut c = Core::new();
    ok(&mut c, "source uiRes; source AEspotLightTemplate; window spotPage; columnLayout spotCol;");
    ok(&mut c, "spotLight -n key;");
    ok(&mut c, "AEspotLightTemplate(\"key\");");
    let page = serde_json::Value::Array(aztek_host::script_objects::take_template());
    let ctrls = controls(&page);
    for wanted in ["coneAngle", "penumbraAngle", "dropoff", "fogSpread", "fogIntensity", "barnDoors", "startDistance1"] {
        assert!(ctrls.iter().any(|a| a == wanted), "spot page: {wanted} in {ctrls:?}");
    }
    let sections = titles(&page);
    assert!(sections.iter().any(|s| s == "Spot Light Attributes"), "{sections:?}");
    assert!(sections.iter().any(|s| s == "Decay Regions"), "{sections:?}");

    ok(&mut c, "setAttr key.barnDoors true; checkBarnDoors(\"key\");");
    let dims = serde_json::Value::Array(aztek_host::script_objects::take_template());
    assert_eq!(dims.as_array().unwrap().len(), 4);
    assert!(dims.as_array().unwrap().iter().all(|d| d["on"] == json!(false)), "{dims:?}");
    ok(&mut c, "setAttr key.barnDoors false; checkBarnDoors(\"key\");");
    let dims = serde_json::Value::Array(aztek_host::script_objects::take_template());
    assert!(dims.as_array().unwrap().iter().all(|d| d["on"] == json!(true)), "{dims:?}");

    ok(&mut c, "setAttr key.useDecayRegions true; checkUseDecayRegions(\"key\");");
    let dims = serde_json::Value::Array(aztek_host::script_objects::take_template());
    assert_eq!(dims.as_array().unwrap().len(), 6);
    assert!(dims.as_array().unwrap().iter().all(|d| d["on"] == json!(false)), "{dims:?}");
    ok(&mut c, "setAttr key.useDecayRegions false; checkUseDecayRegions(\"key\");");
    let dims = serde_json::Value::Array(aztek_host::script_objects::take_template());
    assert!(dims.as_array().unwrap().iter().all(|d| d["on"] == json!(true)), "{dims:?}");
}

#[test]
fn the_volume_light_page_and_its_rows() {
    let mut c = Core::new();
    ok(&mut c, "source uiRes; source AEvolumeLightTemplate; window volumePage; columnLayout volumeCol;");
    ok(&mut c, "shadingNode -asLight volumeLight -n glow;");
    ok(&mut c, "AEvolumeLightTemplate(\"glowShape\");");
    let page = serde_json::Value::Array(aztek_host::script_objects::take_template());
    let ctrls = controls(&page);
    for wanted in ["lightShape", "volumeLightDir", "arc", "coneEndRadius", "fogIntensity", "shadowColor", "useRayTraceShadows"] {
        assert!(ctrls.iter().any(|a| a == wanted), "volume page: {wanted} in {ctrls:?}");
    }
    let sections = titles(&page);
    assert!(sections.iter().any(|s| s == "Volume Light Attributes"), "{sections:?}");
    assert!(sections.iter().any(|s| s == "Raytrace Shadow Attributes"), "{sections:?}");

    ok(&mut c, "setAttr glowShape.lightShape 3; AEvolumeLightUpdateShape(\"glowShape\");");
    let dims = serde_json::Value::Array(aztek_host::script_objects::take_template());
    let by_attr = |name: &str| dims.as_array().unwrap().iter().find(|d| d["attr"] == json!(name)).unwrap()["on"].clone();
    assert_eq!(by_attr("coneEndRadius"), json!(false));
    assert_eq!(by_attr("arc"), json!(false));
    assert_eq!(by_attr("penumbra"), json!(false));

    ok(&mut c, "setAttr glowShape.useRayTraceShadows true; setAttr glowShape.volumeLightDir 2; AEvolumeLightUpdateShadow(\"glowShape\");");
    let dims = serde_json::Value::Array(aztek_host::script_objects::take_template());
    let by_attr = |name: &str| dims.as_array().unwrap().iter().find(|d| d["attr"] == json!(name)).unwrap()["on"].clone();
    assert_eq!(by_attr("lightRadius"), json!(true));
    assert_eq!(by_attr("lightAngle"), json!(false));
    assert_eq!(by_attr("shadowRays"), json!(false));
    ok(&mut c, "setAttr glowShape.useRayTraceShadows false; AEvolumeLightUpdateShadow(\"glowShape\");");
    let dims = serde_json::Value::Array(aztek_host::script_objects::take_template());
    assert!(dims.as_array().unwrap().iter().all(|d| d["on"] == json!(true)), "{dims:?}");
}

#[test]
fn the_tangent_constraint_page_and_rest_dimming() {
    let mut c = Core::new();
    ok(&mut c, "source uiRes; source AEtangentConstraintTemplate;");
    ok(&mut c, "createNode tangentConstraint -n aimNode;");
    ok(&mut c, "AEtangentConstraintTemplate(\"aimNode\");");
    let page = serde_json::Value::Array(aztek_host::script_objects::take_template());
    for wanted in ["aimVector", "upVector", "worldUpType", "worldUpVector", "enableRestPosition", "restRotate"] {
        assert!(controls(&page).iter().any(|a| a == wanted), "tangent page: {wanted}");
    }
    assert!(titles(&page).iter().any(|s| s == "Tangent Constraint Attributes"));

    ok(&mut c, "setAttr aimNode.enableRestPosition true; AEenableRestTangentCallback(\"aimNode\");");
    let t = aztek_host::script_objects::take_template();
    assert_eq!(t[0]["attr"], json!("restRotate"));
    assert_eq!(t[0]["on"], json!(false));
    ok(&mut c, "setAttr aimNode.enableRestPosition false; AEenableRestTangentCallback(\"aimNode\");");
    let t = aztek_host::script_objects::take_template();
    assert_eq!(t[0]["on"], json!(true));

    ok(&mut c, "AEtangentConstraintWorldUpControls(\"aimNode\");");
    let t = aztek_host::script_objects::take_template();
    assert_eq!(t.len(), 1);
    assert_eq!(t[0]["attr"], json!("worldUpVector"));
}

#[test]
fn the_selector_menu_procedures_are_obsolete() {
    let mut c = Core::new();
    for call in [
        "updateSelectionUI();",
        "objectMaskSave();",
        "selObjectMasksAllOn(1);",
        "selObjectMasksToggleAll();",
        "selComponentMasksAllOn(1);",
        "selComponentMasksToggleAll();",
        "compMaskSave();",
        "updateSelectMasks();",
        "updateMenuMappings();",
        "updateSelectMenu();",
        "SelectMenu(\"mainSelect\");",
    ] {
        let msg = c.mel_checked(call).unwrap_err();
        assert!(msg.to_lowercase().contains("obsolete"), "{call}: {msg}");
    }
}

#[test]
fn the_create_menu_builds_its_categories() {
    let mut c = Core::new();
    ok(&mut c, "source ModCreateMenu; window createWin; menu createMenuBar;");
    ok(&mut c, "ModCreateMenu(\"createMenuBar\");");
    assert!(int(&mut c, "menu -q -ni createMenuBar;") >= 8);
    ok(&mut c, "popupMenu createCameraMenu; ModCameraSubMenuItem(\"createCameraMenu\");");
    assert_eq!(int(&mut c, "popupMenu -q -numberOfItems createCameraMenu;"), 4);
    ok(&mut c, "ModSceneAssemblySubMenuItems(\"createCameraMenu\");");
    ok(&mut c, "createTypeCallback(); createSVGCallback();");
    ok(&mut c, "refreshLightsItem();");
    ok(&mut c, "deleteUI -window createWin;");
}

#[test]
fn the_panel_popup_menu_lists_other_panels() {
    let mut c = Core::new();
    ok(&mut c, "source buildPanelPopupMenu; window panelWin; columnLayout panelCol;");
    ok(&mut c, "string $menu = `popupMenu -p panelWin`;");
    ok(&mut c, "popupMenu -e -deleteAllItems $menu;");
    ok(&mut c, "buildOtherPanelSubItemsNow($menu, \"panel1\");");
    ok(&mut c, "buildNamedArrangementsNow($menu);");
    ok(&mut c, "replaceCurrentPanelWithOutliner(\"panel1\");");
    ok(&mut c, "deleteUI -window panelWin;");
}
