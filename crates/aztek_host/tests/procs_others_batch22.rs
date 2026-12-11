//! Batch 22 of the single-procedure `others` scripts: each script defines its procedure, and the procedure loads and runs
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
    Case { file: "toggleClipOffset.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "toggleClipOffset(\"1\", {\"0\",\"0\",\"0\"})" },
    Case { file: "toggleHikFKskeleton.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "toggleHikFKskeleton()" },
    Case { file: "toggleMainWindowComponents.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "toggleMainWindowComponents()" },
    Case { file: "toggleMaterialMapping.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "toggleMaterialMapping(1)" },
    Case { file: "toggleMenuBarsInAllPanels.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "toggleMenuBarsInAllPanels(1)" },
    Case { file: "toggleModelEditorBarsInAllPanels.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "toggleModelEditorBarsInAllPanels(1)" },
    Case { file: "toggleVisibilityAndKeepSelection.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "toggleVisibilityAndKeepSelection(1)" },
    Case { file: "trackProperties.mel", setup: "window batchWin; columnLayout batchCol; polyCube -n testCube1; select -r testCube1;", call: "trackProperties()" },
    Case { file: "trackValues.mel", setup: "window batchWin; columnLayout batchCol;", call: "trackValues(\"testCtx\")" },
    Case { file: "transferToLayer.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "transferToLayer()" },
    Case { file: "translateFilterScript.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "translateFilterScript(\"testCube1\",\"translateX\")" },
    Case { file: "translateMarkingMenuImpl.mel", setup: "window batchWin; menuBarLayout batchBar; menu -label \"M\" batchMenu; setParent -menu batchMenu;", call: "translateMarkingMenuImpl()" },
    Case { file: "transplantHair.mel", setup: "createNode hairSystem -n testHair1; select -r testHair1;", call: "transplantHair(0,0)" },
    Case { file: "trimHistoryAttributes.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "trimHistoryAttributes(\"\",\"\")" },
    Case { file: "trimHistoryReset.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "string $v = trimHistoryReset(\"\",\"\",\"\")" },
    Case { file: "trimToolScript.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "string $v = trimToolScript(4)" },
    Case { file: "trimValues.mel", setup: "window batchWin; columnLayout batchCol;", call: "trimValues(\"testCtx\")" },
    Case { file: "tumbleProperties.mel", setup: "window batchWin; columnLayout batchCol; polyCube -n testCube1; select -r testCube1;", call: "tumbleProperties()" },
    Case { file: "tumbleValues.mel", setup: "window batchWin; columnLayout batchCol;", call: "tumbleValues(\"testCtx\")" },
    Case { file: "turnOnAllRayTracing.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "turnOnAllRayTracing(1)" },
    Case { file: "turnTextureIntoLayeredTexture.mel", setup: "shadingNode -asTexture file -n testTex1;", call: "turnTextureIntoLayeredTexture(\"testTex1\")" },
    Case { file: "twoPointArcProperties.mel", setup: "window batchWin; columnLayout batchCol;", call: "twoPointArcProperties()" },
    Case { file: "twoPointArcValues.mel", setup: "window batchWin; columnLayout batchCol;", call: "twoPointArcValues(\"testCtx\")" },
    Case { file: "typeCreateText.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "typeCreateText()" },
    Case { file: "typeTRSToolOptionsPopup.mel", setup: "window batchWin; menuBarLayout batchBar; menu -label \"M\" batchMenu; setParent -menu batchMenu; polyCube -n testCube1; select -r testCube1;", call: "typeTRSToolOptionsPopup()" },
    Case { file: "typeToolInitStrings.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "typeToolInitStrings()" },
    Case { file: "typeUninitPlugin.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "typeUninitPlugin()" },
    Case { file: "ufeMenuProc.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "ufeMenuProc(\"batchMenu\",\"\",\"\")" },
    Case { file: "uiPrefWnd.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "uiPrefWnd()" },
    Case { file: "unLocalizedUIComponentLabel.mel", setup: "window batchWin; columnLayout batchCol;", call: "string $v = unLocalizedUIComponentLabel(\"Persp View\")" },
    Case { file: "unconvert.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "string $v = unconvert(\"test.ma\")" },
    Case { file: "unfold3DPluginInitStrings.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "unfold3DPluginInitStrings()" },
    Case { file: "uniqueCacheName.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "string $v = uniqueCacheName(\"testCube1\",\".mc\")" },
    Case { file: "unloadRenderLayerFilters.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "unloadRenderLayerFilters()" },
    Case { file: "unlocalizedFactoryWorkspaceLabel.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "string $v = unlocalizedFactoryWorkspaceLabel(\"Persp View\")" },
    Case { file: "unlocalizedPanelLabel.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "string $v = unlocalizedPanelLabel(\"Persp View\")" },
    Case { file: "untrimPreset.mel", setup: "window batchWin; columnLayout batchCol; polyCube -n testCube1; select -r testCube1;", call: "untrimPreset(1,1,0,0)" },
    Case { file: "untrimSetOptionVars.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "untrimSetOptionVars(1)" },
    Case { file: "unusedClips.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "unusedClips()" },
    Case { file: "unusedPoseInterpolatorId.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "int $v = unusedPoseInterpolatorId()" },
    Case { file: "unusedPoses.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "unusedPoses()" },
    Case { file: "updateAEshowAllButton.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "updateAEshowAllButton()" },
    Case { file: "updateBlendShapeEditHUD.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "updateBlendShapeEditHUD()" },
    Case { file: "updateCacheSegmentAtCurrentTime.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "updateCacheSegmentAtCurrentTime(\"testCache\", \"seg\")" },
    Case { file: "updateCutViewVisibility.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "updateCutViewVisibility()" },
    Case { file: "updateDefaultOutlinerState.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "updateDefaultOutlinerState()" },
    Case { file: "updateFileNodeSwatch.mel", setup: "shadingNode -asTexture file -n testTex1;", call: "updateFileNodeSwatch(\"testTex1\")" },
    Case { file: "updateFileTextures.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "updateFileTextures(\"/tmp/test.png\")" },
    Case { file: "updateHyperShadeBinList.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "updateHyperShadeBinList()" },
    Case { file: "updateIKFKState.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "updateIKFKState()" },
    Case { file: "updateLayerManagerPopup.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "updateLayerManagerPopup()" },
    Case { file: "updateLayerStates.mel", setup: "", call: "updateLayerStates(\"ui\", 1)" },
    Case { file: "updateLayerUI.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "updateLayerUI()" },
    Case { file: "updateMotionTrail.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "updateMotionTrail()" },
    Case { file: "updateOptionsState.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "updateOptionsState(\"testEditor\")" },
    Case { file: "updatePanelLayoutFromCurrent.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "updatePanelLayoutFromCurrent(\"Persp View\")" },
    Case { file: "updatePartitionNameWidget.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "updatePartitionNameWidget()" },
    Case { file: "updatePrefsMenu.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "updatePrefsMenu()" },
    Case { file: "updateRenderOverride.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "updateRenderOverride()" },
    Case { file: "updateWorldViewEditors.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "updateWorldViewEditors()" },
    Case { file: "useBookmark.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "useBookmark(\"testEditor\",\"testBookmark\",1)" },
    Case { file: "useTextureAlphasForTransparency.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "useTextureAlphasForTransparency()" },
    Case { file: "uvSetMakeSelectCmd.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "string $v[] = uvSetMakeSelectCmd()" },
    Case { file: "validAttrForCurrentPreset.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "int $v = validAttrForCurrentPreset(\"translateX\")" },
    Case { file: "validNodeTypeAttrForCurrentPreset.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "int $v = validNodeTypeAttrForCurrentPreset(\"transform\",\"translateX\")" },
    Case { file: "validateShelfName.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "int $v = validateShelfName(\"testShelf\")" },
    Case { file: "verifyWorkspaceFileRule.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "verifyWorkspaceFileRule(\"testRule\",\"test/location\")" },
    Case { file: "visorRemoveDiskFolder.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "visorRemoveDiskFolder(\"visor1\",\"testFolder\")" },
    Case { file: "walkProperties.mel", setup: "window batchWin; columnLayout batchCol; polyCube -n testCube1; select -r testCube1;", call: "walkProperties()" },
    Case { file: "walkValues.mel", setup: "window batchWin; columnLayout batchCol;", call: "walkValues(\"testCtx\")" },
    Case { file: "warnIfOutputCurvesSelected.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "int $v = warnIfOutputCurvesSelected(0)" },
    Case { file: "webTutorialNotify.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "webTutorialNotify(\"http://example.com\",\"\",\"\")" },
    Case { file: "wireProperties.mel", setup: "window batchWin; columnLayout batchCol; polyCube -n testCube1; select -r testCube1;", call: "wireProperties()" },
    Case { file: "wireValues.mel", setup: "window batchWin; columnLayout batchCol;", call: "wireValues(\"testCtx\")" },
    Case { file: "wrinkleValues.mel", setup: "window batchWin; columnLayout batchCol;", call: "wrinkleValues(\"testCtx\")" },
    Case { file: "writeAnimationScriptNode.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "writeAnimationScriptNode()" },
    Case { file: "writeIntoSegmentedCache.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "writeIntoSegmentedCache()" },
    Case { file: "xformManipulatorOptionsPopup.mel", setup: "window batchWin; menuBarLayout batchBar; menu -label \"M\" batchMenu; setParent -menu batchMenu;", call: "xformManipulatorOptionsPopup()" },
    Case { file: "xyzRotation.mel", setup: "polyCube -n testCube1; select -r testCube1;", call: "float $r[] = {}; xyzRotation(45.0, {0.0,1.0,0.0}, $r)" },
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
fn the_pure_helpers_answer() {
    let mut c = Core::new();
    ok(&mut c, "source translateFilterScript; source xyzRotation; source validNodeTypeAttrForCurrentPreset; source unlocalizedPanelLabel;");
    assert_eq!(ok(&mut c, "translateFilterScript(\"n\", \"translateX\");"), json!(1));
    assert_eq!(ok(&mut c, "translateFilterScript(\"n\", \"scaleX\");"), json!(0));
    assert_eq!(ok(&mut c, "validNodeTypeAttrForCurrentPreset(\"transform\", \"translateX\");"), json!(1));
    ok(&mut c, "float $r[] = {}; xyzRotation(90.0, {0.0, 1.0, 0.0}, $r);");
    let rot = ok(&mut c, "$r;");
    assert!(rot.as_array().is_some_and(|a| a.len() == 3));
}

#[test]
fn the_batch_script_runs() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/batch/others_batch22.mel");
    let args: Vec<String> = ["aztek", "--batch", "--script", path].iter().map(|s| s.to_string()).collect();
    assert_eq!(aztek_host::batch_run(&args), 0);
}
