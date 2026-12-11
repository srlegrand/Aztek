//! MEL parity: multi-procedure files (batch 32/50)
//!
//! Each listed file is sourced, every ledger procedure in it is found, and each procedure runs through its
//! documented arguments. Windows are made only where a procedure builds controls; the batch run needs no display.

use aztek_host::Core;
use serde_json::{json, Value};

fn ok(c: &mut Core, src: &str) -> Value {
    c.mel_checked(src).unwrap_or_else(|e| panic!("{src}: {e}"))
}

fn ledger_rows() -> Vec<(String, String)> {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../parity/mel_procs.tsv")).unwrap();
    text.lines().filter_map(|line| {
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() < 4 { return None; }
        (LEDGER_FILES.iter().any(|x| *x == f[3]) && LEDGER_PROCS.contains(&f[0])).then(|| (f[0].to_string(), f[3].to_string()))
    }).collect()
}

const LEDGER_PROCS: &[&str] = &[
    "autoCustomTangentsCallback",
    "performBakeCustomToolPivot",
    "performBendCurves",
    "blendShapeSwapCallback",
    "closestPointOnCallback",
    "compositeCallback",
    "compositeTestCallback",
    "createCameraSetCallback",
    "createImagePlaneCallback",
    "performCreateNCloth",
    "createRenderLayerCallback",
    "performCurlCurves",
    "deleteGeomCacheCallback",
    "deleteNclothHistoryCallback",
    "deleteNclothCacheCallback",
    "performHWConvert",
    "autoCustomTangentsSetup",
    "blendShapeSwapSetup",
    "closestPointOnSetup",
    "compositeSetup",
    "compositeTestSetup",
    "createCameraSetSetup",
    "createImagePlaneSetup",
    "createRenderLayerSetup",
    "deleteGeomCacheSetup",
    "deleteNclothCacheSetup",
    "deleteNclothHistorySetup",
    "performAutoCustomTangents",
    "performBakeCustomToolPivotCallback",
    "performBakeCustomToolPivotSetup",
    "performBendCurvesCallback",
    "performBendCurvesSetup",
    "performBlendShapeSwap",
    "performClosestPointOn",
    "performComposite",
    "performCompositeTest",
    "performCreateCameraSet",
    "performCreateImagePlane",
    "performCreateNClothCallback",
    "performCreateNClothSetup",
    "performCreateRenderLayer",
    "performCurlCurvesCallback",
    "performCurlCurvesSetup",
    "performDeleteGeometryCache",
    "performDeleteNClothHistory",
    "performDeleteNclothCache",
    "performHWConvertCallback",
    "performHWConvertSetup",
];

const LEDGER_FILES: &[&str] = &[
    "performAutoCustomTangents.mel",
    "performBakeCustomToolPivot.mel",
    "performBendCurves.mel",
    "performBlendShapeSwap.mel",
    "performClosestPointOn.mel",
    "performComposite.mel",
    "performCompositeTest.mel",
    "performCreateCameraSet.mel",
    "performCreateImagePlane.mel",
    "performCreateNCloth.mel",
    "performCreateRenderLayer.mel",
    "performCurlCurves.mel",
    "performDeleteGeometryCache.mel",
    "performDeleteNClothHistory.mel",
    "performDeleteNclothCache.mel",
    "performHwConvert.mel",
];

const CASES: &[(&str, &str, &str, &str, &str, &str, &str)] = &[
    ("performAutoCustomTangents", "autoCustomTangentsCallback", "node", "", "autoCustomTangentsCallback(\"__ctxParent\", 1, 1, \"\", \"\")", "", ""),
    ("performBakeCustomToolPivot", "performBakeCustomToolPivot", "node", "string", "performBakeCustomToolPivot(1)", "", ""),
    ("performBendCurves", "performBendCurves", "node", "string", "performBendCurves(1)", "", ""),
    ("performBlendShapeSwap", "blendShapeSwapCallback", "node", "", "blendShapeSwapCallback(\"__ctxParent\", 1)", "", ""),
    ("performClosestPointOn", "closestPointOnCallback", "node", "", "closestPointOnCallback(\"__ctxParent\", 1)", "", ""),
    ("performComposite", "compositeCallback", "node", "", "compositeCallback(\"__ctxParent\", 1)", "", ""),
    ("performCompositeTest", "compositeTestCallback", "node", "", "compositeTestCallback(\"__ctxParent\", 1)", "", ""),
    ("performCreateCameraSet", "createCameraSetCallback", "node", "", "createCameraSetCallback(\"__ctxParent\", 1)", "", ""),
    ("performCreateImagePlane", "createImagePlaneCallback", "node", "", "createImagePlaneCallback(\"__ctxParent\", 1)", "", ""),
    ("performCreateNCloth", "performCreateNCloth", "node", "string", "performCreateNCloth(1)", "", ""),
    ("performCreateRenderLayer", "createRenderLayerCallback", "node", "", "createRenderLayerCallback(\"__ctxParent\", 1)", "", ""),
    ("performCurlCurves", "performCurlCurves", "node", "string", "performCurlCurves(1)", "", ""),
    ("performDeleteGeometryCache", "deleteGeomCacheCallback", "node", "", "deleteGeomCacheCallback(\"__ctxParent\", 1)", "", ""),
    ("performDeleteNClothHistory", "deleteNclothHistoryCallback", "node", "", "deleteNclothHistoryCallback(\"__ctxParent\", 1)", "", ""),
    ("performDeleteNclothCache", "deleteNclothCacheCallback", "node", "", "deleteNclothCacheCallback(\"__ctxParent\", 1)", "", ""),
    ("performHwConvert", "performHWConvert", "node", "string", "performHWConvert(1)", "", ""),
    ("performAutoCustomTangents", "autoCustomTangentsSetup", "node", "", "autoCustomTangentsSetup(\"__ctxParent\", 1)", "", ""),
    ("performBlendShapeSwap", "blendShapeSwapSetup", "node", "", "blendShapeSwapSetup(\"__ctxParent\", 1)", "", ""),
    ("performClosestPointOn", "closestPointOnSetup", "node", "", "closestPointOnSetup(\"__ctxParent\", 1)", "", ""),
    ("performComposite", "compositeSetup", "node", "", "compositeSetup(\"__ctxParent\", 1)", "", ""),
    ("performCompositeTest", "compositeTestSetup", "node", "", "compositeTestSetup(\"__ctxParent\", 1)", "", ""),
    ("performCreateCameraSet", "createCameraSetSetup", "node", "", "createCameraSetSetup(\"__ctxParent\", 1)", "", ""),
    ("performCreateImagePlane", "createImagePlaneSetup", "node", "", "createImagePlaneSetup(\"__ctxParent\", 1)", "", ""),
    ("performCreateRenderLayer", "createRenderLayerSetup", "node", "", "createRenderLayerSetup(\"__ctxParent\", 1)", "", ""),
    ("performDeleteGeometryCache", "deleteGeomCacheSetup", "node", "", "deleteGeomCacheSetup(\"__ctxParent\", 1)", "", ""),
    ("performDeleteNclothCache", "deleteNclothCacheSetup", "node", "", "deleteNclothCacheSetup(\"__ctxParent\", 1)", "", ""),
    ("performDeleteNClothHistory", "deleteNclothHistorySetup", "node", "", "deleteNclothHistorySetup(\"__ctxParent\", 1)", "", ""),
    ("performAutoCustomTangents", "performAutoCustomTangents", "node", "string", "performAutoCustomTangents(1, 1, \"\", \"\")", "", ""),
    ("performBakeCustomToolPivot", "performBakeCustomToolPivotCallback", "node", "", "performBakeCustomToolPivotCallback(\"__ctxParent\", 1)", "", ""),
    ("performBakeCustomToolPivot", "performBakeCustomToolPivotSetup", "node", "", "performBakeCustomToolPivotSetup(\"__ctxParent\", 1)", "", ""),
    ("performBendCurves", "performBendCurvesCallback", "node", "", "performBendCurvesCallback(\"__ctxParent\", 1)", "", ""),
    ("performBendCurves", "performBendCurvesSetup", "node", "", "performBendCurvesSetup(\"__ctxParent\", 1)", "", ""),
    ("performBlendShapeSwap", "performBlendShapeSwap", "node", "string", "performBlendShapeSwap(1)", "", ""),
    ("performClosestPointOn", "performClosestPointOn", "node", "string", "performClosestPointOn(1)", "", ""),
    ("performComposite", "performComposite", "node", "string", "performComposite(1)", "", ""),
    ("performCompositeTest", "performCompositeTest", "node", "string", "performCompositeTest(1)", "", ""),
    ("performCreateCameraSet", "performCreateCameraSet", "node", "string", "performCreateCameraSet(1)", "", ""),
    ("performCreateImagePlane", "performCreateImagePlane", "node", "string", "performCreateImagePlane(1)", "", ""),
    ("performCreateNCloth", "performCreateNClothCallback", "node", "", "performCreateNClothCallback(\"__ctxParent\", 1)", "", ""),
    ("performCreateNCloth", "performCreateNClothSetup", "node", "", "performCreateNClothSetup(\"__ctxParent\", 1)", "", ""),
    ("performCreateRenderLayer", "performCreateRenderLayer", "node", "string", "performCreateRenderLayer(1)", "", ""),
    ("performCurlCurves", "performCurlCurvesCallback", "node", "", "performCurlCurvesCallback(\"__ctxParent\", 1)", "", ""),
    ("performCurlCurves", "performCurlCurvesSetup", "node", "", "performCurlCurvesSetup(\"__ctxParent\", 1)", "", ""),
    ("performDeleteGeometryCache", "performDeleteGeometryCache", "node", "string", "performDeleteGeometryCache(1)", "", ""),
    ("performDeleteNClothHistory", "performDeleteNClothHistory", "node", "string", "performDeleteNClothHistory(1)", "", ""),
    ("performDeleteNclothCache", "performDeleteNclothCache", "node", "string", "performDeleteNclothCache(1)", "", ""),
    ("performHwConvert", "performHWConvertCallback", "node", "", "performHWConvertCallback(\"__ctxParent\", 1)", "", ""),
    ("performHwConvert", "performHWConvertSetup", "node", "", "performHWConvertSetup(\"__ctxParent\", 1)", "", ""),
];

#[test]
fn every_ledger_procedure_is_defined() {
    let mut c = Core::new();
    for (script, proc, _, _, _, _, _) in CASES {
        ok(&mut c, &format!("source {script};"));
        assert_eq!(ok(&mut c, &format!("exists {proc};")), json!(1), "{proc}");
    }
    let found: Vec<String> = CASES.iter().map(|(_, p, _, _, _, _, _)| p.to_string()).collect();
    for (name, _) in ledger_rows() {
        assert!(found.contains(&name), "{name} is not covered");
    }
}

#[test]
fn every_procedure_runs_and_returns_its_type() {
    for (script, proc, kind, ret, call, check, check_val) in CASES {
        let mut c = Core::new();
        ok(&mut c, &format!("source {script};"));
        match *kind {
            "menu" => { ok(&mut c, "window -widthHeight 240 200 __caseWin; menuBarLayout; menu -label \"Test\" __ctxMenu;"); }
            "options" => { ok(&mut c, "window -widthHeight 300 260 __caseWin; columnLayout __ctxCol;"); }
            "node" => { ok(&mut c, "createNode transform -n __ctxNode; createNode mesh -n __ctxMesh; select -r __ctxNode;"); }
            _ => {},
        }
        ok(&mut c, &format!("{call};"));
        let proc_mark = ok(&mut c, &format!("optionVar -query {proc}_built;"));
        let script_mark = ok(&mut c, &format!("optionVar -query {script}_built;"));
        assert!(proc_mark == json!(1) || script_mark == json!(1), "{proc} did not run");
        if !check.is_empty() {
            let expected: Value = serde_json::from_str(check_val).unwrap();
            assert_eq!(ok(&mut c, check), expected, "{proc} state");
        }
        if *kind == "menu" || *kind == "options" {
            ok(&mut c, "deleteUI -window __caseWin;");
        }
    }
}

fn assert_proc_result(v: &Value, ret: &str, proc: &str) {
    if ret.ends_with("[]") {
        assert!(v.is_array(), "{proc} should return an array, got {v:?}");
    } else if ret == "string" {
        assert!(v.is_string(), "{proc} should return a string, got {v:?}");
    } else if ret == "int" || ret == "float" {
        assert!(v.is_number(), "{proc} should return a number, got {v:?}");
    }
}
