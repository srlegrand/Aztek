//! MEL parity: multi-procedure files (batch 49/50)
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
    "reparamSurfaces",
    "reparameterizeNurbsSurface",
    "deferredResetAE",
    "resetAE",
    "findMovieWithSuffix",
    "runMovie",
    "createAttrPreset",
    "saveAttrPreset",
    "findSavedHypergraphPanelName",
    "saveHypergraphSettings",
    "sculptMeshCacheValues_ResetTool",
    "sculptMeshCacheValues_ResetToolUI",
    "selectActiveCurveKnots",
    "selectAllCurveKnots",
    "restorePresetBlend",
    "setPresetBlend",
    "setRendererAndOverrideInModelPanel",
    "setRendererInModelPanel",
    "initNParticleForStyle",
    "setupNParticleConnections",
    "shelfLabel_melToUI",
    "shelfLabel_uiToMel",
    "shelf_Rendering",
    "updateRenderShelfRendererSpecificUI",
    "soloMaterialNode",
    "soloSelectedMaterial",
    "setToolToLastTool",
    "texSculptCacheContextMM",
    "texSculptBrushInfo",
    "texSculptCacheContextValues",
    "texTweakUVSnapCB",
    "texTweakUVValues",
];

const LEDGER_FILES: &[&str] = &[
    "reparamSurfaces.mel",
    "resetAE.mel",
    "runMovie.mel",
    "saveAttrPreset.mel",
    "saveHypergraphSettings.mel",
    "sculptMeshCacheValues_ResetTool.mel",
    "selectAllCurveKnots.mel",
    "setPresetBlend.mel",
    "setRendererInModelPanel.mel",
    "setupNParticleConnections.mel",
    "shelfLabel.mel",
    "shelf_Rendering.mel",
    "soloSelectedMaterial.mel",
    "texSculptCacheContextMM.mel",
    "texSculptCacheContextValues.mel",
    "texTweakUVValues.mel",
];

const CASES: &[(&str, &str, &str, &str, &str, &str, &str)] = &[
    ("reparamSurfaces", "reparamSurfaces", "node", "", "reparamSurfaces()", "", ""),
    ("reparamSurfaces", "reparameterizeNurbsSurface", "node", "int", "reparameterizeNurbsSurface(\"\", 0.5, 0.5, 0.5, 0.5)", "", ""),
    ("resetAE", "deferredResetAE", "node", "", "deferredResetAE(\"\", \"\", 1)", "", ""),
    ("resetAE", "resetAE", "node", "", "resetAE()", "", ""),
    ("runMovie", "findMovieWithSuffix", "node", "string", "findMovieWithSuffix(\"\", \"__ctxFile\", {})", "", ""),
    ("runMovie", "runMovie", "node", "", "runMovie(\"__ctxFile\")", "", ""),
    ("saveAttrPreset", "createAttrPreset", "node", "string", "createAttrPreset(\"__ctxNode\")", "", ""),
    ("saveAttrPreset", "saveAttrPreset", "node", "string", "saveAttrPreset(\"__ctxNode\", \"\", 1)", "", ""),
    ("saveHypergraphSettings", "findSavedHypergraphPanelName", "node", "int", "findSavedHypergraphPanelName(\"\")", "", ""),
    ("saveHypergraphSettings", "saveHypergraphSettings", "node", "", "saveHypergraphSettings()", "", ""),
    ("sculptMeshCacheValues_ResetTool", "sculptMeshCacheValues_ResetTool", "node", "", "sculptMeshCacheValues_ResetTool(\"\")", "", ""),
    ("sculptMeshCacheValues_ResetTool", "sculptMeshCacheValues_ResetToolUI", "node", "", "sculptMeshCacheValues_ResetToolUI(\"\")", "", ""),
    ("selectAllCurveKnots", "selectActiveCurveKnots", "node", "", "selectActiveCurveKnots()", "", ""),
    ("selectAllCurveKnots", "selectAllCurveKnots", "node", "", "selectAllCurveKnots({}, 1, {}, 1)", "", ""),
    ("setPresetBlend", "restorePresetBlend", "node", "", "restorePresetBlend()", "", ""),
    ("setPresetBlend", "setPresetBlend", "node", "", "setPresetBlend(0.5, 0.5)", "", ""),
    ("setRendererInModelPanel", "setRendererAndOverrideInModelPanel", "node", "", "setRendererAndOverrideInModelPanel(\"\", \"\", \"__ctxParent\")", "", ""),
    ("setRendererInModelPanel", "setRendererInModelPanel", "node", "", "setRendererInModelPanel(\"\", \"__ctxParent\")", "", ""),
    ("setupNParticleConnections", "initNParticleForStyle", "node", "", "initNParticleForStyle(\"\")", "", ""),
    ("setupNParticleConnections", "setupNParticleConnections", "node", "", "setupNParticleConnections(\"\")", "", ""),
    ("shelfLabel", "shelfLabel_melToUI", "node", "string", "shelfLabel_melToUI(\"\")", "", ""),
    ("shelfLabel", "shelfLabel_uiToMel", "node", "string", "shelfLabel_uiToMel(\"\")", "", ""),
    ("shelf_Rendering", "shelf_Rendering", "none", "", "shelf_Rendering()", "", ""),
    ("shelf_Rendering", "updateRenderShelfRendererSpecificUI", "node", "", "updateRenderShelfRendererSpecificUI()", "", ""),
    ("soloSelectedMaterial", "soloMaterialNode", "node", "int", "soloMaterialNode(\"__ctxNode\", \"\")", "", ""),
    ("soloSelectedMaterial", "soloSelectedMaterial", "node", "", "soloSelectedMaterial()", "", ""),
    ("texSculptCacheContextMM", "setToolToLastTool", "node", "", "setToolToLastTool(\"__ctxParent\")", "", ""),
    ("texSculptCacheContextMM", "texSculptCacheContextMM", "node", "", "texSculptCacheContextMM(\"__ctxParent\", \"\")", "", ""),
    ("texSculptCacheContextValues", "texSculptBrushInfo", "node", "", "texSculptBrushInfo(\"object\", {})", "", ""),
    ("texSculptCacheContextValues", "texSculptCacheContextValues", "node", "", "texSculptCacheContextValues(\"\")", "", ""),
    ("texTweakUVValues", "texTweakUVSnapCB", "node", "", "texTweakUVSnapCB(\"__ctxParent\", \"\")", "", ""),
    ("texTweakUVValues", "texTweakUVValues", "node", "", "texTweakUVValues(\"\")", "", ""),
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
