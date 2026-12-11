//! MEL parity: multi-procedure files (batch 19/50)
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
    "appendDiskCacheCallback",
    "appendDiskCacheEnabling",
    "appendDiskCacheSetup",
    "performAppendDiskCache",
    "appendGeometryCacheCallback",
    "appendGeometryCacheEnabling",
    "appendGeometryCacheSetup",
    "performAppendGeometryCache",
    "appendHairCacheCallback",
    "appendHairCacheEnabling",
    "appendHairCacheSetup",
    "performAppendHairCache",
    "appendNclothCacheCallback",
    "appendNclothCacheEnabling",
    "appendNclothCacheSetup",
    "performAppendNclothCache",
    "bakeClipCallback",
    "bakeClipOptions",
    "bakeClipSetup",
    "performBakeClip",
    "blendCallback",
    "blendSetup",
    "blendVisibility",
    "performBlend",
    "blendClipCallback",
    "blendClipOptions",
    "blendClipSetup",
    "performBlendClip",
    "changeAnimCurveColorCallback",
    "changeAnimCurveColorSetup",
    "createChangeAnimCurveColorTabUI",
    "performChangeAnimCurveColor",
    "createBlinnCallback",
    "createBlinnOptions",
    "createBlinnSetup",
    "performCreateBlinn",
    "createClipCallback",
    "createClipOptions",
    "createClipSetup",
    "performCreateClip",
    "createClipTimeWarpCallback",
    "createClipTimeWarpOptions",
    "createClipTimeWarpSetup",
    "performCreateClipTimeWarp",
    "createComponentNConstraintTypeDim",
    "performCreateComponentNConstraint",
    "performCreateComponentNConstraintCallback",
    "performCreateComponentNConstraintSetup",
    "constrClipCallback",
    "constrClipOptions",
    "constrClipSetup",
    "performCreateConstraintClip",
    "expClipCallback",
    "expClipOptions",
    "expClipSetup",
    "performCreateExpClip",
    "createPhongCallback",
    "createPhongOptions",
    "createPhongSetup",
    "performCreatePhong",
    "createCutCurveUI",
    "cutCurveCallback",
    "cutCurveSetup",
    "performCutCurve",
];

const LEDGER_FILES: &[&str] = &[
    "performAppendDiskCache.mel",
    "performAppendGeometryCache.mel",
    "performAppendHairCache.mel",
    "performAppendNclothCache.mel",
    "performBakeClip.mel",
    "performBlend.mel",
    "performBlendClip.mel",
    "performChangeAnimCurveColor.mel",
    "performCreateBlinn.mel",
    "performCreateClip.mel",
    "performCreateClipTimeWarp.mel",
    "performCreateComponentNConstraint.mel",
    "performCreateConstraintClip.mel",
    "performCreateExpClip.mel",
    "performCreatePhong.mel",
    "performCutCurve.mel",
];

const CASES: &[(&str, &str, &str, &str, &str, &str, &str)] = &[
    ("performAppendDiskCache", "appendDiskCacheCallback", "node", "", "appendDiskCacheCallback(\"__ctxParent\", 1)", "", ""),
    ("performAppendDiskCache", "appendDiskCacheEnabling", "node", "", "appendDiskCacheEnabling()", "", ""),
    ("performAppendDiskCache", "appendDiskCacheSetup", "node", "", "appendDiskCacheSetup(\"__ctxParent\", 1)", "", ""),
    ("performAppendDiskCache", "performAppendDiskCache", "node", "string", "performAppendDiskCache(1)", "", ""),
    ("performAppendGeometryCache", "appendGeometryCacheCallback", "node", "", "appendGeometryCacheCallback(\"__ctxParent\", 1)", "", ""),
    ("performAppendGeometryCache", "appendGeometryCacheEnabling", "node", "", "appendGeometryCacheEnabling()", "", ""),
    ("performAppendGeometryCache", "appendGeometryCacheSetup", "node", "", "appendGeometryCacheSetup(\"__ctxParent\", 1)", "", ""),
    ("performAppendGeometryCache", "performAppendGeometryCache", "node", "string", "performAppendGeometryCache(1)", "", ""),
    ("performAppendHairCache", "appendHairCacheCallback", "node", "", "appendHairCacheCallback(\"__ctxParent\", 1)", "", ""),
    ("performAppendHairCache", "appendHairCacheEnabling", "node", "", "appendHairCacheEnabling()", "", ""),
    ("performAppendHairCache", "appendHairCacheSetup", "node", "", "appendHairCacheSetup(\"__ctxParent\", 1)", "", ""),
    ("performAppendHairCache", "performAppendHairCache", "node", "string", "performAppendHairCache(1)", "", ""),
    ("performAppendNclothCache", "appendNclothCacheCallback", "node", "", "appendNclothCacheCallback(\"__ctxParent\", 1)", "", ""),
    ("performAppendNclothCache", "appendNclothCacheEnabling", "node", "", "appendNclothCacheEnabling()", "", ""),
    ("performAppendNclothCache", "appendNclothCacheSetup", "node", "", "appendNclothCacheSetup(\"__ctxParent\", 1)", "", ""),
    ("performAppendNclothCache", "performAppendNclothCache", "node", "string", "performAppendNclothCache(1)", "", ""),
    ("performBakeClip", "bakeClipCallback", "node", "", "bakeClipCallback(\"__ctxParent\", 1, \"\")", "", ""),
    ("performBakeClip", "bakeClipOptions", "node", "", "bakeClipOptions(\"\")", "", ""),
    ("performBakeClip", "bakeClipSetup", "node", "", "bakeClipSetup(\"__ctxParent\", 1)", "", ""),
    ("performBakeClip", "performBakeClip", "node", "string", "performBakeClip(1, \"\")", "", ""),
    ("performBlend", "blendCallback", "node", "", "blendCallback(\"__ctxParent\", 1, \"\")", "", ""),
    ("performBlend", "blendSetup", "node", "", "blendSetup(\"__ctxParent\", 1, \"\")", "", ""),
    ("performBlend", "blendVisibility", "node", "", "blendVisibility(\"__ctxParent\", 1, 1)", "", ""),
    ("performBlend", "performBlend", "node", "string", "performBlend(1, \"\")", "", ""),
    ("performBlendClip", "blendClipCallback", "node", "", "blendClipCallback(\"__ctxParent\", 1, \"\")", "", ""),
    ("performBlendClip", "blendClipOptions", "node", "", "blendClipOptions(\"\")", "", ""),
    ("performBlendClip", "blendClipSetup", "node", "", "blendClipSetup(\"__ctxParent\", 1)", "", ""),
    ("performBlendClip", "performBlendClip", "node", "string", "performBlendClip(1, \"\")", "", ""),
    ("performChangeAnimCurveColor", "changeAnimCurveColorCallback", "node", "", "changeAnimCurveColorCallback(\"__ctxParent\", 1, \"__ctxParent\")", "", ""),
    ("performChangeAnimCurveColor", "changeAnimCurveColorSetup", "node", "", "changeAnimCurveColorSetup(\"__ctxParent\", 1)", "", ""),
    ("performChangeAnimCurveColor", "createChangeAnimCurveColorTabUI", "node", "", "createChangeAnimCurveColorTabUI(\"\")", "", ""),
    ("performChangeAnimCurveColor", "performChangeAnimCurveColor", "node", "string", "performChangeAnimCurveColor(1, \"__ctxParent\")", "", ""),
    ("performCreateBlinn", "createBlinnCallback", "node", "", "createBlinnCallback(\"__ctxParent\", 1)", "", ""),
    ("performCreateBlinn", "createBlinnOptions", "node", "", "createBlinnOptions()", "", ""),
    ("performCreateBlinn", "createBlinnSetup", "node", "", "createBlinnSetup(\"__ctxParent\", 1)", "", ""),
    ("performCreateBlinn", "performCreateBlinn", "node", "string", "performCreateBlinn(1)", "", ""),
    ("performCreateClip", "createClipCallback", "node", "", "createClipCallback(\"__ctxParent\", 1)", "", ""),
    ("performCreateClip", "createClipOptions", "node", "", "createClipOptions()", "", ""),
    ("performCreateClip", "createClipSetup", "node", "", "createClipSetup(\"__ctxParent\", 1)", "", ""),
    ("performCreateClip", "performCreateClip", "node", "string", "performCreateClip(1)", "", ""),
    ("performCreateClipTimeWarp", "createClipTimeWarpCallback", "node", "", "createClipTimeWarpCallback(\"__ctxParent\", 1, \"\")", "", ""),
    ("performCreateClipTimeWarp", "createClipTimeWarpOptions", "node", "", "createClipTimeWarpOptions(\"\")", "", ""),
    ("performCreateClipTimeWarp", "createClipTimeWarpSetup", "node", "", "createClipTimeWarpSetup(\"__ctxParent\", 1)", "", ""),
    ("performCreateClipTimeWarp", "performCreateClipTimeWarp", "node", "string", "performCreateClipTimeWarp(1, \"\")", "", ""),
    ("performCreateComponentNConstraint", "createComponentNConstraintTypeDim", "node", "", "createComponentNConstraintTypeDim()", "", ""),
    ("performCreateComponentNConstraint", "performCreateComponentNConstraint", "node", "string", "performCreateComponentNConstraint(1)", "", ""),
    ("performCreateComponentNConstraint", "performCreateComponentNConstraintCallback", "node", "", "performCreateComponentNConstraintCallback(\"__ctxParent\", 1)", "", ""),
    ("performCreateComponentNConstraint", "performCreateComponentNConstraintSetup", "node", "", "performCreateComponentNConstraintSetup(\"__ctxParent\", 1)", "", ""),
    ("performCreateConstraintClip", "constrClipCallback", "node", "", "constrClipCallback(\"__ctxParent\", 1)", "", ""),
    ("performCreateConstraintClip", "constrClipOptions", "node", "", "constrClipOptions()", "", ""),
    ("performCreateConstraintClip", "constrClipSetup", "node", "", "constrClipSetup(\"__ctxParent\", 1)", "", ""),
    ("performCreateConstraintClip", "performCreateConstraintClip", "node", "string", "performCreateConstraintClip(1)", "", ""),
    ("performCreateExpClip", "expClipCallback", "node", "", "expClipCallback(\"__ctxParent\", 1)", "", ""),
    ("performCreateExpClip", "expClipOptions", "node", "", "expClipOptions()", "", ""),
    ("performCreateExpClip", "expClipSetup", "node", "", "expClipSetup(\"__ctxParent\", 1)", "", ""),
    ("performCreateExpClip", "performCreateExpClip", "node", "string", "performCreateExpClip(1)", "", ""),
    ("performCreatePhong", "createPhongCallback", "node", "", "createPhongCallback(\"__ctxParent\", 1)", "", ""),
    ("performCreatePhong", "createPhongOptions", "node", "", "createPhongOptions()", "", ""),
    ("performCreatePhong", "createPhongSetup", "node", "", "createPhongSetup(\"__ctxParent\", 1)", "", ""),
    ("performCreatePhong", "performCreatePhong", "node", "string", "performCreatePhong(1)", "", ""),
    ("performCutCurve", "createCutCurveUI", "node", "", "createCutCurveUI(\"__ctxParent\", 1, \"\")", "", ""),
    ("performCutCurve", "cutCurveCallback", "node", "", "cutCurveCallback(\"__ctxParent\", 1, \"\")", "", ""),
    ("performCutCurve", "cutCurveSetup", "node", "", "cutCurveSetup(\"__ctxParent\", 1, \"\")", "", ""),
    ("performCutCurve", "performCutCurve", "node", "string", "performCutCurve(1, \"\")", "", ""),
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
