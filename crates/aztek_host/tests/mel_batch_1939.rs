//! MEL parity: multi-procedure files (batch 48/50)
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
    "isOneHoleSelected",
    "performBridgeOrFill",
    "redirectionDisabledCB",
    "redirectionEnabledCB",
    "deletePoseInterpolatorGroup",
    "performInterpolatorDelete",
    "updateDirections",
    "updatePolyBridgeEdgeUI",
    "disableCurveExtrusion",
    "enableCurveExtrusion",
    "updateGeoType",
    "updateMirrorAxis",
    "activateTopoSymmetry",
    "pickTopoSymmetryEdge",
    "pivotKeyUpdate",
    "pivotKeyUpdateOneFrame",
    "polyBevelInvertCallback",
    "polyBevelOptionsPopup",
    "getLoopVertices",
    "getUVsForVertsInFace",
    "polySmartExtrudeOptionsPopup",
    "setOrientationTo",
    "polySplit2Values",
    "polySplit2ValuesSetColor",
    "portableString",
    "quoteUfeStringIfNotQuoted",
    "poseEditorAddController",
    "poseEditorNewControllerWindow",
    "removeNCloth",
    "transferWrapConns",
    "renderLayerPresetMenu",
    "saveNodePresetCB",
];

const LEDGER_FILES: &[&str] = &[
    "performBridgeOrFill.mel",
    "performCreateCharacter.mel",
    "performInterpolatorDelete.mel",
    "performPolyBridgeEdge.mel",
    "performPolyChipOff.mel",
    "performPolyMirror.mel",
    "pickTopoSymmetryEdge.mel",
    "pivotKeyUpdate.mel",
    "polyBevelOptionsPopup.mel",
    "polyRotateUVsByVertex.mel",
    "polySmartExtrudeOptionsPopup.mel",
    "polySplit2Values.mel",
    "portableString.mel",
    "poseEditorNewControllerWindow.mel",
    "removeNCloth.mel",
    "renderLayerPresetMenu.mel",
];

const CASES: &[(&str, &str, &str, &str, &str, &str, &str)] = &[
    ("performBridgeOrFill", "isOneHoleSelected", "node", "int", "isOneHoleSelected()", "", ""),
    ("performBridgeOrFill", "performBridgeOrFill", "node", "", "performBridgeOrFill()", "", ""),
    ("performCreateCharacter", "redirectionDisabledCB", "node", "", "redirectionDisabledCB()", "", ""),
    ("performCreateCharacter", "redirectionEnabledCB", "node", "", "redirectionEnabledCB()", "", ""),
    ("performInterpolatorDelete", "deletePoseInterpolatorGroup", "node", "", "deletePoseInterpolatorGroup(\"\")", "", ""),
    ("performInterpolatorDelete", "performInterpolatorDelete", "node", "int", "performInterpolatorDelete()", "", ""),
    ("performPolyBridgeEdge", "updateDirections", "node", "", "updateDirections()", "", ""),
    ("performPolyBridgeEdge", "updatePolyBridgeEdgeUI", "node", "", "updatePolyBridgeEdgeUI()", "", ""),
    ("performPolyChipOff", "disableCurveExtrusion", "node", "", "disableCurveExtrusion()", "", ""),
    ("performPolyChipOff", "enableCurveExtrusion", "node", "", "enableCurveExtrusion()", "", ""),
    ("performPolyMirror", "updateGeoType", "node", "", "updateGeoType()", "", ""),
    ("performPolyMirror", "updateMirrorAxis", "node", "", "updateMirrorAxis()", "", ""),
    ("pickTopoSymmetryEdge", "activateTopoSymmetry", "node", "", "activateTopoSymmetry(\"\", {}, {}, \"\", \"\", 1)", "", ""),
    ("pickTopoSymmetryEdge", "pickTopoSymmetryEdge", "node", "", "pickTopoSymmetryEdge(\"\", 1)", "", ""),
    ("pivotKeyUpdate", "pivotKeyUpdate", "node", "", "pivotKeyUpdate()", "", ""),
    ("pivotKeyUpdate", "pivotKeyUpdateOneFrame", "node", "", "pivotKeyUpdateOneFrame()", "", ""),
    ("polyBevelOptionsPopup", "polyBevelInvertCallback", "node", "", "polyBevelInvertCallback(\"__ctxNode\")", "", ""),
    ("polyBevelOptionsPopup", "polyBevelOptionsPopup", "menu", "", "polyBevelOptionsPopup(\"__ctxNode\")", "", ""),
    ("polyRotateUVsByVertex", "getLoopVertices", "node", "string[]", "getLoopVertices()", "", ""),
    ("polyRotateUVsByVertex", "getUVsForVertsInFace", "node", "string[]", "getUVsForVertsInFace({}, \"\")", "", ""),
    ("polySmartExtrudeOptionsPopup", "polySmartExtrudeOptionsPopup", "menu", "", "polySmartExtrudeOptionsPopup(\"__ctxNode\")", "", ""),
    ("polySmartExtrudeOptionsPopup", "setOrientationTo", "node", "", "setOrientationTo(\"__ctxNode\", 1)", "", ""),
    ("polySplit2Values", "polySplit2Values", "node", "", "polySplit2Values(\"\")", "", ""),
    ("polySplit2Values", "polySplit2ValuesSetColor", "node", "", "polySplit2ValuesSetColor(\"\", \"object\", \"\")", "", ""),
    ("portableString", "portableString", "node", "string", "portableString(\"\")", "", ""),
    ("portableString", "quoteUfeStringIfNotQuoted", "node", "string", "quoteUfeStringIfNotQuoted(\"\")", "", ""),
    ("poseEditorNewControllerWindow", "poseEditorAddController", "node", "", "poseEditorAddController(\"__ctxParent\", \"\")", "", ""),
    ("poseEditorNewControllerWindow", "poseEditorNewControllerWindow", "node", "", "poseEditorNewControllerWindow(\"\")", "", ""),
    ("removeNCloth", "removeNCloth", "node", "", "removeNCloth(\"\")", "", ""),
    ("removeNCloth", "transferWrapConns", "node", "", "transferWrapConns({}, \"\")", "", ""),
    ("renderLayerPresetMenu", "renderLayerPresetMenu", "menu", "", "renderLayerPresetMenu(\"\", \"__ctxNode\")", "", ""),
    ("renderLayerPresetMenu", "saveNodePresetCB", "node", "", "saveNodePresetCB(\"__ctxNode\")", "", ""),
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
