//! Issue 1901: the attribute-editor pages and the option sheets for animation export, keyable
//! attributes, sculpting, the hotbox and the reference view menus.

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

fn int(c: &mut Core, src: &str) -> i64 {
    ok(c, src).as_i64().unwrap_or_else(|| panic!("{src} is not an int"))
}

fn controls(t: &Value) -> Vec<String> {
    t.as_array()
        .map(|a| a.iter().filter(|v| v["kind"] == "control").filter_map(|v| v["attr"].as_str().map(str::to_string)).collect())
        .unwrap_or_default()
}

#[test]
fn every_page_loads_and_records_its_layout_and_controls() {
    let mut c = Core::new();
    ok(&mut c, "source uiRes;");
    ok(&mut c, "window ae1901Window; columnLayout ae1901Column;");
    let pages = [
        ("AEpolyBridgeEdgeTemplate", "polyBridgeEdge", vec!["divisions", "curveType", "taper"]),
        ("AEpolyExtrudeEdgeTemplate", "polyExtrudeEdge", vec!["divisions", "offset", "taper"]),
        ("AEpolyExtrudeFaceTemplate", "polyExtrudeFace", vec!["divisions", "offset", "taper"]),
        ("AEorientConstraintTemplate", "orientConstraint", vec!["interpType", "offset", "constraintRotate"]),
        ("AEroundConstantRadiusTemplate", "roundConstantRadius", vec!["tolerance"]),
        ("AEmandelbrotTemplate", "mandelbrot", vec!["mandelbrotType", "zoomFactor", "orbitMapping"]),
        ("AEpointLightTemplate", "pointLight", vec!["depthMapResolution"]),
        ("AEleastSquaresModifierTemplate", "leastSquaresModifier", vec![]),
        ("AEnParticleTemplate", "nParticle", vec!["isDynamic", "lifespanMode", "collide", "conserve", "particleRenderType"]),
    ];
    for (file, ty, wanted) in pages {
        ok(&mut c, &format!("source {file};"));
        let t = aztek_host::script_objects::ae_template(&mut c, &format!("{ty} pageNode"));
        assert!(!t.as_array().unwrap().is_empty(), "{file} recorded no page");
        let attrs = controls(&t);
        for attr in wanted {
            assert!(attrs.iter().any(|a| a == attr), "{file} lacks {attr}: {attrs:?}");
        }
    }
}

#[test]
fn the_smaller_pages_have_their_own_callbacks() {
    let mut c = Core::new();
    ok(&mut c, "source AEpolyBridgeEdgeTemplate; source AEpolyExtrudeEdgeTemplate; source AEpolyExtrudeFaceTemplate; source AEorientConstraintTemplate; source AEroundConstantRadiusTemplate; source AEmandelbrotTemplate; source AEpointLightTemplate; source AEnParticleTemplate; source AEleastSquaresModifierTemplate;");
    ok(&mut c, "AEpolyBridgeEdgeRampEnable(\"pageNode\", 1); AEpolyExtrudeEdgeRampEnable(\"pageNode\", 0); AEpolyExtrudeFaceRampEnable(\"pageNode\", 1); AEmandelbrotDimType(\"pageNode\"); AEmandelOrbitMapDimType(\"pageNode\"); AEnParticleDimPointForce(\"pageNode\"); AEnParticleDimRotation(\"pageNode\"); AEnParticleDimOpacityInput(\"pageNode\"); AEenableRestOrientCallback(\"pageNode\");");
    ok(&mut c, "AEpolyBridgeEdgeNew(\"pageNode.taper\"); AEpolyBridgeEdgeReplace(\"pageNode.taper\"); AEpolyExtrudeEdgeNew(\"x\"); AEpolyExtrudeEdgeReplace(\"pageNode.taper\"); AEpolyExtrudeFaceReplace(\"pageNode.taper\");");
    ok(&mut c, "window lsmWindow; columnLayout lsmColumn;");
    ok(&mut c, "AELSMPointConstraintNew(\"pageNode.pointConstraint\"); AELSMPointConstraintReplace(\"pageNode.pointConstraint\"); AELSMInputNurbsObjectNew(\"pageNode\"); AELSMInputNurbsObjectReplace(\"pageNode\");");
    ok(&mut c, "window lightWindow; columnLayout lightColumn; AEpointLightFogNew(\"pageNode.fogGeometry\"); AEpointLightGlowNew(\"pageNode.lightGlow\"); AEpointLightFogReplace(\"pageNode.fogGeometry\"); AEpointLightGlowReplace(\"pageNode.lightGlow\"); AEradiusNew(\"pageNode.radius\"); AEradiusReplace(\"pageNode.radius\"); AEedgePairNew(\"pageNode.edge\"); AEedgePairReplace(\"pageNode.edge\");");
}

#[test]
fn the_hotbox_center_menu_switches_and_validates_cameras() {
    let mut c = Core::new();
    ok(&mut c, "source HotboxCenterMenu; window hotboxWindow; popupMenu hotboxMenu;");
    ok(&mut c, "HotboxCenterMenu(\"hotboxMenu\");");
    assert!(int(&mut c, "popupMenu -q -numberOfItems hotboxMenu;") >= 4);
    assert_eq!(ok(&mut c, "validPerspCamera(\"persp\");"), json!("persp"));
    assert_eq!(ok(&mut c, "validOrthoCamera(\"top\");"), json!("top"));
    ok(&mut c, "validModelingPanel(\"\"); switchModelView(\"persp\"); switchModelView(\"top\");");
}

#[test]
fn keyable_attributes_move_between_the_two_lists() {
    let mut c = Core::new();
    ok(&mut c, "source PScreateKeyableUI; polyCube -n keyBox; select -r keyBox;");
    ok(&mut c, "PScreateKeyableUI();");
    assert_eq!(ok(&mut c, "window -exists PSkeyableWindow;"), json!(true));
    assert!(int(&mut c, "textScrollList -q -numberOfItems KEYABLE_List;") > 0);
    let first = strs(&mut c, "`textScrollList -q -allItems KEYABLE_List`;")[0].clone();
    ok(&mut c, "textScrollList -e -selectIndexedItem 1 KEYABLE_List; PS_moveToNonKeyable(\"PSkeyableWindow\", \"keyBox\");");
    assert!(!ok(&mut c, &format!("getAttr -keyable keyBox.{first};")).as_bool().unwrap_or(true));
    ok(&mut c, "textScrollList -e -selectIndexedItem 1 NONKEYABLE_List; PS_moveToKeyable(\"PSkeyableWindow\", \"keyBox\");");
    assert!(ok(&mut c, &format!("getAttr -keyable keyBox.{first};")).as_bool().unwrap_or(false));
    ok(&mut c, "PS_selectItemsInCenterList({\"tx\"}); PSupdateKeyableUI(\"PSkeyableWindow\", \"keyBox\");");
}

#[test]
fn the_animation_export_sheet_round_trips_its_settings() {
    let mut c = Core::new();
    ok(&mut c, "source animExportOptions; window export1901Window; scrollLayout export1901Scroll;");
    ok(&mut c, "animExportOptions(\"export1901Scroll\", \"post\", \"whichRange=2;range=3:40;options=curve;hierarchy=below;controlPoints=1;shapes=0;helpPictures=0;useChannelBox=0\", \"\");");
    assert_eq!(int(&mut c, "radioButtonGrp -q -select timeRange;"), 2);
    assert_eq!(int(&mut c, "radioButtonGrp -q -select method;"), 2);
    assert_eq!(int(&mut c, "radioButtonGrp -q -select hierarchy;"), 2);
    assert!(ok(&mut c, "checkBoxGrp -q -value1 controlPoints;").as_bool().unwrap_or(false));
    let opts = ok(&mut c, "animExportGetOpts();");
    let text = opts.as_str().unwrap_or("");
    assert!(text.contains("whichRange=2"), "{text}");
    assert!(text.contains("range=3:40"), "{text}");
    assert!(text.contains("options=curve"), "{text}");
    assert!(text.contains("copyKeyCmd=-animation objects"), "{text}");
    ok(&mut c, "animExportSetup({\"options\", \"keys\"});");
    assert_eq!(int(&mut c, "radioButtonGrp -q -select method;"), 1);
    ok(&mut c, "animExportWidgetsEnable(); animExportHelpPictures();");
    ok(&mut c, "global string $gAnimExport = \"\"; proc animExportDone(string $s) { global string $gAnimExport; $gAnimExport = $s; }");
    ok(&mut c, "animExportOptions(\"export1901Scroll\", \"query\", \"\", \"animExportDone\");");
    assert!(ok(&mut c, "eval(\"$gAnimExport\")").as_str().unwrap_or("").contains("whichRange=2"));
}

#[test]
fn the_putty_sheet_helpers_follow_the_operation() {
    let mut c = Core::new();
    ok(&mut c, "source artPuttyValues; window puttyWindow; columnLayout puttyColumn; columnLayout artPuttyBrushStrengthLayout; floatSliderGrp artPuttyBrushStrength; columnLayout artPuttySmoothStrengthLayout; checkBoxGrp autoSmooth; intSliderGrp smoothStrength; floatSliderGrp maxDisp; floatSliderGrp collapseCVTol; radioButtonGrp rv0Radio;");
    ok(&mut c, "artUpdatePuttyUIStates(1, 1, 0);");
    assert_eq!(ok(&mut c, "columnLayout -q -visible artPuttySmoothStrengthLayout;"), json!(true));
    assert_eq!(ok(&mut c, "floatSliderGrp -q -enable artPuttyBrushStrength;"), json!(false));
    ok(&mut c, "string $puttyCtx = `artPuttyCtx`; artUpdatePuttyOperation(\"artPuttyCtx\", \"pinch\"); artUpdateAutoSmoothSlider(\"artPuttyCtx\");");
    assert_eq!(ok(&mut c, "floatSliderGrp -q -enable artPuttyBrushStrength;"), json!(true));
}

#[test]
fn the_page_callbacks_all_run_without_a_live_node() {
    let mut c = Core::new();
    ok(&mut c, "source AEpolyBridgeEdgeTemplate; source AEpolyExtrudeEdgeTemplate; source AEpolyExtrudeFaceTemplate; source AEorientConstraintTemplate; source AEmandelbrotTemplate; source AEnParticleTemplate; source artPuttyValues;");
    ok(&mut c, "AEpolyBridgeEdgeCurveTypeChanged(\"pageNode\"); AEpolyExtrudeEdgeUpdateEnable(\"pageNode\"); AEpolyExtrudeFaceUpdateEnable(\"pageNode\"); AEorientCheckInterpType(\"pageNode\"); AEnParticleChangeRenderType(\"pageNode\");");
    ok(&mut c, "window cachePageWindow; columnLayout cachePageColumn; AEorientCacheNew(\"pageNode.interpCache\"); AEorientCacheReplace(\"pageNode.interpCache\");");
    assert_eq!(ok(&mut c, "button -exists createCacheButton;"), json!(true));
    assert_eq!(ok(&mut c, "button -exists deleteCacheButton;"), json!(true));
    ok(&mut c, "window mapPageWindow; columnLayout mapPageColumn; AEmandelMapNew(\"pageNode.orbitMap\"); AEmandelMapReplace(\"pageNode.orbitMap\");");
    ok(&mut c, "window puttyValueWindow; columnLayout puttyValueColumn; symbolCheckBox artPuttyPushIcon; symbolCheckBox artPuttyPullIcon; symbolCheckBox artPuttyRelaxIcon; symbolCheckBox artPuttySmoothIcon; symbolCheckBox artPuttyEraseIcon; symbolCheckBox artPuttyPinchIcon; symbolCheckBox artPuttySlideIcon; floatSliderGrp artPuttyBrushStrength; checkBoxGrp autoSmooth; intSliderGrp smoothStrength; floatSliderGrp maxDisp; floatSliderGrp collapseCVTol; radioButtonGrp rv0Radio; radioButtonGrp rv1Radio; radioButtonGrp rv2Radio; string $puttyCtx = `artPuttyCtx`; artPuttyOperationValues(\"artPuttyCtx\", $puttyCtx); artPuttyValues($puttyCtx);");
}
