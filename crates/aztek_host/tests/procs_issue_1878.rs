//! Issue 1878: the single-procedure files batch.

use aztek_host::Core;
use serde_json::Value;

fn ok(c: &mut Core, src: &str) -> Value {
    c.mel_checked(src).unwrap_or_else(|e| panic!("{src}: {e}"))
}

fn int(c: &mut Core, src: &str) -> i64 {
    ok(c, src).as_i64().unwrap_or_else(|| panic!("{src} is not an int"))
}

#[test]
fn every_file_sources_and_defines_its_procedure() {
    let mut c = Core::new();
    let mut missing = Vec::new();
    ok(&mut c, "source bezierPatches;");
    if int(&mut c, "exists bezierPatches;") != 1 { missing.push("bezierPatches: bezierPatches"); }
    ok(&mut c, "source binNameExistsInHyperShadeBinList;");
    if int(&mut c, "exists binNameExistsInHyperShadeBinList;") != 1 { missing.push("binNameExistsInHyperShadeBinList: binNameExistsInHyperShadeBinList"); }
    ok(&mut c, "source birailHistoryLink;");
    if int(&mut c, "exists birailHistoryLink;") != 1 { missing.push("birailHistoryLink: birailHistoryLink"); }
    ok(&mut c, "source birailPreset;");
    if int(&mut c, "exists birailPreset;") != 1 { missing.push("birailPreset: birailPreset"); }
    ok(&mut c, "source blendGraphEdit;");
    if int(&mut c, "exists blendGraphEdit;") != 1 { missing.push("blendGraphEdit: blendGraphEdit"); }
    ok(&mut c, "source blendHistoryAttributes;");
    if int(&mut c, "exists blendHistoryAttributes;") != 1 { missing.push("blendHistoryAttributes: blendHistoryAttributes"); }
    ok(&mut c, "source blendHistoryLink;");
    if int(&mut c, "exists blendHistoryLink;") != 1 { missing.push("blendHistoryLink: blendHistoryLink"); }
    ok(&mut c, "source blendHistoryReset;");
    if int(&mut c, "exists blendHistoryReset;") != 1 { missing.push("blendHistoryReset: blendHistoryReset"); }
    ok(&mut c, "source blendProperties;");
    if int(&mut c, "exists blendProperties;") != 1 { missing.push("blendProperties: blendProperties"); }
    ok(&mut c, "source blendShapeAddBaseTarget;");
    if int(&mut c, "exists blendShapeAddBaseTarget;") != 1 { missing.push("blendShapeAddBaseTarget: blendShapeAddBaseTarget"); }
    ok(&mut c, "source blendShapeChangeInBetweenWeight;");
    if int(&mut c, "exists doBlendShapeAddInBetweenTargetWithSpecifiedBaseAndTarget;") != 1 { missing.push("blendShapeChangeInBetweenWeight: doBlendShapeAddInBetweenTargetWithSpecifiedBaseAndTarget"); }
    ok(&mut c, "source blendShapeCreateEmptyDirectory;");
    if int(&mut c, "exists blendShapeCreateEmptyDirectory;") != 1 { missing.push("blendShapeCreateEmptyDirectory: blendShapeCreateEmptyDirectory"); }
    ok(&mut c, "source blendShapeCreateGroupForSelected;");
    if int(&mut c, "exists blendShapeCreateGroupForSelected;") != 1 { missing.push("blendShapeCreateGroupForSelected: blendShapeCreateGroupForSelected"); }
    ok(&mut c, "source blendShapeDeleteCurveWindow;");
    if int(&mut c, "exists blendShapeDeleteCurveWindow;") != 1 { missing.push("blendShapeDeleteCurveWindow: blendShapeDeleteCurveWindow"); }
    ok(&mut c, "source blendShapeDeleteTarget;");
    if int(&mut c, "exists blendShapeDeleteTarget;") != 1 { missing.push("blendShapeDeleteTarget: blendShapeDeleteTarget"); }
    ok(&mut c, "source blendShapeDeleteTargetGroup;");
    if int(&mut c, "exists blendShapeDeleteTargetGroup;") != 1 { missing.push("blendShapeDeleteTargetGroup: blendShapeDeleteTargetGroup"); }
    ok(&mut c, "source blendShapeDuplicateTarget;");
    if int(&mut c, "exists blendShapeDuplicateIBTarget;") != 1 { missing.push("blendShapeDuplicateTarget: blendShapeDuplicateIBTarget"); }
    ok(&mut c, "source blendShapeEditorDuplicateTargets;");
    if int(&mut c, "exists blendShapeEditorDuplicateTargets;") != 1 { missing.push("blendShapeEditorDuplicateTargets: blendShapeEditorDuplicateTargets"); }
    ok(&mut c, "source blendShapeEditorMergeTarget;");
    if int(&mut c, "exists blendShapeEditorMergeTarget;") != 1 { missing.push("blendShapeEditorMergeTarget: blendShapeEditorMergeTarget"); }
    ok(&mut c, "source blendShapeExportShapes;");
    if int(&mut c, "exists blendShapeExportShapes;") != 1 { missing.push("blendShapeExportShapes: blendShapeExportShapes"); }
    ok(&mut c, "source blendShapeGetNodeNameById;");
    if int(&mut c, "exists blendShapeGetNodeNameById;") != 1 { missing.push("blendShapeGetNodeNameById: blendShapeGetNodeNameById"); }
    ok(&mut c, "source blendShapeGetTopoSymmetryEdge;");
    if int(&mut c, "exists blendShapeGetTopoSymmetryEdge;") != 1 { missing.push("blendShapeGetTopoSymmetryEdge: blendShapeGetTopoSymmetryEdge"); }
    ok(&mut c, "source blendShapeImportShapes;");
    if int(&mut c, "exists blendShapeImportShapes;") != 1 { missing.push("blendShapeImportShapes: blendShapeImportShapes"); }
    ok(&mut c, "source blendShapeIsVisible;");
    if int(&mut c, "exists blendShapeIsVisible;") != 1 { missing.push("blendShapeIsVisible: blendShapeIsVisible"); }
    ok(&mut c, "source blendShapeRenameTargetDirectoryAlias;");
    if int(&mut c, "exists blendShapeRenameTargetDirectoryAlias;") != 1 { missing.push("blendShapeRenameTargetDirectoryAlias: blendShapeRenameTargetDirectoryAlias"); }
    ok(&mut c, "source blendShapeResetInterpolationCurve;");
    if int(&mut c, "exists blendShapeResetInterpolationCurve;") != 1 { missing.push("blendShapeResetInterpolationCurve: blendShapeResetInterpolationCurve"); }
    ok(&mut c, "source blendShapeTargetDirectoryIndexFromName;");
    if int(&mut c, "exists blendShapeTargetDirectoryIndexFromName;") != 1 { missing.push("blendShapeTargetDirectoryIndexFromName: blendShapeTargetDirectoryIndexFromName"); }
    ok(&mut c, "source blendShapeTargetDirectoryNameFromIndex;");
    if int(&mut c, "exists blendShapeTargetDirectoryNameFromIndex;") != 1 { missing.push("blendShapeTargetDirectoryNameFromIndex: blendShapeTargetDirectoryNameFromIndex"); }
    ok(&mut c, "source blendShapeTargetFromDirectory;");
    if int(&mut c, "exists blendShapeTargetFromDirectory;") != 1 { missing.push("blendShapeTargetFromDirectory: blendShapeTargetFromDirectory"); }
    ok(&mut c, "source blendShapeTargetGetCombinationShape;");
    if int(&mut c, "exists blendShapeTargetGetCombinationShape;") != 1 { missing.push("blendShapeTargetGetCombinationShape: blendShapeTargetGetCombinationShape"); }
    ok(&mut c, "source blendShapeTargetIsVisible;");
    if int(&mut c, "exists blendShapeTargetIsVisible;") != 1 { missing.push("blendShapeTargetIsVisible: blendShapeTargetIsVisible"); }
    ok(&mut c, "source blendShapeTargetMove;");
    if int(&mut c, "exists blendShapeTargetMove;") != 1 { missing.push("blendShapeTargetMove: blendShapeTargetMove"); }
    ok(&mut c, "source blendShapeToggleVisibility;");
    if int(&mut c, "exists blendShapeToggleVisibility;") != 1 { missing.push("blendShapeToggleVisibility: blendShapeToggleVisibility"); }
    ok(&mut c, "source blendShapeUnusedTargetDirectoryIndex;");
    if int(&mut c, "exists blendShapeUnusedTargetDirectoryIndex;") != 1 { missing.push("blendShapeUnusedTargetDirectoryIndex: blendShapeUnusedTargetDirectoryIndex"); }
    ok(&mut c, "source blendToolScript;");
    if int(&mut c, "exists blendToolScript;") != 1 { missing.push("blendToolScript: blendToolScript"); }
    ok(&mut c, "source blendValues;");
    if int(&mut c, "exists blendValues;") != 1 { missing.push("blendValues: blendValues"); }
    ok(&mut c, "source botifyAll;");
    if int(&mut c, "exists botifyAll;") != 1 { missing.push("botifyAll: botifyAll"); }
    ok(&mut c, "source boxZoomProperties;");
    if int(&mut c, "exists boxZoomProperties;") != 1 { missing.push("boxZoomProperties: boxZoomProperties"); }
    ok(&mut c, "source boxZoomValues;");
    if int(&mut c, "exists boxZoomValues;") != 1 { missing.push("boxZoomValues: boxZoomValues"); }
    ok(&mut c, "source bpCreateProperties;");
    if int(&mut c, "exists bpCreateProperties;") != 1 { missing.push("bpCreateProperties: bpCreateProperties"); }
    ok(&mut c, "source bpDrawOptionsPopup;");
    if int(&mut c, "exists bpDrawOptionsPopup;") != 1 { missing.push("bpDrawOptionsPopup: bpDrawOptionsPopup"); }
    ok(&mut c, "source bpDrawProperties;");
    if int(&mut c, "exists bpDrawProperties;") != 1 { missing.push("bpDrawProperties: bpDrawProperties"); }
    ok(&mut c, "source bpDrawValues;");
    if int(&mut c, "exists bpDrawValues;") != 1 { missing.push("bpDrawValues: bpDrawValues"); }
    ok(&mut c, "source bpTransformProperties;");
    if int(&mut c, "exists bpTransformProperties;") != 1 { missing.push("bpTransformProperties: bpTransformProperties"); }
    ok(&mut c, "source bpTransformValues;");
    if int(&mut c, "exists bpTransformValues;") != 1 { missing.push("bpTransformValues: bpTransformValues"); }
    ok(&mut c, "source breakRigidBodyConnections;");
    if int(&mut c, "exists breakRigidBodyConnections;") != 1 { missing.push("breakRigidBodyConnections: breakRigidBodyConnections"); }
    ok(&mut c, "source breakSymmetry;");
    if int(&mut c, "exists breakSymmetry;") != 1 { missing.push("breakSymmetry: breakSymmetry"); }
    ok(&mut c, "source breakTangentToolScript;");
    if int(&mut c, "exists breakTangentToolScript;") != 1 { missing.push("breakTangentToolScript: breakTangentToolScript"); }
    ok(&mut c, "source bsplineToBezier;");
    if int(&mut c, "exists bsplineToBezier;") != 1 { missing.push("bsplineToBezier: bsplineToBezier"); }
    ok(&mut c, "source buildCameraBookmarkMenu;");
    if int(&mut c, "exists buildCameraBookmarkMenu;") != 1 { missing.push("buildCameraBookmarkMenu: buildCameraBookmarkMenu"); }
    ok(&mut c, "source buildConvertMM;");
    if int(&mut c, "exists buildConvertMM;") != 1 { missing.push("buildConvertMM: buildConvertMM"); }
    ok(&mut c, "source buildCopyUVsToUVSetMenu;");
    if int(&mut c, "exists buildCopyUVsToUVSetMenu;") != 1 { missing.push("buildCopyUVsToUVSetMenu: buildCopyUVsToUVSetMenu"); }
    ok(&mut c, "source buildDefaultSceneUI;");
    if int(&mut c, "exists buildDefaultSceneUI;") != 1 { missing.push("buildDefaultSceneUI: buildDefaultSceneUI"); }
    ok(&mut c, "source buildHypergraphFilePopupMenuItems;");
    if int(&mut c, "exists buildHypergraphFilePopupMenuItems;") != 1 { missing.push("buildHypergraphFilePopupMenuItems: buildHypergraphFilePopupMenuItems"); }
    ok(&mut c, "source buildHypergraphNodePopupMenuItems;");
    if int(&mut c, "exists buildHypergraphNodePopupMenuItems;") != 1 { missing.push("buildHypergraphNodePopupMenuItems: buildHypergraphNodePopupMenuItems"); }
    ok(&mut c, "source buildMaskSettingMenu;");
    if int(&mut c, "exists buildMaskSettingMenu;") != 1 { missing.push("buildMaskSettingMenu: buildMaskSettingMenu"); }
    ok(&mut c, "source buildMaterialRemoveOverrideMenu;");
    if int(&mut c, "exists buildMaterialRemoveOverrideMenu;") != 1 { missing.push("buildMaterialRemoveOverrideMenu: buildMaterialRemoveOverrideMenu"); }
    ok(&mut c, "source buildNewSceneUI;");
    if int(&mut c, "exists buildNewSceneUI;") != 1 { missing.push("buildNewSceneUI: buildNewSceneUI"); }
    ok(&mut c, "source buildObjectMenuItemsNow;");
    if int(&mut c, "exists buildObjectMenuItemsNow;") != 1 { missing.push("buildObjectMenuItemsNow: buildObjectMenuItemsNow"); }
    ok(&mut c, "source buildOrthoLookthruMenu;");
    if int(&mut c, "exists buildOrthoLookthruMenu;") != 1 { missing.push("buildOrthoLookthruMenu: buildOrthoLookthruMenu"); }
    ok(&mut c, "source buildPerspLookthruMenu;");
    if int(&mut c, "exists buildPerspLookthruMenu;") != 1 { missing.push("buildPerspLookthruMenu: buildPerspLookthruMenu"); }
    ok(&mut c, "source buildPreferenceMenu;");
    if int(&mut c, "exists buildPreferenceMenu;") != 1 { missing.push("buildPreferenceMenu: buildPreferenceMenu"); }
    ok(&mut c, "source buildRestoreCmd;");
    if int(&mut c, "exists buildRestoreCmd;") != 1 { missing.push("buildRestoreCmd: buildRestoreCmd"); }
    ok(&mut c, "source buildRotateMM;");
    if int(&mut c, "exists buildRotateMM;") != 1 { missing.push("buildRotateMM: buildRotateMM"); }
    ok(&mut c, "source buildScaleMM;");
    if int(&mut c, "exists buildScaleMM;") != 1 { missing.push("buildScaleMM: buildScaleMM"); }
    ok(&mut c, "source buildSelectMM;");
    if int(&mut c, "exists buildSelectMM;") != 1 { missing.push("buildSelectMM: buildSelectMM"); }
    ok(&mut c, "source buildSelectMenu;");
    if int(&mut c, "exists buildSelectMenu;") != 1 { missing.push("buildSelectMenu: buildSelectMenu"); }
    ok(&mut c, "source buildSetCharacterMenu;");
    if int(&mut c, "exists buildSetCharacterMenu;") != 1 { missing.push("buildSetCharacterMenu: buildSetCharacterMenu"); }
    ok(&mut c, "source buildStereoCameraSetLookthruMenu;");
    if int(&mut c, "exists buildStereoCameraSetLookthruMenu;") != 1 { missing.push("buildStereoCameraSetLookthruMenu: buildStereoCameraSetLookthruMenu"); }
    ok(&mut c, "source buildTexSelConstMenu;");
    if int(&mut c, "exists buildTexSelConstMenu;") != 1 { missing.push("buildTexSelConstMenu: buildTexSelConstMenu"); }
    ok(&mut c, "source buildTexTranConstMenu;");
    if int(&mut c, "exists buildTexTranConstMenu;") != 1 { missing.push("buildTexTranConstMenu: buildTexTranConstMenu"); }
    ok(&mut c, "source buildToolOptionsMM;");
    if int(&mut c, "exists buildToolOptionsMM;") != 1 { missing.push("buildToolOptionsMM: buildToolOptionsMM"); }
    ok(&mut c, "source buildTranslateMM;");
    if int(&mut c, "exists buildTranslateMM;") != 1 { missing.push("buildTranslateMM: buildTranslateMM"); }
    ok(&mut c, "source buildXYZRotMM;");
    if int(&mut c, "exists buildXYZRotMM;") != 1 { missing.push("buildXYZRotMM: buildXYZRotMM"); }
    ok(&mut c, "source buildXYZScaleMM;");
    if int(&mut c, "exists buildXYZScaleMM;") != 1 { missing.push("buildXYZScaleMM: buildXYZScaleMM"); }
    ok(&mut c, "source buildXYZTransMM;");
    if int(&mut c, "exists buildXYZTransMM;") != 1 { missing.push("buildXYZTransMM: buildXYZTransMM"); }
    ok(&mut c, "source bulletInitStrings;");
    if int(&mut c, "exists bulletInitStrings;") != 1 { missing.push("bulletInitStrings: bulletInitStrings"); }
    ok(&mut c, "source cacheClipWeightGraph;");
    if int(&mut c, "exists cacheClipWeightGraph;") != 1 { missing.push("cacheClipWeightGraph: cacheClipWeightGraph"); }
    ok(&mut c, "source cacheControl;");
    if int(&mut c, "exists cacheControl;") != 1 { missing.push("cacheControl: cacheControl"); }
    ok(&mut c, "source cacheDelete;");
    if int(&mut c, "exists cacheDelete;") != 1 { missing.push("cacheDelete: cacheDelete"); }
    ok(&mut c, "source cacheGetCurrentDir;");
    if int(&mut c, "exists cacheGetCurrentDir;") != 1 { missing.push("cacheGetCurrentDir: cacheGetCurrentDir"); }
    ok(&mut c, "source cacheReplaceNotAdd;");
    if int(&mut c, "exists cacheReplaceNotAdd;") != 1 { missing.push("cacheReplaceNotAdd: cacheReplaceNotAdd"); }
    ok(&mut c, "source cacheTimeRangeOptions;");
    if int(&mut c, "exists cacheTimeRangeOptions;") != 1 { missing.push("cacheTimeRangeOptions: cacheTimeRangeOptions"); }
    ok(&mut c, "source cameraMakeNode;");
    if int(&mut c, "exists cameraMakeNode;") != 1 { missing.push("cameraMakeNode: cameraMakeNode"); }
    ok(&mut c, "source cameraSetExtraProperties;");
    if int(&mut c, "exists cameraSetExtraProperties;") != 1 { missing.push("cameraSetExtraProperties: cameraSetExtraProperties"); }
    ok(&mut c, "source cameraSetLocation;");
    if int(&mut c, "exists cameraSetLocation;") != 1 { missing.push("cameraSetLocation: cameraSetLocation"); }
    ok(&mut c, "source canAddMultiSkinClustersDialog;");
    if int(&mut c, "exists canAddMultiSkinClustersDialog;") != 1 { missing.push("canAddMultiSkinClustersDialog: canAddMultiSkinClustersDialog"); }
    ok(&mut c, "source cancelBatchRender;");
    if int(&mut c, "exists cancelBatchRender;") != 1 { missing.push("cancelBatchRender: cancelBatchRender"); }
    ok(&mut c, "source capNurbsPrimitive;");
    if int(&mut c, "exists capNurbsPrimitive;") != 1 { missing.push("capNurbsPrimitive: capNurbsPrimitive"); }
    ok(&mut c, "source centerReferencePivot;");
    if int(&mut c, "exists centerReferencePivot;") != 1 { missing.push("centerReferencePivot: centerReferencePivot"); }
    ok(&mut c, "source changeNParticleInput;");
    if int(&mut c, "exists changeNParticleInput;") != 1 { missing.push("changeNParticleInput: changeNParticleInput"); }
    ok(&mut c, "source changeToolIcon;");
    if int(&mut c, "exists changeToolIcon;") != 1 { missing.push("changeToolIcon: changeToolIcon"); }
    ok(&mut c, "source channelBoxCommand;");
    if int(&mut c, "exists modifyPlugsInLayers;") != 1 { missing.push("channelBoxCommand: modifyPlugsInLayers"); }
    ok(&mut c, "source characterFind;");
    if int(&mut c, "exists characterFind;") != 1 { missing.push("characterFind: characterFind"); }
    ok(&mut c, "source characterMemberForClipChannel;");
    if int(&mut c, "exists characterMemberForClipChannel;") != 1 { missing.push("characterMemberForClipChannel: characterMemberForClipChannel"); }
    ok(&mut c, "source characterizationToolUICmdInitStrings;");
    if int(&mut c, "exists characterizationToolUICmdInitStrings;") != 1 { missing.push("characterizationToolUICmdInitStrings: characterizationToolUICmdInitStrings"); }
    ok(&mut c, "source checkForUnknownImageTypes;");
    if int(&mut c, "exists checkForUnknownImageTypes;") != 1 { missing.push("checkForUnknownImageTypes: checkForUnknownImageTypes"); }
    ok(&mut c, "source checkForUnknownNodes;");
    if int(&mut c, "exists checkForUnknownNodes;") != 1 { missing.push("checkForUnknownNodes: checkForUnknownNodes"); }
    ok(&mut c, "source checkHGLabel;");
    if int(&mut c, "exists checkHGLabel;") != 1 { missing.push("checkHGLabel: checkHGLabel"); }
    ok(&mut c, "source checkMemoryForConsolidatedWorld;");
    if int(&mut c, "exists checkMemoryForConsolidatedWorld;") != 1 { missing.push("checkMemoryForConsolidatedWorld: checkMemoryForConsolidatedWorld"); }
    assert!(missing.is_empty(), "{missing:?}");
}
