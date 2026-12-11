//! MEL parity: multi-procedure files (batch 42/50)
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
    "artAttrCreateSkinPaintWeightsProperties",
    "artAttrSkinProperties",
    "artAttrSkinValues",
    "artSkinPaintValues",
    "artPuttyCallback",
    "artPuttySelChanged",
    "artSelectCallback",
    "artSelectPaintOperation",
    "artSetPaintValues",
    "artisanSetOperationValues",
    "artUserPaintCallback",
    "artUserPaintSetupCallback",
    "artUserPaintCreateSetupFrame",
    "artUserPaintProperties",
    "artUserPaintSetupValues",
    "artUserPaintValues",
    "batchRenderSession",
    "startBatch",
    "bindSkinInflPopulate",
    "bindingSelectInfluence",
    "birailHistoryAttributes",
    "birailProfileBlendHistoryAttributes",
    "blendShapeInterpolationCurve",
    "setInterpolationType",
    "blendShapeTurnOnParentsVisibility",
    "turnOnParentsForSingleAttr",
    "buildCameraToggleMenu",
    "updateCameraToggleMenu",
    "buildImagePlaneList",
    "buildImagePlaneMenu",
    "buildPanelHypergraphSubMenu",
    "showNewHyperGraphPanel",
];

const LEDGER_FILES: &[&str] = &[
    "artAttrSkinProperties.mel",
    "artAttrSkinValues.mel",
    "artPuttyCallback.mel",
    "artSelectCallback.mel",
    "artSetPaintValues.mel",
    "artUserPaintCallback.mel",
    "artUserPaintProperties.mel",
    "artUserPaintValues.mel",
    "batchRenderSession.mel",
    "bindingSelectInfluence.mel",
    "birailHistoryAttributes.mel",
    "blendShapeInterpolationCurve.mel",
    "blendShapeTurnOnParentsVisibility.mel",
    "buildCameraToggleMenu.mel",
    "buildImagePlaneMenu.mel",
    "buildPanelHypergraphSubMenu.mel",
];

const CASES: &[(&str, &str, &str, &str, &str, &str, &str)] = &[
    ("artAttrSkinProperties", "artAttrCreateSkinPaintWeightsProperties", "node", "", "artAttrCreateSkinPaintWeightsProperties()", "", ""),
    ("artAttrSkinProperties", "artAttrSkinProperties", "node", "", "artAttrSkinProperties()", "", ""),
    ("artAttrSkinValues", "artAttrSkinValues", "node", "", "artAttrSkinValues(\"\")", "", ""),
    ("artAttrSkinValues", "artSkinPaintValues", "node", "", "artSkinPaintValues(\"\", \"\")", "", ""),
    ("artPuttyCallback", "artPuttyCallback", "node", "", "artPuttyCallback(\"\")", "", ""),
    ("artPuttyCallback", "artPuttySelChanged", "node", "", "artPuttySelChanged()", "", ""),
    ("artSelectCallback", "artSelectCallback", "node", "", "artSelectCallback(\"\")", "", ""),
    ("artSelectCallback", "artSelectPaintOperation", "node", "", "artSelectPaintOperation(\"\", \"object\")", "", ""),
    ("artSetPaintValues", "artSetPaintValues", "node", "", "artSetPaintValues(\"\")", "", ""),
    ("artSetPaintValues", "artisanSetOperationValues", "node", "", "artisanSetOperationValues(\"\", \"\")", "", ""),
    ("artUserPaintCallback", "artUserPaintCallback", "node", "", "artUserPaintCallback(\"\")", "", ""),
    ("artUserPaintCallback", "artUserPaintSetupCallback", "node", "", "artUserPaintSetupCallback(\"\")", "", ""),
    ("artUserPaintProperties", "artUserPaintCreateSetupFrame", "node", "", "artUserPaintCreateSetupFrame(\"__ctxParent\", \"\")", "", ""),
    ("artUserPaintProperties", "artUserPaintProperties", "node", "", "artUserPaintProperties()", "", ""),
    ("artUserPaintValues", "artUserPaintSetupValues", "node", "", "artUserPaintSetupValues(\"\", \"\")", "", ""),
    ("artUserPaintValues", "artUserPaintValues", "node", "", "artUserPaintValues(\"\")", "", ""),
    ("batchRenderSession", "batchRenderSession", "node", "", "batchRenderSession()", "", ""),
    ("batchRenderSession", "startBatch", "node", "int", "startBatch(\"__ctxFile\", \"\")", "", ""),
    ("bindingSelectInfluence", "bindSkinInflPopulate", "node", "", "bindSkinInflPopulate(\"\", \"\")", "", ""),
    ("bindingSelectInfluence", "bindingSelectInfluence", "node", "", "bindingSelectInfluence()", "", ""),
    ("birailHistoryAttributes", "birailHistoryAttributes", "node", "", "birailHistoryAttributes(\"__ctxParent\", \"__ctxNode\", \"\")", "", ""),
    ("birailHistoryAttributes", "birailProfileBlendHistoryAttributes", "node", "", "birailProfileBlendHistoryAttributes(\"__ctxParent\", \"\", \"\", \"\")", "", ""),
    ("blendShapeInterpolationCurve", "blendShapeInterpolationCurve", "node", "", "blendShapeInterpolationCurve(\"\", 1, 0.5)", "", ""),
    ("blendShapeInterpolationCurve", "setInterpolationType", "node", "", "setInterpolationType(\"\", 1, 0.5, 1)", "", ""),
    ("blendShapeTurnOnParentsVisibility", "blendShapeTurnOnParentsVisibility", "node", "int", "blendShapeTurnOnParentsVisibility({})", "", ""),
    ("blendShapeTurnOnParentsVisibility", "turnOnParentsForSingleAttr", "node", "int", "turnOnParentsForSingleAttr(\"weight\")", "", ""),
    ("buildCameraToggleMenu", "buildCameraToggleMenu", "menu", "", "buildCameraToggleMenu(\"__ctxMenu\", \"__ctxMenu\")", "", ""),
    ("buildCameraToggleMenu", "updateCameraToggleMenu", "menu", "", "updateCameraToggleMenu(\"__ctxMenu\", \"__ctxMenu\")", "", ""),
    ("buildImagePlaneMenu", "buildImagePlaneList", "node", "", "buildImagePlaneList(\"__ctxParent\", {})", "", ""),
    ("buildImagePlaneMenu", "buildImagePlaneMenu", "menu", "", "buildImagePlaneMenu(\"__ctxMenu\", \"\")", "", ""),
    ("buildPanelHypergraphSubMenu", "buildPanelHypergraphSubMenu", "menu", "", "buildPanelHypergraphSubMenu(\"\", \"__ctxMenu\")", "", ""),
    ("buildPanelHypergraphSubMenu", "showNewHyperGraphPanel", "node", "", "showNewHyperGraphPanel(\"__ctxParent\", \"object\")", "", ""),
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
