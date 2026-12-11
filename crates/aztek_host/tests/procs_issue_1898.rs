//! Issue 1898: the attribute-editor template batch.

use aztek_host::Core;
use serde_json::{json, Value};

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
    ok(&mut c, "source AEenvFogTemplate;");
    if int(&mut c, "exists AEenvFogTemplate;") != 1 { missing.push("AEenvFogTemplate: AEenvFogTemplate"); }
    ok(&mut c, "source AEenvFogTemplate;");
    if int(&mut c, "exists checkFogType;") != 1 { missing.push("AEenvFogTemplate: checkFogType"); }
    ok(&mut c, "source AEenvFogTemplate;");
    if int(&mut c, "exists checkPhysicalFog;") != 1 { missing.push("AEenvFogTemplate: checkPhysicalFog"); }
    ok(&mut c, "source AEenvFogTemplate;");
    if int(&mut c, "exists checkUseHeight;") != 1 { missing.push("AEenvFogTemplate: checkUseHeight"); }
    ok(&mut c, "source AEenvFogTemplate;");
    if int(&mut c, "exists checkUseLayer;") != 1 { missing.push("AEenvFogTemplate: checkUseLayer"); }
    ok(&mut c, "source AEenvFogTemplate;");
    if int(&mut c, "exists checkWhichClipPlanes;") != 1 { missing.push("AEenvFogTemplate: checkWhichClipPlanes"); }
    ok(&mut c, "source AEfilletCurveTemplate;");
    if int(&mut c, "exists AEcircularNew;") != 1 { missing.push("AEfilletCurveTemplate: AEcircularNew"); }
    ok(&mut c, "source AEfilletCurveTemplate;");
    if int(&mut c, "exists AEcircularReplace;") != 1 { missing.push("AEfilletCurveTemplate: AEcircularReplace"); }
    ok(&mut c, "source AEfilletCurveTemplate;");
    if int(&mut c, "exists AEfilletCurveTemplate;") != 1 { missing.push("AEfilletCurveTemplate: AEfilletCurveTemplate"); }
    ok(&mut c, "source AEfilletCurveTemplate;");
    if int(&mut c, "exists AEfreeformBlendNew;") != 1 { missing.push("AEfilletCurveTemplate: AEfreeformBlendNew"); }
    ok(&mut c, "source AEfilletCurveTemplate;");
    if int(&mut c, "exists AEfreeformBlendReplace;") != 1 { missing.push("AEfilletCurveTemplate: AEfreeformBlendReplace"); }
    ok(&mut c, "source AEfilletCurveTemplate;");
    if int(&mut c, "exists blendOptionControls;") != 1 { missing.push("AEfilletCurveTemplate: blendOptionControls"); }
    ok(&mut c, "source AEfltLightPointShapeTemplate;");
    if int(&mut c, "exists AEfltLightPointShapeTemplate;") != 1 { missing.push("AEfltLightPointShapeTemplate: AEfltLightPointShapeTemplate"); }
    ok(&mut c, "source AEfltLightPointShapeTemplate;");
    if int(&mut c, "exists checkFLTDecayRateBox;") != 1 { missing.push("AEfltLightPointShapeTemplate: checkFLTDecayRateBox"); }
    ok(&mut c, "source AEfltLightPointShapeTemplate;");
    if int(&mut c, "exists checkFLTDirectionalType;") != 1 { missing.push("AEfltLightPointShapeTemplate: checkFLTDirectionalType"); }
    ok(&mut c, "source AEfltLightPointShapeTemplate;");
    if int(&mut c, "exists checkFLTDisplayMode;") != 1 { missing.push("AEfltLightPointShapeTemplate: checkFLTDisplayMode"); }
    ok(&mut c, "source AEfltLightPointShapeTemplate;");
    if int(&mut c, "exists checkFLTFadingMode;") != 1 { missing.push("AEfltLightPointShapeTemplate: checkFLTFadingMode"); }
    ok(&mut c, "source AEfltLightPointShapeTemplate;");
    if int(&mut c, "exists checkFLTFogPunchMode;") != 1 { missing.push("AEfltLightPointShapeTemplate: checkFLTFogPunchMode"); }
    ok(&mut c, "source AEfollicleTemplate;");
    if int(&mut c, "exists AEfolliceUpdateSampling;") != 1 { missing.push("AEfollicleTemplate: AEfolliceUpdateSampling"); }
    ok(&mut c, "source AEfollicleTemplate;");
    if int(&mut c, "exists AEfollicleTemplate;") != 1 { missing.push("AEfollicleTemplate: AEfollicleTemplate"); }
    ok(&mut c, "source AEfollicleTemplate;");
    if int(&mut c, "exists AEfollicleUpdateClumpWidth;") != 1 { missing.push("AEfollicleTemplate: AEfollicleUpdateClumpWidth"); }
    ok(&mut c, "source AEfollicleTemplate;");
    if int(&mut c, "exists AEfollicleUpdateOverrideDynamics;") != 1 { missing.push("AEfollicleTemplate: AEfollicleUpdateOverrideDynamics"); }
    ok(&mut c, "source AEfollicleTemplate;");
    if int(&mut c, "exists AEfollicleUpdateSimulationMethod;") != 1 { missing.push("AEfollicleTemplate: AEfollicleUpdateSimulationMethod"); }
    ok(&mut c, "source AEfollicleTemplate;");
    if int(&mut c, "exists AEfollicleUpdateStartAttract;") != 1 { missing.push("AEfollicleTemplate: AEfollicleUpdateStartAttract"); }
    ok(&mut c, "source AEikSystemTemplate;");
    if int(&mut c, "exists AEikSystemTemplate;") != 1 { missing.push("AEikSystemTemplate: AEikSystemTemplate"); }
    ok(&mut c, "source AEikSystemTemplate;");
    if int(&mut c, "exists buildSolverPriorityList;") != 1 { missing.push("AEikSystemTemplate: buildSolverPriorityList"); }
    ok(&mut c, "source AEikSystemTemplate;");
    if int(&mut c, "exists ikListSolverTypes;") != 1 { missing.push("AEikSystemTemplate: ikListSolverTypes"); }
    ok(&mut c, "source AEikSystemTemplate;");
    if int(&mut c, "exists replaceSolverPriorityList;") != 1 { missing.push("AEikSystemTemplate: replaceSolverPriorityList"); }
    ok(&mut c, "source AEikSystemTemplate;");
    if int(&mut c, "exists selectSolverItem;") != 1 { missing.push("AEikSystemTemplate: selectSolverItem"); }
    ok(&mut c, "source AEikSystemTemplate;");
    if int(&mut c, "exists unselectSolverItem;") != 1 { missing.push("AEikSystemTemplate: unselectSolverItem"); }
    ok(&mut c, "source AEnurbsTessellateTemplate;");
    if int(&mut c, "exists AEnurbsAdvancedTessControls;") != 1 { missing.push("AEnurbsTessellateTemplate: AEnurbsAdvancedTessControls"); }
    ok(&mut c, "source AEnurbsTessellateTemplate;");
    if int(&mut c, "exists AEnurbsCheckTessSmoothEdge;") != 1 { missing.push("AEnurbsTessellateTemplate: AEnurbsCheckTessSmoothEdge"); }
    ok(&mut c, "source AEnurbsTessellateTemplate;");
    if int(&mut c, "exists AEnurbsFormatControls;") != 1 { missing.push("AEnurbsTessellateTemplate: AEnurbsFormatControls"); }
    ok(&mut c, "source AEnurbsTessellateTemplate;");
    if int(&mut c, "exists AEnurbsTessellateTemplate;") != 1 { missing.push("AEnurbsTessellateTemplate: AEnurbsTessellateTemplate"); }
    ok(&mut c, "source AEnurbsTessellateTemplate;");
    if int(&mut c, "exists AEnurbsUseChordHeightControls;") != 1 { missing.push("AEnurbsTessellateTemplate: AEnurbsUseChordHeightControls"); }
    ok(&mut c, "source AEnurbsTessellateTemplate;");
    if int(&mut c, "exists AEnurbsUseChordHeightRatioControls;") != 1 { missing.push("AEnurbsTessellateTemplate: AEnurbsUseChordHeightRatioControls"); }
    ok(&mut c, "source AEparticleCollisionNew;");
    if int(&mut c, "exists AEparticleCollisionNew;") != 1 { missing.push("AEparticleCollisionNew: AEparticleCollisionNew"); }
    ok(&mut c, "source AEparticleCollisionNew;");
    if int(&mut c, "exists AEparticleCollisionReplace;") != 1 { missing.push("AEparticleCollisionNew: AEparticleCollisionReplace"); }
    ok(&mut c, "source AEparticleCollisionNew;");
    if int(&mut c, "exists dynOffsetChange;") != 1 { missing.push("AEparticleCollisionNew: dynOffsetChange"); }
    ok(&mut c, "source AEparticleCollisionNew;");
    if int(&mut c, "exists dynSetFriction;") != 1 { missing.push("AEparticleCollisionNew: dynSetFriction"); }
    ok(&mut c, "source AEparticleCollisionNew;");
    if int(&mut c, "exists dynSetOffset;") != 1 { missing.push("AEparticleCollisionNew: dynSetOffset"); }
    ok(&mut c, "source AEparticleCollisionNew;");
    if int(&mut c, "exists dynSetResilience;") != 1 { missing.push("AEparticleCollisionNew: dynSetResilience"); }
    ok(&mut c, "source AEplace3dTextureTemplate;");
    if int(&mut c, "exists AEmakePlacementActive;") != 1 { missing.push("AEplace3dTextureTemplate: AEmakePlacementActive"); }
    ok(&mut c, "source AEplace3dTextureTemplate;");
    if int(&mut c, "exists AEplace3dTextureTemplate;") != 1 { missing.push("AEplace3dTextureTemplate: AEplace3dTextureTemplate"); }
    ok(&mut c, "source AEplace3dTextureTemplate;");
    if int(&mut c, "exists PSfitPlacementToGroup;") != 1 { missing.push("AEplace3dTextureTemplate: PSfitPlacementToGroup"); }
    ok(&mut c, "source AEplace3dTextureTemplate;");
    if int(&mut c, "exists PSinvokePlacement;") != 1 { missing.push("AEplace3dTextureTemplate: PSinvokePlacement"); }
    ok(&mut c, "source AEplace3dTextureTemplate;");
    if int(&mut c, "exists PSmakePlacement;") != 1 { missing.push("AEplace3dTextureTemplate: PSmakePlacement"); }
    ok(&mut c, "source AEplace3dTextureTemplate;");
    if int(&mut c, "exists PSreplacePlacement;") != 1 { missing.push("AEplace3dTextureTemplate: PSreplacePlacement"); }
    ok(&mut c, "source AErampTemplate;");
    if int(&mut c, "exists AEmakeRampInteractiveNew;") != 1 { missing.push("AErampTemplate: AEmakeRampInteractiveNew"); }
    ok(&mut c, "source AErampTemplate;");
    if int(&mut c, "exists AEmakeRampInteractiveReplace;") != 1 { missing.push("AErampTemplate: AEmakeRampInteractiveReplace"); }
    ok(&mut c, "source AErampTemplate;");
    if int(&mut c, "exists AErampTemplate;") != 1 { missing.push("AErampTemplate: AErampTemplate"); }
    ok(&mut c, "source AErampTemplate;");
    if int(&mut c, "exists editRampNode;") != 1 { missing.push("AErampTemplate: editRampNode"); }
    ok(&mut c, "source AErampTemplate;");
    if int(&mut c, "exists editRampNodeAttributeDeleted;") != 1 { missing.push("AErampTemplate: editRampNodeAttributeDeleted"); }
    ok(&mut c, "source AErampTemplate;");
    if int(&mut c, "exists editRampNodeSetVertical;") != 1 { missing.push("AErampTemplate: editRampNodeSetVertical"); }
    ok(&mut c, "source artisanRampCallback;");
    if int(&mut c, "exists artisanCreateRamp;") != 1 { missing.push("artisanRampCallback: artisanCreateRamp"); }
    ok(&mut c, "source artisanRampCallback;");
    if int(&mut c, "exists artisanRampCallback;") != 1 { missing.push("artisanRampCallback: artisanRampCallback"); }
    ok(&mut c, "source artisanRampCallback;");
    if int(&mut c, "exists artisanSetColorRampKey;") != 1 { missing.push("artisanRampCallback: artisanSetColorRampKey"); }
    ok(&mut c, "source artisanRampCallback;");
    if int(&mut c, "exists artisanUpdateRampColorEnable;") != 1 { missing.push("artisanRampCallback: artisanUpdateRampColorEnable"); }
    ok(&mut c, "source artisanRampCallback;");
    if int(&mut c, "exists setRampMaxColorCallback;") != 1 { missing.push("artisanRampCallback: setRampMaxColorCallback"); }
    ok(&mut c, "source artisanRampCallback;");
    if int(&mut c, "exists setRampMinColorCallback;") != 1 { missing.push("artisanRampCallback: setRampMinColorCallback"); }
    ok(&mut c, "source blendShapeToggleSoloState;");
    if int(&mut c, "exists blendShapeToggleSoloState;") != 1 { missing.push("blendShapeToggleSoloState: blendShapeToggleSoloState"); }
    ok(&mut c, "source blendShapeToggleSoloState;");
    if int(&mut c, "exists getBlendShapeGroupChildItems;") != 1 { missing.push("blendShapeToggleSoloState: getBlendShapeGroupChildItems"); }
    ok(&mut c, "source blendShapeToggleSoloState;");
    if int(&mut c, "exists getBlendShapeParentItems;") != 1 { missing.push("blendShapeToggleSoloState: getBlendShapeParentItems"); }
    ok(&mut c, "source blendShapeToggleSoloState;");
    if int(&mut c, "exists getOtherVisibleAttrs;") != 1 { missing.push("blendShapeToggleSoloState: getOtherVisibleAttrs"); }
    ok(&mut c, "source blendShapeToggleSoloState;");
    if int(&mut c, "exists getTargetGroupChildItems;") != 1 { missing.push("blendShapeToggleSoloState: getTargetGroupChildItems"); }
    ok(&mut c, "source blendShapeToggleSoloState;");
    if int(&mut c, "exists getTargetParentItems;") != 1 { missing.push("blendShapeToggleSoloState: getTargetParentItems"); }
    ok(&mut c, "source buildImageFormatsMenu;");
    if int(&mut c, "exists buildImageFormatsMenu;") != 1 { missing.push("buildImageFormatsMenu: buildImageFormatsMenu"); }
    ok(&mut c, "source buildImageFormatsMenu;");
    if int(&mut c, "exists imageFormatIsIMFPlugin;") != 1 { missing.push("buildImageFormatsMenu: imageFormatIsIMFPlugin"); }
    ok(&mut c, "source buildImageFormatsMenu;");
    if int(&mut c, "exists imageFormatsMenuImfAttrId;") != 1 { missing.push("buildImageFormatsMenu: imageFormatsMenuImfAttrId"); }
    ok(&mut c, "source buildImageFormatsMenu;");
    if int(&mut c, "exists imageFormatsMenuImfExt;") != 1 { missing.push("buildImageFormatsMenu: imageFormatsMenuImfExt"); }
    ok(&mut c, "source buildImageFormatsMenu;");
    if int(&mut c, "exists imageFormatsMenuImfKey;") != 1 { missing.push("buildImageFormatsMenu: imageFormatsMenuImfKey"); }
    ok(&mut c, "source buildImageFormatsMenu;");
    if int(&mut c, "exists imageFormatsMenuSelectImfKey;") != 1 { missing.push("buildImageFormatsMenu: imageFormatsMenuSelectImfKey"); }
    ok(&mut c, "source buildSendToSubMenus;");
    if int(&mut c, "exists buildSendToAppMenu;") != 1 { missing.push("buildSendToSubMenus: buildSendToAppMenu"); }
    ok(&mut c, "source buildSendToSubMenus;");
    if int(&mut c, "exists buildSendToSubMenus;") != 1 { missing.push("buildSendToSubMenus: buildSendToSubMenus"); }
    ok(&mut c, "source buildSendToSubMenus;");
    if int(&mut c, "exists getSendToCommandForApp;") != 1 { missing.push("buildSendToSubMenus: getSendToCommandForApp"); }
    ok(&mut c, "source buildSendToSubMenus;");
    if int(&mut c, "exists setSendToStatusDisplayCallback;") != 1 { missing.push("buildSendToSubMenus: setSendToStatusDisplayCallback"); }
    ok(&mut c, "source buildSendToSubMenus;");
    if int(&mut c, "exists updateSendToAppMenu;") != 1 { missing.push("buildSendToSubMenus: updateSendToAppMenu"); }
    ok(&mut c, "source buildSendToSubMenus;");
    if int(&mut c, "exists updateSendToStatusDisplay;") != 1 { missing.push("buildSendToSubMenus: updateSendToStatusDisplay"); }
    ok(&mut c, "source contextXGenCutToolMM;");
    if int(&mut c, "exists contextXGenCutToolMM;") != 1 { missing.push("contextXGenCutToolMM: contextXGenCutToolMM"); }
    ok(&mut c, "source contextXGenCutToolMM;");
    if int(&mut c, "exists xgmSwitchCutMode;") != 1 { missing.push("contextXGenCutToolMM: xgmSwitchCutMode"); }
    ok(&mut c, "source contextXGenCutToolMM;");
    if int(&mut c, "exists xgmToggleCutFilterBackfaces;") != 1 { missing.push("contextXGenCutToolMM: xgmToggleCutFilterBackfaces"); }
    ok(&mut c, "source contextXGenCutToolMM;");
    if int(&mut c, "exists xgmToggleCutInvertFrozenEffect;") != 1 { missing.push("contextXGenCutToolMM: xgmToggleCutInvertFrozenEffect"); }
    ok(&mut c, "source contextXGenCutToolMM;");
    if int(&mut c, "exists xgmToggleCutPreselectionHighlight;") != 1 { missing.push("contextXGenCutToolMM: xgmToggleCutPreselectionHighlight"); }
    ok(&mut c, "source contextXGenCutToolMM;");
    if int(&mut c, "exists xgmToggleCutShowFrozen;") != 1 { missing.push("contextXGenCutToolMM: xgmToggleCutShowFrozen"); }
    ok(&mut c, "source createSuitesInteractionModeDialog;");
    if int(&mut c, "exists createSuitesInteractionModeDialog;") != 1 { missing.push("createSuitesInteractionModeDialog: createSuitesInteractionModeDialog"); }
    ok(&mut c, "source createSuitesInteractionModeDialog;");
    if int(&mut c, "exists getSuitesInteractionModeSettings;") != 1 { missing.push("createSuitesInteractionModeDialog: getSuitesInteractionModeSettings"); }
    ok(&mut c, "source createSuitesInteractionModeDialog;");
    if int(&mut c, "exists initializeSuitesInteractionModeSettings;") != 1 { missing.push("createSuitesInteractionModeDialog: initializeSuitesInteractionModeSettings"); }
    ok(&mut c, "source createSuitesInteractionModeDialog;");
    if int(&mut c, "exists restoreSuitesInteractionModeSettings;") != 1 { missing.push("createSuitesInteractionModeDialog: restoreSuitesInteractionModeSettings"); }
    ok(&mut c, "source createSuitesInteractionModeDialog;");
    if int(&mut c, "exists updateSuitesInteractionModeSettings;") != 1 { missing.push("createSuitesInteractionModeDialog: updateSuitesInteractionModeSettings"); }
    ok(&mut c, "source createSuitesInteractionModeDialog;");
    if int(&mut c, "exists updateSuitesSelectInteractionModeOptions;") != 1 { missing.push("createSuitesInteractionModeDialog: updateSuitesSelectInteractionModeOptions"); }
    ok(&mut c, "source gameVertexCountUtils;");
    if int(&mut c, "exists gameVertexCount_evalOptPrefix;") != 1 { missing.push("gameVertexCountUtils: gameVertexCount_evalOptPrefix"); }
    ok(&mut c, "source gameVertexCountUtils;");
    if int(&mut c, "exists gameVertexCount_evalOptPrefixActive;") != 1 { missing.push("gameVertexCountUtils: gameVertexCount_evalOptPrefixActive"); }
    ok(&mut c, "source gameVertexCountUtils;");
    if int(&mut c, "exists gameVertexCount_evalOptPrefixesAll;") != 1 { missing.push("gameVertexCountUtils: gameVertexCount_evalOptPrefixesAll"); }
    ok(&mut c, "source gameVertexCountUtils;");
    if int(&mut c, "exists gameVertexCount_evalOptScript;") != 1 { missing.push("gameVertexCountUtils: gameVertexCount_evalOptScript"); }
    ok(&mut c, "source gameVertexCountUtils;");
    if int(&mut c, "exists gameVertexCount_evalOptScriptActive;") != 1 { missing.push("gameVertexCountUtils: gameVertexCount_evalOptScriptActive"); }
    ok(&mut c, "source gameVertexCountUtils;");
    if int(&mut c, "exists gameVertexCount_evalOptScriptsAll;") != 1 { missing.push("gameVertexCountUtils: gameVertexCount_evalOptScriptsAll"); }
    assert!(missing.is_empty(), "{missing:?}");
}

#[test]
fn image_format_and_send_to_menus_build() {
    let mut c = Core::new();
    ok(&mut c, "source supportRenderers; window fmtWin; menu fmtMenu;");
    ok(&mut c, "source buildImageFormatsMenu; buildImageFormatsMenu(1, 1, 1, 1, 1);");
    assert!(int(&mut c, "menu -q -numberOfItems fmtMenu;") > 5);
    ok(&mut c, "source buildSendToSubMenus;");
    assert_eq!(ok(&mut c, "getSendToCommandForApp(\"Send\", \"Mudbox\");"), json!("SendAsNewSceneMudbox"));
    assert_eq!(ok(&mut c, "getSendToCommandForApp(\"Update\", \"Flame\");"), json!("UpdateCurrentSceneFlame"));
}

#[test]
fn suite_interaction_mode_preferences_round_trip() {
    let mut c = Core::new();
    ok(&mut c, "source createSuitesInteractionModeDialog;");
    ok(&mut c, "initializeSuitesInteractionModeSettings();");
    let before = ok(&mut c, "getSuitesInteractionModeSettings();");
    assert!(!before.as_str().unwrap_or("").is_empty(), "{before}");
    ok(&mut c, "updateSuitesInteractionModeSettings(); updateSuitesSelectInteractionModeOptions(); restoreSuitesInteractionModeSettings(0);");
}


#[test]
fn the_fillet_and_follicle_templates_build() {
    let mut c = Core::new();
    ok(&mut c, "source AEfilletCurveTemplate; source AEfollicleTemplate;");
    ok(&mut c, "createNode filletCurve -n fillet1; addAttr -ln isCircular -at bool fillet1; addAttr -ln isFreeformBlend -at bool fillet1; window filletWin; columnLayout filletCol; AEfilletCurveTemplate(\"fillet1\"); AEcircularNew(\"fillet1.isCircular\"); AEcircularReplace(\"fillet1.isCircular\"); AEfreeformBlendNew(\"fillet1.isFreeformBlend\"); AEfreeformBlendReplace(\"fillet1.isFreeformBlend\"); blendOptionControls(\"fillet1\");");
    ok(&mut c, "createNode follicle -n follicle1; string $foll[] = `ls -type follicle`; if (!`attributeExists \"simulationMethod\" $foll[0]`) addAttr -ln simulationMethod -at long $foll[0]; if (!`attributeExists \"overrideDynamics\" $foll[0]`) addAttr -ln overrideDynamics -at bool $foll[0]; if (!`attributeExists \"clumpWidth\" $foll[0]`) addAttr -ln clumpWidth -at double $foll[0]; if (!`attributeExists \"startCurveAttract\" $foll[0]`) addAttr -ln startCurveAttract -at double $foll[0]; if (!`attributeExists \"fixedSegmentLength\" $foll[0]`) addAttr -ln fixedSegmentLength -at bool $foll[0]; if (!`attributeExists \"stiffness\" $foll[0]`) addAttr -ln stiffness -at double $foll[0]; if (!`attributeExists \"stiffnessScale\" $foll[0]`) addAttr -ln stiffnessScale -at double $foll[0]; if (!`attributeExists \"lengthFlex\" $foll[0]`) addAttr -ln lengthFlex -at double $foll[0]; if (!`attributeExists \"damp\" $foll[0]`) addAttr -ln damp -at double $foll[0]; if (!`attributeExists \"sampleDensity\" $foll[0]`) addAttr -ln sampleDensity -at double $foll[0]; if (!`attributeExists \"segmentLength\" $foll[0]`) addAttr -ln segmentLength -at double $foll[0]; if (!`attributeExists \"attractionScale\" $foll[0]`) addAttr -ln attractionScale -at double $foll[0]; if (!`attributeExists \"attractionDamp\" $foll[0]`) addAttr -ln attractionDamp -at double $foll[0]; if (!`attributeExists \"clumpWidthScale\" $foll[0]`) addAttr -ln clumpWidthScale -at double $foll[0]; if (!`attributeExists \"pointLock\" $foll[0]`) addAttr -ln pointLock -at long $foll[0]; if (!`attributeExists \"restPose\" $foll[0]`) addAttr -ln restPose -at long $foll[0]; if (!`attributeExists \"collide\" $foll[0]`) addAttr -ln collide -at bool $foll[0]; window follWin; columnLayout follCol; AEfollicleTemplate($foll[0]); AEfolliceUpdateSampling($foll[0]); AEfollicleUpdateClumpWidth($foll[0]); AEfollicleUpdateOverrideDynamics($foll[0]); AEfollicleUpdateSimulationMethod($foll[0]); AEfollicleUpdateStartAttract($foll[0]);");
}

#[test]
fn the_ik_system_template_builds_its_solver_list() {
    let mut c = Core::new();
    ok(&mut c, "source AEikSystemTemplate; createNode ikRPsolver; createNode ikSCsolver; createNode ikSystem -n ikSystem1; window ikSysWin; columnLayout ikSysCol; AEikSystemTemplate(\"ikSystem1\");");
}

#[test]
fn the_nurbs_tessellation_template_builds() {
    let mut c = Core::new();
    ok(&mut c, "source AEnurbsTessellateTemplate; createNode nurbsTessellate -n tess1; window tessWin; columnLayout tessCol; AEnurbsTessellateTemplate(\"tess1\"); AEnurbsAdvancedTessControls(\"tess1\"); AEnurbsCheckTessSmoothEdge(\"tess1\"); AEnurbsFormatControls(\"tess1\"); AEnurbsUseChordHeightControls(\"tess1\"); AEnurbsUseChordHeightRatioControls(\"tess1\");");
}

#[test]
fn the_place3d_and_ramp_templates_build() {
    let mut c = Core::new();
    ok(&mut c, "source AEplace3dTextureTemplate; source AErampTemplate;");
    ok(&mut c, "createNode place3dTexture -n place1; window placeWin; columnLayout placeCol; AEplace3dTextureTemplate(\"place1\");");
    ok(&mut c, "createNode ramp -n ramp1; window rampWin; columnLayout rampCol; AErampTemplate(\"ramp1\");");
}




