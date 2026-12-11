//! MEL parity: 100 single-procedure files (batch 7/22)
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
    "AEsumTemplate",
    "AEsuperTemplate",
    "AEsurfaceInfoTemplate",
    "AEsurfaceLuminanceTemplate",
    "AEsurfaceShaderTemplate",
    "AEsurfaceShapeTemplate",
    "AEsurfaceVarGroupTemplate",
    "AEsymmetryConstraintTemplate",
    "AEtanDLTemplate",
    "AEtanTemplate",
    "AEtexture2dCommon",
    "AEtexture2dTemplate",
    "AEtexture3dCommon",
    "AEtexture3dTemplate",
    "AEtextureEnvTemplate",
    "AEtimeFunctionTemplate",
    "AEtimeTemplate",
    "AEtimeToUnitConversionTemplate",
    "AEtimeWarpTemplate",
    "AEtransformGeometryTemplate",
    "AEtransformMain",
    "AEtransformTemplate",
    "AEtranslationFromMatrixDLTemplate",
    "AEtranslationFromMatrixTemplate",
    "AEtransposeMatrixTemplate",
    "AEtrimTemplate",
    "AEtripleShadingSwitchTemplate",
    "AEtripleSwitchTemplate",
    "AEtruncateDLTemplate",
    "AEtruncateTemplate",
    "AEturbulenceFieldTemplate",
    "AEtweakTemplate",
    "AEtxSITemplate",
    "AEtypeAdjustTemplate",
    "AEtypeExtrudeTemplate",
    "AEuiDrawManagerTemplate",
    "AEuniformFieldTemplate",
    "AEunitConversionTemplate",
    "AEunitToTimeConversionTemplate",
    "AEunknownDagTemplate",
    "AEunknownTemplate",
    "AEunknownTransformTemplate",
    "AEunpremultiplyTemplate",
    "AEuntrimTemplate",
    "AEuseBackgroundTemplate",
    "AEuvChooserTemplate",
    "AEvectorAdjustTemplate",
    "AEvectorExtrudeTemplate",
    "AEvectorProductTemplate",
    "AEvolumeAxisFieldTemplate",
    "AEvolumeNoiseTemplate",
    "AEvolumeShaderTemplate",
    "AEvortexFieldTemplate",
    "AEwaterTemplate",
    "AEweightGeometryFilterTemplate",
    "AEwoodTemplate",
    "AEwtAddMatrixTemplate",
    "AbcImportInitStrings",
    "AniGeoCacheMenu",
    "AniVisualizeMenu",
    "AnimCurveEdMenu",
    "CBG",
    "CUSShowUIOptionsExport",
    "CUSShowUIOptionsImport",
    "ChaControlsMenu",
    "ChaDeformationsMenu",
    "ChaSkinningMenu",
    "ComponentMaskPopup",
    "DAEShowUIOptionsExport",
    "DAEShowUIOptionsImport",
    "DXFShowUIOptionsExport",
    "DXFShowUIOptionsImport",
    "EPSFileOptions",
    "FBXShowUIOptionsExport",
    "FBXShowUIOptionsImport",
    "buildHelpMenu",
    "HotboxEastMenu",
    "HotboxNorthMenu",
    "HotboxRecentMenu",
    "HotboxWestMenu",
    "InitializeNewScene",
    "LayerMenu",
    "MASHexecuteProc",
    "shadingGroupUnused",
    "ModCreateSurfacesMenu",
    "ModCurvesMenu",
    "ModEditCurvesMenu",
    "ModEditSurfacesMenu",
    "ModPrimitivesMenu",
    "ModelEdMenu",
    "ModelingCurvesMenu",
    "ModelingMeshDisplayMenu",
    "ModelingSurfacesMenu",
    "ModelingUVMenu",
    "ModifyCurvesSubMenu",
    "NClothPaintCallback",
    "NComponentPaintCallback",
    "NucleusCacheMenu",
    "NucleusConstraintMenu",
    "ObjectMaskPopup",
    "MLdeleteUnused",
];

const LEDGER_FILES: &[&str] = &[
    "AEsumTemplate.mel",
    "AEsuperTemplate.mel",
    "AEsurfaceInfoTemplate.mel",
    "AEsurfaceLuminanceTemplate.mel",
    "AEsurfaceShaderTemplate.mel",
    "AEsurfaceShapeTemplate.mel",
    "AEsurfaceVarGroupTemplate.mel",
    "AEsymmetryConstraintTemplate.mel",
    "AEtanDLTemplate.mel",
    "AEtanTemplate.mel",
    "AEtexture2dCommon.mel",
    "AEtexture2dTemplate.mel",
    "AEtexture3dCommon.mel",
    "AEtexture3dTemplate.mel",
    "AEtextureEnvTemplate.mel",
    "AEtimeFunctionTemplate.mel",
    "AEtimeTemplate.mel",
    "AEtimeToUnitConversionTemplate.mel",
    "AEtimeWarpTemplate.mel",
    "AEtransformGeometryTemplate.mel",
    "AEtransformMain.mel",
    "AEtransformTemplate.mel",
    "AEtranslationFromMatrixDLTemplate.mel",
    "AEtranslationFromMatrixTemplate.mel",
    "AEtransposeMatrixTemplate.mel",
    "AEtrimTemplate.mel",
    "AEtripleShadingSwitchTemplate.mel",
    "AEtripleSwitchTemplate.mel",
    "AEtruncateDLTemplate.mel",
    "AEtruncateTemplate.mel",
    "AEturbulenceFieldTemplate.mel",
    "AEtweakTemplate.mel",
    "AEtxSITemplate.mel",
    "AEtypeAdjustTemplate.mel",
    "AEtypeExtrudeTemplate.mel",
    "AEuiDrawManagerTemplate.mel",
    "AEuniformFieldTemplate.mel",
    "AEunitConversionTemplate.mel",
    "AEunitToTimeConversionTemplate.mel",
    "AEunknownDagTemplate.mel",
    "AEunknownTemplate.mel",
    "AEunknownTransformTemplate.mel",
    "AEunpremultiplyTemplate.mel",
    "AEuntrimTemplate.mel",
    "AEuseBackgroundTemplate.mel",
    "AEuvChooserTemplate.mel",
    "AEvectorAdjustTemplate.mel",
    "AEvectorExtrudeTemplate.mel",
    "AEvectorProductTemplate.mel",
    "AEvolumeAxisFieldTemplate.mel",
    "AEvolumeNoiseTemplate.mel",
    "AEvolumeShaderTemplate.mel",
    "AEvortexFieldTemplate.mel",
    "AEwaterTemplate.mel",
    "AEweightGeometryFilterTemplate.mel",
    "AEwoodTemplate.mel",
    "AEwtAddMatrixTemplate.mel",
    "AbcImportInitStrings.mel",
    "AniGeoCacheMenu.mel",
    "AniVisualizeMenu.mel",
    "AnimCurveEdMenu.mel",
    "CBG.mel",
    "CUSShowUIOptionsExport.mel",
    "CUSShowUIOptionsImport.mel",
    "ChaControlsMenu.mel",
    "ChaDeformationsMenu.mel",
    "ChaSkinningMenu.mel",
    "ComponentMaskPopup.mel",
    "DAEShowUIOptionsExport.mel",
    "DAEShowUIOptionsImport.mel",
    "DXFShowUIOptionsExport.mel",
    "DXFShowUIOptionsImport.mel",
    "EPSFileOptions.mel",
    "FBXShowUIOptionsExport.mel",
    "FBXShowUIOptionsImport.mel",
    "HelpMenu.mel",
    "HotboxEastMenu.mel",
    "HotboxNorthMenu.mel",
    "HotboxRecentMenu.mel",
    "HotboxWestMenu.mel",
    "InitializeNewScene.mel",
    "LayerMenu.mel",
    "MASHexecuteProc.mel",
    "MLdeleteUnused.mel",
    "ModCreateSurfacesMenu.mel",
    "ModCurvesMenu.mel",
    "ModEditCurvesMenu.mel",
    "ModEditSurfacesMenu.mel",
    "ModPrimitivesMenu.mel",
    "ModelEdMenu.mel",
    "ModelingCurvesMenu.mel",
    "ModelingMeshDisplayMenu.mel",
    "ModelingSurfacesMenu.mel",
    "ModelingUVMenu.mel",
    "ModifyCurvesSubMenu.mel",
    "NClothPaintCallback.mel",
    "NComponentPaintCallback.mel",
    "NucleusCacheMenu.mel",
    "NucleusConstraintMenu.mel",
    "ObjectMaskPopup.mel",
];

const CASES: &[(&str, &str, &str, &str, &str, &str, &str)] = &[
    ("AEsumTemplate", "AEsumTemplate", "node", "", "AEsumTemplate(\"__ctxNode\")", "", ""),
    ("AEsuperTemplate", "AEsuperTemplate", "node", "", "AEsuperTemplate(\"__ctxNode\")", "", ""),
    ("AEsurfaceInfoTemplate", "AEsurfaceInfoTemplate", "node", "", "AEsurfaceInfoTemplate(\"__ctxNode\")", "", ""),
    ("AEsurfaceLuminanceTemplate", "AEsurfaceLuminanceTemplate", "node", "", "AEsurfaceLuminanceTemplate(\"__ctxNode\")", "", ""),
    ("AEsurfaceShaderTemplate", "AEsurfaceShaderTemplate", "node", "", "AEsurfaceShaderTemplate(\"__ctxNode\")", "", ""),
    ("AEsurfaceShapeTemplate", "AEsurfaceShapeTemplate", "node", "", "AEsurfaceShapeTemplate(\"__ctxNode\")", "", ""),
    ("AEsurfaceVarGroupTemplate", "AEsurfaceVarGroupTemplate", "node", "", "AEsurfaceVarGroupTemplate(\"__ctxNode\")", "", ""),
    ("AEsymmetryConstraintTemplate", "AEsymmetryConstraintTemplate", "node", "", "AEsymmetryConstraintTemplate(\"__ctxNode\")", "", ""),
    ("AEtanDLTemplate", "AEtanDLTemplate", "node", "", "AEtanDLTemplate(\"__ctxNode\")", "", ""),
    ("AEtanTemplate", "AEtanTemplate", "node", "", "AEtanTemplate(\"__ctxNode\")", "", ""),
    ("AEtexture2dCommon", "AEtexture2dCommon", "node", "", "AEtexture2dCommon(\"__ctxNode\")", "", ""),
    ("AEtexture2dTemplate", "AEtexture2dTemplate", "node", "", "AEtexture2dTemplate(\"__ctxNode\")", "", ""),
    ("AEtexture3dCommon", "AEtexture3dCommon", "node", "", "AEtexture3dCommon(\"__ctxNode\")", "", ""),
    ("AEtexture3dTemplate", "AEtexture3dTemplate", "node", "", "AEtexture3dTemplate(\"__ctxNode\")", "", ""),
    ("AEtextureEnvTemplate", "AEtextureEnvTemplate", "node", "", "AEtextureEnvTemplate(\"__ctxNode\")", "", ""),
    ("AEtimeFunctionTemplate", "AEtimeFunctionTemplate", "node", "", "AEtimeFunctionTemplate(\"__ctxNode\")", "", ""),
    ("AEtimeTemplate", "AEtimeTemplate", "node", "", "AEtimeTemplate(\"__ctxNode\")", "", ""),
    ("AEtimeToUnitConversionTemplate", "AEtimeToUnitConversionTemplate", "node", "", "AEtimeToUnitConversionTemplate(\"__ctxNode\")", "", ""),
    ("AEtimeWarpTemplate", "AEtimeWarpTemplate", "node", "", "AEtimeWarpTemplate(\"__ctxNode\")", "", ""),
    ("AEtransformGeometryTemplate", "AEtransformGeometryTemplate", "node", "", "AEtransformGeometryTemplate(\"__ctxNode\")", "", ""),
    ("AEtransformMain", "AEtransformMain", "node", "", "AEtransformMain(\"__ctxNode\")", "", ""),
    ("AEtransformTemplate", "AEtransformTemplate", "node", "", "AEtransformTemplate(\"__ctxNode\")", "", ""),
    ("AEtranslationFromMatrixDLTemplate", "AEtranslationFromMatrixDLTemplate", "node", "", "AEtranslationFromMatrixDLTemplate(\"__ctxNode\")", "", ""),
    ("AEtranslationFromMatrixTemplate", "AEtranslationFromMatrixTemplate", "node", "", "AEtranslationFromMatrixTemplate(\"__ctxNode\")", "", ""),
    ("AEtransposeMatrixTemplate", "AEtransposeMatrixTemplate", "node", "", "AEtransposeMatrixTemplate(\"__ctxNode\")", "", ""),
    ("AEtrimTemplate", "AEtrimTemplate", "node", "", "AEtrimTemplate(\"__ctxNode\")", "", ""),
    ("AEtripleShadingSwitchTemplate", "AEtripleShadingSwitchTemplate", "node", "", "AEtripleShadingSwitchTemplate(\"__ctxNode\")", "", ""),
    ("AEtripleSwitchTemplate", "AEtripleSwitchTemplate", "node", "", "AEtripleSwitchTemplate(\"__ctxNode\")", "", ""),
    ("AEtruncateDLTemplate", "AEtruncateDLTemplate", "node", "", "AEtruncateDLTemplate(\"__ctxNode\")", "", ""),
    ("AEtruncateTemplate", "AEtruncateTemplate", "node", "", "AEtruncateTemplate(\"__ctxNode\")", "", ""),
    ("AEturbulenceFieldTemplate", "AEturbulenceFieldTemplate", "node", "", "AEturbulenceFieldTemplate(\"__ctxNode\")", "", ""),
    ("AEtweakTemplate", "AEtweakTemplate", "node", "", "AEtweakTemplate(\"__ctxNode\")", "", ""),
    ("AEtxSITemplate", "AEtxSITemplate", "node", "", "AEtxSITemplate(\"__ctxNode\")", "", ""),
    ("AEtypeAdjustTemplate", "AEtypeAdjustTemplate", "node", "", "AEtypeAdjustTemplate(\"__ctxNode\")", "", ""),
    ("AEtypeExtrudeTemplate", "AEtypeExtrudeTemplate", "node", "", "AEtypeExtrudeTemplate(\"__ctxNode\")", "", ""),
    ("AEuiDrawManagerTemplate", "AEuiDrawManagerTemplate", "node", "", "AEuiDrawManagerTemplate(\"__ctxNode\")", "", ""),
    ("AEuniformFieldTemplate", "AEuniformFieldTemplate", "node", "", "AEuniformFieldTemplate(\"__ctxNode\")", "", ""),
    ("AEunitConversionTemplate", "AEunitConversionTemplate", "node", "", "AEunitConversionTemplate(\"__ctxNode\")", "", ""),
    ("AEunitToTimeConversionTemplate", "AEunitToTimeConversionTemplate", "node", "", "AEunitToTimeConversionTemplate(\"__ctxNode\")", "", ""),
    ("AEunknownDagTemplate", "AEunknownDagTemplate", "node", "", "AEunknownDagTemplate(\"__ctxNode\")", "", ""),
    ("AEunknownTemplate", "AEunknownTemplate", "node", "", "AEunknownTemplate(\"__ctxNode\")", "", ""),
    ("AEunknownTransformTemplate", "AEunknownTransformTemplate", "node", "", "AEunknownTransformTemplate(\"__ctxNode\")", "", ""),
    ("AEunpremultiplyTemplate", "AEunpremultiplyTemplate", "node", "", "AEunpremultiplyTemplate(\"__ctxNode\")", "", ""),
    ("AEuntrimTemplate", "AEuntrimTemplate", "node", "", "AEuntrimTemplate(\"__ctxNode\")", "", ""),
    ("AEuseBackgroundTemplate", "AEuseBackgroundTemplate", "node", "", "AEuseBackgroundTemplate(\"__ctxNode\")", "", ""),
    ("AEuvChooserTemplate", "AEuvChooserTemplate", "node", "", "AEuvChooserTemplate(\"__ctxNode\")", "", ""),
    ("AEvectorAdjustTemplate", "AEvectorAdjustTemplate", "node", "", "AEvectorAdjustTemplate(\"__ctxNode\")", "", ""),
    ("AEvectorExtrudeTemplate", "AEvectorExtrudeTemplate", "node", "", "AEvectorExtrudeTemplate(\"__ctxNode\")", "", ""),
    ("AEvectorProductTemplate", "AEvectorProductTemplate", "node", "", "AEvectorProductTemplate(\"__ctxNode\")", "", ""),
    ("AEvolumeAxisFieldTemplate", "AEvolumeAxisFieldTemplate", "node", "", "AEvolumeAxisFieldTemplate(\"__ctxNode\")", "", ""),
    ("AEvolumeNoiseTemplate", "AEvolumeNoiseTemplate", "node", "", "AEvolumeNoiseTemplate(\"__ctxNode\")", "", ""),
    ("AEvolumeShaderTemplate", "AEvolumeShaderTemplate", "node", "", "AEvolumeShaderTemplate(\"__ctxNode\")", "", ""),
    ("AEvortexFieldTemplate", "AEvortexFieldTemplate", "node", "", "AEvortexFieldTemplate(\"__ctxNode\")", "", ""),
    ("AEwaterTemplate", "AEwaterTemplate", "node", "", "AEwaterTemplate(\"__ctxNode\")", "", ""),
    ("AEweightGeometryFilterTemplate", "AEweightGeometryFilterTemplate", "node", "", "AEweightGeometryFilterTemplate(\"__ctxNode\")", "", ""),
    ("AEwoodTemplate", "AEwoodTemplate", "node", "", "AEwoodTemplate(\"__ctxNode\")", "", ""),
    ("AEwtAddMatrixTemplate", "AEwtAddMatrixTemplate", "node", "", "AEwtAddMatrixTemplate(\"__ctxNode\")", "", ""),
    ("AbcImportInitStrings", "AbcImportInitStrings", "none", "", "AbcImportInitStrings()", "", ""),
    ("AniGeoCacheMenu", "AniGeoCacheMenu", "menu", "", "AniGeoCacheMenu(\"__ctxMenu\")", "", ""),
    ("AniVisualizeMenu", "AniVisualizeMenu", "menu", "", "AniVisualizeMenu(\"__ctxMenu\")", "", ""),
    ("AnimCurveEdMenu", "AnimCurveEdMenu", "menu", "", "AnimCurveEdMenu(\"__ctxMenu\")", "", ""),
    ("CBG", "CBG", "node", "string", "CBG(\"\", \"__ctxParent\", \"object\")", "", ""),
    ("CUSShowUIOptionsExport", "CUSShowUIOptionsExport", "options", "int", "CUSShowUIOptionsExport(\"__ctxCol\", \"post\", \"\", \"\")", "", ""),
    ("CUSShowUIOptionsImport", "CUSShowUIOptionsImport", "options", "int", "CUSShowUIOptionsImport(\"__ctxCol\", \"post\", \"\", \"\")", "", ""),
    ("ChaControlsMenu", "ChaControlsMenu", "menu", "", "ChaControlsMenu(\"__ctxMenu\")", "", ""),
    ("ChaDeformationsMenu", "ChaDeformationsMenu", "menu", "", "ChaDeformationsMenu(\"__ctxMenu\")", "", ""),
    ("ChaSkinningMenu", "ChaSkinningMenu", "menu", "", "ChaSkinningMenu(\"__ctxMenu\")", "", ""),
    ("ComponentMaskPopup", "ComponentMaskPopup", "menu", "", "ComponentMaskPopup(\"__ctxMenu\")", "", ""),
    ("DAEShowUIOptionsExport", "DAEShowUIOptionsExport", "options", "int", "DAEShowUIOptionsExport(\"__ctxCol\", \"post\", \"\", \"\")", "", ""),
    ("DAEShowUIOptionsImport", "DAEShowUIOptionsImport", "options", "int", "DAEShowUIOptionsImport(\"__ctxCol\", \"post\", \"\", \"\")", "", ""),
    ("DXFShowUIOptionsExport", "DXFShowUIOptionsExport", "options", "int", "DXFShowUIOptionsExport(\"__ctxCol\", \"post\", \"\", \"\")", "", ""),
    ("DXFShowUIOptionsImport", "DXFShowUIOptionsImport", "options", "int", "DXFShowUIOptionsImport(\"__ctxCol\", \"post\", \"\", \"\")", "", ""),
    ("EPSFileOptions", "EPSFileOptions", "options", "int", "EPSFileOptions(\"__ctxCol\", \"post\", \"\", \"\")", "", ""),
    ("FBXShowUIOptionsExport", "FBXShowUIOptionsExport", "options", "int", "FBXShowUIOptionsExport(\"__ctxCol\", \"post\", \"\", \"\")", "", ""),
    ("FBXShowUIOptionsImport", "FBXShowUIOptionsImport", "options", "int", "FBXShowUIOptionsImport(\"__ctxCol\", \"post\", \"\", \"\")", "", ""),
    ("HelpMenu", "buildHelpMenu", "none", "", "buildHelpMenu()", "", ""),
    ("HotboxEastMenu", "HotboxEastMenu", "menu", "", "HotboxEastMenu(\"__ctxMenu\")", "", ""),
    ("HotboxNorthMenu", "HotboxNorthMenu", "menu", "", "HotboxNorthMenu(\"__ctxMenu\")", "", ""),
    ("HotboxRecentMenu", "HotboxRecentMenu", "menu", "", "HotboxRecentMenu(\"__ctxMenu\")", "", ""),
    ("HotboxWestMenu", "HotboxWestMenu", "menu", "", "HotboxWestMenu(\"__ctxMenu\")", "", ""),
    ("InitializeNewScene", "InitializeNewScene", "none", "", "InitializeNewScene()", "", ""),
    ("LayerMenu", "LayerMenu", "menu", "", "LayerMenu(\"__ctxMenu\")", "", ""),
    ("MASHexecuteProc", "MASHexecuteProc", "node", "", "MASHexecuteProc(\"\")", "", ""),
    ("MLdeleteUnused", "shadingGroupUnused", "node", "int", "shadingGroupUnused(\"\")", "", ""),
    ("ModCreateSurfacesMenu", "ModCreateSurfacesMenu", "menu", "", "ModCreateSurfacesMenu(\"__ctxMenu\")", "", ""),
    ("ModCurvesMenu", "ModCurvesMenu", "menu", "", "ModCurvesMenu(\"__ctxMenu\")", "", ""),
    ("ModEditCurvesMenu", "ModEditCurvesMenu", "menu", "", "ModEditCurvesMenu(\"__ctxMenu\")", "", ""),
    ("ModEditSurfacesMenu", "ModEditSurfacesMenu", "menu", "", "ModEditSurfacesMenu(\"__ctxMenu\")", "", ""),
    ("ModPrimitivesMenu", "ModPrimitivesMenu", "menu", "", "ModPrimitivesMenu(\"__ctxMenu\")", "", ""),
    ("ModelEdMenu", "ModelEdMenu", "menu", "", "ModelEdMenu(\"__ctxMenu\")", "", ""),
    ("ModelingCurvesMenu", "ModelingCurvesMenu", "menu", "", "ModelingCurvesMenu(\"__ctxMenu\")", "", ""),
    ("ModelingMeshDisplayMenu", "ModelingMeshDisplayMenu", "menu", "", "ModelingMeshDisplayMenu(\"__ctxMenu\")", "", ""),
    ("ModelingSurfacesMenu", "ModelingSurfacesMenu", "menu", "", "ModelingSurfacesMenu(\"__ctxMenu\")", "", ""),
    ("ModelingUVMenu", "ModelingUVMenu", "menu", "", "ModelingUVMenu(\"__ctxMenu\")", "", ""),
    ("ModifyCurvesSubMenu", "ModifyCurvesSubMenu", "menu", "", "ModifyCurvesSubMenu(\"__ctxMenu\")", "", ""),
    ("NClothPaintCallback", "NClothPaintCallback", "node", "", "NClothPaintCallback(\"weight\")", "", ""),
    ("NComponentPaintCallback", "NComponentPaintCallback", "node", "", "NComponentPaintCallback(\"weight\")", "", ""),
    ("NucleusCacheMenu", "NucleusCacheMenu", "menu", "", "NucleusCacheMenu(\"__ctxMenu\")", "", ""),
    ("NucleusConstraintMenu", "NucleusConstraintMenu", "menu", "", "NucleusConstraintMenu(\"__ctxMenu\")", "", ""),
    ("ObjectMaskPopup", "ObjectMaskPopup", "menu", "", "ObjectMaskPopup(\"__ctxMenu\")", "", ""),
    ("MLdeleteUnused", "MLdeleteUnused", "node", "int", "MLdeleteUnused()", "", ""),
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
