//! Batch 18 of the single-procedure `others` scripts: each script defines its procedure, and the procedure loads and runs
//! to the point where its domain data is needed.

use aztek_host::Core;
use serde_json::json;

fn ok(c: &mut Core, src: &str) -> serde_json::Value {
    c.mel_checked(src).unwrap_or_else(|e| panic!("{src}: {e}"))
}

struct Case {
    file: &'static str,
    setup: &'static str,
    call: &'static str,
}

const CASES: &[Case] = &[
    Case { file: "polyRotateUVsAboutVertex.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "polyRotateUVsAboutVertex(45.0)" },
    Case { file: "polySelectEdgesPattern.mel", setup: "polyCube -n testCube1; select -r testCube1.e[0] testCube1.e[1];", call: "polySelectEdgesPattern(\"loop\")" },
    Case { file: "polySelectEditOptionsPopup.mel", setup: "window batchWin; menuBarLayout batchBar; menu -label \"M\" batchMenu; setParent -menu batchMenu;", call: "polySelectEditOptionsPopup()" },
    Case { file: "polySelectEditProperties.mel", setup: "window batchWin; columnLayout batchCol;", call: "polySelectEditProperties()" },
    Case { file: "polySelectEditValues.mel", setup: "window batchWin; columnLayout batchCol;", call: "polySelectEditValues(\"testCtx\")" },
    Case { file: "polySelectFacePerimeter.mel", setup: "polyCube -n testCube1; select -r testCube1.f[0] testCube1.f[1];", call: "polySelectFacePerimeter()" },
    Case { file: "polySelectOptionsPopup.mel", setup: "window batchWin; menuBarLayout batchBar; menu -label \"M\" batchMenu; setParent -menu batchMenu;", call: "polySelectOptionsPopup()" },
    Case { file: "polySelectProperties.mel", setup: "window batchWin; columnLayout batchCol;", call: "polySelectProperties()" },
    Case { file: "polySelectValues.mel", setup: "window batchWin; columnLayout batchCol;", call: "polySelectValues(\"testCtx\")" },
    Case { file: "polyShortestPathProperties.mel", setup: "window batchWin; columnLayout batchCol;", call: "polyShortestPathProperties()" },
    Case { file: "polyShortestPathValues.mel", setup: "window batchWin; columnLayout batchCol;", call: "polyShortestPathValues(\"testCtx\")" },
    Case { file: "polySlideEdgeOptionsPopup.mel", setup: "window batchWin; menuBarLayout batchBar; menu -label \"M\" batchMenu; setParent -menu batchMenu;", call: "polySlideEdgeOptionsPopup()" },
    Case { file: "polySlideEdgeProperties.mel", setup: "window batchWin; columnLayout batchCol;", call: "polySlideEdgeProperties()" },
    Case { file: "polySlideEdgeValues.mel", setup: "window batchWin; columnLayout batchCol;", call: "polySlideEdgeValues(\"testCtx\")" },
    Case { file: "polySplit2OptionsPopup.mel", setup: "window batchWin; menuBarLayout batchBar; menu -label \"M\" batchMenu; setParent -menu batchMenu;", call: "polySplit2OptionsPopup()" },
    Case { file: "polySplit2Properties.mel", setup: "window batchWin; columnLayout batchCol;", call: "polySplit2Properties()" },
    Case { file: "polySplitProperties.mel", setup: "window batchWin; columnLayout batchCol;", call: "polySplitProperties()" },
    Case { file: "polySplitTextureUV.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "polySplitTextureUV()" },
    Case { file: "polySplitValues.mel", setup: "window batchWin; columnLayout batchCol;", call: "polySplitValues(\"testCtx\")" },
    Case { file: "polyUVBorderHard.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "polyUVBorderHard()" },
    Case { file: "polyUVCutCtxAction.mel", setup: "", call: "polyUVCutCtxAction(3)" },
    Case { file: "polyUVCutCtxRefineSelConst.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "polyUVCutCtxRefineSelConst(1,\"bo\")" },
    Case { file: "polyUVHardEdgesAutoSeams.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "string $r[] = polyUVHardEdgesAutoSeams(0)" },
    Case { file: "polyUVMakeInstanceCurrent.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "polyUVMakeInstanceCurrent()" },
    Case { file: "polyUVSelectSharedInstances.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "polyUVSelectSharedInstances()" },
    Case { file: "polyUVShareInstances.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "polyUVShareInstances()" },
    Case { file: "polyUnmirrorSmoothProxy.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "polyUnmirrorSmoothProxy(1,0,0,0)" },
    Case { file: "polyVertexNormalEditProperties.mel", setup: "window batchWin; columnLayout batchCol;", call: "polyVertexNormalEditProperties()" },
    Case { file: "polyVertexNormalEditValues.mel", setup: "window batchWin; columnLayout batchCol;", call: "polyVertexNormalEditValues(\"testCtx\")" },
    Case { file: "popFix.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "popFix()" },
    Case { file: "precisionPrompt.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "precisionPrompt(\"\",2,10)" },
    Case { file: "prefsHoldCurrentState.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "prefsHoldCurrentState(\"clear\")" },
    Case { file: "prefsHoldOptionVars.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "prefsHoldOptionVars({\"a\",\"b\"},\"save\")" },
    Case { file: "prepareForLightLinkerCleanup.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "prepareForLightLinkerCleanup()" },
    Case { file: "prepareSurfacesToStitch.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "prepareSurfacesToStitch()" },
    Case { file: "presetSetPressure.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "presetSetPressure(1,2,0.0,1.0)" },
    Case { file: "proxyActivate.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "proxyActivate(\"testRef1\",0)" },
    Case { file: "proxyAdd.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "proxyAdd(\"testRef1\",\"test.ma\",\"tag\")" },
    Case { file: "proxyMultiSwitch.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "proxyMultiSwitch(\"tag\")" },
    Case { file: "proxyRefreshUI.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "proxyRefreshUI()" },
    Case { file: "proxyRemove.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "proxyRemove(\"testRef1\")" },
    Case { file: "proxyResetOptionVars.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "proxyResetOptionVars()" },
    Case { file: "proxySwitch.mel", setup: "", call: "proxySwitch(\"testRef1\")" },
    Case { file: "pruneSearch.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "string $r[] = pruneSearch(\"testCube1\",0,{\"mesh\"})" },
    Case { file: "psdUpdateTextures.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "psdUpdateTextures()" },
    Case { file: "publishAnchorNodes.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "publishAnchorNodes(\"1\",{\"0\",\"0\",\"0\",\"0\"})" },
    Case { file: "quatNodesInitStrings.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "quatNodesInitStrings()" },
    Case { file: "raiseAllWindows.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "raiseAllWindows()" },
    Case { file: "rampLight.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "rampLight()" },
    Case { file: "randomizeFollicles.mel", setup: "createNode follicle -n testFollicle1; select -r testFollicle1;", call: "randomizeFollicles(0.1)" },
    Case { file: "readAnimationScriptNode.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "readAnimationScriptNode()" },
    Case { file: "rearrangeSelection.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "string $r[] = rearrangeSelection({\"testCube1.f[0]\"})" },
    Case { file: "refEdUpdateFilter.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "refEdUpdateFilter()" },
    Case { file: "refObjFeature.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "refObjFeature()" },
    Case { file: "refreshAE.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "refreshAE()" },
    Case { file: "refreshHyperShadeBinsUI.mel", setup: "", call: "refreshHyperShadeBinsUI(\"batchCol\", 0)" },
    Case { file: "refreshIprImage.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "refreshIprImage()" },
    Case { file: "regionSelectKeyProperties.mel", setup: "window batchWin; columnLayout batchCol;", call: "regionSelectKeyProperties()" },
    Case { file: "regionSelectKeyValues.mel", setup: "window batchWin; columnLayout batchCol;", call: "regionSelectKeyValues(\"testCtx\")" },
    Case { file: "registerPluginResource.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "registerPluginResource(\"testPlugin\",\"testString\",\"Test\")" },
    Case { file: "registerRepresentations.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "registerRepresentations()" },
    Case { file: "rememberViewportSettings.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "string $p = rememberViewportSettings(\"Persp View\",\"persp\")" },
    Case { file: "removeAEFilter.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "removeAEFilter(\"testType\")" },
    Case { file: "removeBookmark.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "removeBookmark({}, \"testType\")" },
    Case { file: "removeCurrentLayer.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "removeCurrentLayer()" },
    Case { file: "removeDuplicateNetworks.mel", setup: "", call: "removeDuplicateNetworks({\"testCube1\"})" },
    Case { file: "removeDuplicateShadingNetworks.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "removeDuplicateShadingNetworks(0)" },
    Case { file: "removeDynamicConstraint.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "removeDynamicConstraint(\"all\")" },
    Case { file: "removeEmptyTracks.mel", setup: "window batchWin; columnLayout batchCol; clipEditor testClipEd;", call: "removeEmptyTracks(\"testClipEd\")" },
    Case { file: "removeMaterialSoloing.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "removeMaterialSoloing()" },
    Case { file: "removeMenuItems.mel", setup: "window batchWin; menuBarLayout batchBar; menu -label \"M\" batchMenu; menuItem -label \"A\" itemA; menuItem -label \"B\" itemB; setParent -menu batchMenu;", call: "removeMenuItems(\"itemA\",\"itemB\")" },
    Case { file: "removeOldSceneUI.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "removeOldSceneUI()" },
    Case { file: "removePanelCategory.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "removePanelCategory(\"testCategory\")" },
    Case { file: "removeParticleFromSurfaceFlow.mel", setup: "", call: "removeParticleFromSurfaceFlow(\"testFlow\", \"testParticleShape\")" },
    Case { file: "removeParticlesFromSurfaceFlow.mel", setup: "", call: "removeParticlesFromSurfaceFlow(\"testFlow\")" },
    Case { file: "removeRenderLayerAdjustmentAndUnlock.mel", setup: "", call: "removeRenderLayerAdjustmentAndUnlock(\"testCube1.tx\")" },
    Case { file: "removeShaderInstances.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "removeShaderInstances(\"lambert1\")" },
    Case { file: "removeSharedOutlinerEditor.mel", setup: "window batchWin; columnLayout batchCol; outlinerEditor testOutliner;", call: "string $p = removeSharedOutlinerEditor(\"testOutliner\")" },
    Case { file: "removeToolIcon.mel", setup: "", call: "removeToolIcon(\"testCtx\")" },
    Case { file: "renameTextureViewPanel.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "renameTextureViewPanel()" },
    Case { file: "renderCreateNode.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "string $n = renderCreateNode(\"-asTexture\",\"\",\"file\",\"\",0,0,1,0,0,\"\")" },
    Case { file: "renderLayerCleanup.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "renderLayerCleanup()" },
    Case { file: "renderLayerDisplayName.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "string $n = renderLayerDisplayName(\"defaultRenderLayer\")" },
    Case { file: "renderLayerParent.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "renderLayerParent(\"defaultRenderLayer\",\"testLayer1\")" },
    Case { file: "renderLayerSaveCustomPreset.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "renderLayerSaveCustomPreset(\"defaultRenderLayer\",\"testPreset\")" },
    Case { file: "renderLayerUnparent.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "renderLayerUnparent(\"defaultRenderLayer\",\"testLayer1\")" },
    Case { file: "renderOptions.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "renderOptions()" },
    Case { file: "renderSequenceDefaultAlternateOutputFileLocation.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "string $p = renderSequenceDefaultAlternateOutputFileLocation()" },
    Case { file: "renderSetupLayerMembers.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "string $r[] = renderSetupLayerMembers(0)" },
    Case { file: "renderWindowCaption.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "string $c = renderWindowCaption(\"batch\",0.0)" },
    Case { file: "renderWindowChangeImage.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "renderWindowChangeImage(1)" },
    Case { file: "renderWindowMakeResolutionItem.mel", setup: "window batchWin; menuBarLayout batchBar; menu -label \"M\" batchMenu;", call: "renderWindowMakeResolutionItem(\"batchMenu\",\"modelPanel4\")" },
    Case { file: "renderWithCurrentRenderer.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "string $r = renderWithCurrentRenderer(\"\", \"persp\", {320,240}, 0, 0, \"\")" },
    Case { file: "renderingRelationshipPanelPop.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "renderingRelationshipPanelPop()" },
    Case { file: "reorderLayers.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "reorderLayers(1)" },
    Case { file: "reparameterizeNurbsCurve.mel", setup: "curve -p 0 0 0 -p 1 0 0 -p 2 0 0 -n testCurve1; select -r testCurve1;", call: "reparameterizeNurbsCurve(0.0,1.0)" },
    Case { file: "reparameterizeNurbsSurfaceAlongU.mel", setup: "nurbsPlane -n testSurf1; select -r testSurf1;", call: "reparameterizeNurbsSurfaceAlongU(0.0,1.0)" },
    Case { file: "reparameterizeNurbsSurfaceAlongV.mel", setup: "nurbsPlane -n testSurf1; select -r testSurf1;", call: "reparameterizeNurbsSurfaceAlongV(0.0,1.0)" },
    Case { file: "replaceEditor.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "replaceEditor(\"outliner\",\"print \\\"x\\\"\")" },
    Case { file: "replaceNode.mel", setup: "polyCube -n testCube1; polyCube -n testCube2;", call: "replaceNode(\"testCube1\",\"testCube2\")" },
];

fn ledger_names() -> Vec<(String, String)> {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../parity/mel_procs.tsv"
    ))
    .unwrap();
    let files: Vec<&str> = CASES.iter().map(|c| c.file).collect();
    text.lines()
        .filter_map(|line| {
            let f: Vec<&str> = line.split('\t').collect();
            (f.len() >= 4 && files.contains(&f[3])).then(|| (f[0].to_string(), f[3].to_string()))
        })
        .collect()
}

#[test]
fn every_ledger_procedure_is_defined() {
    let mut c = Core::new();
    for case in CASES {
        ok(&mut c, &format!("source {};", case.file.trim_end_matches(".mel")));
    }
    for (name, file) in ledger_names() {
        assert_eq!(ok(&mut c, &format!("exists {name};")), json!(1), "{file}: {name}");
    }
}

#[test]
fn every_procedure_loads_and_reaches_its_data() {
    let mut failures = Vec::new();
    for case in CASES {
        let mut c = Core::new();
        ok(&mut c, &format!("source {};", case.file.trim_end_matches(".mel")));
        ok(&mut c, "if (`window -exists batchWin`) deleteUI -window batchWin;");
        if !case.setup.is_empty() {
            ok(&mut c, case.setup);
        }
        if let Err(error) = c.mel_checked(case.call) {
            let interface = ["Syntax error", "Cannot find procedure", "invalid flag", "Wrong number of arguments",
                             "Cannot convert data", "scalar operation", "Unknown command"];
            if interface.iter().any(|needle| error.contains(needle)) {
                failures.push(format!("{}: {}: {error}", case.file, case.call));
            }
        }
    }
    assert!(failures.is_empty(), "interface failures:\n{}", failures.join("\n"));
}

#[test]
fn the_option_helpers_keep_their_state() {
    let mut c = Core::new();
    ok(&mut c, "source removeAEFilter; source removePanelCategory; source prefsHoldOptionVars;");
    ok(&mut c, "optionVar -stringValueAppend activeAEShowFilterTypes \"testType\"; optionVar -intValueAppend activeAEShowFilterStates 1;");
    ok(&mut c, "removeAEFilter(\"testType\");");
    assert_eq!(ok(&mut c, "optionVar -arraySize activeAEShowFilterTypes;"), json!(0));
    ok(&mut c, "global string $gCategoryName[] = {\"catA\"}; global string $gCategoryInsertAfter[] = {\"\"}; global string $gCategoryCmd[] = {\"fillA\"};");
    assert_eq!(ok(&mut c, "removePanelCategory(\"catA\");"), json!(1));
    assert_eq!(ok(&mut c, "size($gCategoryName);"), json!(0));
    ok(&mut c, "optionVar -intValue testHeld 7; prefsHoldOptionVars({\"testHeld\"}, \"save\"); optionVar -intValue testHeld 1; prefsHoldOptionVars({\"testHeld\"}, \"restore\");");
    assert_eq!(ok(&mut c, "optionVar -query testHeld;"), json!(7));
}

#[test]
fn the_batch_script_runs() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/batch/others_batch18.mel");
    let args: Vec<String> = ["aztek", "--batch", "--script", path].iter().map(|s| s.to_string()).collect();
    assert_eq!(aztek_host::batch_run(&args), 0);
}
