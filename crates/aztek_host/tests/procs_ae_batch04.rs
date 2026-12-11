//! Batch 4 of the single-procedure Attribute Editor pages: each page defines its one procedure, takes the page
//! options it is given, and records the sections and controls it shows.

use aztek_host::Core;
use serde_json::json;

fn ok(c: &mut Core, src: &str) -> serde_json::Value {
    c.mel_checked(src).unwrap_or_else(|e| panic!("{src}: {e}"))
}

struct Page {
    file: &'static str,
    call: &'static str,
    want: &'static [&'static str],
}

const PAGES: &[Page] = &[
    Page { file: "AElightGroupTemplate", call: "AElightGroupTemplate(\"testNode\")", want: &[] },
    Page { file: "AElightInfoTemplate", call: "AElightInfoTemplate(\"testNode\")", want: &["lightDirectionOnly"] },
    Page { file: "AElightItemTemplate", call: "AElightItemTemplate(\"testNode\")", want: &[] },
    Page { file: "AElightLinkerTemplate", call: "AElightLinkerTemplate(\"testNode\")", want: &[] },
    Page { file: "AElightListTemplate", call: "AElightListTemplate(\"testNode\")", want: &[] },
    Page { file: "AElightTemplate", call: "AElightTemplate(\"testNode\")", want: &[] },
    Page { file: "AElocatorCommon", call: "AElocatorCommon(\"testNode\")", want: &["localPosition", "localScale"] },
    Page { file: "AElocatorInclude", call: "AElocatorInclude(\"testNode\")", want: &[] },
    Page { file: "AElocatorTemplate", call: "AElocatorTemplate(\"testNode\")", want: &[] },
    Page { file: "AElodThresholdsTemplate", call: "AElodThresholdsTemplate(\"testNode\")", want: &["threshold", "inBoxMin", "inBoxMax", "camera"] },
    Page { file: "AElogDLTemplate", call: "AElogDLTemplate(\"testNode\")", want: &[] },
    Page { file: "AElogTemplate", call: "AElogTemplate(\"testNode\")", want: &[] },
    Page { file: "AElookAtTemplate", call: "AElookAtTemplate(\"testNode\")", want: &["worldUpType", "worldUpVector", "twist", "distanceBetween", "aimVector", "upVector", "displayConnector"] },
    Page { file: "AEluminanceTemplate", call: "AEluminanceTemplate(\"testNode\")", want: &["value", "renderPassMode"] },
    Page { file: "AEmakeGroupTemplate", call: "AEmakeGroupTemplate(\"testNode\")", want: &["AEinputNew"] },
    Page { file: "AEmakeNurbConeTemplate", call: "AEmakeNurbConeTemplate(\"testNode\")", want: &[] },
    Page { file: "AEmakeNurbCubeTemplate", call: "AEmakeNurbCubeTemplate(\"testNode\")", want: &["degree", "patchesU", "patchesV", "width", "lengthRatio", "heightRatio"] },
    Page { file: "AEmakeNurbCylinderTemplate", call: "AEmakeNurbCylinderTemplate(\"testNode\")", want: &[] },
    Page { file: "AEmakeNurbPlaneTemplate", call: "AEmakeNurbPlaneTemplate(\"testNode\")", want: &["degree", "patchesU", "patchesV", "width", "lengthRatio"] },
    Page { file: "AEmakeNurbSphereTemplate", call: "AEmakeNurbSphereTemplate(\"testNode\")", want: &[] },
    Page { file: "AEmakeNurbTorusTemplate", call: "AEmakeNurbTorusTemplate(\"testNode\")", want: &["minorSweep"] },
    Page { file: "AEmakeNurbsSquareTemplate", call: "AEmakeNurbsSquareTemplate(\"testNode\")", want: &["sideLength1", "sideLength2", "spansPerSide", "degree", "normal", "center"] },
    Page { file: "AEmakeThreePointCircularArcTemplate", call: "AEmakeThreePointCircularArcTemplate(\"testNode\")", want: &["point1", "point2", "point3"] },
    Page { file: "AEmakeTwoPointCircularArcTemplate", call: "AEmakeTwoPointCircularArcTemplate(\"testNode\")", want: &["point1", "point2", "directionVector", "radius", "toggleArc"] },
    Page { file: "AEmarbleTemplate", call: "AEmarbleTemplate(\"testNode\")", want: &["fillerColor", "veinColor", "veinWidth", "diffusion", "contrast", "amplitude", "ratio", "ripples", "depth"] },
    Page { file: "AEmaterialFacadeTemplate", call: "AEmaterialFacadeTemplate(\"testNode\")", want: &[] },
    Page { file: "AEmathNodeTemplate", call: "AEmathNodeTemplate(\"testNode\", \"Input\", {\"input\", \"base\"})", want: &["input", "base"] },
    Page { file: "AEmatrixNodesCommonTemplate", call: "AEinputOutputMatrixTemplate()", want: &["inputMatrix", "outputMatrix"] },
    Page { file: "AEmaxDLTemplate", call: "AEmaxDLTemplate(\"testNode\")", want: &[] },
    Page { file: "AEmaxTemplate", call: "AEmaxTemplate(\"testNode\")", want: &[] },
    Page { file: "AEmeshRelated", call: "AEmeshRelated(\"mesh1\")", want: &[] },
    Page { file: "AEmeshVarGroupTemplate", call: "AEmeshVarGroupTemplate(\"testNode\")", want: &[] },
    Page { file: "AEminDLTemplate", call: "AEminDLTemplate(\"testNode\")", want: &[] },
    Page { file: "AEminTemplate", call: "AEminTemplate(\"testNode\")", want: &[] },
    Page { file: "AEmoduloDLTemplate", call: "AEmoduloDLTemplate(\"testNode\")", want: &[] },
    Page { file: "AEmoduloTemplate", call: "AEmoduloTemplate(\"testNode\")", want: &[] },
    Page { file: "AEmotionTrailTemplate", call: "AEmotionTrailTemplate(\"testNode\")", want: &["startTime", "endTime", "increment", "AEinputNew"] },
    Page { file: "AEmountainTemplate", call: "AEmountainTemplate(\"testNode\")", want: &["snowColor", "rockColor", "amplitude", "snowRoughness", "rockRoughness", "boundary", "snowAltitude", "snowDropoff", "snowSlope", "depthMax"] },
    Page { file: "AEmovieTemplate", call: "AEmovieTemplate(\"testNode\")", want: &[] },
    Page { file: "AEmpBirailSrfTemplate", call: "AEmpBirailSrfTemplate(\"testNode\")", want: &["AEmultiInputNew", "tangentContinuityProfile1", "tangentContinuityProfile2"] },
    Page { file: "AEmultDLTemplate", call: "AEmultDLTemplate(\"testNode\")", want: &[] },
    Page { file: "AEmultMatrixTemplate", call: "AEmultMatrixTemplate(\"testNode\")", want: &["matrixIn"] },
    Page { file: "AEmultilisterLightTemplate", call: "AEmultilisterLightTemplate(\"testNode\")", want: &[] },
    Page { file: "AEmultiplyDLTemplate", call: "AEmultiplyDLTemplate(\"testNode\")", want: &[] },
    Page { file: "AEmultiplyDivideTemplate", call: "AEmultiplyDivideTemplate(\"testNode\")", want: &["operation", "input1", "input2"] },
    Page { file: "AEmultiplyPointByMatrixDLTemplate", call: "AEmultiplyPointByMatrixDLTemplate(\"testNode\")", want: &[] },
    Page { file: "AEmultiplyPointByMatrixTemplate", call: "AEmultiplyPointByMatrixTemplate(\"testNode\")", want: &[] },
    Page { file: "AEmultiplyTemplate", call: "AEmultiplyTemplate(\"testNode\")", want: &[] },
    Page { file: "AEmultiplyVectorByMatrixDLTemplate", call: "AEmultiplyVectorByMatrixDLTemplate(\"testNode\")", want: &[] },
    Page { file: "AEmultiplyVectorByMatrixTemplate", call: "AEmultiplyVectorByMatrixTemplate(\"testNode\")", want: &[] },
    Page { file: "AEmuteTemplate", call: "AEmuteTemplate(\"testNode\")", want: &["mute"] },
    Page { file: "AEnClothRelated", call: "AEnClothRelated(\"mesh1\")", want: &[] },
    Page { file: "AEnComponentRelated", call: "AEnComponentRelated(\"mesh1\")", want: &[] },
    Page { file: "AEnParticleRelated", call: "AEnParticleRelated(\"mesh1\")", want: &[] },
    Page { file: "AEnRigidRelated", call: "AEnRigidRelated(\"mesh1\")", want: &[] },
    Page { file: "AEnearestPointOnCurveTemplate", call: "AEnearestPointOnCurveTemplate(\"testNode\")", want: &["AEinputNew", "inPosition", "position", "parameter"] },
    Page { file: "AEnearestPointOnMeshTemplate", call: "AEnearestPointOnMeshTemplate(\"testNode\")", want: &["AEinputNew", "inPosition", "position", "normal", "parameterU", "parameterV", "nearestFaceIndex"] },
    Page { file: "AEnegateDLTemplate", call: "AEnegateDLTemplate(\"testNode\")", want: &[] },
    Page { file: "AEnegateTemplate", call: "AEnegateTemplate(\"testNode\")", want: &[] },
    Page { file: "AEnetworkTemplate", call: "AEnetworkTemplate(\"testNode\")", want: &[] },
    Page { file: "AEnewComponent", call: "AEnewComponent(\"polySurface1\")", want: &[] },
    Page { file: "AEnewtonFieldTemplate", call: "AEnewtonFieldTemplate(\"testNode\")", want: &["minDistance"] },
    Page { file: "AEnoiseTemplate", call: "AEnoiseTemplate(\"testNode\")", want: &["threshold", "amplitude", "ratio", "frequencyRatio", "depthMax", "inflection", "time", "frequency", "implode", "implodeCenter", "noiseType", "density", "spottyness", "sizeRand", "randomness", "falloff", "numWaves"] },
    Page { file: "AEnonAmbientLightShapeNodeDecay", call: "AEnonAmbientLightShapeNodeDecay(\"testNode\")", want: &[] },
    Page { file: "AEnonAmbientLightShapeNodeTemplate", call: "AEnonAmbientLightShapeNodeTemplate(\"testNode\")", want: &[] },
    Page { file: "AEnonExtendedLightShapeNodeTemplate", call: "AEnonExtendedLightShapeNodeTemplate(\"testNode\")", want: &[] },
    Page { file: "AEnonExtendedLightShapeShadowAttr", call: "AEnonExtendedLightShapeShadowAttr(\"testNode\")", want: &[] },
    Page { file: "AEnormalizeDLTemplate", call: "AEnormalizeDLTemplate(\"testNode\")", want: &[] },
    Page { file: "AEnormalizeTemplate", call: "AEnormalizeTemplate(\"testNode\")", want: &[] },
    Page { file: "AEnotTemplate", call: "AEnotTemplate(\"testNode\")", want: &[] },
    Page { file: "AEnucleusRelated", call: "AEnucleusRelated(\"mesh1\")", want: &[] },
    Page { file: "AEnurbsCurveRelated", call: "AEnurbsCurveRelated(\"curve1\")", want: &[] },
    Page { file: "AEnurbsCurveTemplate", call: "AEnurbsCurveTemplate(\"testNode\")", want: &["lockLength", "minMaxValue", "spans", "form", "degree", "dispCV", "dispEP", "dispHull", "dispGeometry"] },
    Page { file: "AEnurbsDimShapeTemplate", call: "AEnurbsDimShapeTemplate(\"testNode\")", want: &["uParamValue", "vParamValue", "AEinputNew"] },
    Page { file: "AEnurbsSurfaceRelated", call: "AEnurbsSurfaceRelated(\"surface1\")", want: &[] },
    Page { file: "AEnurbsToSubdivTemplate", call: "AEnurbsToSubdivTemplate(\"testNode\")", want: &["AEinputNew", "maxPolyCount"] },
    Page { file: "AEobjectSetTemplate", call: "AEobjectSetTemplate(\"testNode\")", want: &[] },
    Page { file: "AEoffsetCosTemplate", call: "AEoffsetCosTemplate(\"testNode\")", want: &["AEinputNew", "distance", "connectBreaks", "cutLoop", "subdivisionDensity", "tolerance"] },
    Page { file: "AEoffsetDeformerTemplate", call: "AEoffsetDeformerTemplate(\"testNode\")", want: &["offsetX", "offsetY", "offsetZ", "numTasks"] },
    Page { file: "AEoffsetSurfaceTemplate", call: "AEoffsetSurfaceTemplate(\"testNode\")", want: &["AEinputNew", "distance", "method"] },
    Page { file: "AEoldPlace3dTxTemplate", call: "AEoldPlace3dTxTemplate(\"testNode\")", want: &["translate", "rotate", "scale"] },
    Page { file: "AEorTemplate", call: "AEorTemplate(\"testNode\")", want: &[] },
    Page { file: "AEorientationMarkerTemplate", call: "AEorientationMarkerTemplate(\"testNode\")", want: &["upTwist", "sideTwist", "frontTwist"] },
    Page { file: "AEorthoGridTemplate", call: "AEorthoGridTemplate(\"testNode\")", want: &[] },
    Page { file: "AEpairBlendTemplate", call: "AEpairBlendTemplate(\"testNode\")", want: &["translateXMode", "translateYMode", "translateZMode", "rotateMode", "rotInterpolation", "currentDriver", "weight", "inTranslate1", "inRotate1", "inTranslate2", "inRotate2"] },
    Page { file: "AEparamDimensionTemplate", call: "AEparamDimensionTemplate(\"testNode\")", want: &[] },
    Page { file: "AEparticleAgeMapperTemplate", call: "AEparticleAgeMapperTemplate(\"testNode\")", want: &["particleLifeSpan", "relativeAge", "timeScale", "foldAtEnd"] },
    Page { file: "AEparticleColorMapperTemplate", call: "AEparticleColorMapperTemplate(\"testNode\")", want: &["particleColor"] },
    Page { file: "AEparticleRelated", call: "AEparticleRelated(\"particle1\")", want: &[] },
    Page { file: "AEparticleTemplate", call: "AEparticleTemplate(\"testNode\")", want: &[] },
    Page { file: "AEpartitionTemplate", call: "AEpartitionTemplate(\"testNode\")", want: &["AEinputNew"] },
    Page { file: "AEphongETemplate", call: "AEphongETemplate(\"testNode\")", want: &["roughness", "highlightSize", "whiteness"] },
    Page { file: "AEphongTemplate", call: "AEphongTemplate(\"testNode\")", want: &["cosinePower"] },
    Page { file: "AEpiTemplate", call: "AEpiTemplate(\"testNode\")", want: &[] },
    Page { file: "AEplanarTrimSurfaceTemplate", call: "AEplanarTrimSurfaceTemplate(\"testNode\")", want: &["AEmultiInputNew", "degree", "keepOutside", "tolerance"] },
    Page { file: "AEplaneTemplate", call: "AEplaneTemplate(\"testNode\")", want: &[] },
    Page { file: "AEpluginShaderTemplate", call: "AEpluginShaderTemplate(\"testNode\")", want: &[] },
    Page { file: "AEplusMinusAverageTemplate", call: "AEplusMinusAverageTemplate(\"testNode\")", want: &["operation", "input1D", "input2D", "input3D"] },
    Page { file: "AEpointEmitterRelated", call: "AEpointEmitterRelated(\"emitter1\")", want: &[] },
    Page { file: "AEpointOnCurveInfoTemplate", call: "AEpointOnCurveInfoTemplate(\"testNode\")", want: &["AEinputNew", "parameter", "turnOnPercentage", "position", "normal", "tangent", "curvatureCenter", "curvatureRadius"] },
];

fn ledger_names() -> Vec<String> {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../parity/mel_procs.tsv"
    ))
    .unwrap();
    let files: Vec<&str> = PAGES.iter().map(|p| p.file).collect();
    text.lines()
        .filter_map(|line| {
            let f: Vec<&str> = line.split('\t').collect();
            (f.len() >= 4 && files.contains(&f[3].trim_end_matches(".mel"))).then(|| f[0].to_string())
        })
        .collect()
}

#[test]
fn every_ledger_procedure_is_defined() {
    let mut c = Core::new();
    for page in PAGES {
        ok(&mut c, &format!("source {};", page.file));
    }
    let names = ledger_names();
    assert_eq!(names.len(), PAGES.len(), "one ledger procedure per page");
    for name in names {
        assert_eq!(ok(&mut c, &format!("exists {name};")), json!(1), "{name}");
    }
}

#[test]
fn every_page_records_its_rows() {
    for page in PAGES {
        let mut c = Core::new();
        ok(&mut c, &format!("source {};", page.file));
        ok(&mut c, "window aeBatchWin; columnLayout aeBatchCol;");
        ok(&mut c, "createNode transform -n testNode;");
        ok(&mut c, page.call);
        let t = aztek_host::script_objects::take_template();
        let items = t;
        for wanted in page.want {
            let found = items.iter().any(|v| {
                v.get("attr").and_then(|x| x.as_str()) == Some(wanted)
                    || v.get("newProc").and_then(|x| x.as_str()).is_some_and(|p| p.starts_with(wanted))
            });
            assert!(found, "{}: missing row {wanted} in {items:?}", page.file);
        }
        if !page.want.is_empty() {
            assert!(!items.is_empty(), "{}: empty page", page.file);
        }
        ok(&mut c, "deleteUI -window aeBatchWin;");
    }
}

fn related_case(file: &str, proc: &str, setup: &str, node: &str) {
    let mut c = Core::new();
    ok(&mut c, &format!("source {file}; {setup}"));
    let result = ok(&mut c, &format!("{proc}(\"{node}\");"));
    let list = result.as_array().unwrap_or_else(|| panic!("{proc} did not return an array"));
    assert!(!list.is_empty(), "{proc}: empty");
    assert!(list.iter().any(|v| v == node), "{proc}: {node} missing from {list:?}");
}

#[test]
fn the_mesh_related_page_lists_the_mesh() {
    related_case("AEmeshRelated", "AEmeshRelated", "polyCube -n mesh1;", "mesh1");
}

#[test]
fn the_solver_related_pages_list_their_object() {
    related_case("AEnClothRelated", "AEnClothRelated", "createNode transform -n mesh1;", "mesh1");
    related_case("AEnComponentRelated", "AEnComponentRelated", "createNode transform -n mesh1;", "mesh1");
    related_case("AEnParticleRelated", "AEnParticleRelated", "createNode transform -n mesh1;", "mesh1");
    related_case("AEnRigidRelated", "AEnRigidRelated", "createNode transform -n mesh1;", "mesh1");
    related_case("AEnucleusRelated", "AEnucleusRelated", "createNode transform -n mesh1;", "mesh1");
}

#[test]
fn the_curve_and_surface_related_pages_list_their_shape() {
    related_case("AEnurbsCurveRelated", "AEnurbsCurveRelated", "createNode transform -n curve1;", "curve1");
    related_case("AEnurbsSurfaceRelated", "AEnurbsSurfaceRelated", "createNode transform -n surface1;", "surface1");
    related_case("AEparticleRelated", "AEparticleRelated", "createNode transform -n particle1;", "particle1");
    related_case("AEpointEmitterRelated", "AEpointEmitterRelated", "createNode transform -n emitter1;", "emitter1");
}

#[test]
fn the_embedded_channel_box_builds_in_a_column() {
    let mut c = Core::new();
    ok(&mut c, "source AEnewComponent; window aeCompWin; columnLayout aeCompCol;");
    ok(&mut c, "AEnewComponent(\"mesh1\");");
    ok(&mut c, "deleteUI -window aeCompWin;");
}

#[test]
fn the_batch_script_runs() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/batch/ae_batch04.mel");
    let args: Vec<String> = ["aztek", "--batch", "--script", path].iter().map(|s| s.to_string()).collect();
    assert_eq!(aztek_host::batch_run(&args), 0);
}
