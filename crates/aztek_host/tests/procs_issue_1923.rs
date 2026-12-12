//! Issue 1923: the multi-procedure files batch 32 — automatic/custom tangents, and the option boxes for bake
//! custom tool pivot, bend and curl curves, blend shape swap, closest point on, composite and composite test,
//! create camera set, image plane, nCloth and render layer, delete geometry, nCloth history and nCloth cache,
//! and hardware convert.

use aztek_host::Core;
use serde_json::Value;

fn ok(c: &mut Core, src: &str) -> Value {
    c.mel_checked(src).unwrap_or_else(|e| panic!("{src}: {e}"))
}

fn int(c: &mut Core, src: &str) -> i64 {
    ok(c, src)
        .as_i64()
        .unwrap_or_else(|| panic!("{src} is not an int"))
}

fn text(c: &mut Core, src: &str) -> String {
    ok(c, src)
        .as_str()
        .unwrap_or_else(|| panic!("{src} is not a string"))
        .to_string()
}

fn rows() -> Vec<String> {
    include_str!("../../../parity/mel_procs.tsv")
        .lines()
        .filter(|l| l.contains("procs_issue_1923.rs"))
        .map(str::to_owned)
        .collect()
}

#[test]
fn every_row_is_done_and_its_procedure_exists() {
    let rows = rows();
    assert_eq!(rows.len(), 48, "the batch ledger rows");
    let mut c = Core::new();
    for row in &rows {
        let f: Vec<&str> = row.split('\t').collect();
        assert_eq!(f[4], "done", "{}: status", f[0]);
        ok(
            &mut c,
            &format!("source \"{}\";", f[3].trim_end_matches(".mel")),
        );
        assert_eq!(int(&mut c, &format!("exists {};", f[0])), 1, "{}", f[0]);
    }
}

#[test]
fn the_auto_custom_tangents_box_runs() {
    let mut c = Core::new();
    ok(&mut c, "source \"performAutoCustomTangents\";");
    ok(&mut c, "window tangentWin1923; columnLayout tangentCol1923; autoCustomTangentsSetup(\"tangentCol1923\", 1);");
    ok(&mut c, "floatSliderGrp -edit -value 0.75 autoTangentCoeffSlider; autoCustomTangentsCallback(\"tangentCol1923\", 1);");
    assert_eq!(ok(&mut c, "cubicCoeff();").as_f64().unwrap(), 0.75);
    ok(&mut c, "setCubicCoeff(0.25);");
    assert_eq!(ok(&mut c, "cubicCoeff();").as_f64().unwrap(), 0.25);
    let result = text(&mut c, "performAutoCustomTangents(3, 0, \"\", \"\");");
    assert!(result.contains("coeff=0.25"), "{result}");
    assert_eq!(
        text(&mut c, "autoCustomTangentsWidgets(\"\");"),
        "autoCustomTangentsLayout"
    );
    let options = text(&mut c, "autoCustomTangentsOptions(0, \"\", \"\");");
    assert!(options.contains("0.25"), "{options}");
}

#[test]
fn the_bake_bend_and_curl_option_boxes_run() {
    let mut c = Core::new();
    ok(&mut c, "source \"performBakeCustomToolPivot\"; source \"performBendCurves\"; source \"performCurlCurves\";");
    ok(
        &mut c,
        "window extensionWin1923; columnLayout extensionCol1923;",
    );
    ok(&mut c, "performBakeCustomToolPivotSetup(\"extensionCol1923\", 1); performBakeCustomToolPivotCallback(\"extensionCol1923\", 1);");
    assert!(text(&mut c, "performBakeCustomToolPivot(3);").contains("allSelected="));
    ok(&mut c, "performBendCurvesSetup(\"extensionCol1923\", 1); performBendCurvesCallback(\"extensionCol1923\", 1);");
    assert!(text(&mut c, "performBendCurves(3);").contains("allSelected="));
    ok(&mut c, "performCurlCurvesSetup(\"extensionCol1923\", 1); performCurlCurvesCallback(\"extensionCol1923\", 1);");
    assert!(text(&mut c, "performCurlCurves(3);").contains("allSelected="));
}

#[test]
fn the_blend_shape_swap_box_runs() {
    let mut c = Core::new();
    ok(&mut c, "source \"performBlendShapeSwap\";");
    ok(&mut c, "window swapWin1923; columnLayout swapCol1923; blendShapeSwapSetup(\"swapCol1923\", 1); blendShapeSwapCallback(\"swapCol1923\", 1);");
    assert!(text(&mut c, "performBlendShapeSwap(3);").contains("allSelected="));
}

#[test]
fn the_closest_point_and_composite_boxes_run() {
    let mut c = Core::new();
    ok(&mut c, "source \"performClosestPointOn\"; source \"performComposite\"; source \"performCompositeTest\";");
    ok(
        &mut c,
        "window geometryWin1923; columnLayout geometryCol1923;",
    );
    ok(&mut c, "closestPointOnSetup(\"geometryCol1923\", 1); closestPointOnCallback(\"geometryCol1923\", 1);");
    assert!(text(&mut c, "performClosestPointOn(3);").contains("allSelected="));
    ok(
        &mut c,
        "compositeSetup(\"geometryCol1923\", 1); compositeCallback(\"geometryCol1923\", 1);",
    );
    assert!(text(&mut c, "performComposite(3);").contains("allSelected="));
    ok(&mut c, "compositeTestSetup(\"geometryCol1923\", 1); compositeTestCallback(\"geometryCol1923\", 1);");
    assert!(text(&mut c, "performCompositeTest(3);").contains("allSelected="));
}

#[test]
fn the_create_camera_image_plane_and_layer_boxes_run() {
    let mut c = Core::new();
    ok(&mut c, "source \"performCreateCameraSet\"; source \"performCreateImagePlane\"; source \"performCreateRenderLayer\";");
    ok(&mut c, "window createWin1923; columnLayout createCol1923;");
    ok(&mut c, "createCameraSetSetup(\"createCol1923\", 1); createCameraSetCallback(\"createCol1923\", 1);");
    assert!(text(&mut c, "performCreateCameraSet(3);").contains("allSelected="));
    ok(&mut c, "createImagePlaneSetup(\"createCol1923\", 1); createImagePlaneCallback(\"createCol1923\", 1);");
    assert!(text(&mut c, "performCreateImagePlane(3);").contains("allSelected="));
    ok(&mut c, "createRenderLayerSetup(\"createCol1923\", 1); createRenderLayerCallback(\"createCol1923\", 1);");
    assert!(text(&mut c, "performCreateRenderLayer(3);").contains("allSelected="));
}

#[test]
fn the_ncloth_and_cache_boxes_run() {
    let mut c = Core::new();
    ok(&mut c, "source \"performCreateNCloth\"; source \"performDeleteGeometryCache\"; source \"performDeleteNClothHistory\"; source \"performDeleteNclothCache\";");
    ok(&mut c, "window clothWin1923; columnLayout clothCol1923;");
    ok(&mut c, "performCreateNClothSetup(\"clothCol1923\", 1); performCreateNClothCallback(\"clothCol1923\", 1);");
    assert!(text(&mut c, "performCreateNCloth(3);").contains("allSelected="));
    ok(
        &mut c,
        "deleteGeomCacheSetup(\"clothCol1923\", 1); deleteGeomCacheCallback(\"clothCol1923\", 1);",
    );
    assert!(text(&mut c, "performDeleteGeometryCache(3);").contains("allSelected="));
    ok(&mut c, "deleteNclothHistorySetup(\"clothCol1923\", 1); deleteNclothHistoryCallback(\"clothCol1923\", 1);");
    assert!(text(&mut c, "performDeleteNClothHistory(3);").contains("allSelected="));
    ok(&mut c, "deleteNclothCacheSetup(\"clothCol1923\", 1); deleteNclothCacheCallback(\"clothCol1923\", 1);");
    assert!(text(&mut c, "performDeleteNclothCache(3);").contains("allSelected="));
}

#[test]
fn the_hardware_convert_box_runs() {
    let mut c = Core::new();
    ok(&mut c, "source \"performHwConvert\";");
    ok(&mut c, "window convertWin1923; columnLayout convertCol1923; performHWConvertSetup(\"convertCol1923\", 1); performHWConvertCallback(\"convertCol1923\", 1);");
    assert!(text(&mut c, "performHWConvert(3);").contains("allSelected="));
}

#[test]
fn batch_check() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/batch/issue_1923.mel");
    let args: Vec<String> = ["aztek", "--batch", "--script", path]
        .iter()
        .map(|s| s.to_string())
        .collect();
    assert_eq!(aztek_host::batch_run(&args), 0);
}
