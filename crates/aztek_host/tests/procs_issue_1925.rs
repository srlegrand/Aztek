//! Issue 1925: the multi-procedure files batch 34 — the option boxes for rotating UVs about a vertex, UV snap
//! points and stitching, prelight, soft edge, random follicles, relax initial state, resolve interpenetration,
//! contiguous edges, NURBS borders, select similar, LOD setup, smooth hair curves, and the graph editor buffer,
//! results and stacked curve displays.

use aztek_host::Core;
use serde_json::Value;

fn ok(c: &mut Core, src: &str) -> Value {
    c.mel_checked(src).unwrap_or_else(|e| panic!("{src}: {e}"))
}

fn int(c: &mut Core, src: &str) -> i64 {
    ok(c, src)
        .as_i64()
        .unwrap_or_else(|| panic!("{src} is not an int"))
}

fn text(c: &mut Core, src: &str) -> String {
    ok(c, src)
        .as_str()
        .unwrap_or_else(|| panic!("{src} is not a string"))
        .to_string()
}

fn rows() -> Vec<String> {
    include_str!("../../../parity/mel_procs.tsv")
        .lines()
        .filter(|l| l.contains("procs_issue_1925.rs"))
        .map(str::to_owned)
        .collect()
}

#[test]
fn every_row_is_done_and_its_procedure_exists() {
    let rows = rows();
    assert_eq!(rows.len(), 48, "the batch ledger rows");
    let mut c = Core::new();
    for row in &rows {
        let f: Vec<&str> = row.split('\t').collect();
        assert_eq!(f[4], "done", "{}: status", f[0]);
        ok(
            &mut c,
            &format!("source \"{}\";", f[3].trim_end_matches(".mel")),
        );
        assert_eq!(int(&mut c, &format!("exists {};", f[0])), 1, "{}", f[0]);
    }
}

#[test]
fn the_generic_polygon_and_animation_boxes_run() {
    let mut c = Core::new();
    let boxes = [
        (
            "performPolyRotateUVsAboutVertex",
            "performPolyRotateUVsAboutVertexSetup",
            "performPolyRotateUVsAboutVertexCallback",
            "performPolyRotateUVsAboutVertex",
            "polyRotateUVs",
        ),
        (
            "performPolyUVSnapPoints",
            "UVSnapPointsSetup",
            "UVSnapPointsCallback",
            "performPolyUVSnapPoints",
            "UVSnapPoints",
        ),
        (
            "performPolyUVStitchTogether",
            "UVStitchTogetherSetup",
            "UVStitchTogetherCallback",
            "performPolyUVStitchTogether",
            "UVStitchTogether",
        ),
        (
            "performPrelight",
            "performPrelightSetup",
            "performPrelightCallback",
            "performPrelight",
            "polyPrelight",
        ),
        (
            "performQuadDrawSoftEdge",
            "performQuadDrawSoftEdgeSetup",
            "performQuadDrawSoftEdgeCallback",
            "performQuadDrawSoftEdge",
            "quadDrawSoftEdge",
        ),
        (
            "performRandomizeFollicles",
            "performRandomizeFolliclesSetup",
            "performRandomizeFolliclesCallback",
            "performRandomizeFollicles",
            "randomizeFollicles",
        ),
        (
            "performRelaxInitialState",
            "performRelaxInitialStateSetup",
            "performRelaxInitialStateCallback",
            "performRelaxInitialState",
            "relaxInitialState",
        ),
        (
            "performResolveInterpenetration",
            "performResolveInterpenetrationSetup",
            "performResolveInterpenetrationCallback",
            "performResolveInterpenetration",
            "resolveInterpenetration",
        ),
        (
            "performSelContiguousEdges",
            "performSelContiguousEdgesSetup",
            "performSelContiguousEdgesCallback",
            "performSelContiguousEdges",
            "selContiguousEdges",
        ),
        (
            "performSelectNurbsBorder",
            "performSelectNurbsBorderSetup",
            "performSelectNurbsBorderCallback",
            "performSelectNurbsBorder",
            "selectNurbsBorder",
        ),
        (
            "performSelectSimilar",
            "selectSimilarSetup",
            "selectSimilarCallback",
            "performSelectSimilar",
            "selectSimilar",
        ),
        (
            "performSetupLod",
            "setupLodSetup",
            "setupLodCallback",
            "performSetupLod",
            "setupLod",
        ),
        (
            "performSmoothHairCurves",
            "performSmoothHairCurvesSetup",
            "performSmoothHairCurvesCallback",
            "performSmoothHairCurves",
            "smoothHairCurves",
        ),
    ];
    for (file, _, _, _, _) in boxes {
        ok(&mut c, &format!("source \"{file}\";"));
    }
    ok(
        &mut c,
        "window polyBoxWin1925; columnLayout polyBoxCol1925;",
    );
    for (_, setup, callback, perform, optbase) in boxes {
        ok(&mut c, &format!("{setup}(\"polyBoxCol1925\", 1);"));
        ok(&mut c, &format!("{callback}(\"polyBoxCol1925\", 1);"));
        let result = text(&mut c, &format!("{perform}(3);"));
        assert!(result.contains("allSelected="), "{perform}: {result}");
        assert_eq!(
            int(&mut c, &format!("optionVar -query {optbase}AllSelected;")),
            1
        );
    }
}

#[test]
fn the_graph_editor_curve_boxes_run() {
    let mut c = Core::new();
    let boxes = [
        (
            "performShowBufferCurves",
            "bufferCurvesSetup",
            "bufferCurvesCallback",
            "performShowBufferCurves",
            "bufferCurves",
        ),
        (
            "performShowResults",
            "resultsSetup",
            "resultsCallback",
            "performShowResults",
            "results",
        ),
        (
            "performStackedCurves",
            "stackedCurvesSetup",
            "stackedCurvesCallback",
            "performStackedCurves",
            "stackedCurves",
        ),
    ];
    for (file, _, _, _, _) in boxes {
        ok(&mut c, &format!("source \"{file}\";"));
    }
    ok(
        &mut c,
        "window graphBoxWin1925; columnLayout graphBoxCol1925;",
    );
    for (_, setup, callback, perform, base) in boxes {
        ok(&mut c, &format!("{setup}(\"graphBoxCol1925\", 1);"));
        ok(
            &mut c,
            &format!("{callback}(\"graphBoxCol1925\", 1, \"graphEditor1GraphEd\");"),
        );
        let result = text(&mut c, &format!("{perform}(3, \"graphEditor1GraphEd\");"));
        assert!(
            result.contains("graphEd=graphEditor1GraphEd"),
            "{perform}: {result}"
        );
        assert_eq!(
            text(&mut c, &format!("{base}Widgets(\"\");")),
            format!("{base}Layout")
        );
        assert!(
            text(&mut c, &format!("{base}Options(\"graphEditor1GraphEd\");"))
                .contains("allSelected=")
        );
    }
}

#[test]
fn batch_check() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/batch/issue_1925.mel");
    let args: Vec<String> = ["aztek", "--batch", "--script", path]
        .iter()
        .map(|s| s.to_string())
        .collect();
    assert_eq!(aztek_host::batch_run(&args), 0);
}
