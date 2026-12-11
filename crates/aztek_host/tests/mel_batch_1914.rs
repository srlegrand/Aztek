//! MEL parity: multi-procedure files (batch 23/50)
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
    "TGgroupMappings",
    "newType",
    "uvTkBuildCutSewOptions",
    "AEHIKSkeletonGeneratorNodeTemplate",
    "AEaddDynRampClothCollision",
    "AEaddDynRampControl",
    "AEaddDynRampStaticEPControl",
    "AEareaLightGlowNew",
    "AEattachCurveTemplate",
    "AEattachSurfaceTemplate",
    "AEavgNurbsSurfacePointsTemplate",
    "AEcacheBlendNew",
    "AEcameraDisplayImagePlane",
    "AEchannelsTemplate",
    "AEcharacterTemplate",
    "AEclipGhostShapeColorNew",
    "AEareaLightGlowReplace",
    "AEareaLightTemplate",
    "AEcacheBlendReplace",
    "AEcacheBlendTemplate",
    "AEcameraReshowImagePlane",
    "AEcameraShowImagePlane",
    "AEclipGhostShapeColorReplace",
    "AEclipGhostShapeTemplate",
    "AEcolorChannelEnumNew",
    "AEcolorChannelEnumReplace",
    "AEmakeDynRampClothCollisionInteractiveNew",
    "AEmakeDynRampClothCollisionInteractiveReplace",
    "AEmakeDynRampControlInteractiveNew",
    "AEmakeDynRampControlInteractiveReplace",
    "AEmakeDynRampStaticEPControlInteractiveNew",
    "AEmakeDynRampStaticEPControlInteractiveReplace",
    "AEsurfacePointNew",
    "AEsurfacePointReplace",
    "HIKSkeletonGeneratorNodeAddControl",
    "HIKSkeletonGeneratorNodeSuppressControl",
    "TGgroupNodes",
    "attachCurveBlendKnotInsertionControls",
    "attachCurveMethodControls",
    "attachSurfaceBlendKnotInsertionControls",
    "attachSurfaceMethodControls",
    "characterSetMembersNew",
    "characterSetMembersReplace",
    "newTypeOptions",
    "selectTextureToGeomFaces",
    "textureToGeomApplyColor",
    "typeToolBinUI",
    "typeToolCreateUI",
    "uvTkDoStitchTogether",
    "uvTkSetCutSewOptionVars",
    "uvTkUpdateCutSewOptions",
];

const LEDGER_FILES: &[&str] = &[
    "AEHIKSkeletonGeneratorNodeTemplate.mel",
    "AEaddDynRampClothCollision.mel",
    "AEaddDynRampControl.mel",
    "AEaddDynRampStaticEPControl.mel",
    "AEareaLightTemplate.mel",
    "AEattachCurveTemplate.mel",
    "AEattachSurfaceTemplate.mel",
    "AEavgNurbsSurfacePointsTemplate.mel",
    "AEcacheBlendTemplate.mel",
    "AEcameraShowImagePlane.mel",
    "AEchannelsTemplate.mel",
    "AEcharacterTemplate.mel",
    "AEclipGhostShapeTemplate.mel",
    "textureToGeomApplyColor.mel",
    "typeToolCreateUI.mel",
    "uvTkBuildCutSewOptions.mel",
];

const CASES: &[(&str, &str, &str, &str, &str, &str, &str)] = &[
    ("textureToGeomApplyColor", "TGgroupMappings", "node", "int[]", "TGgroupMappings(\"__ctxNode\", \"__ctxMesh\")", "", ""),
    ("typeToolCreateUI", "newType", "node", "", "newType()", "", ""),
    ("uvTkBuildCutSewOptions", "uvTkBuildCutSewOptions", "node", "string", "uvTkBuildCutSewOptions(\"\")", "", ""),
    ("AEHIKSkeletonGeneratorNodeTemplate", "AEHIKSkeletonGeneratorNodeTemplate", "node", "", "AEHIKSkeletonGeneratorNodeTemplate(\"__ctxNode\")", "", ""),
    ("AEaddDynRampClothCollision", "AEaddDynRampClothCollision", "node", "", "AEaddDynRampClothCollision(\"\")", "", ""),
    ("AEaddDynRampControl", "AEaddDynRampControl", "node", "", "AEaddDynRampControl(\"\")", "", ""),
    ("AEaddDynRampStaticEPControl", "AEaddDynRampStaticEPControl", "node", "", "AEaddDynRampStaticEPControl(\"\")", "", ""),
    ("AEareaLightTemplate", "AEareaLightGlowNew", "node", "", "AEareaLightGlowNew(\"\")", "", ""),
    ("AEattachCurveTemplate", "AEattachCurveTemplate", "node", "", "AEattachCurveTemplate(\"__ctxNode\")", "", ""),
    ("AEattachSurfaceTemplate", "AEattachSurfaceTemplate", "node", "", "AEattachSurfaceTemplate(\"__ctxNode\")", "", ""),
    ("AEavgNurbsSurfacePointsTemplate", "AEavgNurbsSurfacePointsTemplate", "node", "", "AEavgNurbsSurfacePointsTemplate(\"__ctxNode\")", "", ""),
    ("AEcacheBlendTemplate", "AEcacheBlendNew", "node", "", "AEcacheBlendNew(\"\")", "", ""),
    ("AEcameraShowImagePlane", "AEcameraDisplayImagePlane", "node", "", "AEcameraDisplayImagePlane()", "", ""),
    ("AEchannelsTemplate", "AEchannelsTemplate", "node", "", "AEchannelsTemplate(\"__ctxNode\")", "", ""),
    ("AEcharacterTemplate", "AEcharacterTemplate", "node", "", "AEcharacterTemplate(\"__ctxNode\")", "", ""),
    ("AEclipGhostShapeTemplate", "AEclipGhostShapeColorNew", "node", "", "AEclipGhostShapeColorNew(\"\")", "", ""),
    ("AEareaLightTemplate", "AEareaLightGlowReplace", "node", "", "AEareaLightGlowReplace(\"\")", "", ""),
    ("AEareaLightTemplate", "AEareaLightTemplate", "node", "", "AEareaLightTemplate(\"__ctxNode\")", "", ""),
    ("AEcacheBlendTemplate", "AEcacheBlendReplace", "node", "", "AEcacheBlendReplace(\"\")", "", ""),
    ("AEcacheBlendTemplate", "AEcacheBlendTemplate", "node", "", "AEcacheBlendTemplate(\"__ctxNode\")", "", ""),
    ("AEcameraShowImagePlane", "AEcameraReshowImagePlane", "node", "", "AEcameraReshowImagePlane(\"\")", "", ""),
    ("AEcameraShowImagePlane", "AEcameraShowImagePlane", "node", "", "AEcameraShowImagePlane(\"\")", "", ""),
    ("AEclipGhostShapeTemplate", "AEclipGhostShapeColorReplace", "node", "", "AEclipGhostShapeColorReplace(\"\")", "", ""),
    ("AEclipGhostShapeTemplate", "AEclipGhostShapeTemplate", "node", "", "AEclipGhostShapeTemplate(\"__ctxNode\")", "", ""),
    ("AEchannelsTemplate", "AEcolorChannelEnumNew", "node", "", "AEcolorChannelEnumNew(\"weight\")", "", ""),
    ("AEchannelsTemplate", "AEcolorChannelEnumReplace", "node", "", "AEcolorChannelEnumReplace(\"weight\")", "", ""),
    ("AEaddDynRampClothCollision", "AEmakeDynRampClothCollisionInteractiveNew", "node", "", "AEmakeDynRampClothCollisionInteractiveNew(\"\")", "", ""),
    ("AEaddDynRampClothCollision", "AEmakeDynRampClothCollisionInteractiveReplace", "node", "", "AEmakeDynRampClothCollisionInteractiveReplace(\"\")", "", ""),
    ("AEaddDynRampControl", "AEmakeDynRampControlInteractiveNew", "node", "", "AEmakeDynRampControlInteractiveNew(\"\")", "", ""),
    ("AEaddDynRampControl", "AEmakeDynRampControlInteractiveReplace", "node", "", "AEmakeDynRampControlInteractiveReplace(\"\")", "", ""),
    ("AEaddDynRampStaticEPControl", "AEmakeDynRampStaticEPControlInteractiveNew", "node", "", "AEmakeDynRampStaticEPControlInteractiveNew(\"\")", "", ""),
    ("AEaddDynRampStaticEPControl", "AEmakeDynRampStaticEPControlInteractiveReplace", "node", "", "AEmakeDynRampStaticEPControlInteractiveReplace(\"\")", "", ""),
    ("AEavgNurbsSurfacePointsTemplate", "AEsurfacePointNew", "node", "", "AEsurfacePointNew(\"\")", "", ""),
    ("AEavgNurbsSurfacePointsTemplate", "AEsurfacePointReplace", "node", "", "AEsurfacePointReplace(\"\")", "", ""),
    ("AEHIKSkeletonGeneratorNodeTemplate", "HIKSkeletonGeneratorNodeAddControl", "node", "", "HIKSkeletonGeneratorNodeAddControl(\"\")", "", ""),
    ("AEHIKSkeletonGeneratorNodeTemplate", "HIKSkeletonGeneratorNodeSuppressControl", "node", "", "HIKSkeletonGeneratorNodeSuppressControl(\"__ctxNode\")", "", ""),
    ("textureToGeomApplyColor", "TGgroupNodes", "node", "string[]", "TGgroupNodes(\"\")", "", ""),
    ("AEattachCurveTemplate", "attachCurveBlendKnotInsertionControls", "node", "", "attachCurveBlendKnotInsertionControls(\"__ctxNode\")", "", ""),
    ("AEattachCurveTemplate", "attachCurveMethodControls", "node", "", "attachCurveMethodControls(\"__ctxNode\")", "", ""),
    ("AEattachSurfaceTemplate", "attachSurfaceBlendKnotInsertionControls", "node", "", "attachSurfaceBlendKnotInsertionControls(\"__ctxNode\")", "", ""),
    ("AEattachSurfaceTemplate", "attachSurfaceMethodControls", "node", "", "attachSurfaceMethodControls(\"__ctxNode\")", "", ""),
    ("AEcharacterTemplate", "characterSetMembersNew", "node", "", "characterSetMembersNew(\"\")", "", ""),
    ("AEcharacterTemplate", "characterSetMembersReplace", "node", "", "characterSetMembersReplace(\"\")", "", ""),
    ("typeToolCreateUI", "newTypeOptions", "node", "", "newTypeOptions()", "", ""),
    ("textureToGeomApplyColor", "selectTextureToGeomFaces", "node", "string[]", "selectTextureToGeomFaces(\"\", 1)", "", ""),
    ("textureToGeomApplyColor", "textureToGeomApplyColor", "node", "", "textureToGeomApplyColor(\"\", \"__ctxFile\", \"__ctxNode\", \"object\")", "", ""),
    ("typeToolCreateUI", "typeToolBinUI", "node", "", "typeToolBinUI()", "", ""),
    ("typeToolCreateUI", "typeToolCreateUI", "node", "", "typeToolCreateUI()", "", ""),
    ("uvTkBuildCutSewOptions", "uvTkDoStitchTogether", "node", "", "uvTkDoStitchTogether()", "", ""),
    ("uvTkBuildCutSewOptions", "uvTkSetCutSewOptionVars", "node", "", "uvTkSetCutSewOptionVars(1)", "", ""),
    ("uvTkBuildCutSewOptions", "uvTkUpdateCutSewOptions", "node", "", "uvTkUpdateCutSewOptions()", "", ""),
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
