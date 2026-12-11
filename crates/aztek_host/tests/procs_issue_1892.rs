//! Issue 1892: multi-procedure files batch 1.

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
    ok(&mut c, "source art3dPaintCallback;");
    if int(&mut c, "exists art3dDragLowRadiusSlider;") != 1 { missing.push("art3dPaintCallback: art3dDragLowRadiusSlider"); }
    ok(&mut c, "source art3dPaintCallback;");
    if int(&mut c, "exists art3dDragUppRadiusSlider;") != 1 { missing.push("art3dPaintCallback: art3dDragUppRadiusSlider"); }
    ok(&mut c, "source art3dPaintCallback;");
    if int(&mut c, "exists art3dFloodEraseCallback;") != 1 { missing.push("art3dPaintCallback: art3dFloodEraseCallback"); }
    ok(&mut c, "source art3dPaintCallback;");
    if int(&mut c, "exists art3dFloodPaintCallback;") != 1 { missing.push("art3dPaintCallback: art3dFloodPaintCallback"); }
    ok(&mut c, "source art3dPaintCallback;");
    if int(&mut c, "exists art3dPFXPressureMap;") != 1 { missing.push("art3dPaintCallback: art3dPFXPressureMap"); }
    ok(&mut c, "source art3dPaintCallback;");
    if int(&mut c, "exists art3dPaintAssignFileTexture;") != 1 { missing.push("art3dPaintCallback: art3dPaintAssignFileTexture"); }
    ok(&mut c, "source art3dPaintCallback;");
    if int(&mut c, "exists art3dPaintAssignFileTextureNow;") != 1 { missing.push("art3dPaintCallback: art3dPaintAssignFileTextureNow"); }
    ok(&mut c, "source art3dPaintCallback;");
    if int(&mut c, "exists art3dPaintCallback;") != 1 { missing.push("art3dPaintCallback: art3dPaintCallback"); }
    ok(&mut c, "source art3dPaintCallback;");
    if int(&mut c, "exists art3dPaintConvertProceduralToFileTextures;") != 1 { missing.push("art3dPaintCallback: art3dPaintConvertProceduralToFileTextures"); }
    ok(&mut c, "source art3dPaintCallback;");
    if int(&mut c, "exists art3dPaintEnableDisableConvertSolidOptions;") != 1 { missing.push("art3dPaintCallback: art3dPaintEnableDisableConvertSolidOptions"); }
    ok(&mut c, "source art3dPaintCallback;");
    if int(&mut c, "exists art3dPaintFileFormatOptionMenuCmd;") != 1 { missing.push("art3dPaintCallback: art3dPaintFileFormatOptionMenuCmd"); }
    ok(&mut c, "source art3dPaintCallback;");
    if int(&mut c, "exists art3dPaintGetConnectedTexture;") != 1 { missing.push("art3dPaintCallback: art3dPaintGetConnectedTexture"); }
    ok(&mut c, "source art3dPaintCallback;");
    if int(&mut c, "exists art3dPaintKeepAspectRatio;") != 1 { missing.push("art3dPaintCallback: art3dPaintKeepAspectRatio"); }
    ok(&mut c, "source art3dPaintCallback;");
    if int(&mut c, "exists art3dPaintSaveFileTextures;") != 1 { missing.push("art3dPaintCallback: art3dPaintSaveFileTextures"); }
    ok(&mut c, "source art3dPaintCallback;");
    if int(&mut c, "exists art3dPaintSetFileSizeX;") != 1 { missing.push("art3dPaintCallback: art3dPaintSetFileSizeX"); }
    ok(&mut c, "source art3dPaintCallback;");
    if int(&mut c, "exists art3dPaintSetFileSizeY;") != 1 { missing.push("art3dPaintCallback: art3dPaintSetFileSizeY"); }
    ok(&mut c, "source art3dPaintCallback;");
    if int(&mut c, "exists art3dResetBrushesCallback;") != 1 { missing.push("art3dPaintCallback: art3dResetBrushesCallback"); }
    ok(&mut c, "source art3dPaintCallback;");
    if int(&mut c, "exists art3dSetLowRadiusSlider;") != 1 { missing.push("art3dPaintCallback: art3dSetLowRadiusSlider"); }
    ok(&mut c, "source art3dPaintCallback;");
    if int(&mut c, "exists art3dSetUppRadiusSlider;") != 1 { missing.push("art3dPaintCallback: art3dSetUppRadiusSlider"); }
    ok(&mut c, "source art3dPaintCallback;");
    if int(&mut c, "exists art3dStampProfileCB;") != 1 { missing.push("art3dPaintCallback: art3dStampProfileCB"); }
    ok(&mut c, "source art3dPaintCallback;");
    if int(&mut c, "exists art3dStampProfileDialog;") != 1 { missing.push("art3dPaintCallback: art3dStampProfileDialog"); }
    ok(&mut c, "source art3dPaintCallback;");
    if int(&mut c, "exists art3dUpdateBlurInt_CB;") != 1 { missing.push("art3dPaintCallback: art3dUpdateBlurInt_CB"); }
    ok(&mut c, "source art3dPaintCallback;");
    if int(&mut c, "exists art3dUpdateColor_CB;") != 1 { missing.push("art3dPaintCallback: art3dUpdateColor_CB"); }
    ok(&mut c, "source art3dPaintCallback;");
    if int(&mut c, "exists art3dUpdateDisplayValues;") != 1 { missing.push("art3dPaintCallback: art3dUpdateDisplayValues"); }
    ok(&mut c, "source art3dPaintCallback;");
    if int(&mut c, "exists art3dUpdateFlood_CB;") != 1 { missing.push("art3dPaintCallback: art3dUpdateFlood_CB"); }
    ok(&mut c, "source art3dPaintCallback;");
    if int(&mut c, "exists art3dUpdateLastBrushIcon;") != 1 { missing.push("art3dPaintCallback: art3dUpdateLastBrushIcon"); }
    ok(&mut c, "source art3dPaintCallback;");
    if int(&mut c, "exists art3dUpdatePaintMode;") != 1 { missing.push("art3dPaintCallback: art3dUpdatePaintMode"); }
    ok(&mut c, "source art3dPaintCallback;");
    if int(&mut c, "exists art3dUpdatePaintOperation;") != 1 { missing.push("art3dPaintCallback: art3dUpdatePaintOperation"); }
    ok(&mut c, "source art3dPaintCallback;");
    if int(&mut c, "exists art3dUpdatePfxPressure;") != 1 { missing.push("art3dPaintCallback: art3dUpdatePfxPressure"); }
    ok(&mut c, "source art3dPaintCallback;");
    if int(&mut c, "exists art3dUpdatePressure;") != 1 { missing.push("art3dPaintCallback: art3dUpdatePressure"); }
    ok(&mut c, "source art3dPaintCallback;");
    if int(&mut c, "exists art3dUpdateRadiusSliders;") != 1 { missing.push("art3dPaintCallback: art3dUpdateRadiusSliders"); }
    ok(&mut c, "source art3dPaintCallback;");
    if int(&mut c, "exists art3dUpdateStampProfile;") != 1 { missing.push("art3dPaintCallback: art3dUpdateStampProfile"); }
    ok(&mut c, "source art3dPaintCallback;");
    if int(&mut c, "exists setFloodEraseState;") != 1 { missing.push("art3dPaintCallback: setFloodEraseState"); }
    ok(&mut c, "source createModelPanelMenu;");
    if int(&mut c, "exists buildRendererMenu;") != 1 { missing.push("createModelPanelMenu: buildRendererMenu"); }
    ok(&mut c, "source createModelPanelMenu;");
    if int(&mut c, "exists changeCameraLockStatus;") != 1 { missing.push("createModelPanelMenu: changeCameraLockStatus"); }
    ok(&mut c, "source createModelPanelMenu;");
    if int(&mut c, "exists createModelPanelMenu;") != 1 { missing.push("createModelPanelMenu: createModelPanelMenu"); }
    ok(&mut c, "source createModelPanelMenu;");
    if int(&mut c, "exists createModelPanelMenuDoIt;") != 1 { missing.push("createModelPanelMenu: createModelPanelMenuDoIt"); }
    ok(&mut c, "source createModelPanelMenu;");
    if int(&mut c, "exists displayLineWidthOptionBox;") != 1 { missing.push("createModelPanelMenu: displayLineWidthOptionBox"); }
    ok(&mut c, "source createModelPanelMenu;");
    if int(&mut c, "exists displayTexturedOptionBox;") != 1 { missing.push("createModelPanelMenu: displayTexturedOptionBox"); }
    ok(&mut c, "source createModelPanelMenu;");
    if int(&mut c, "exists isCameraLocked;") != 1 { missing.push("createModelPanelMenu: isCameraLocked"); }
    ok(&mut c, "source createModelPanelMenu;");
    if int(&mut c, "exists isolateSelectAddObject;") != 1 { missing.push("createModelPanelMenu: isolateSelectAddObject"); }
    ok(&mut c, "source createModelPanelMenu;");
    if int(&mut c, "exists isolateSelectAutoAddCallback;") != 1 { missing.push("createModelPanelMenu: isolateSelectAutoAddCallback"); }
    ok(&mut c, "source createModelPanelMenu;");
    if int(&mut c, "exists lineWidthReset;") != 1 { missing.push("createModelPanelMenu: lineWidthReset"); }
    ok(&mut c, "source createModelPanelMenu;");
    if int(&mut c, "exists postModelEditorSelectCamera;") != 1 { missing.push("createModelPanelMenu: postModelEditorSelectCamera"); }
    ok(&mut c, "source createModelPanelMenu;");
    if int(&mut c, "exists postModelEditorViewMenuCmd;") != 1 { missing.push("createModelPanelMenu: postModelEditorViewMenuCmd"); }
    ok(&mut c, "source createModelPanelMenu;");
    if int(&mut c, "exists postModelEditorViewMenuCmd_Old;") != 1 { missing.push("createModelPanelMenu: postModelEditorViewMenuCmd_Old"); }
    ok(&mut c, "source createModelPanelMenu;");
    if int(&mut c, "exists refreshModelPanelMenu;") != 1 { missing.push("createModelPanelMenu: refreshModelPanelMenu"); }
    ok(&mut c, "source createModelPanelMenu;");
    if int(&mut c, "exists setLineWidth;") != 1 { missing.push("createModelPanelMenu: setLineWidth"); }
    ok(&mut c, "source createModelPanelMenu;");
    if int(&mut c, "exists switchDisplayMode;") != 1 { missing.push("createModelPanelMenu: switchDisplayMode"); }
    ok(&mut c, "source createModelPanelMenu;");
    if int(&mut c, "exists toggleInteractiveShading;") != 1 { missing.push("createModelPanelMenu: toggleInteractiveShading"); }
    ok(&mut c, "source createModelPanelMenu;");
    if int(&mut c, "exists togglePlayblastMenuItem;") != 1 { missing.push("createModelPanelMenu: togglePlayblastMenuItem"); }
    ok(&mut c, "source createModelPanelMenu;");
    if int(&mut c, "exists togglePrimTransparencySorting;") != 1 { missing.push("createModelPanelMenu: togglePrimTransparencySorting"); }
    ok(&mut c, "source createModelPanelMenu;");
    if int(&mut c, "exists updateAllModelEditorsToShadingSetting;") != 1 { missing.push("createModelPanelMenu: updateAllModelEditorsToShadingSetting"); }
    ok(&mut c, "source createModelPanelMenu;");
    if int(&mut c, "exists updateCameraMenu;") != 1 { missing.push("createModelPanelMenu: updateCameraMenu"); }
    ok(&mut c, "source createModelPanelMenu;");
    if int(&mut c, "exists updateIsolateMenu;") != 1 { missing.push("createModelPanelMenu: updateIsolateMenu"); }
    ok(&mut c, "source createModelPanelMenu;");
    if int(&mut c, "exists updateLightingMenu;") != 1 { missing.push("createModelPanelMenu: updateLightingMenu"); }
    ok(&mut c, "source createModelPanelMenu;");
    if int(&mut c, "exists updatePlayblastPluginMenus;") != 1 { missing.push("createModelPanelMenu: updatePlayblastPluginMenus"); }
    ok(&mut c, "source createModelPanelMenu;");
    if int(&mut c, "exists updateShadingMenu;") != 1 { missing.push("createModelPanelMenu: updateShadingMenu"); }
    ok(&mut c, "source createModelPanelMenu;");
    if int(&mut c, "exists updateShowMenu;") != 1 { missing.push("createModelPanelMenu: updateShowMenu"); }
    ok(&mut c, "source performAlembicImport;");
    if int(&mut c, "exists Alembic_importAddMergeSelectionChanged;") != 1 { missing.push("performAlembicImport: Alembic_importAddMergeSelectionChanged"); }
    ok(&mut c, "source performAlembicImport;");
    if int(&mut c, "exists Alembic_importCallback;") != 1 { missing.push("performAlembicImport: Alembic_importCallback"); }
    ok(&mut c, "source performAlembicImport;");
    if int(&mut c, "exists Alembic_importFileContentChanged;") != 1 { missing.push("performAlembicImport: Alembic_importFileContentChanged"); }
    ok(&mut c, "source performAlembicImport;");
    if int(&mut c, "exists Alembic_importFileOptionsUICommit;") != 1 { missing.push("performAlembicImport: Alembic_importFileOptionsUICommit"); }
    ok(&mut c, "source performAlembicImport;");
    if int(&mut c, "exists Alembic_importFileOptionsUICreate;") != 1 { missing.push("performAlembicImport: Alembic_importFileOptionsUICreate"); }
    ok(&mut c, "source performAlembicImport;");
    if int(&mut c, "exists Alembic_importFileOptionsUIInit;") != 1 { missing.push("performAlembicImport: Alembic_importFileOptionsUIInit"); }
    ok(&mut c, "source performAlembicImport;");
    if int(&mut c, "exists Alembic_importSetup;") != 1 { missing.push("performAlembicImport: Alembic_importSetup"); }
    ok(&mut c, "source performAlembicImport;");
    if int(&mut c, "exists captureAlembicImportOptionVars;") != 1 { missing.push("performAlembicImport: captureAlembicImportOptionVars"); }
    ok(&mut c, "source performAlembicImport;");
    if int(&mut c, "exists performAlembicImport;") != 1 { missing.push("performAlembicImport: performAlembicImport"); }
    ok(&mut c, "source performCreateNclothCache;");
    if int(&mut c, "exists disableNclothDiskCacheAttrs;") != 1 { missing.push("performCreateNclothCache: disableNclothDiskCacheAttrs"); }
    ok(&mut c, "source performCreateNclothCache;");
    if int(&mut c, "exists nclothCacheCallback;") != 1 { missing.push("performCreateNclothCache: nclothCacheCallback"); }
    ok(&mut c, "source performCreateNclothCache;");
    if int(&mut c, "exists nclothCacheFormatChanged;") != 1 { missing.push("performCreateNclothCache: nclothCacheFormatChanged"); }
    ok(&mut c, "source performCreateNclothCache;");
    if int(&mut c, "exists nclothCacheNameChanged;") != 1 { missing.push("performCreateNclothCache: nclothCacheNameChanged"); }
    ok(&mut c, "source performCreateNclothCache;");
    if int(&mut c, "exists nclothCacheSetDirOptionVar;") != 1 { missing.push("performCreateNclothCache: nclothCacheSetDirOptionVar"); }
    ok(&mut c, "source performCreateNclothCache;");
    if int(&mut c, "exists nclothCacheSetup;") != 1 { missing.push("performCreateNclothCache: nclothCacheSetup"); }
    ok(&mut c, "source performCreateNclothCache;");
    if int(&mut c, "exists nclothDistributionChanged;") != 1 { missing.push("performCreateNclothCache: nclothDistributionChanged"); }
    ok(&mut c, "source performCreateNclothCache;");
    if int(&mut c, "exists performCreateNclothCache;") != 1 { missing.push("performCreateNclothCache: performCreateNclothCache"); }
    ok(&mut c, "source performCreateNclothCache;");
    if int(&mut c, "exists setNclothCacheName;") != 1 { missing.push("performCreateNclothCache: setNclothCacheName"); }
    ok(&mut c, "source performDisplayControl;");
    if int(&mut c, "exists displayControlBuild;") != 1 { missing.push("performDisplayControl: displayControlBuild"); }
    ok(&mut c, "source performDisplayControl;");
    if int(&mut c, "exists displayControlBuildButtons;") != 1 { missing.push("performDisplayControl: displayControlBuildButtons"); }
    ok(&mut c, "source performDisplayControl;");
    if int(&mut c, "exists displayControlCallback;") != 1 { missing.push("performDisplayControl: displayControlCallback"); }
    ok(&mut c, "source performDisplayControl;");
    if int(&mut c, "exists displayControlEditOptions;") != 1 { missing.push("performDisplayControl: displayControlEditOptions"); }
    ok(&mut c, "source performDisplayControl;");
    if int(&mut c, "exists displayControlOffButtonPressed;") != 1 { missing.push("performDisplayControl: displayControlOffButtonPressed"); }
    ok(&mut c, "source performDisplayControl;");
    if int(&mut c, "exists displayControlOnButtonPressed;") != 1 { missing.push("performDisplayControl: displayControlOnButtonPressed"); }
    ok(&mut c, "source performDisplayControl;");
    if int(&mut c, "exists displayControlSetUpHelper;") != 1 { missing.push("performDisplayControl: displayControlSetUpHelper"); }
    ok(&mut c, "source performDisplayControl;");
    if int(&mut c, "exists displayControlSetup;") != 1 { missing.push("performDisplayControl: displayControlSetup"); }
    ok(&mut c, "source performDisplayControl;");
    if int(&mut c, "exists performDisplayControl;") != 1 { missing.push("performDisplayControl: performDisplayControl"); }
    ok(&mut c, "source performExportToBackburner;");
    if int(&mut c, "exists backburnerExportClose;") != 1 { missing.push("performExportToBackburner: backburnerExportClose"); }
    ok(&mut c, "source performExportToBackburner;");
    if int(&mut c, "exists backburnerExportGetBackburnerPath;") != 1 { missing.push("performExportToBackburner: backburnerExportGetBackburnerPath"); }
    ok(&mut c, "source performExportToBackburner;");
    if int(&mut c, "exists backburnerExportGetRendererPath;") != 1 { missing.push("performExportToBackburner: backburnerExportGetRendererPath"); }
    ok(&mut c, "source performExportToBackburner;");
    if int(&mut c, "exists backburnerExportPopulateCmdString;") != 1 { missing.push("performExportToBackburner: backburnerExportPopulateCmdString"); }
    ok(&mut c, "source performExportToBackburner;");
    if int(&mut c, "exists backburnerExportSettingChange;") != 1 { missing.push("performExportToBackburner: backburnerExportSettingChange"); }
    ok(&mut c, "source performExportToBackburner;");
    if int(&mut c, "exists backburnerExportSubmitJob;") != 1 { missing.push("performExportToBackburner: backburnerExportSubmitJob"); }
    ok(&mut c, "source performExportToBackburner;");
    if int(&mut c, "exists backburnerExportSubmitJobClose;") != 1 { missing.push("performExportToBackburner: backburnerExportSubmitJobClose"); }
    ok(&mut c, "source performExportToBackburner;");
    if int(&mut c, "exists backburnerExportUpdateTaskSize;") != 1 { missing.push("performExportToBackburner: backburnerExportUpdateTaskSize"); }
    ok(&mut c, "source performExportToBackburner;");
    if int(&mut c, "exists performExportToBackburner;") != 1 { missing.push("performExportToBackburner: performExportToBackburner"); }
    ok(&mut c, "source performGpuCacheExport;");
    if int(&mut c, "exists captureGpuCacheExportOptionVars;") != 1 { missing.push("performGpuCacheExport: captureGpuCacheExportOptionVars"); }
    ok(&mut c, "source performGpuCacheExport;");
    if int(&mut c, "exists getGpuCacheExportNodeList;") != 1 { missing.push("performGpuCacheExport: getGpuCacheExportNodeList"); }
    ok(&mut c, "source performGpuCacheExport;");
    if int(&mut c, "exists gpuCache_exportCacheTimeRangeChanged;") != 1 { missing.push("performGpuCacheExport: gpuCache_exportCacheTimeRangeChanged"); }
    ok(&mut c, "source performGpuCacheExport;");
    if int(&mut c, "exists gpuCache_exportCallback;") != 1 { missing.push("performGpuCacheExport: gpuCache_exportCallback"); }
    ok(&mut c, "source performGpuCacheExport;");
    if int(&mut c, "exists gpuCache_exportOptimizeHierarchyChanged;") != 1 { missing.push("performGpuCacheExport: gpuCache_exportOptimizeHierarchyChanged"); }
    ok(&mut c, "source performGpuCacheExport;");
    if int(&mut c, "exists gpuCache_exportOptionsUI;") != 1 { missing.push("performGpuCacheExport: gpuCache_exportOptionsUI"); }
    ok(&mut c, "source performGpuCacheExport;");
    if int(&mut c, "exists gpuCache_exportSaveMultipleFilesChanged;") != 1 { missing.push("performGpuCacheExport: gpuCache_exportSaveMultipleFilesChanged"); }
    ok(&mut c, "source performGpuCacheExport;");
    if int(&mut c, "exists gpuCache_exportSetup;") != 1 { missing.push("performGpuCacheExport: gpuCache_exportSetup"); }
    ok(&mut c, "source performGpuCacheExport;");
    if int(&mut c, "exists performGpuCacheExport;") != 1 { missing.push("performGpuCacheExport: performGpuCacheExport"); }
    ok(&mut c, "source performPolyWarpImage;");
    if int(&mut c, "exists performPolyWarpImage;") != 1 { missing.push("performPolyWarpImage: performPolyWarpImage"); }
    ok(&mut c, "source performPolyWarpImage;");
    if int(&mut c, "exists polyWarpImageCallback;") != 1 { missing.push("performPolyWarpImage: polyWarpImageCallback"); }
    ok(&mut c, "source performPolyWarpImage;");
    if int(&mut c, "exists polyWarpImageSetup;") != 1 { missing.push("performPolyWarpImage: polyWarpImageSetup"); }
    ok(&mut c, "source performPolyWarpImage;");
    if int(&mut c, "exists polyWarpNewImageBrowse;") != 1 { missing.push("performPolyWarpImage: polyWarpNewImageBrowse"); }
    ok(&mut c, "source performPolyWarpImage;");
    if int(&mut c, "exists polyWarpNewImageBrowseCallback;") != 1 { missing.push("performPolyWarpImage: polyWarpNewImageBrowseCallback"); }
    ok(&mut c, "source performPolyWarpImage;");
    if int(&mut c, "exists polyWarpNewImageFileNameCallback;") != 1 { missing.push("performPolyWarpImage: polyWarpNewImageFileNameCallback"); }
    ok(&mut c, "source performPolyWarpImage;");
    if int(&mut c, "exists polyWarpSourceImageBrowse;") != 1 { missing.push("performPolyWarpImage: polyWarpSourceImageBrowse"); }
    ok(&mut c, "source performPolyWarpImage;");
    if int(&mut c, "exists polyWarpSourceImageBrowseCallback;") != 1 { missing.push("performPolyWarpImage: polyWarpSourceImageBrowseCallback"); }
    ok(&mut c, "source performPolyWarpImage;");
    if int(&mut c, "exists polyWarpSourceImageFileNameCallback;") != 1 { missing.push("performPolyWarpImage: polyWarpSourceImageFileNameCallback"); }
    ok(&mut c, "source uvTkBuildSelectionOptions;");
    if int(&mut c, "exists uvTkBuildSelectionOptions;") != 1 { missing.push("uvTkBuildSelectionOptions: uvTkBuildSelectionOptions"); }
    ok(&mut c, "source uvTkBuildSelectionOptions;");
    if int(&mut c, "exists uvTkBuildSymmetryMenu;") != 1 { missing.push("uvTkBuildSelectionOptions: uvTkBuildSymmetryMenu"); }
    ok(&mut c, "source uvTkBuildSelectionOptions;");
    if int(&mut c, "exists uvTkResetSelectionOptions;") != 1 { missing.push("uvTkBuildSelectionOptions: uvTkResetSelectionOptions"); }
    ok(&mut c, "source uvTkBuildSelectionOptions;");
    if int(&mut c, "exists uvTkToggleSymmetryMenu;") != 1 { missing.push("uvTkBuildSelectionOptions: uvTkToggleSymmetryMenu"); }
    ok(&mut c, "source uvTkBuildSelectionOptions;");
    if int(&mut c, "exists uvTkToggleSymmetrySet;") != 1 { missing.push("uvTkBuildSelectionOptions: uvTkToggleSymmetrySet"); }
    ok(&mut c, "source uvTkBuildSelectionOptions;");
    if int(&mut c, "exists uvTkUpdateSelectionCompInfo;") != 1 { missing.push("uvTkBuildSelectionOptions: uvTkUpdateSelectionCompInfo"); }
    ok(&mut c, "source uvTkBuildSelectionOptions;");
    if int(&mut c, "exists uvTkUpdateSelectionStyleInfo;") != 1 { missing.push("uvTkBuildSelectionOptions: uvTkUpdateSelectionStyleInfo"); }
    ok(&mut c, "source uvTkBuildSelectionOptions;");
    if int(&mut c, "exists uvTkUpdateSoftSelInfo;") != 1 { missing.push("uvTkBuildSelectionOptions: uvTkUpdateSoftSelInfo"); }
    ok(&mut c, "source uvTkBuildSelectionOptions;");
    if int(&mut c, "exists uvTkUpdateSymmetryField;") != 1 { missing.push("uvTkBuildSelectionOptions: uvTkUpdateSymmetryField"); }
    ok(&mut c, "source AEbulletSolverShapeTemplate;");
    if int(&mut c, "exists AEbulletSolverShapeTemplate;") != 1 { missing.push("AEbulletSolverShapeTemplate: AEbulletSolverShapeTemplate"); }
    ok(&mut c, "source AEbulletSolverShapeTemplate;");
    if int(&mut c, "exists AEcollisionFilterValueChanged;") != 1 { missing.push("AEbulletSolverShapeTemplate: AEcollisionFilterValueChanged"); }
    ok(&mut c, "source AEbulletSolverShapeTemplate;");
    if int(&mut c, "exists AEcollisionFiltersDeleteControls;") != 1 { missing.push("AEbulletSolverShapeTemplate: AEcollisionFiltersDeleteControls"); }
    ok(&mut c, "source AEbulletSolverShapeTemplate;");
    if int(&mut c, "exists AEcollisionFiltersNew;") != 1 { missing.push("AEbulletSolverShapeTemplate: AEcollisionFiltersNew"); }
    ok(&mut c, "source AEbulletSolverShapeTemplate;");
    if int(&mut c, "exists AEcollisionFiltersReplace;") != 1 { missing.push("AEbulletSolverShapeTemplate: AEcollisionFiltersReplace"); }
    ok(&mut c, "source AEbulletSolverShapeTemplate;");
    if int(&mut c, "exists AEsolverDisplayOptionsNew;") != 1 { missing.push("AEbulletSolverShapeTemplate: AEsolverDisplayOptionsNew"); }
    ok(&mut c, "source AEbulletSolverShapeTemplate;");
    if int(&mut c, "exists AEsolverDisplayOptionsReplace;") != 1 { missing.push("AEbulletSolverShapeTemplate: AEsolverDisplayOptionsReplace"); }
    ok(&mut c, "source AEbulletSolverShapeTemplate;");
    if int(&mut c, "exists callUpdateUseMayaFields;") != 1 { missing.push("AEbulletSolverShapeTemplate: callUpdateUseMayaFields"); }
    ok(&mut c, "source AEdynamicConstraintTemplate;");
    if int(&mut c, "exists AEdynamicConstraintConMethod;") != 1 { missing.push("AEdynamicConstraintTemplate: AEdynamicConstraintConMethod"); }
    ok(&mut c, "source AEdynamicConstraintTemplate;");
    if int(&mut c, "exists AEdynamicConstraintDimBend;") != 1 { missing.push("AEdynamicConstraintTemplate: AEdynamicConstraintDimBend"); }
    ok(&mut c, "source AEdynamicConstraintTemplate;");
    if int(&mut c, "exists AEdynamicConstraintDimGlue;") != 1 { missing.push("AEdynamicConstraintTemplate: AEdynamicConstraintDimGlue"); }
    ok(&mut c, "source AEdynamicConstraintTemplate;");
    if int(&mut c, "exists AEdynamicConstraintDimLocalCollide;") != 1 { missing.push("AEdynamicConstraintTemplate: AEdynamicConstraintDimLocalCollide"); }
    ok(&mut c, "source AEdynamicConstraintTemplate;");
    if int(&mut c, "exists AEdynamicConstraintDimMethod;") != 1 { missing.push("AEdynamicConstraintTemplate: AEdynamicConstraintDimMethod"); }
    ok(&mut c, "source AEdynamicConstraintTemplate;");
    if int(&mut c, "exists AEdynamicConstraintDimRestLength;") != 1 { missing.push("AEdynamicConstraintTemplate: AEdynamicConstraintDimRestLength"); }
    ok(&mut c, "source AEdynamicConstraintTemplate;");
    if int(&mut c, "exists AEdynamicConstraintDimUpdate;") != 1 { missing.push("AEdynamicConstraintTemplate: AEdynamicConstraintDimUpdate"); }
    ok(&mut c, "source AEdynamicConstraintTemplate;");
    if int(&mut c, "exists AEdynamicConstraintTemplate;") != 1 { missing.push("AEdynamicConstraintTemplate: AEdynamicConstraintTemplate"); }
    ok(&mut c, "source AEhardwareTextureTemplate;");
    if int(&mut c, "exists AEhardwareTextureChangedCB;") != 1 { missing.push("AEhardwareTextureTemplate: AEhardwareTextureChangedCB"); }
    ok(&mut c, "source AEhardwareTextureTemplate;");
    if int(&mut c, "exists AEhardwareTextureChannelCB;") != 1 { missing.push("AEhardwareTextureTemplate: AEhardwareTextureChannelCB"); }
    ok(&mut c, "source AEhardwareTextureTemplate;");
    if int(&mut c, "exists AEhardwareTextureFilterCB;") != 1 { missing.push("AEhardwareTextureTemplate: AEhardwareTextureFilterCB"); }
    ok(&mut c, "source AEhardwareTextureTemplate;");
    if int(&mut c, "exists AEhardwareTextureMaterialChangedCB;") != 1 { missing.push("AEhardwareTextureTemplate: AEhardwareTextureMaterialChangedCB"); }
    ok(&mut c, "source AEhardwareTextureTemplate;");
    if int(&mut c, "exists AEhardwareTextureNew;") != 1 { missing.push("AEhardwareTextureTemplate: AEhardwareTextureNew"); }
    ok(&mut c, "source AEhardwareTextureTemplate;");
    if int(&mut c, "exists AEhardwareTextureQualityCB;") != 1 { missing.push("AEhardwareTextureTemplate: AEhardwareTextureQualityCB"); }
    ok(&mut c, "source AEhardwareTextureTemplate;");
    if int(&mut c, "exists AEhardwareTextureReplace;") != 1 { missing.push("AEhardwareTextureTemplate: AEhardwareTextureReplace"); }
    ok(&mut c, "source AEhardwareTextureTemplate;");
    if int(&mut c, "exists AEhardwareTextureTemplate;") != 1 { missing.push("AEhardwareTextureTemplate: AEhardwareTextureTemplate"); }
    ok(&mut c, "source AEparentConstraintTemplate;");
    if int(&mut c, "exists AEenableRestParentCallback;") != 1 { missing.push("AEparentConstraintTemplate: AEenableRestParentCallback"); }
    ok(&mut c, "source AEparentConstraintTemplate;");
    if int(&mut c, "exists AEparentCacheNew;") != 1 { missing.push("AEparentConstraintTemplate: AEparentCacheNew"); }
    ok(&mut c, "source AEparentConstraintTemplate;");
    if int(&mut c, "exists AEparentCacheReplace;") != 1 { missing.push("AEparentConstraintTemplate: AEparentCacheReplace"); }
    ok(&mut c, "source AEparentConstraintTemplate;");
    if int(&mut c, "exists AEparentCheckInterpType;") != 1 { missing.push("AEparentConstraintTemplate: AEparentCheckInterpType"); }
    ok(&mut c, "source AEparentConstraintTemplate;");
    if int(&mut c, "exists AEparentConstraintNew;") != 1 { missing.push("AEparentConstraintTemplate: AEparentConstraintNew"); }
    ok(&mut c, "source AEparentConstraintTemplate;");
    if int(&mut c, "exists AEparentConstraintReplace;") != 1 { missing.push("AEparentConstraintTemplate: AEparentConstraintReplace"); }
    ok(&mut c, "source AEparentConstraintTemplate;");
    if int(&mut c, "exists AEparentConstraintTemplate;") != 1 { missing.push("AEparentConstraintTemplate: AEparentConstraintTemplate"); }
    ok(&mut c, "source AEparentConstraintTemplate;");
    if int(&mut c, "exists parentConstraintTargetIndex;") != 1 { missing.push("AEparentConstraintTemplate: parentConstraintTargetIndex"); }
    ok(&mut c, "source AEparticleEditComponent;");
    if int(&mut c, "exists AEparticleEditComponent;") != 1 { missing.push("AEparticleEditComponent: AEparticleEditComponent"); }
    ok(&mut c, "source AEparticleEditComponent;");
    if int(&mut c, "exists pEditCompAttrNameCB;") != 1 { missing.push("AEparticleEditComponent: pEditCompAttrNameCB"); }
    ok(&mut c, "source AEparticleEditComponent;");
    if int(&mut c, "exists pEditCompGetAttrCB;") != 1 { missing.push("AEparticleEditComponent: pEditCompGetAttrCB"); }
    ok(&mut c, "source AEparticleEditComponent;");
    if int(&mut c, "exists pEditCompObjNameCB;") != 1 { missing.push("AEparticleEditComponent: pEditCompObjNameCB"); }
    ok(&mut c, "source AEparticleEditComponent;");
    if int(&mut c, "exists pEditCompSelectTypeCB;") != 1 { missing.push("AEparticleEditComponent: pEditCompSelectTypeCB"); }
    ok(&mut c, "source AEparticleEditComponent;");
    if int(&mut c, "exists pEditCompSetAttrCB;") != 1 { missing.push("AEparticleEditComponent: pEditCompSetAttrCB"); }
    ok(&mut c, "source AEparticleEditComponent;");
    if int(&mut c, "exists pEditCompSetAverage;") != 1 { missing.push("AEparticleEditComponent: pEditCompSetAverage"); }
    ok(&mut c, "source AEparticleEditComponent;");
    if int(&mut c, "exists pEditCompSetSliderLabels;") != 1 { missing.push("AEparticleEditComponent: pEditCompSetSliderLabels"); }
    ok(&mut c, "source AEplace2dTextureTemplate;");
    if int(&mut c, "exists AEnewPlace2dTxContext;") != 1 { missing.push("AEplace2dTextureTemplate: AEnewPlace2dTxContext"); }
    ok(&mut c, "source AEplace2dTextureTemplate;");
    if int(&mut c, "exists AEplace2dTextureTemplate;") != 1 { missing.push("AEplace2dTextureTemplate: AEplace2dTextureTemplate"); }
    ok(&mut c, "source AEplace2dTextureTemplate;");
    if int(&mut c, "exists AEreplacePlace2dTxContext;") != 1 { missing.push("AEplace2dTextureTemplate: AEreplacePlace2dTxContext"); }
    ok(&mut c, "source AEplace2dTextureTemplate;");
    if int(&mut c, "exists PPmirrorU;") != 1 { missing.push("AEplace2dTextureTemplate: PPmirrorU"); }
    ok(&mut c, "source AEplace2dTextureTemplate;");
    if int(&mut c, "exists PPmirrorV;") != 1 { missing.push("AEplace2dTextureTemplate: PPmirrorV"); }
    ok(&mut c, "source AEplace2dTextureTemplate;");
    if int(&mut c, "exists PPstagger;") != 1 { missing.push("AEplace2dTextureTemplate: PPstagger"); }
    ok(&mut c, "source AEplace2dTextureTemplate;");
    if int(&mut c, "exists PPwrapU;") != 1 { missing.push("AEplace2dTextureTemplate: PPwrapU"); }
    ok(&mut c, "source AEplace2dTextureTemplate;");
    if int(&mut c, "exists PPwrapV;") != 1 { missing.push("AEplace2dTextureTemplate: PPwrapV"); }
    ok(&mut c, "source AEpolySuperShapeTemplate;");
    if int(&mut c, "exists AECSSaddRandomButton;") != 1 { missing.push("AEpolySuperShapeTemplate: AECSSaddRandomButton"); }
    ok(&mut c, "source AEpolySuperShapeTemplate;");
    if int(&mut c, "exists AECSSaddRandomButtonEdit;") != 1 { missing.push("AEpolySuperShapeTemplate: AECSSaddRandomButtonEdit"); }
    ok(&mut c, "source AEpolySuperShapeTemplate;");
    if int(&mut c, "exists AECSSmergeVertsChanged;") != 1 { missing.push("AEpolySuperShapeTemplate: AECSSmergeVertsChanged"); }
    ok(&mut c, "source AEpolySuperShapeTemplate;");
    if int(&mut c, "exists AECSSmirrorChanged;") != 1 { missing.push("AEpolySuperShapeTemplate: AECSSmirrorChanged"); }
    ok(&mut c, "source AEpolySuperShapeTemplate;");
    if int(&mut c, "exists AECSSmodeChanged;") != 1 { missing.push("AEpolySuperShapeTemplate: AECSSmodeChanged"); }
    ok(&mut c, "source AEpolySuperShapeTemplate;");
    if int(&mut c, "exists AECSSrandomize;") != 1 { missing.push("AEpolySuperShapeTemplate: AECSSrandomize"); }
    ok(&mut c, "source AEpolySuperShapeTemplate;");
    if int(&mut c, "exists AECSSreset;") != 1 { missing.push("AEpolySuperShapeTemplate: AECSSreset"); }
    ok(&mut c, "source AEpolySuperShapeTemplate;");
    if int(&mut c, "exists AEpolySuperShapeTemplate;") != 1 { missing.push("AEpolySuperShapeTemplate: AEpolySuperShapeTemplate"); }
    assert!(missing.is_empty(), "{missing:?}");
}
