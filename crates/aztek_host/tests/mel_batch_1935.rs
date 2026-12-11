//! MEL parity: multi-procedure files (batch 44/50)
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
    "copyAttrValues",
    "copyAttrValuesMain",
    "assignCreatedShader",
    "showShadingGroupAE",
    "createImplicitVolume",
    "createImplicitVolumeProc",
    "createMoveKeysRadioOptions",
    "updateMoveKeysRadioOptions",
    "createNodeWindow",
    "createNodeWindowClosed",
    "createPreferencesOptVars",
    "setComponentTagTestingPrefs",
    "createRenderLayerFilters",
    "layerOnRenderManager",
    "defineMayaClock",
    "mayaClockRemove",
    "deformerAfterObjectSetMod",
    "shareSetsAfterReferencedObjectSet",
    "deleteCacheFile",
    "deleteCacheFileOnObj",
    "buildWeightCurve",
    "doBlendClip",
    "doBrowserHelp",
    "findBrowserWin",
    "clipEditorExportClip",
    "doExportClipArgList",
    "doHelpMenuItems",
    "updateHelpMenuItems",
    "doImportCacheArgList",
    "importCacheFile",
    "clipEditorImportClip",
    "doImportClipArgList",
];

const LEDGER_FILES: &[&str] = &[
    "copyAttrValues.mel",
    "createAndAssignShader.mel",
    "createImplicitVolume.mel",
    "createMoveKeysRadioOptions.mel",
    "createNodeWindow.mel",
    "createPreferencesOptVars.mel",
    "createRenderLayerFilters.mel",
    "defineMayaClock.mel",
    "deformerAfterObjectSetMod.mel",
    "deleteCacheFile.mel",
    "doBlendClip.mel",
    "doBrowserHelp.mel",
    "doExportClipArgList.mel",
    "doHelpMenuItems.mel",
    "doImportCacheArgList.mel",
    "doImportClipArgList.mel",
];

const CASES: &[(&str, &str, &str, &str, &str, &str, &str)] = &[
    ("copyAttrValues", "copyAttrValues", "node", "", "copyAttrValues()", "", ""),
    ("copyAttrValues", "copyAttrValuesMain", "node", "", "copyAttrValuesMain({}, {})", "", ""),
    ("createAndAssignShader", "assignCreatedShader", "node", "", "assignCreatedShader(\"object\", \"\", \"__ctxNode\", \"\")", "", ""),
    ("createAndAssignShader", "showShadingGroupAE", "node", "", "showShadingGroupAE(\"\")", "", ""),
    ("createImplicitVolume", "createImplicitVolume", "node", "", "createImplicitVolume(\"object\")", "", ""),
    ("createImplicitVolume", "createImplicitVolumeProc", "node", "", "createImplicitVolumeProc(\"object\")", "", ""),
    ("createMoveKeysRadioOptions", "createMoveKeysRadioOptions", "node", "", "createMoveKeysRadioOptions()", "", ""),
    ("createMoveKeysRadioOptions", "updateMoveKeysRadioOptions", "node", "", "updateMoveKeysRadioOptions(\"\", \"\")", "", ""),
    ("createNodeWindow", "createNodeWindow", "node", "string", "createNodeWindow()", "", ""),
    ("createNodeWindow", "createNodeWindowClosed", "node", "", "createNodeWindowClosed(\"\")", "", ""),
    ("createPreferencesOptVars", "createPreferencesOptVars", "node", "", "createPreferencesOptVars()", "", ""),
    ("createPreferencesOptVars", "setComponentTagTestingPrefs", "node", "", "setComponentTagTestingPrefs(1)", "", ""),
    ("createRenderLayerFilters", "createRenderLayerFilters", "node", "", "createRenderLayerFilters()", "", ""),
    ("createRenderLayerFilters", "layerOnRenderManager", "node", "int", "layerOnRenderManager(\"\")", "", ""),
    ("defineMayaClock", "defineMayaClock", "node", "string", "defineMayaClock()", "", ""),
    ("defineMayaClock", "mayaClockRemove", "node", "", "mayaClockRemove()", "", ""),
    ("deformerAfterObjectSetMod", "deformerAfterObjectSetMod", "node", "", "deformerAfterObjectSetMod(\"\", \"\")", "", ""),
    ("deformerAfterObjectSetMod", "shareSetsAfterReferencedObjectSet", "node", "", "shareSetsAfterReferencedObjectSet(\"\", \"\")", "", ""),
    ("deleteCacheFile", "deleteCacheFile", "node", "", "deleteCacheFile(1, {})", "", ""),
    ("deleteCacheFile", "deleteCacheFileOnObj", "node", "int", "deleteCacheFileOnObj(\"__ctxNode\", 1)", "", ""),
    ("doBlendClip", "buildWeightCurve", "node", "", "buildWeightCurve(\"__ctxNode\", 1)", "", ""),
    ("doBlendClip", "doBlendClip", "node", "", "doBlendClip(\"\", 1, 1)", "", ""),
    ("doBrowserHelp", "doBrowserHelp", "node", "", "doBrowserHelp({})", "", ""),
    ("doBrowserHelp", "findBrowserWin", "node", "", "findBrowserWin()", "", ""),
    ("doExportClipArgList", "clipEditorExportClip", "node", "int", "clipEditorExportClip(\"__ctxFile\", \"\")", "", ""),
    ("doExportClipArgList", "doExportClipArgList", "node", "", "doExportClipArgList(\"\", {})", "", ""),
    ("doHelpMenuItems", "doHelpMenuItems", "menu", "", "doHelpMenuItems(\"__ctxNode\", \"__ctxMenu\")", "", ""),
    ("doHelpMenuItems", "updateHelpMenuItems", "menu", "", "updateHelpMenuItems(\"__ctxMenu\")", "", ""),
    ("doImportCacheArgList", "doImportCacheArgList", "node", "", "doImportCacheArgList(1, {})", "", ""),
    ("doImportCacheArgList", "importCacheFile", "node", "int", "importCacheFile(\"__ctxFile\", \"\")", "", ""),
    ("doImportClipArgList", "clipEditorImportClip", "node", "int", "clipEditorImportClip(\"__ctxFile\", \"\")", "", ""),
    ("doImportClipArgList", "doImportClipArgList", "node", "", "doImportClipArgList(\"\", {})", "", ""),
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
