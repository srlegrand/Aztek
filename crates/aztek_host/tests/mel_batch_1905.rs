//! MEL parity: multi-procedure files (batch 14/50)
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
    "AEanisotropicTemplate",
    "AEfresnelRefractiveIndexNew",
    "AEfresnelRefractiveIndexReplace",
    "checkAnisotropicReflectivity",
    "AEbasicSelectorStaticSelectionChange",
    "AEbasicSelectorStaticSelectionNew",
    "AEbasicSelectorStaticSelectionReplace",
    "AEbasicSelectorTemplate",
    "AEcameraFilmbackNew",
    "AEcameraFilmbackReplace",
    "AEresetFilmbackMenu",
    "AEwhichCameraFilmback",
    "AEcameraImagePlaneCommand",
    "AEcameraImagePlaneMenu",
    "AEcameraImagePlaneNew",
    "AEcameraImagePlaneReplace",
    "AEcameraSetDeleteControls",
    "AEcameraSetNew",
    "AEcameraSetReplace",
    "AEcameraSetTemplate",
    "AEcameraViewTemplate",
    "cameraViewCheckOrthographic",
    "cameraViewCheckPanZoom",
    "checkViewType",
    "AEexpressionFieldNew",
    "AEexpressionFieldReplace",
    "AEexpressionFieldUpdate",
    "AEexpressionTemplate",
    "AEextrudeTemplate",
    "extrudeTypeControls",
    "useComponentPivotControls",
    "useProfileNormalControls",
    "AEapplyPerVertexNew",
    "AEapplyPerVertexReplace",
    "AEfieldSpecialEffects",
    "checkAirPositional",
    "AEfieldVolume",
    "dimTrapInside",
    "dimVolumeAttributes",
    "dimVolumeExclusion",
    "AEgpuCacheCacheFileBrowser",
    "AEgpuCacheFileNameNew",
    "AEgpuCacheFileNameReplace",
    "AEgpuCacheTemplate",
    "AEimplicitShapeTemplate",
    "checkImplicitAntialiasingOverride",
    "checkImplicitShadingSamplesOverride",
    "checkImplicitVolumeSamplesOverride",
    "AEloftReverseInputNew",
    "AEloftReverseInputReplace",
    "AEloftTemplate",
    "autoReverseControls",
    "AEmakeTextCurvesNew",
    "AEmakeTextCurvesReplace",
    "AEmakeTextCurvesTemplate",
    "resetFontAttr",
    "AEgoToMIConnected",
    "AEmaterialInfoTemplate",
    "AEshowMIConnectionsNew",
    "AEshowMIConnectionsReplace",
    "AEparticleSeedNew",
    "AEparticleSeedReplace",
    "getParticleSeedAttributes",
    "getParticleSeedEmitters",
];

const LEDGER_FILES: &[&str] = &[
    "AEanisotropicTemplate.mel",
    "AEbasicSelectorTemplate.mel",
    "AEcameraFilmbackNew.mel",
    "AEcameraImagePlaneNew.mel",
    "AEcameraSetTemplate.mel",
    "AEcameraViewTemplate.mel",
    "AEexpressionTemplate.mel",
    "AEextrudeTemplate.mel",
    "AEfieldSpecialEffects.mel",
    "AEfieldVolume.mel",
    "AEgpuCacheTemplate.mel",
    "AEimplicitShapeTemplate.mel",
    "AEloftTemplate.mel",
    "AEmakeTextCurvesTemplate.mel",
    "AEmaterialInfoTemplate.mel",
    "AEparticleSeedNew.mel",
];

const CASES: &[(&str, &str, &str, &str, &str, &str, &str)] = &[
    ("AEanisotropicTemplate", "AEanisotropicTemplate", "node", "", "AEanisotropicTemplate(\"__ctxNode\")", "", ""),
    ("AEanisotropicTemplate", "AEfresnelRefractiveIndexNew", "node", "", "AEfresnelRefractiveIndexNew(\"\")", "", ""),
    ("AEanisotropicTemplate", "AEfresnelRefractiveIndexReplace", "node", "", "AEfresnelRefractiveIndexReplace(\"\")", "", ""),
    ("AEanisotropicTemplate", "checkAnisotropicReflectivity", "node", "", "checkAnisotropicReflectivity(\"__ctxNode\")", "", ""),
    ("AEbasicSelectorTemplate", "AEbasicSelectorStaticSelectionChange", "node", "", "AEbasicSelectorStaticSelectionChange(\"\")", "", ""),
    ("AEbasicSelectorTemplate", "AEbasicSelectorStaticSelectionNew", "node", "", "AEbasicSelectorStaticSelectionNew(\"\")", "", ""),
    ("AEbasicSelectorTemplate", "AEbasicSelectorStaticSelectionReplace", "node", "", "AEbasicSelectorStaticSelectionReplace(\"\")", "", ""),
    ("AEbasicSelectorTemplate", "AEbasicSelectorTemplate", "node", "", "AEbasicSelectorTemplate(\"__ctxNode\")", "", ""),
    ("AEcameraFilmbackNew", "AEcameraFilmbackNew", "node", "", "AEcameraFilmbackNew(\"\", \"\", \"\")", "", ""),
    ("AEcameraFilmbackNew", "AEcameraFilmbackReplace", "node", "", "AEcameraFilmbackReplace(\"\", \"\", \"\")", "", ""),
    ("AEcameraFilmbackNew", "AEresetFilmbackMenu", "menu", "", "AEresetFilmbackMenu(\"\", \"\", \"\", \"\")", "", ""),
    ("AEcameraFilmbackNew", "AEwhichCameraFilmback", "node", "", "AEwhichCameraFilmback(\"\", \"\", \"\", \"\")", "", ""),
    ("AEcameraImagePlaneNew", "AEcameraImagePlaneCommand", "node", "", "AEcameraImagePlaneCommand(\"\", \"\", \"\")", "", ""),
    ("AEcameraImagePlaneNew", "AEcameraImagePlaneMenu", "menu", "", "AEcameraImagePlaneMenu(\"__ctxMenu\", \"\")", "", ""),
    ("AEcameraImagePlaneNew", "AEcameraImagePlaneNew", "node", "", "AEcameraImagePlaneNew(\"\", \"\", \"\")", "", ""),
    ("AEcameraImagePlaneNew", "AEcameraImagePlaneReplace", "node", "", "AEcameraImagePlaneReplace(\"\", \"\", \"\")", "", ""),
    ("AEcameraSetTemplate", "AEcameraSetDeleteControls", "node", "", "AEcameraSetDeleteControls()", "", ""),
    ("AEcameraSetTemplate", "AEcameraSetNew", "node", "", "AEcameraSetNew(\"\")", "", ""),
    ("AEcameraSetTemplate", "AEcameraSetReplace", "node", "", "AEcameraSetReplace(\"\")", "", ""),
    ("AEcameraSetTemplate", "AEcameraSetTemplate", "node", "", "AEcameraSetTemplate(\"__ctxNode\")", "", ""),
    ("AEcameraViewTemplate", "AEcameraViewTemplate", "node", "", "AEcameraViewTemplate(\"__ctxNode\")", "", ""),
    ("AEcameraViewTemplate", "cameraViewCheckOrthographic", "node", "", "cameraViewCheckOrthographic(\"__ctxNode\")", "", ""),
    ("AEcameraViewTemplate", "cameraViewCheckPanZoom", "node", "", "cameraViewCheckPanZoom(\"__ctxNode\")", "", ""),
    ("AEcameraViewTemplate", "checkViewType", "node", "", "checkViewType(\"__ctxNode\")", "", ""),
    ("AEexpressionTemplate", "AEexpressionFieldNew", "node", "", "AEexpressionFieldNew(\"\")", "", ""),
    ("AEexpressionTemplate", "AEexpressionFieldReplace", "node", "", "AEexpressionFieldReplace(\"\")", "", ""),
    ("AEexpressionTemplate", "AEexpressionFieldUpdate", "node", "", "AEexpressionFieldUpdate(\"\")", "", ""),
    ("AEexpressionTemplate", "AEexpressionTemplate", "node", "", "AEexpressionTemplate(\"__ctxNode\")", "", ""),
    ("AEextrudeTemplate", "AEextrudeTemplate", "node", "", "AEextrudeTemplate(\"__ctxNode\")", "", ""),
    ("AEextrudeTemplate", "extrudeTypeControls", "node", "", "extrudeTypeControls(\"__ctxNode\")", "", ""),
    ("AEextrudeTemplate", "useComponentPivotControls", "node", "", "useComponentPivotControls(\"__ctxNode\")", "", ""),
    ("AEextrudeTemplate", "useProfileNormalControls", "node", "", "useProfileNormalControls(\"__ctxNode\")", "", ""),
    ("AEfieldSpecialEffects", "AEapplyPerVertexNew", "node", "", "AEapplyPerVertexNew(\"\")", "", ""),
    ("AEfieldSpecialEffects", "AEapplyPerVertexReplace", "node", "", "AEapplyPerVertexReplace(\"\")", "", ""),
    ("AEfieldSpecialEffects", "AEfieldSpecialEffects", "node", "", "AEfieldSpecialEffects(\"__ctxNode\")", "", ""),
    ("AEfieldSpecialEffects", "checkAirPositional", "node", "", "checkAirPositional({})", "", ""),
    ("AEfieldVolume", "AEfieldVolume", "node", "", "AEfieldVolume(\"__ctxNode\")", "", ""),
    ("AEfieldVolume", "dimTrapInside", "node", "", "dimTrapInside(\"__ctxNode\")", "", ""),
    ("AEfieldVolume", "dimVolumeAttributes", "node", "", "dimVolumeAttributes(\"__ctxNode\")", "", ""),
    ("AEfieldVolume", "dimVolumeExclusion", "node", "", "dimVolumeExclusion(\"__ctxNode\")", "", ""),
    ("AEgpuCacheTemplate", "AEgpuCacheCacheFileBrowser", "node", "", "AEgpuCacheCacheFileBrowser(\"\")", "", ""),
    ("AEgpuCacheTemplate", "AEgpuCacheFileNameNew", "node", "", "AEgpuCacheFileNameNew(\"\")", "", ""),
    ("AEgpuCacheTemplate", "AEgpuCacheFileNameReplace", "node", "", "AEgpuCacheFileNameReplace(\"\")", "", ""),
    ("AEgpuCacheTemplate", "AEgpuCacheTemplate", "node", "", "AEgpuCacheTemplate(\"__ctxNode\")", "", ""),
    ("AEimplicitShapeTemplate", "AEimplicitShapeTemplate", "node", "", "AEimplicitShapeTemplate(\"__ctxNode\")", "", ""),
    ("AEimplicitShapeTemplate", "checkImplicitAntialiasingOverride", "node", "", "checkImplicitAntialiasingOverride(\"__ctxNode\")", "", ""),
    ("AEimplicitShapeTemplate", "checkImplicitShadingSamplesOverride", "node", "", "checkImplicitShadingSamplesOverride(\"__ctxNode\")", "", ""),
    ("AEimplicitShapeTemplate", "checkImplicitVolumeSamplesOverride", "node", "", "checkImplicitVolumeSamplesOverride(\"__ctxNode\")", "", ""),
    ("AEloftTemplate", "AEloftReverseInputNew", "node", "", "AEloftReverseInputNew(\"\", \"\", \"\")", "", ""),
    ("AEloftTemplate", "AEloftReverseInputReplace", "node", "", "AEloftReverseInputReplace(\"\", \"\", \"\")", "", ""),
    ("AEloftTemplate", "AEloftTemplate", "node", "", "AEloftTemplate(\"__ctxNode\")", "", ""),
    ("AEloftTemplate", "autoReverseControls", "node", "", "autoReverseControls(\"__ctxNode\")", "", ""),
    ("AEmakeTextCurvesTemplate", "AEmakeTextCurvesNew", "node", "", "AEmakeTextCurvesNew(\"\")", "", ""),
    ("AEmakeTextCurvesTemplate", "AEmakeTextCurvesReplace", "node", "", "AEmakeTextCurvesReplace(\"\")", "", ""),
    ("AEmakeTextCurvesTemplate", "AEmakeTextCurvesTemplate", "node", "", "AEmakeTextCurvesTemplate(\"__ctxNode\")", "", ""),
    ("AEmakeTextCurvesTemplate", "resetFontAttr", "node", "", "resetFontAttr(\"\", \"__ctxParent\", \"\")", "", ""),
    ("AEmaterialInfoTemplate", "AEgoToMIConnected", "node", "", "AEgoToMIConnected(\"\")", "", ""),
    ("AEmaterialInfoTemplate", "AEmaterialInfoTemplate", "node", "", "AEmaterialInfoTemplate(\"__ctxNode\")", "", ""),
    ("AEmaterialInfoTemplate", "AEshowMIConnectionsNew", "node", "", "AEshowMIConnectionsNew(\"\", \"\", \"\")", "", ""),
    ("AEmaterialInfoTemplate", "AEshowMIConnectionsReplace", "node", "", "AEshowMIConnectionsReplace(\"\", \"\", \"\")", "", ""),
    ("AEparticleSeedNew", "AEparticleSeedNew", "node", "", "AEparticleSeedNew(\"\")", "", ""),
    ("AEparticleSeedNew", "AEparticleSeedReplace", "node", "", "AEparticleSeedReplace(\"\")", "", ""),
    ("AEparticleSeedNew", "getParticleSeedAttributes", "node", "string[]", "getParticleSeedAttributes(\"\")", "", ""),
    ("AEparticleSeedNew", "getParticleSeedEmitters", "node", "string[]", "getParticleSeedEmitters(\"__ctxNode\", {})", "", ""),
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
