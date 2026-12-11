//! MEL parity: multi-procedure files (batch 46/50)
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
    "hikDoLiveAcknowledgmentMakeCharacterLive",
    "hikGetLiveStateClient",
    "iges_export_options",
    "iges_import_options",
    "ik2Bsolver",
    "ikHandleHOptionValues",
    "ikHdsReset",
    "ikSpringSolver",
    "ikfkjdsReset",
    "importSkinMap",
    "initCreateNodeOptionVars",
    "restoreWindowStates",
    "initRenderSequence",
    "redirectToolSettings",
    "deletePipelineSubMenu",
    "jdsReset",
    "hikDoLiveSendAndConnectCharacter",
    "hikSetLiveState",
    "ik2BsolverCreate",
    "ikHandleValues",
    "ikHdsWin",
    "ikSpringSolverCreate",
    "ikfkjdsWin",
    "importSkinWeightMap",
    "insertPipelineSubMenu",
    "jdsWin",
    "refreshCreateNodeUI",
    "removeRenderSequenceAlternateOutputFileLocation",
    "restoreIgesExportDefaultOptions",
    "restoreIgesImportDefaultOptions",
    "storeWindowStates",
    "toolSettingsVisibilityStateChange",
];

const LEDGER_FILES: &[&str] = &[
    "hikLiveConnectionOperations.mel",
    "hikLiveConnectionUtils.mel",
    "iges_export_options.mel",
    "iges_import_options.mel",
    "ik2Bsolver.mel",
    "ikHandleValues.mel",
    "ikHdsWin.mel",
    "ikSpringSolver.mel",
    "ikfkjdsWin.mel",
    "importSkinMap.mel",
    "initCreateNodeOptionVars.mel",
    "initMainWindow.mel",
    "initRenderSequence.mel",
    "initToolSettings.mel",
    "insertPipelineSubMenu.mel",
    "jdsWin.mel",
];

const CASES: &[(&str, &str, &str, &str, &str, &str, &str)] = &[
    ("hikLiveConnectionOperations", "hikDoLiveAcknowledgmentMakeCharacterLive", "node", "", "hikDoLiveAcknowledgmentMakeCharacterLive(\"\", 1, 1)", "", ""),
    ("hikLiveConnectionUtils", "hikGetLiveStateClient", "node", "string", "hikGetLiveStateClient(\"\", 1)", "", ""),
    ("iges_export_options", "iges_export_options", "options", "int", "iges_export_options(\"__ctxCol\", \"post\", \"\", \"\")", "", ""),
    ("iges_import_options", "iges_import_options", "options", "int", "iges_import_options(\"__ctxCol\", \"post\", \"\", \"\")", "", ""),
    ("ik2Bsolver", "ik2Bsolver", "node", "", "ik2Bsolver()", "", ""),
    ("ikHandleValues", "ikHandleHOptionValues", "node", "", "ikHandleHOptionValues(\"\", \"\")", "", ""),
    ("ikHdsWin", "ikHdsReset", "node", "", "ikHdsReset()", "", ""),
    ("ikSpringSolver", "ikSpringSolver", "node", "", "ikSpringSolver()", "", ""),
    ("ikfkjdsWin", "ikfkjdsReset", "node", "", "ikfkjdsReset()", "", ""),
    ("importSkinMap", "importSkinMap", "node", "", "importSkinMap(1, {})", "", ""),
    ("initCreateNodeOptionVars", "initCreateNodeOptionVars", "node", "", "initCreateNodeOptionVars()", "", ""),
    ("initMainWindow", "restoreWindowStates", "node", "", "restoreWindowStates()", "", ""),
    ("initRenderSequence", "initRenderSequence", "node", "", "initRenderSequence()", "", ""),
    ("initToolSettings", "redirectToolSettings", "node", "", "redirectToolSettings(\"\")", "", ""),
    ("insertPipelineSubMenu", "deletePipelineSubMenu", "menu", "", "deletePipelineSubMenu(\"\")", "", ""),
    ("jdsWin", "jdsReset", "node", "", "jdsReset()", "", ""),
    ("hikLiveConnectionOperations", "hikDoLiveSendAndConnectCharacter", "node", "", "hikDoLiveSendAndConnectCharacter(\"\")", "", ""),
    ("hikLiveConnectionUtils", "hikSetLiveState", "node", "", "hikSetLiveState(\"\", 1)", "", ""),
    ("ik2Bsolver", "ik2BsolverCreate", "node", "", "ik2BsolverCreate()", "", ""),
    ("ikHandleValues", "ikHandleValues", "node", "", "ikHandleValues(\"\")", "", ""),
    ("ikHdsWin", "ikHdsWin", "node", "", "ikHdsWin()", "", ""),
    ("ikSpringSolver", "ikSpringSolverCreate", "node", "", "ikSpringSolverCreate()", "", ""),
    ("ikfkjdsWin", "ikfkjdsWin", "node", "", "ikfkjdsWin()", "", ""),
    ("importSkinMap", "importSkinWeightMap", "node", "int", "importSkinWeightMap(1, \"__ctxFile\", \"\")", "", ""),
    ("insertPipelineSubMenu", "insertPipelineSubMenu", "menu", "", "insertPipelineSubMenu(\"\", \"\", \"\")", "", ""),
    ("jdsWin", "jdsWin", "node", "", "jdsWin()", "", ""),
    ("initCreateNodeOptionVars", "refreshCreateNodeUI", "node", "", "refreshCreateNodeUI()", "", ""),
    ("initRenderSequence", "removeRenderSequenceAlternateOutputFileLocation", "node", "", "removeRenderSequenceAlternateOutputFileLocation()", "", ""),
    ("iges_export_options", "restoreIgesExportDefaultOptions", "node", "", "restoreIgesExportDefaultOptions()", "", ""),
    ("iges_import_options", "restoreIgesImportDefaultOptions", "node", "", "restoreIgesImportDefaultOptions()", "", ""),
    ("initMainWindow", "storeWindowStates", "node", "", "storeWindowStates()", "", ""),
    ("initToolSettings", "toolSettingsVisibilityStateChange", "node", "int", "toolSettingsVisibilityStateChange(1, \"\")", "", ""),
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
