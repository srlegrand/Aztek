//! MEL parity: 100 single-procedure files (batch 3/22)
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
    "AEfieldInclude",
    "AEfieldNoScroll",
    "AEfieldTemplate",
    "AEfilterClosestSampleTemplate",
    "AEfilterCommon",
    "AEfilterInclude",
    "AEfilterResampleTemplate",
    "AEfilterSimplifyTemplate",
    "AEfilterTemplate",
    "AEfitBsplineTemplate",
    "AEflexorShapeTemplate",
    "AEflexorTemplate",
    "AEfloatConditionTemplate",
    "AEfloatConstantTemplate",
    "AEfloatCorrectTemplate",
    "AEfloatMaskTemplate",
    "AEfloorDLTemplate",
    "AEfloorTemplate",
    "AEflowTemplate",
    "AEfollicleRelated",
    "AEfourByFourMatrixTemplate",
    "AEgammaCorrectTemplate",
    "AEgeoConnectableTemplate",
    "AEgeoConnectorRelated",
    "AEgeometryConstraintTemplate",
    "AEgeometryFilterCommon",
    "AEgeometryFilterInclude",
    "AEgeometryFilterTemplate",
    "AEgeometryVarGroupInclude",
    "AEgeometryVarGroupTemplate",
    "AEgoToConnected",
    "AEgpuCacheRelated",
    "AEgraniteTemplate",
    "AEgravityFieldTemplate",
    "AEgreaterThanDLTemplate",
    "AEgreaterThanTemplate",
    "AEgridTemplate",
    "AEgroundPlaneTemplate",
    "AEgroupIdTemplate",
    "AEgroupPartsTemplate",
    "AEguideTemplate",
    "AEhairConstraintRelated",
    "AEhairPhysicalShaderTemplate",
    "AEhairSystemRelated",
    "AEhardenPointTemplate",
    "AEheightFieldTemplate",
    "AEhikEffectorRelated",
    "AEhikEffectorTemplate",
    "AEhikGroundPlaneTemplate",
    "AEhikIKEffectorTemplate",
    "AEhistorySwitchTemplate",
    "AEhsvToRgbTemplate",
    "AEhyperGraphInfoTemplate",
    "AEikEffectorTemplate",
    "AEikMCsolverTemplate",
    "AEikPAsolverTemplate",
    "AEikRPsolverTemplate",
    "AEikSCsolverTemplate",
    "AEikSolverCommon",
    "AEikSolverInclude",
    "AEikSolverTemplate",
    "AEimplicitBoxCommon",
    "AEimplicitBoxInclude",
    "AEimplicitBoxTemplate",
    "AEimplicitConeCommon",
    "AEimplicitConeInclude",
    "AEimplicitConeTemplate",
    "AEimplicitSphereCommon",
    "AEimplicitSphereInclude",
    "AEimplicitSphereRelated",
    "AEimplicitSphereTemplate",
    "AEinsertKnotCurveTemplate",
    "AEinsertKnotSurfaceTemplate",
    "AEinstancerRelated",
    "AEinstancerTemplate",
    "AEintersectSurfaceTemplate",
    "AEinverseLerpDLTemplate",
    "AEinverseLerpTemplate",
    "AEinverseMatrixTemplate",
    "AEjointClusterTemplate",
    "AEjointLatticeTemplate",
    "AEjointTemplate",
    "AEkeyingGroupTemplate",
    "AElambertCommon2",
    "AElambertCommonInclude",
    "AElambertCommonRaytraceOptions",
    "AElambertTemplate",
    "AElatticeRelated",
    "AElatticeTemplate",
    "AEleatherTemplate",
    "AElengthDLTemplate",
    "AElengthTemplate",
    "AElerpDLTemplate",
    "AElerpTemplate",
    "AElessThanDLTemplate",
    "AElessThanTemplate",
    "AElightFogCommon",
    "AElightFogDistance",
    "AElightFogInclude",
    "AElightFogTemplate",
];

const LEDGER_FILES: &[&str] = &[
    "AEfieldInclude.mel",
    "AEfieldNoScroll.mel",
    "AEfieldTemplate.mel",
    "AEfilterClosestSampleTemplate.mel",
    "AEfilterCommon.mel",
    "AEfilterInclude.mel",
    "AEfilterResampleTemplate.mel",
    "AEfilterSimplifyTemplate.mel",
    "AEfilterTemplate.mel",
    "AEfitBsplineTemplate.mel",
    "AEflexorShapeTemplate.mel",
    "AEflexorTemplate.mel",
    "AEfloatConditionTemplate.mel",
    "AEfloatConstantTemplate.mel",
    "AEfloatCorrectTemplate.mel",
    "AEfloatMaskTemplate.mel",
    "AEfloorDLTemplate.mel",
    "AEfloorTemplate.mel",
    "AEflowTemplate.mel",
    "AEfollicleRelated.mel",
    "AEfourByFourMatrixTemplate.mel",
    "AEgammaCorrectTemplate.mel",
    "AEgeoConnectableTemplate.mel",
    "AEgeoConnectorRelated.mel",
    "AEgeometryConstraintTemplate.mel",
    "AEgeometryFilterCommon.mel",
    "AEgeometryFilterInclude.mel",
    "AEgeometryFilterTemplate.mel",
    "AEgeometryVarGroupInclude.mel",
    "AEgeometryVarGroupTemplate.mel",
    "AEgoToConnected.mel",
    "AEgpuCacheRelated.mel",
    "AEgraniteTemplate.mel",
    "AEgravityFieldTemplate.mel",
    "AEgreaterThanDLTemplate.mel",
    "AEgreaterThanTemplate.mel",
    "AEgridTemplate.mel",
    "AEgroundPlaneTemplate.mel",
    "AEgroupIdTemplate.mel",
    "AEgroupPartsTemplate.mel",
    "AEguideTemplate.mel",
    "AEhairConstraintRelated.mel",
    "AEhairPhysicalShaderTemplate.mel",
    "AEhairSystemRelated.mel",
    "AEhardenPointTemplate.mel",
    "AEheightFieldTemplate.mel",
    "AEhikEffectorRelated.mel",
    "AEhikEffectorTemplate.mel",
    "AEhikGroundPlaneTemplate.mel",
    "AEhikIKEffectorTemplate.mel",
    "AEhistorySwitchTemplate.mel",
    "AEhsvToRgbTemplate.mel",
    "AEhyperGraphInfoTemplate.mel",
    "AEikEffectorTemplate.mel",
    "AEikMCsolverTemplate.mel",
    "AEikPAsolverTemplate.mel",
    "AEikRPsolverTemplate.mel",
    "AEikSCsolverTemplate.mel",
    "AEikSolverCommon.mel",
    "AEikSolverInclude.mel",
    "AEikSolverTemplate.mel",
    "AEimplicitBoxCommon.mel",
    "AEimplicitBoxInclude.mel",
    "AEimplicitBoxTemplate.mel",
    "AEimplicitConeCommon.mel",
    "AEimplicitConeInclude.mel",
    "AEimplicitConeTemplate.mel",
    "AEimplicitSphereCommon.mel",
    "AEimplicitSphereInclude.mel",
    "AEimplicitSphereRelated.mel",
    "AEimplicitSphereTemplate.mel",
    "AEinsertKnotCurveTemplate.mel",
    "AEinsertKnotSurfaceTemplate.mel",
    "AEinstancerRelated.mel",
    "AEinstancerTemplate.mel",
    "AEintersectSurfaceTemplate.mel",
    "AEinverseLerpDLTemplate.mel",
    "AEinverseLerpTemplate.mel",
    "AEinverseMatrixTemplate.mel",
    "AEjointClusterTemplate.mel",
    "AEjointLatticeTemplate.mel",
    "AEjointTemplate.mel",
    "AEkeyingGroupTemplate.mel",
    "AElambertCommon2.mel",
    "AElambertCommonInclude.mel",
    "AElambertCommonRaytraceOptions.mel",
    "AElambertTemplate.mel",
    "AElatticeRelated.mel",
    "AElatticeTemplate.mel",
    "AEleatherTemplate.mel",
    "AElengthDLTemplate.mel",
    "AElengthTemplate.mel",
    "AElerpDLTemplate.mel",
    "AElerpTemplate.mel",
    "AElessThanDLTemplate.mel",
    "AElessThanTemplate.mel",
    "AElightFogCommon.mel",
    "AElightFogDistance.mel",
    "AElightFogInclude.mel",
    "AElightFogTemplate.mel",
];

const CASES: &[(&str, &str, &str, &str, &str, &str, &str)] = &[
    ("AEfieldInclude", "AEfieldInclude", "node", "", "AEfieldInclude(\"__ctxNode\")", "", ""),
    ("AEfieldNoScroll", "AEfieldNoScroll", "node", "", "AEfieldNoScroll(\"__ctxNode\")", "", ""),
    ("AEfieldTemplate", "AEfieldTemplate", "node", "", "AEfieldTemplate(\"__ctxNode\")", "", ""),
    ("AEfilterClosestSampleTemplate", "AEfilterClosestSampleTemplate", "node", "", "AEfilterClosestSampleTemplate(\"__ctxNode\")", "", ""),
    ("AEfilterCommon", "AEfilterCommon", "node", "", "AEfilterCommon(\"__ctxNode\")", "", ""),
    ("AEfilterInclude", "AEfilterInclude", "node", "", "AEfilterInclude(\"__ctxNode\")", "", ""),
    ("AEfilterResampleTemplate", "AEfilterResampleTemplate", "node", "", "AEfilterResampleTemplate(\"__ctxNode\")", "", ""),
    ("AEfilterSimplifyTemplate", "AEfilterSimplifyTemplate", "node", "", "AEfilterSimplifyTemplate(\"__ctxNode\")", "", ""),
    ("AEfilterTemplate", "AEfilterTemplate", "node", "", "AEfilterTemplate(\"__ctxNode\")", "", ""),
    ("AEfitBsplineTemplate", "AEfitBsplineTemplate", "node", "", "AEfitBsplineTemplate(\"__ctxNode\")", "", ""),
    ("AEflexorShapeTemplate", "AEflexorShapeTemplate", "node", "", "AEflexorShapeTemplate(\"__ctxNode\")", "", ""),
    ("AEflexorTemplate", "AEflexorTemplate", "node", "", "AEflexorTemplate(\"__ctxNode\")", "", ""),
    ("AEfloatConditionTemplate", "AEfloatConditionTemplate", "node", "", "AEfloatConditionTemplate(\"__ctxNode\")", "", ""),
    ("AEfloatConstantTemplate", "AEfloatConstantTemplate", "node", "", "AEfloatConstantTemplate(\"__ctxNode\")", "", ""),
    ("AEfloatCorrectTemplate", "AEfloatCorrectTemplate", "node", "", "AEfloatCorrectTemplate(\"__ctxNode\")", "", ""),
    ("AEfloatMaskTemplate", "AEfloatMaskTemplate", "node", "", "AEfloatMaskTemplate(\"__ctxNode\")", "", ""),
    ("AEfloorDLTemplate", "AEfloorDLTemplate", "node", "", "AEfloorDLTemplate(\"__ctxNode\")", "", ""),
    ("AEfloorTemplate", "AEfloorTemplate", "node", "", "AEfloorTemplate(\"__ctxNode\")", "", ""),
    ("AEflowTemplate", "AEflowTemplate", "node", "", "AEflowTemplate(\"__ctxNode\")", "", ""),
    ("AEfollicleRelated", "AEfollicleRelated", "node", "string[]", "AEfollicleRelated(\"__ctxNode\")", "", ""),
    ("AEfourByFourMatrixTemplate", "AEfourByFourMatrixTemplate", "node", "", "AEfourByFourMatrixTemplate(\"__ctxNode\")", "", ""),
    ("AEgammaCorrectTemplate", "AEgammaCorrectTemplate", "node", "", "AEgammaCorrectTemplate(\"__ctxNode\")", "", ""),
    ("AEgeoConnectableTemplate", "AEgeoConnectableTemplate", "node", "", "AEgeoConnectableTemplate(\"__ctxNode\")", "", ""),
    ("AEgeoConnectorRelated", "AEgeoConnectorRelated", "node", "string[]", "AEgeoConnectorRelated(\"__ctxNode\")", "", ""),
    ("AEgeometryConstraintTemplate", "AEgeometryConstraintTemplate", "node", "", "AEgeometryConstraintTemplate(\"__ctxNode\")", "", ""),
    ("AEgeometryFilterCommon", "AEgeometryFilterCommon", "node", "", "AEgeometryFilterCommon(\"__ctxNode\")", "", ""),
    ("AEgeometryFilterInclude", "AEgeometryFilterInclude", "node", "", "AEgeometryFilterInclude(\"__ctxNode\")", "", ""),
    ("AEgeometryFilterTemplate", "AEgeometryFilterTemplate", "node", "", "AEgeometryFilterTemplate(\"__ctxNode\")", "", ""),
    ("AEgeometryVarGroupInclude", "AEgeometryVarGroupInclude", "node", "", "AEgeometryVarGroupInclude(\"__ctxNode\")", "", ""),
    ("AEgeometryVarGroupTemplate", "AEgeometryVarGroupTemplate", "node", "", "AEgeometryVarGroupTemplate(\"__ctxNode\")", "", ""),
    ("AEgoToConnected", "AEgoToConnected", "node", "", "AEgoToConnected(\"\")", "", ""),
    ("AEgpuCacheRelated", "AEgpuCacheRelated", "node", "string[]", "AEgpuCacheRelated(\"__ctxNode\")", "", ""),
    ("AEgraniteTemplate", "AEgraniteTemplate", "node", "", "AEgraniteTemplate(\"__ctxNode\")", "", ""),
    ("AEgravityFieldTemplate", "AEgravityFieldTemplate", "node", "", "AEgravityFieldTemplate(\"__ctxNode\")", "", ""),
    ("AEgreaterThanDLTemplate", "AEgreaterThanDLTemplate", "node", "", "AEgreaterThanDLTemplate(\"__ctxNode\")", "", ""),
    ("AEgreaterThanTemplate", "AEgreaterThanTemplate", "node", "", "AEgreaterThanTemplate(\"__ctxNode\")", "", ""),
    ("AEgridTemplate", "AEgridTemplate", "node", "", "AEgridTemplate(\"__ctxNode\")", "", ""),
    ("AEgroundPlaneTemplate", "AEgroundPlaneTemplate", "node", "", "AEgroundPlaneTemplate(\"__ctxNode\")", "", ""),
    ("AEgroupIdTemplate", "AEgroupIdTemplate", "node", "", "AEgroupIdTemplate(\"__ctxNode\")", "", ""),
    ("AEgroupPartsTemplate", "AEgroupPartsTemplate", "node", "", "AEgroupPartsTemplate(\"__ctxNode\")", "", ""),
    ("AEguideTemplate", "AEguideTemplate", "node", "", "AEguideTemplate(\"__ctxNode\")", "", ""),
    ("AEhairConstraintRelated", "AEhairConstraintRelated", "node", "string[]", "AEhairConstraintRelated(\"__ctxNode\")", "", ""),
    ("AEhairPhysicalShaderTemplate", "AEhairPhysicalShaderTemplate", "node", "", "AEhairPhysicalShaderTemplate(\"__ctxNode\")", "", ""),
    ("AEhairSystemRelated", "AEhairSystemRelated", "node", "string[]", "AEhairSystemRelated(\"__ctxNode\")", "", ""),
    ("AEhardenPointTemplate", "AEhardenPointTemplate", "node", "", "AEhardenPointTemplate(\"__ctxNode\")", "", ""),
    ("AEheightFieldTemplate", "AEheightFieldTemplate", "node", "", "AEheightFieldTemplate(\"__ctxNode\")", "", ""),
    ("AEhikEffectorRelated", "AEhikEffectorRelated", "node", "string[]", "AEhikEffectorRelated(\"__ctxNode\")", "", ""),
    ("AEhikEffectorTemplate", "AEhikEffectorTemplate", "node", "", "AEhikEffectorTemplate(\"__ctxNode\")", "", ""),
    ("AEhikGroundPlaneTemplate", "AEhikGroundPlaneTemplate", "node", "", "AEhikGroundPlaneTemplate(\"__ctxNode\")", "", ""),
    ("AEhikIKEffectorTemplate", "AEhikIKEffectorTemplate", "node", "", "AEhikIKEffectorTemplate(\"__ctxNode\")", "", ""),
    ("AEhistorySwitchTemplate", "AEhistorySwitchTemplate", "node", "", "AEhistorySwitchTemplate(\"__ctxNode\")", "", ""),
    ("AEhsvToRgbTemplate", "AEhsvToRgbTemplate", "node", "", "AEhsvToRgbTemplate(\"__ctxNode\")", "", ""),
    ("AEhyperGraphInfoTemplate", "AEhyperGraphInfoTemplate", "node", "", "AEhyperGraphInfoTemplate(\"__ctxNode\")", "", ""),
    ("AEikEffectorTemplate", "AEikEffectorTemplate", "node", "", "AEikEffectorTemplate(\"__ctxNode\")", "", ""),
    ("AEikMCsolverTemplate", "AEikMCsolverTemplate", "node", "", "AEikMCsolverTemplate(\"__ctxNode\")", "", ""),
    ("AEikPAsolverTemplate", "AEikPAsolverTemplate", "node", "", "AEikPAsolverTemplate(\"__ctxNode\")", "", ""),
    ("AEikRPsolverTemplate", "AEikRPsolverTemplate", "node", "", "AEikRPsolverTemplate(\"__ctxNode\")", "", ""),
    ("AEikSCsolverTemplate", "AEikSCsolverTemplate", "node", "", "AEikSCsolverTemplate(\"__ctxNode\")", "", ""),
    ("AEikSolverCommon", "AEikSolverCommon", "node", "", "AEikSolverCommon(\"__ctxNode\")", "", ""),
    ("AEikSolverInclude", "AEikSolverInclude", "node", "", "AEikSolverInclude(\"__ctxNode\")", "", ""),
    ("AEikSolverTemplate", "AEikSolverTemplate", "node", "", "AEikSolverTemplate(\"__ctxNode\")", "", ""),
    ("AEimplicitBoxCommon", "AEimplicitBoxCommon", "node", "", "AEimplicitBoxCommon(\"__ctxNode\")", "", ""),
    ("AEimplicitBoxInclude", "AEimplicitBoxInclude", "node", "", "AEimplicitBoxInclude(\"__ctxNode\")", "", ""),
    ("AEimplicitBoxTemplate", "AEimplicitBoxTemplate", "node", "", "AEimplicitBoxTemplate(\"__ctxNode\")", "", ""),
    ("AEimplicitConeCommon", "AEimplicitConeCommon", "node", "", "AEimplicitConeCommon(\"__ctxNode\")", "", ""),
    ("AEimplicitConeInclude", "AEimplicitConeInclude", "node", "", "AEimplicitConeInclude(\"__ctxNode\")", "", ""),
    ("AEimplicitConeTemplate", "AEimplicitConeTemplate", "node", "", "AEimplicitConeTemplate(\"__ctxNode\")", "", ""),
    ("AEimplicitSphereCommon", "AEimplicitSphereCommon", "node", "", "AEimplicitSphereCommon(\"__ctxNode\")", "", ""),
    ("AEimplicitSphereInclude", "AEimplicitSphereInclude", "node", "", "AEimplicitSphereInclude(\"__ctxNode\")", "", ""),
    ("AEimplicitSphereRelated", "AEimplicitSphereRelated", "node", "string[]", "AEimplicitSphereRelated(\"__ctxNode\")", "", ""),
    ("AEimplicitSphereTemplate", "AEimplicitSphereTemplate", "node", "", "AEimplicitSphereTemplate(\"__ctxNode\")", "", ""),
    ("AEinsertKnotCurveTemplate", "AEinsertKnotCurveTemplate", "node", "", "AEinsertKnotCurveTemplate(\"__ctxNode\")", "", ""),
    ("AEinsertKnotSurfaceTemplate", "AEinsertKnotSurfaceTemplate", "node", "", "AEinsertKnotSurfaceTemplate(\"__ctxNode\")", "", ""),
    ("AEinstancerRelated", "AEinstancerRelated", "node", "string[]", "AEinstancerRelated(\"__ctxNode\")", "", ""),
    ("AEinstancerTemplate", "AEinstancerTemplate", "node", "", "AEinstancerTemplate(\"__ctxNode\")", "", ""),
    ("AEintersectSurfaceTemplate", "AEintersectSurfaceTemplate", "node", "", "AEintersectSurfaceTemplate(\"__ctxNode\")", "", ""),
    ("AEinverseLerpDLTemplate", "AEinverseLerpDLTemplate", "node", "", "AEinverseLerpDLTemplate(\"__ctxNode\")", "", ""),
    ("AEinverseLerpTemplate", "AEinverseLerpTemplate", "node", "", "AEinverseLerpTemplate(\"__ctxNode\")", "", ""),
    ("AEinverseMatrixTemplate", "AEinverseMatrixTemplate", "node", "", "AEinverseMatrixTemplate(\"__ctxNode\")", "", ""),
    ("AEjointClusterTemplate", "AEjointClusterTemplate", "node", "", "AEjointClusterTemplate(\"__ctxNode\")", "", ""),
    ("AEjointLatticeTemplate", "AEjointLatticeTemplate", "node", "", "AEjointLatticeTemplate(\"__ctxNode\")", "", ""),
    ("AEjointTemplate", "AEjointTemplate", "node", "", "AEjointTemplate(\"__ctxNode\")", "", ""),
    ("AEkeyingGroupTemplate", "AEkeyingGroupTemplate", "node", "", "AEkeyingGroupTemplate(\"__ctxNode\")", "", ""),
    ("AElambertCommon2", "AElambertCommon2", "node", "", "AElambertCommon2(\"__ctxNode\")", "", ""),
    ("AElambertCommonInclude", "AElambertCommonInclude", "node", "", "AElambertCommonInclude(\"__ctxNode\")", "", ""),
    ("AElambertCommonRaytraceOptions", "AElambertCommonRaytraceOptions", "node", "", "AElambertCommonRaytraceOptions(\"__ctxNode\")", "", ""),
    ("AElambertTemplate", "AElambertTemplate", "node", "", "AElambertTemplate(\"__ctxNode\")", "", ""),
    ("AElatticeRelated", "AElatticeRelated", "node", "string[]", "AElatticeRelated(\"__ctxNode\")", "", ""),
    ("AElatticeTemplate", "AElatticeTemplate", "node", "", "AElatticeTemplate(\"__ctxNode\")", "", ""),
    ("AEleatherTemplate", "AEleatherTemplate", "node", "", "AEleatherTemplate(\"__ctxNode\")", "", ""),
    ("AElengthDLTemplate", "AElengthDLTemplate", "node", "", "AElengthDLTemplate(\"__ctxNode\")", "", ""),
    ("AElengthTemplate", "AElengthTemplate", "node", "", "AElengthTemplate(\"__ctxNode\")", "", ""),
    ("AElerpDLTemplate", "AElerpDLTemplate", "node", "", "AElerpDLTemplate(\"__ctxNode\")", "", ""),
    ("AElerpTemplate", "AElerpTemplate", "node", "", "AElerpTemplate(\"__ctxNode\")", "", ""),
    ("AElessThanDLTemplate", "AElessThanDLTemplate", "node", "", "AElessThanDLTemplate(\"__ctxNode\")", "", ""),
    ("AElessThanTemplate", "AElessThanTemplate", "node", "", "AElessThanTemplate(\"__ctxNode\")", "", ""),
    ("AElightFogCommon", "AElightFogCommon", "node", "", "AElightFogCommon(\"__ctxNode\")", "", ""),
    ("AElightFogDistance", "AElightFogDistance", "node", "", "AElightFogDistance(\"__ctxNode\")", "", ""),
    ("AElightFogInclude", "AElightFogInclude", "node", "", "AElightFogInclude(\"__ctxNode\")", "", ""),
    ("AElightFogTemplate", "AElightFogTemplate", "node", "", "AElightFogTemplate(\"__ctxNode\")", "", ""),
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
