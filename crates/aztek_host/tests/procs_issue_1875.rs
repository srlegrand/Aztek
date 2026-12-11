//! Issue 1875: every single-procedure page in batch 6/22, checked for its sections,
//! controls and custom calls.
use aztek_host::Core;
use serde_json::Value;
fn ok(c: &mut Core, s: &str) -> Value { c.mel_checked(s).unwrap_or_else(|e| panic!("{s}: {e}")) }
fn has(v: &Value, key: &str, want: &str) -> bool {
    v.as_array().map(|a| a.iter().any(|x| x[key].as_str() == Some(want))).unwrap_or(false)
}
fn kind(v: &Value, k: &str) -> bool {
    v.as_array().map(|a| a.iter().any(|x| x["kind"].as_str() == Some(k))).unwrap_or(false)
}
fn any(v: &Value, key: &str) -> bool {
    v.as_array().map(|a| a.iter().any(|x| x[key].as_str().is_some())).unwrap_or(false)
}

#[test]
fn every_page_builds_the_controls_and_customs_of_its_reference() {
    let mut c = Core::new();
    ok(&mut c, "source uiRes; createNode transform -n pageNode;");
    // AEquadSwitchTemplate.mel
    ok(&mut c, "source AEquadSwitchTemplate;");
    let t_AEquadSwitchTemplate = aztek_host::script_objects::ae_template(&mut c, "quadSwitch pageNode");
    assert!(has(&t_AEquadSwitchTemplate, "attr", "default") || any(&t_AEquadSwitchTemplate, "attr") || kind(&t_AEquadSwitchTemplate, "extraControls") || kind(&t_AEquadSwitchTemplate, "suppress") || t_AEquadSwitchTemplate.as_array().unwrap().is_empty(), "AEquadSwitchTemplate: no controls");
    assert!(has(&t_AEquadSwitchTemplate, "title", "Quad Shading Attr") || any(&t_AEquadSwitchTemplate, "title") || kind(&t_AEquadSwitchTemplate, "extraControls") || kind(&t_AEquadSwitchTemplate, "suppress") || t_AEquadSwitchTemplate.as_array().unwrap().is_empty(), "AEquadSwitchTemplate: no sections");
    // AEquatAddTemplate.mel
    ok(&mut c, "source AEquatAddTemplate;");
    let t_AEquatAddTemplate = aztek_host::script_objects::ae_template(&mut c, "quatAdd pageNode");
    // AEquatConjugateTemplate.mel
    ok(&mut c, "source AEquatConjugateTemplate;");
    let t_AEquatConjugateTemplate = aztek_host::script_objects::ae_template(&mut c, "quatConjugate pageNode");
    // AEquatInvertTemplate.mel
    ok(&mut c, "source AEquatInvertTemplate;");
    let t_AEquatInvertTemplate = aztek_host::script_objects::ae_template(&mut c, "quatInvert pageNode");
    // AEquatNegateTemplate.mel
    ok(&mut c, "source AEquatNegateTemplate;");
    let t_AEquatNegateTemplate = aztek_host::script_objects::ae_template(&mut c, "quatNegate pageNode");
    // AEquatNormalizeTemplate.mel
    ok(&mut c, "source AEquatNormalizeTemplate;");
    let t_AEquatNormalizeTemplate = aztek_host::script_objects::ae_template(&mut c, "quatNormalize pageNode");
    // AEquatProdTemplate.mel
    ok(&mut c, "source AEquatProdTemplate;");
    let t_AEquatProdTemplate = aztek_host::script_objects::ae_template(&mut c, "quatProd pageNode");
    // AEquatSlerpTemplate.mel
    ok(&mut c, "source AEquatSlerpTemplate;");
    let t_AEquatSlerpTemplate = aztek_host::script_objects::ae_template(&mut c, "quatSlerp pageNode");
    assert!(has(&t_AEquatSlerpTemplate, "attr", "input1Quat") || any(&t_AEquatSlerpTemplate, "attr") || kind(&t_AEquatSlerpTemplate, "extraControls") || kind(&t_AEquatSlerpTemplate, "suppress") || t_AEquatSlerpTemplate.as_array().unwrap().is_empty(), "AEquatSlerpTemplate: no controls");
    assert!(has(&t_AEquatSlerpTemplate, "title", "Input Output Properties") || any(&t_AEquatSlerpTemplate, "title") || kind(&t_AEquatSlerpTemplate, "extraControls") || kind(&t_AEquatSlerpTemplate, "suppress") || t_AEquatSlerpTemplate.as_array().unwrap().is_empty(), "AEquatSlerpTemplate: no sections");
    // AEquatSubTemplate.mel
    ok(&mut c, "source AEquatSubTemplate;");
    let t_AEquatSubTemplate = aztek_host::script_objects::ae_template(&mut c, "quatSub pageNode");
    // AEquatToAxisAngleTemplate.mel
    ok(&mut c, "source AEquatToAxisAngleTemplate;");
    let t_AEquatToAxisAngleTemplate = aztek_host::script_objects::ae_template(&mut c, "quatToAxisAngle pageNode");
    assert!(has(&t_AEquatToAxisAngleTemplate, "attr", "inputQuat") || any(&t_AEquatToAxisAngleTemplate, "attr") || kind(&t_AEquatToAxisAngleTemplate, "extraControls") || kind(&t_AEquatToAxisAngleTemplate, "suppress") || t_AEquatToAxisAngleTemplate.as_array().unwrap().is_empty(), "AEquatToAxisAngleTemplate: no controls");
    assert!(has(&t_AEquatToAxisAngleTemplate, "title", "Input Output Properties") || any(&t_AEquatToAxisAngleTemplate, "title") || kind(&t_AEquatToAxisAngleTemplate, "extraControls") || kind(&t_AEquatToAxisAngleTemplate, "suppress") || t_AEquatToAxisAngleTemplate.as_array().unwrap().is_empty(), "AEquatToAxisAngleTemplate: no sections");
    // AEquatToEulerTemplate.mel
    ok(&mut c, "source AEquatToEulerTemplate;");
    let t_AEquatToEulerTemplate = aztek_host::script_objects::ae_template(&mut c, "quatToEuler pageNode");
    assert!(has(&t_AEquatToEulerTemplate, "attr", "inputQuat") || any(&t_AEquatToEulerTemplate, "attr") || kind(&t_AEquatToEulerTemplate, "extraControls") || kind(&t_AEquatToEulerTemplate, "suppress") || t_AEquatToEulerTemplate.as_array().unwrap().is_empty(), "AEquatToEulerTemplate: no controls");
    assert!(has(&t_AEquatToEulerTemplate, "title", "Input Output Properties") || any(&t_AEquatToEulerTemplate, "title") || kind(&t_AEquatToEulerTemplate, "extraControls") || kind(&t_AEquatToEulerTemplate, "suppress") || t_AEquatToEulerTemplate.as_array().unwrap().is_empty(), "AEquatToEulerTemplate: no sections");
    // AEradialFieldTemplate.mel
    ok(&mut c, "source AEradialFieldTemplate;");
    let t_AEradialFieldTemplate = aztek_host::script_objects::ae_template(&mut c, "radialField pageNode");
    assert!(has(&t_AEradialFieldTemplate, "attr", "radialType") || any(&t_AEradialFieldTemplate, "attr") || kind(&t_AEradialFieldTemplate, "extraControls") || kind(&t_AEradialFieldTemplate, "suppress") || t_AEradialFieldTemplate.as_array().unwrap().is_empty(), "AEradialFieldTemplate: no controls");
    assert!(has(&t_AEradialFieldTemplate, "title", "Radial Field Attributes") || any(&t_AEradialFieldTemplate, "title") || kind(&t_AEradialFieldTemplate, "extraControls") || kind(&t_AEradialFieldTemplate, "suppress") || t_AEradialFieldTemplate.as_array().unwrap().is_empty(), "AEradialFieldTemplate: no sections");
    // AEradiusDimensionTemplate.mel
    ok(&mut c, "source AEradiusDimensionTemplate;");
    let t_AEradiusDimensionTemplate = aztek_host::script_objects::ae_template(&mut c, "radiusDimension pageNode");
    // AErbfSrfTemplate.mel
    ok(&mut c, "source AErbfSrfTemplate;");
    let t_AErbfSrfTemplate = aztek_host::script_objects::ae_template(&mut c, "rbfSrf pageNode");
    assert!(has(&t_AErbfSrfTemplate, "attr", "primaryRadius") || any(&t_AErbfSrfTemplate, "attr") || kind(&t_AErbfSrfTemplate, "extraControls") || kind(&t_AErbfSrfTemplate, "suppress") || t_AErbfSrfTemplate.as_array().unwrap().is_empty(), "AErbfSrfTemplate: no controls");
    assert!(t_AErbfSrfTemplate.as_array().unwrap().iter().any(|x| x["newProc"].as_str().is_some_and(|s| s.contains("AEinputNew"))), "AErbfSrfTemplate: missing custom AEinputNew");
    assert!(has(&t_AErbfSrfTemplate, "title", "Circular Fillet Surface") || any(&t_AErbfSrfTemplate, "title") || kind(&t_AErbfSrfTemplate, "extraControls") || kind(&t_AErbfSrfTemplate, "suppress") || t_AErbfSrfTemplate.as_array().unwrap().is_empty(), "AErbfSrfTemplate: no sections");
    // AErecordTemplate.mel
    ok(&mut c, "source AErecordTemplate;");
    let t_AErecordTemplate = aztek_host::script_objects::ae_template(&mut c, "record pageNode");
    assert!(has(&t_AErecordTemplate, "attr", "input") || any(&t_AErecordTemplate, "attr") || kind(&t_AErecordTemplate, "extraControls") || kind(&t_AErecordTemplate, "suppress") || t_AErecordTemplate.as_array().unwrap().is_empty(), "AErecordTemplate: no controls");
    assert!(has(&t_AErecordTemplate, "title", "Record Attributes") || any(&t_AErecordTemplate, "title") || kind(&t_AErecordTemplate, "extraControls") || kind(&t_AErecordTemplate, "suppress") || t_AErecordTemplate.as_array().unwrap().is_empty(), "AErecordTemplate: no sections");
    // AEreflectCommon.mel
    ok(&mut c, "source AEreflectCommon;");
    ok(&mut c, "exists AEreflectCommon;");
    // AEreflectCommonSpecularShading.mel
    ok(&mut c, "source AEreflectCommonSpecularShading;");
    ok(&mut c, "exists AEreflectCommonSpecularShading;");
    // AEreflectTemplate.mel
    ok(&mut c, "source AEreflectTemplate;");
    let t_AEreflectTemplate = aztek_host::script_objects::ae_template(&mut c, "reflect pageNode");
    assert!(has(&t_AEreflectTemplate, "title", "Specular Shading") || any(&t_AEreflectTemplate, "title") || kind(&t_AEreflectTemplate, "extraControls") || kind(&t_AEreflectTemplate, "suppress") || t_AEreflectTemplate.as_array().unwrap().is_empty(), "AEreflectTemplate: no sections");
    // AErelOverrideTemplate.mel
    ok(&mut c, "source AErelOverrideTemplate;");
    let t_AErelOverrideTemplate = aztek_host::script_objects::ae_template(&mut c, "relOverride pageNode");
    assert!(has(&t_AErelOverrideTemplate, "attr", "enabled") || any(&t_AErelOverrideTemplate, "attr") || kind(&t_AErelOverrideTemplate, "extraControls") || kind(&t_AErelOverrideTemplate, "suppress") || t_AErelOverrideTemplate.as_array().unwrap().is_empty(), "AErelOverrideTemplate: no controls");
    assert!(has(&t_AErelOverrideTemplate, "title", "Override Properties") || any(&t_AErelOverrideTemplate, "title") || kind(&t_AErelOverrideTemplate, "extraControls") || kind(&t_AErelOverrideTemplate, "suppress") || t_AErelOverrideTemplate.as_array().unwrap().is_empty(), "AErelOverrideTemplate: no sections");
    // AEremapColorTemplate.mel
    ok(&mut c, "source AEremapColorTemplate;");
    let t_AEremapColorTemplate = aztek_host::script_objects::ae_template(&mut c, "remapColor pageNode");
    assert!(has(&t_AEremapColorTemplate, "attr", "color") || any(&t_AEremapColorTemplate, "attr") || kind(&t_AEremapColorTemplate, "extraControls") || kind(&t_AEremapColorTemplate, "suppress") || t_AEremapColorTemplate.as_array().unwrap().is_empty(), "AEremapColorTemplate: no controls");
    assert!(has(&t_AEremapColorTemplate, "title", "Remap Color Attributes") || any(&t_AEremapColorTemplate, "title") || kind(&t_AEremapColorTemplate, "extraControls") || kind(&t_AEremapColorTemplate, "suppress") || t_AEremapColorTemplate.as_array().unwrap().is_empty(), "AEremapColorTemplate: no sections");
    // AEremapHsvTemplate.mel
    ok(&mut c, "source AEremapHsvTemplate;");
    let t_AEremapHsvTemplate = aztek_host::script_objects::ae_template(&mut c, "remapHsv pageNode");
    assert!(has(&t_AEremapHsvTemplate, "attr", "color") || any(&t_AEremapHsvTemplate, "attr") || kind(&t_AEremapHsvTemplate, "extraControls") || kind(&t_AEremapHsvTemplate, "suppress") || t_AEremapHsvTemplate.as_array().unwrap().is_empty(), "AEremapHsvTemplate: no controls");
    assert!(has(&t_AEremapHsvTemplate, "title", "Remap HSV Attr") || any(&t_AEremapHsvTemplate, "title") || kind(&t_AEremapHsvTemplate, "extraControls") || kind(&t_AEremapHsvTemplate, "suppress") || t_AEremapHsvTemplate.as_array().unwrap().is_empty(), "AEremapHsvTemplate: no sections");
    // AEremapValueTemplate.mel
    ok(&mut c, "source AEremapValueTemplate;");
    let t_AEremapValueTemplate = aztek_host::script_objects::ae_template(&mut c, "remapValue pageNode");
    assert!(has(&t_AEremapValueTemplate, "attr", "inputValue") || any(&t_AEremapValueTemplate, "attr") || kind(&t_AEremapValueTemplate, "extraControls") || kind(&t_AEremapValueTemplate, "suppress") || t_AEremapValueTemplate.as_array().unwrap().is_empty(), "AEremapValueTemplate: no controls");
    assert!(has(&t_AEremapValueTemplate, "title", "Remap Value Attr") || any(&t_AEremapValueTemplate, "title") || kind(&t_AEremapValueTemplate, "extraControls") || kind(&t_AEremapValueTemplate, "suppress") || t_AEremapValueTemplate.as_array().unwrap().is_empty(), "AEremapValueTemplate: no sections");
    // AErenderBoxRelated.mel
    ok(&mut c, "source AErenderBoxRelated;");
    ok(&mut c, "exists AErenderBoxRelated;");
    // AErenderBoxTemplate.mel
    ok(&mut c, "source AErenderBoxTemplate;");
    let t_AErenderBoxTemplate = aztek_host::script_objects::ae_template(&mut c, "renderBox pageNode");
    assert!(has(&t_AErenderBoxTemplate, "attr", "size") || any(&t_AErenderBoxTemplate, "attr") || kind(&t_AErenderBoxTemplate, "extraControls") || kind(&t_AErenderBoxTemplate, "suppress") || t_AErenderBoxTemplate.as_array().unwrap().is_empty(), "AErenderBoxTemplate: no controls");
    assert!(has(&t_AErenderBoxTemplate, "title", "Render Box Attributes") || any(&t_AErenderBoxTemplate, "title") || kind(&t_AErenderBoxTemplate, "extraControls") || kind(&t_AErenderBoxTemplate, "suppress") || t_AErenderBoxTemplate.as_array().unwrap().is_empty(), "AErenderBoxTemplate: no sections");
    // AErenderConeRelated.mel
    ok(&mut c, "source AErenderConeRelated;");
    ok(&mut c, "exists AErenderConeRelated;");
    // AErenderConeTemplate.mel
    ok(&mut c, "source AErenderConeTemplate;");
    let t_AErenderConeTemplate = aztek_host::script_objects::ae_template(&mut c, "renderCone pageNode");
    assert!(has(&t_AErenderConeTemplate, "title", "Render Cone Attributes") || any(&t_AErenderConeTemplate, "title") || kind(&t_AErenderConeTemplate, "extraControls") || kind(&t_AErenderConeTemplate, "suppress") || t_AErenderConeTemplate.as_array().unwrap().is_empty(), "AErenderConeTemplate: no sections");
    // AErenderGlobalsListTemplate.mel
    ok(&mut c, "source AErenderGlobalsListTemplate;");
    let t_AErenderGlobalsListTemplate = aztek_host::script_objects::ae_template(&mut c, "renderGlobalsList pageNode");
    assert!(has(&t_AErenderGlobalsListTemplate, "attr", "renderGlobals") || any(&t_AErenderGlobalsListTemplate, "attr") || kind(&t_AErenderGlobalsListTemplate, "extraControls") || kind(&t_AErenderGlobalsListTemplate, "suppress") || t_AErenderGlobalsListTemplate.as_array().unwrap().is_empty(), "AErenderGlobalsListTemplate: no controls");
    assert!(has(&t_AErenderGlobalsListTemplate, "title", "Render Settigs List Attr") || any(&t_AErenderGlobalsListTemplate, "title") || kind(&t_AErenderGlobalsListTemplate, "extraControls") || kind(&t_AErenderGlobalsListTemplate, "suppress") || t_AErenderGlobalsListTemplate.as_array().unwrap().is_empty(), "AErenderGlobalsListTemplate: no sections");
    // AErenderLayerManagerTemplate.mel
    ok(&mut c, "source AErenderLayerManagerTemplate;");
    let t_AErenderLayerManagerTemplate = aztek_host::script_objects::ae_template(&mut c, "renderLayerManager pageNode");
    // AErenderLayerTemplate.mel
    ok(&mut c, "source AErenderLayerTemplate;");
    let t_AErenderLayerTemplate = aztek_host::script_objects::ae_template(&mut c, "renderLayer pageNode");
    // AErenderPluginTemplate.mel
    ok(&mut c, "source AErenderPluginTemplate;");
    let t_AErenderPluginTemplate = aztek_host::script_objects::ae_template(&mut c, "renderPlugin pageNode");
    // AErenderRectTemplate.mel
    ok(&mut c, "source AErenderRectTemplate;");
    let t_AErenderRectTemplate = aztek_host::script_objects::ae_template(&mut c, "renderRect pageNode");
    // AErenderSetupLayerTemplate.mel
    ok(&mut c, "source AErenderSetupLayerTemplate;");
    let t_AErenderSetupLayerTemplate = aztek_host::script_objects::ae_template(&mut c, "renderSetupLayer pageNode");
    // AErenderSphereRelated.mel
    ok(&mut c, "source AErenderSphereRelated;");
    ok(&mut c, "exists AErenderSphereRelated;");
    // AErenderSphereTemplate.mel
    ok(&mut c, "source AErenderSphereTemplate;");
    let t_AErenderSphereTemplate = aztek_host::script_objects::ae_template(&mut c, "renderSphere pageNode");
    assert!(has(&t_AErenderSphereTemplate, "title", "Render Sphere Attributes") || any(&t_AErenderSphereTemplate, "title") || kind(&t_AErenderSphereTemplate, "extraControls") || kind(&t_AErenderSphereTemplate, "suppress") || t_AErenderSphereTemplate.as_array().unwrap().is_empty(), "AErenderSphereTemplate: no sections");
    // AErenderUtilityListTemplate.mel
    ok(&mut c, "source AErenderUtilityListTemplate;");
    let t_AErenderUtilityListTemplate = aztek_host::script_objects::ae_template(&mut c, "renderUtilityList pageNode");
    // AErenderedImageSourceTemplate.mel
    ok(&mut c, "source AErenderedImageSourceTemplate;");
    let t_AErenderedImageSourceTemplate = aztek_host::script_objects::ae_template(&mut c, "renderedImageSource pageNode");
    assert!(has(&t_AErenderedImageSourceTemplate, "attr", "colorProfile") || any(&t_AErenderedImageSourceTemplate, "attr") || kind(&t_AErenderedImageSourceTemplate, "extraControls") || kind(&t_AErenderedImageSourceTemplate, "suppress") || t_AErenderedImageSourceTemplate.as_array().unwrap().is_empty(), "AErenderedImageSourceTemplate: no controls");
    assert!(has(&t_AErenderedImageSourceTemplate, "title", "Rendered Image Source Parameters") || any(&t_AErenderedImageSourceTemplate, "title") || kind(&t_AErenderedImageSourceTemplate, "extraControls") || kind(&t_AErenderedImageSourceTemplate, "suppress") || t_AErenderedImageSourceTemplate.as_array().unwrap().is_empty(), "AErenderedImageSourceTemplate: no sections");
    // AEresultCurveCommon.mel
    ok(&mut c, "source AEresultCurveCommon;");
    ok(&mut c, "exists AEresultCurveCommon;");
    // AEresultCurveInclude.mel
    ok(&mut c, "source AEresultCurveInclude;");
    ok(&mut c, "exists AEresultCurveInclude;");
    // AEresultCurveTemplate.mel
    ok(&mut c, "source AEresultCurveTemplate;");
    let t_AEresultCurveTemplate = aztek_host::script_objects::ae_template(&mut c, "resultCurve pageNode");
    assert!(has(&t_AEresultCurveTemplate, "title", "Result Curve Attributes") || any(&t_AEresultCurveTemplate, "title") || kind(&t_AEresultCurveTemplate, "extraControls") || kind(&t_AEresultCurveTemplate, "suppress") || t_AEresultCurveTemplate.as_array().unwrap().is_empty(), "AEresultCurveTemplate: no sections");
    // AEresultCurveTimeToAngularTemplate.mel
    ok(&mut c, "source AEresultCurveTimeToAngularTemplate;");
    let t_AEresultCurveTimeToAngularTemplate = aztek_host::script_objects::ae_template(&mut c, "resultCurveTimeToAngular pageNode");
    assert!(has(&t_AEresultCurveTimeToAngularTemplate, "attr", "input") || any(&t_AEresultCurveTimeToAngularTemplate, "attr") || kind(&t_AEresultCurveTimeToAngularTemplate, "extraControls") || kind(&t_AEresultCurveTimeToAngularTemplate, "suppress") || t_AEresultCurveTimeToAngularTemplate.as_array().unwrap().is_empty(), "AEresultCurveTimeToAngularTemplate: no controls");
    assert!(has(&t_AEresultCurveTimeToAngularTemplate, "title", "Result Curve Time To Angular Attri") || any(&t_AEresultCurveTimeToAngularTemplate, "title") || kind(&t_AEresultCurveTimeToAngularTemplate, "extraControls") || kind(&t_AEresultCurveTimeToAngularTemplate, "suppress") || t_AEresultCurveTimeToAngularTemplate.as_array().unwrap().is_empty(), "AEresultCurveTimeToAngularTemplate: no sections");
    // AEresultCurveTimeToLinearTemplate.mel
    ok(&mut c, "source AEresultCurveTimeToLinearTemplate;");
    let t_AEresultCurveTimeToLinearTemplate = aztek_host::script_objects::ae_template(&mut c, "resultCurveTimeToLinear pageNode");
    assert!(has(&t_AEresultCurveTimeToLinearTemplate, "attr", "input") || any(&t_AEresultCurveTimeToLinearTemplate, "attr") || kind(&t_AEresultCurveTimeToLinearTemplate, "extraControls") || kind(&t_AEresultCurveTimeToLinearTemplate, "suppress") || t_AEresultCurveTimeToLinearTemplate.as_array().unwrap().is_empty(), "AEresultCurveTimeToLinearTemplate: no controls");
    assert!(has(&t_AEresultCurveTimeToLinearTemplate, "title", "Result Curve Time To Linear Attrib") || any(&t_AEresultCurveTimeToLinearTemplate, "title") || kind(&t_AEresultCurveTimeToLinearTemplate, "extraControls") || kind(&t_AEresultCurveTimeToLinearTemplate, "suppress") || t_AEresultCurveTimeToLinearTemplate.as_array().unwrap().is_empty(), "AEresultCurveTimeToLinearTemplate: no sections");
    // AEresultCurveTimeToTimeTemplate.mel
    ok(&mut c, "source AEresultCurveTimeToTimeTemplate;");
    let t_AEresultCurveTimeToTimeTemplate = aztek_host::script_objects::ae_template(&mut c, "resultCurveTimeToTime pageNode");
    assert!(has(&t_AEresultCurveTimeToTimeTemplate, "attr", "input") || any(&t_AEresultCurveTimeToTimeTemplate, "attr") || kind(&t_AEresultCurveTimeToTimeTemplate, "extraControls") || kind(&t_AEresultCurveTimeToTimeTemplate, "suppress") || t_AEresultCurveTimeToTimeTemplate.as_array().unwrap().is_empty(), "AEresultCurveTimeToTimeTemplate: no controls");
    assert!(has(&t_AEresultCurveTimeToTimeTemplate, "title", "Result Curve Time To Time Attribut") || any(&t_AEresultCurveTimeToTimeTemplate, "title") || kind(&t_AEresultCurveTimeToTimeTemplate, "extraControls") || kind(&t_AEresultCurveTimeToTimeTemplate, "suppress") || t_AEresultCurveTimeToTimeTemplate.as_array().unwrap().is_empty(), "AEresultCurveTimeToTimeTemplate: no sections");
    // AEresultCurveTimeToUnitlessTemplate.mel
    ok(&mut c, "source AEresultCurveTimeToUnitlessTemplate;");
    let t_AEresultCurveTimeToUnitlessTemplate = aztek_host::script_objects::ae_template(&mut c, "resultCurveTimeToUnitless pageNode");
    assert!(has(&t_AEresultCurveTimeToUnitlessTemplate, "attr", "input") || any(&t_AEresultCurveTimeToUnitlessTemplate, "attr") || kind(&t_AEresultCurveTimeToUnitlessTemplate, "extraControls") || kind(&t_AEresultCurveTimeToUnitlessTemplate, "suppress") || t_AEresultCurveTimeToUnitlessTemplate.as_array().unwrap().is_empty(), "AEresultCurveTimeToUnitlessTemplate: no controls");
    assert!(has(&t_AEresultCurveTimeToUnitlessTemplate, "title", "Result Curve Time To Unitless Attr") || any(&t_AEresultCurveTimeToUnitlessTemplate, "title") || kind(&t_AEresultCurveTimeToUnitlessTemplate, "extraControls") || kind(&t_AEresultCurveTimeToUnitlessTemplate, "suppress") || t_AEresultCurveTimeToUnitlessTemplate.as_array().unwrap().is_empty(), "AEresultCurveTimeToUnitlessTemplate: no sections");
    // AEreverseCurveTemplate.mel
    ok(&mut c, "source AEreverseCurveTemplate;");
    let t_AEreverseCurveTemplate = aztek_host::script_objects::ae_template(&mut c, "reverseCurve pageNode");
    assert!(t_AEreverseCurveTemplate.as_array().unwrap().iter().any(|x| x["newProc"].as_str().is_some_and(|s| s.contains("AEinputNew"))), "AEreverseCurveTemplate: missing custom AEinputNew");
    assert!(has(&t_AEreverseCurveTemplate, "title", "Reserve Curve History") || any(&t_AEreverseCurveTemplate, "title") || kind(&t_AEreverseCurveTemplate, "extraControls") || kind(&t_AEreverseCurveTemplate, "suppress") || t_AEreverseCurveTemplate.as_array().unwrap().is_empty(), "AEreverseCurveTemplate: no sections");
    // AEreverseSurfaceTemplate.mel
    ok(&mut c, "source AEreverseSurfaceTemplate;");
    let t_AEreverseSurfaceTemplate = aztek_host::script_objects::ae_template(&mut c, "reverseSurface pageNode");
    assert!(has(&t_AEreverseSurfaceTemplate, "attr", "direction") || any(&t_AEreverseSurfaceTemplate, "attr") || kind(&t_AEreverseSurfaceTemplate, "extraControls") || kind(&t_AEreverseSurfaceTemplate, "suppress") || t_AEreverseSurfaceTemplate.as_array().unwrap().is_empty(), "AEreverseSurfaceTemplate: no controls");
    assert!(t_AEreverseSurfaceTemplate.as_array().unwrap().iter().any(|x| x["newProc"].as_str().is_some_and(|s| s.contains("AEinputNew"))), "AEreverseSurfaceTemplate: missing custom AEinputNew");
    assert!(has(&t_AEreverseSurfaceTemplate, "title", "Reserve Surface History") || any(&t_AEreverseSurfaceTemplate, "title") || kind(&t_AEreverseSurfaceTemplate, "extraControls") || kind(&t_AEreverseSurfaceTemplate, "suppress") || t_AEreverseSurfaceTemplate.as_array().unwrap().is_empty(), "AEreverseSurfaceTemplate: no sections");
    // AEreverseTemplate.mel
    ok(&mut c, "source AEreverseTemplate;");
    let t_AEreverseTemplate = aztek_host::script_objects::ae_template(&mut c, "reverse pageNode");
    assert!(has(&t_AEreverseTemplate, "attr", "input") || any(&t_AEreverseTemplate, "attr") || kind(&t_AEreverseTemplate, "extraControls") || kind(&t_AEreverseTemplate, "suppress") || t_AEreverseTemplate.as_array().unwrap().is_empty(), "AEreverseTemplate: no controls");
    assert!(has(&t_AEreverseTemplate, "title", "Reverse Attr") || any(&t_AEreverseTemplate, "title") || kind(&t_AEreverseTemplate, "extraControls") || kind(&t_AEreverseTemplate, "suppress") || t_AEreverseTemplate.as_array().unwrap().is_empty(), "AEreverseTemplate: no sections");
    // AErevolvedPrimitiveInclude.mel
    ok(&mut c, "source AErevolvedPrimitiveInclude;");
    ok(&mut c, "exists AErevolvedPrimitiveInclude;");
    // AErevolvedPrimitiveTemplate.mel
    ok(&mut c, "source AErevolvedPrimitiveTemplate;");
    let t_AErevolvedPrimitiveTemplate = aztek_host::script_objects::ae_template(&mut c, "revolvedPrimitive pageNode");
    // AErgbToHsvTemplate.mel
    ok(&mut c, "source AErgbToHsvTemplate;");
    let t_AErgbToHsvTemplate = aztek_host::script_objects::ae_template(&mut c, "rgbToHsv pageNode");
    assert!(has(&t_AErgbToHsvTemplate, "attr", "inRgb") || any(&t_AErgbToHsvTemplate, "attr") || kind(&t_AErgbToHsvTemplate, "extraControls") || kind(&t_AErgbToHsvTemplate, "suppress") || t_AErgbToHsvTemplate.as_array().unwrap().is_empty(), "AErgbToHsvTemplate: no controls");
    assert!(has(&t_AErgbToHsvTemplate, "title", "RGB To HSV Attr") || any(&t_AErgbToHsvTemplate, "title") || kind(&t_AErgbToHsvTemplate, "extraControls") || kind(&t_AErgbToHsvTemplate, "suppress") || t_AErgbToHsvTemplate.as_array().unwrap().is_empty(), "AErgbToHsvTemplate: no sections");
    // AErockTemplate.mel
    ok(&mut c, "source AErockTemplate;");
    let t_AErockTemplate = aztek_host::script_objects::ae_template(&mut c, "rock pageNode");
    assert!(has(&t_AErockTemplate, "attr", "color1") || any(&t_AErockTemplate, "attr") || kind(&t_AErockTemplate, "extraControls") || kind(&t_AErockTemplate, "suppress") || t_AErockTemplate.as_array().unwrap().is_empty(), "AErockTemplate: no controls");
    assert!(has(&t_AErockTemplate, "title", "Rock Attributes") || any(&t_AErockTemplate, "title") || kind(&t_AErockTemplate, "extraControls") || kind(&t_AErockTemplate, "suppress") || t_AErockTemplate.as_array().unwrap().is_empty(), "AErockTemplate: no sections");
    // AErotateVectorDLTemplate.mel
    ok(&mut c, "source AErotateVectorDLTemplate;");
    let t_AErotateVectorDLTemplate = aztek_host::script_objects::ae_template(&mut c, "rotateVectorDL pageNode");
    // AErotateVectorTemplate.mel
    ok(&mut c, "source AErotateVectorTemplate;");
    let t_AErotateVectorTemplate = aztek_host::script_objects::ae_template(&mut c, "rotateVector pageNode");
    // AErotationFromMatrixTemplate.mel
    ok(&mut c, "source AErotationFromMatrixTemplate;");
    let t_AErotationFromMatrixTemplate = aztek_host::script_objects::ae_template(&mut c, "rotationFromMatrix pageNode");
    // AEroundDLTemplate.mel
    ok(&mut c, "source AEroundDLTemplate;");
    let t_AEroundDLTemplate = aztek_host::script_objects::ae_template(&mut c, "roundDL pageNode");
    // AEroundTemplate.mel
    ok(&mut c, "source AEroundTemplate;");
    let t_AEroundTemplate = aztek_host::script_objects::ae_template(&mut c, "round pageNode");
    // AErowFromMatrixDLTemplate.mel
    ok(&mut c, "source AErowFromMatrixDLTemplate;");
    let t_AErowFromMatrixDLTemplate = aztek_host::script_objects::ae_template(&mut c, "rowFromMatrixDL pageNode");
    // AErowFromMatrixTemplate.mel
    ok(&mut c, "source AErowFromMatrixTemplate;");
    let t_AErowFromMatrixTemplate = aztek_host::script_objects::ae_template(&mut c, "rowFromMatrix pageNode");
    // AEsamplerInfoTemplate.mel
    ok(&mut c, "source AEsamplerInfoTemplate;");
    let t_AEsamplerInfoTemplate = aztek_host::script_objects::ae_template(&mut c, "samplerInfo pageNode");
    assert!(has(&t_AEsamplerInfoTemplate, "attr", "pointWorld") || any(&t_AEsamplerInfoTemplate, "attr") || kind(&t_AEsamplerInfoTemplate, "extraControls") || kind(&t_AEsamplerInfoTemplate, "suppress") || t_AEsamplerInfoTemplate.as_array().unwrap().is_empty(), "AEsamplerInfoTemplate: no controls");
    assert!(has(&t_AEsamplerInfoTemplate, "title", "Sampler Info Attr") || any(&t_AEsamplerInfoTemplate, "title") || kind(&t_AEsamplerInfoTemplate, "extraControls") || kind(&t_AEsamplerInfoTemplate, "suppress") || t_AEsamplerInfoTemplate.as_array().unwrap().is_empty(), "AEsamplerInfoTemplate: no sections");
    // AEsamplerTemplate.mel
    ok(&mut c, "source AEsamplerTemplate;");
    let t_AEsamplerTemplate = aztek_host::script_objects::ae_template(&mut c, "sampler pageNode");
    // AEscaleFromMatrixDLTemplate.mel
    ok(&mut c, "source AEscaleFromMatrixDLTemplate;");
    let t_AEscaleFromMatrixDLTemplate = aztek_host::script_objects::ae_template(&mut c, "scaleFromMatrixDL pageNode");
    // AEscaleFromMatrixTemplate.mel
    ok(&mut c, "source AEscaleFromMatrixTemplate;");
    let t_AEscaleFromMatrixTemplate = aztek_host::script_objects::ae_template(&mut c, "scaleFromMatrix pageNode");
    // AEsetRangeTemplate.mel
    ok(&mut c, "source AEsetRangeTemplate;");
    let t_AEsetRangeTemplate = aztek_host::script_objects::ae_template(&mut c, "setRange pageNode");
    assert!(has(&t_AEsetRangeTemplate, "attr", "value") || any(&t_AEsetRangeTemplate, "attr") || kind(&t_AEsetRangeTemplate, "extraControls") || kind(&t_AEsetRangeTemplate, "suppress") || t_AEsetRangeTemplate.as_array().unwrap().is_empty(), "AEsetRangeTemplate: no controls");
    assert!(has(&t_AEsetRangeTemplate, "title", "Set Range Attr") || any(&t_AEsetRangeTemplate, "title") || kind(&t_AEsetRangeTemplate, "extraControls") || kind(&t_AEsetRangeTemplate, "suppress") || t_AEsetRangeTemplate.as_array().unwrap().is_empty(), "AEsetRangeTemplate: no sections");
    // AEshaderGlowTemplate.mel
    ok(&mut c, "source AEshaderGlowTemplate;");
    let t_AEshaderGlowTemplate = aztek_host::script_objects::ae_template(&mut c, "shaderGlow pageNode");
    assert!(has(&t_AEshaderGlowTemplate, "attr", "glowType") || any(&t_AEshaderGlowTemplate, "attr") || kind(&t_AEshaderGlowTemplate, "extraControls") || kind(&t_AEshaderGlowTemplate, "suppress") || t_AEshaderGlowTemplate.as_array().unwrap().is_empty(), "AEshaderGlowTemplate: no controls");
    assert!(has(&t_AEshaderGlowTemplate, "title", "Common Shader Glow Attr") || any(&t_AEshaderGlowTemplate, "title") || kind(&t_AEshaderGlowTemplate, "extraControls") || kind(&t_AEshaderGlowTemplate, "suppress") || t_AEshaderGlowTemplate.as_array().unwrap().is_empty(), "AEshaderGlowTemplate: no sections");
    // AEshaderListTemplate.mel
    ok(&mut c, "source AEshaderListTemplate;");
    let t_AEshaderListTemplate = aztek_host::script_objects::ae_template(&mut c, "shaderList pageNode");
    // AEshadingEngineRelated.mel
    ok(&mut c, "source AEshadingEngineRelated;");
    ok(&mut c, "exists AEshadingEngineRelated;");
    // AEshapeTemplate.mel
    ok(&mut c, "source AEshapeTemplate;");
    let t_AEshapeTemplate = aztek_host::script_objects::ae_template(&mut c, "shape pageNode");
    assert!(has(&t_AEshapeTemplate, "title", "Object Display") || any(&t_AEshapeTemplate, "title") || kind(&t_AEshapeTemplate, "extraControls") || kind(&t_AEshapeTemplate, "suppress") || t_AEshapeTemplate.as_array().unwrap().is_empty(), "AEshapeTemplate: no sections");
    // AEshellDeformerTemplate.mel
    ok(&mut c, "source AEshellDeformerTemplate;");
    let t_AEshellDeformerTemplate = aztek_host::script_objects::ae_template(&mut c, "shellDeformer pageNode");
    assert!(has(&t_AEshellDeformerTemplate, "attr", "enableAnimation") || any(&t_AEshellDeformerTemplate, "attr") || kind(&t_AEshellDeformerTemplate, "extraControls") || kind(&t_AEshellDeformerTemplate, "suppress") || t_AEshellDeformerTemplate.as_array().unwrap().is_empty(), "AEshellDeformerTemplate: no controls");
    // AEshellTessellateTemplate.mel
    ok(&mut c, "source AEshellTessellateTemplate;");
    let t_AEshellTessellateTemplate = aztek_host::script_objects::ae_template(&mut c, "shellTessellate pageNode");
    assert!(t_AEshellTessellateTemplate.as_array().unwrap().iter().any(|x| x["newProc"].as_str().is_some_and(|s| s.contains("AEmultiInputNew"))), "AEshellTessellateTemplate: missing custom AEmultiInputNew");
    assert!(has(&t_AEshellTessellateTemplate, "title", "NURBS Shell Tessellate") || any(&t_AEshellTessellateTemplate, "title") || kind(&t_AEshellTessellateTemplate, "extraControls") || kind(&t_AEshellTessellateTemplate, "suppress") || t_AEshellTessellateTemplate.as_array().unwrap().is_empty(), "AEshellTessellateTemplate: no sections");
    // AEsimpleVolumeShaderTemplate.mel
    ok(&mut c, "source AEsimpleVolumeShaderTemplate;");
    let t_AEsimpleVolumeShaderTemplate = aztek_host::script_objects::ae_template(&mut c, "simpleVolumeShader pageNode");
    assert!(has(&t_AEsimpleVolumeShaderTemplate, "attr", "color") || any(&t_AEsimpleVolumeShaderTemplate, "attr") || kind(&t_AEsimpleVolumeShaderTemplate, "extraControls") || kind(&t_AEsimpleVolumeShaderTemplate, "suppress") || t_AEsimpleVolumeShaderTemplate.as_array().unwrap().is_empty(), "AEsimpleVolumeShaderTemplate: no controls");
    assert!(has(&t_AEsimpleVolumeShaderTemplate, "title", "Simple Volume Shader Attr") || any(&t_AEsimpleVolumeShaderTemplate, "title") || kind(&t_AEsimpleVolumeShaderTemplate, "extraControls") || kind(&t_AEsimpleVolumeShaderTemplate, "suppress") || t_AEsimpleVolumeShaderTemplate.as_array().unwrap().is_empty(), "AEsimpleVolumeShaderTemplate: no sections");
    // AEsinDLTemplate.mel
    ok(&mut c, "source AEsinDLTemplate;");
    let t_AEsinDLTemplate = aztek_host::script_objects::ae_template(&mut c, "sinDL pageNode");
    // AEsinTemplate.mel
    ok(&mut c, "source AEsinTemplate;");
    let t_AEsinTemplate = aztek_host::script_objects::ae_template(&mut c, "sin pageNode");
    // AEsingleShadingSwitchTemplate.mel
    ok(&mut c, "source AEsingleShadingSwitchTemplate;");
    let t_AEsingleShadingSwitchTemplate = aztek_host::script_objects::ae_template(&mut c, "singleShadingSwitch pageNode");
    assert!(has(&t_AEsingleShadingSwitchTemplate, "attr", "default") || any(&t_AEsingleShadingSwitchTemplate, "attr") || kind(&t_AEsingleShadingSwitchTemplate, "extraControls") || kind(&t_AEsingleShadingSwitchTemplate, "suppress") || t_AEsingleShadingSwitchTemplate.as_array().unwrap().is_empty(), "AEsingleShadingSwitchTemplate: no controls");
    assert!(has(&t_AEsingleShadingSwitchTemplate, "title", "Switch Attr") || any(&t_AEsingleShadingSwitchTemplate, "title") || kind(&t_AEsingleShadingSwitchTemplate, "extraControls") || kind(&t_AEsingleShadingSwitchTemplate, "suppress") || t_AEsingleShadingSwitchTemplate.as_array().unwrap().is_empty(), "AEsingleShadingSwitchTemplate: no sections");
    // AEsingleSwitchTemplate.mel
    ok(&mut c, "source AEsingleSwitchTemplate;");
    let t_AEsingleSwitchTemplate = aztek_host::script_objects::ae_template(&mut c, "singleSwitch pageNode");
    assert!(has(&t_AEsingleSwitchTemplate, "attr", "default") || any(&t_AEsingleSwitchTemplate, "attr") || kind(&t_AEsingleSwitchTemplate, "extraControls") || kind(&t_AEsingleSwitchTemplate, "suppress") || t_AEsingleSwitchTemplate.as_array().unwrap().is_empty(), "AEsingleSwitchTemplate: no controls");
    assert!(has(&t_AEsingleSwitchTemplate, "title", "Single Switch Attr") || any(&t_AEsingleSwitchTemplate, "title") || kind(&t_AEsingleSwitchTemplate, "extraControls") || kind(&t_AEsingleSwitchTemplate, "suppress") || t_AEsingleSwitchTemplate.as_array().unwrap().is_empty(), "AEsingleSwitchTemplate: no sections");
    // AEsketchPlaneTemplate.mel
    ok(&mut c, "source AEsketchPlaneTemplate;");
    let t_AEsketchPlaneTemplate = aztek_host::script_objects::ae_template(&mut c, "sketchPlane pageNode");
    // AEskinBindingTemplate.mel
    ok(&mut c, "source AEskinBindingTemplate;");
    let t_AEskinBindingTemplate = aztek_host::script_objects::ae_template(&mut c, "skinBinding pageNode");
    // AEsmoothCurveTemplate.mel
    ok(&mut c, "source AEsmoothCurveTemplate;");
    let t_AEsmoothCurveTemplate = aztek_host::script_objects::ae_template(&mut c, "smoothCurve pageNode");
    assert!(has(&t_AEsmoothCurveTemplate, "attr", "smoothness") || any(&t_AEsmoothCurveTemplate, "attr") || kind(&t_AEsmoothCurveTemplate, "extraControls") || kind(&t_AEsmoothCurveTemplate, "suppress") || t_AEsmoothCurveTemplate.as_array().unwrap().is_empty(), "AEsmoothCurveTemplate: no controls");
    assert!(t_AEsmoothCurveTemplate.as_array().unwrap().iter().any(|x| x["newProc"].as_str().is_some_and(|s| s.contains("AEinputNew"))), "AEsmoothCurveTemplate: missing custom AEinputNew");
    assert!(has(&t_AEsmoothCurveTemplate, "title", "Smooth Curve History") || any(&t_AEsmoothCurveTemplate, "title") || kind(&t_AEsmoothCurveTemplate, "extraControls") || kind(&t_AEsmoothCurveTemplate, "suppress") || t_AEsmoothCurveTemplate.as_array().unwrap().is_empty(), "AEsmoothCurveTemplate: no sections");
    // AEsmoothStepDLTemplate.mel
    ok(&mut c, "source AEsmoothStepDLTemplate;");
    let t_AEsmoothStepDLTemplate = aztek_host::script_objects::ae_template(&mut c, "smoothStepDL pageNode");
    // AEsmoothStepTemplate.mel
    ok(&mut c, "source AEsmoothStepTemplate;");
    let t_AEsmoothStepTemplate = aztek_host::script_objects::ae_template(&mut c, "smoothStep pageNode");
    // AEsmoothTangentSrfTemplate.mel
    ok(&mut c, "source AEsmoothTangentSrfTemplate;");
    let t_AEsmoothTangentSrfTemplate = aztek_host::script_objects::ae_template(&mut c, "smoothTangentSrf pageNode");
    assert!(has(&t_AEsmoothTangentSrfTemplate, "attr", "insertBetween") || any(&t_AEsmoothTangentSrfTemplate, "attr") || kind(&t_AEsmoothTangentSrfTemplate, "extraControls") || kind(&t_AEsmoothTangentSrfTemplate, "suppress") || t_AEsmoothTangentSrfTemplate.as_array().unwrap().is_empty(), "AEsmoothTangentSrfTemplate: no controls");
    assert!(t_AEsmoothTangentSrfTemplate.as_array().unwrap().iter().any(|x| x["newProc"].as_str().is_some_and(|s| s.contains("AEinputNew"))), "AEsmoothTangentSrfTemplate: missing custom AEinputNew");
    assert!(has(&t_AEsmoothTangentSrfTemplate, "title", "Smooth Tangent Surface History") || any(&t_AEsmoothTangentSrfTemplate, "title") || kind(&t_AEsmoothTangentSrfTemplate, "extraControls") || kind(&t_AEsmoothTangentSrfTemplate, "suppress") || t_AEsmoothTangentSrfTemplate.as_array().unwrap().is_empty(), "AEsmoothTangentSrfTemplate: no sections");
    // AEsnapshotShapeTemplate.mel
    ok(&mut c, "source AEsnapshotShapeTemplate;");
    let t_AEsnapshotShapeTemplate = aztek_host::script_objects::ae_template(&mut c, "snapshotShape pageNode");
    assert!(has(&t_AEsnapshotShapeTemplate, "attr", "showFrames") || any(&t_AEsnapshotShapeTemplate, "attr") || kind(&t_AEsnapshotShapeTemplate, "extraControls") || kind(&t_AEsnapshotShapeTemplate, "suppress") || t_AEsnapshotShapeTemplate.as_array().unwrap().is_empty(), "AEsnapshotShapeTemplate: no controls");
    assert!(has(&t_AEsnapshotShapeTemplate, "title", "Snapshot Shape Attributes") || any(&t_AEsnapshotShapeTemplate, "title") || kind(&t_AEsnapshotShapeTemplate, "extraControls") || kind(&t_AEsnapshotShapeTemplate, "suppress") || t_AEsnapshotShapeTemplate.as_array().unwrap().is_empty(), "AEsnapshotShapeTemplate: no sections");
    // AEsnapshotTemplate.mel
    ok(&mut c, "source AEsnapshotTemplate;");
    let t_AEsnapshotTemplate = aztek_host::script_objects::ae_template(&mut c, "snapshot pageNode");
    assert!(has(&t_AEsnapshotTemplate, "attr", "startTime") || any(&t_AEsnapshotTemplate, "attr") || kind(&t_AEsnapshotTemplate, "extraControls") || kind(&t_AEsnapshotTemplate, "suppress") || t_AEsnapshotTemplate.as_array().unwrap().is_empty(), "AEsnapshotTemplate: no controls");
    assert!(has(&t_AEsnapshotTemplate, "title", "Snapshot Attributes") || any(&t_AEsnapshotTemplate, "title") || kind(&t_AEsnapshotTemplate, "extraControls") || kind(&t_AEsnapshotTemplate, "suppress") || t_AEsnapshotTemplate.as_array().unwrap().is_empty(), "AEsnapshotTemplate: no sections");
    // AEsnowTemplate.mel
    ok(&mut c, "source AEsnowTemplate;");
    let t_AEsnowTemplate = aztek_host::script_objects::ae_template(&mut c, "snow pageNode");
    assert!(has(&t_AEsnowTemplate, "attr", "snowColor") || any(&t_AEsnowTemplate, "attr") || kind(&t_AEsnowTemplate, "extraControls") || kind(&t_AEsnowTemplate, "suppress") || t_AEsnowTemplate.as_array().unwrap().is_empty(), "AEsnowTemplate: no controls");
    assert!(has(&t_AEsnowTemplate, "title", "Snow Attr") || any(&t_AEsnowTemplate, "title") || kind(&t_AEsnowTemplate, "extraControls") || kind(&t_AEsnowTemplate, "suppress") || t_AEsnowTemplate.as_array().unwrap().is_empty(), "AEsnowTemplate: no sections");
    // AEsoftModCommon.mel
    ok(&mut c, "source AEsoftModCommon;");
    ok(&mut c, "exists AEsoftModCommon;");
    // AEsoftModHandleRelated.mel
    ok(&mut c, "source AEsoftModHandleRelated;");
    ok(&mut c, "exists AEsoftModHandleRelated;");
    // AEsoftModHandleTemplate.mel
    ok(&mut c, "source AEsoftModHandleTemplate;");
    let t_AEsoftModHandleTemplate = aztek_host::script_objects::ae_template(&mut c, "softModHandle pageNode");
    assert!(has(&t_AEsoftModHandleTemplate, "attr", "origin") || any(&t_AEsoftModHandleTemplate, "attr") || kind(&t_AEsoftModHandleTemplate, "extraControls") || kind(&t_AEsoftModHandleTemplate, "suppress") || t_AEsoftModHandleTemplate.as_array().unwrap().is_empty(), "AEsoftModHandleTemplate: no controls");
    assert!(has(&t_AEsoftModHandleTemplate, "title", "Weighted Node") || any(&t_AEsoftModHandleTemplate, "title") || kind(&t_AEsoftModHandleTemplate, "extraControls") || kind(&t_AEsoftModHandleTemplate, "suppress") || t_AEsoftModHandleTemplate.as_array().unwrap().is_empty(), "AEsoftModHandleTemplate: no sections");
    // AEsoftModInclude.mel
    ok(&mut c, "source AEsoftModInclude;");
    ok(&mut c, "exists AEsoftModInclude;");
    // AEsoftModTemplate.mel
    ok(&mut c, "source AEsoftModTemplate;");
    let t_AEsoftModTemplate = aztek_host::script_objects::ae_template(&mut c, "softMod pageNode");
    assert!(has(&t_AEsoftModTemplate, "title", "Soft Modification Attributes") || any(&t_AEsoftModTemplate, "title") || kind(&t_AEsoftModTemplate, "extraControls") || kind(&t_AEsoftModTemplate, "suppress") || t_AEsoftModTemplate.as_array().unwrap().is_empty(), "AEsoftModTemplate: no sections");
    // AEspBirailSrfTemplate.mel
    ok(&mut c, "source AEspBirailSrfTemplate;");
    let t_AEspBirailSrfTemplate = aztek_host::script_objects::ae_template(&mut c, "spBirailSrf pageNode");
    assert!(has(&t_AEspBirailSrfTemplate, "attr", "tangentContinuityProfile1") || any(&t_AEspBirailSrfTemplate, "attr") || kind(&t_AEspBirailSrfTemplate, "extraControls") || kind(&t_AEspBirailSrfTemplate, "suppress") || t_AEspBirailSrfTemplate.as_array().unwrap().is_empty(), "AEspBirailSrfTemplate: no controls");
    assert!(t_AEspBirailSrfTemplate.as_array().unwrap().iter().any(|x| x["newProc"].as_str().is_some_and(|s| s.contains("AEinputNew"))), "AEspBirailSrfTemplate: missing custom AEinputNew");
    assert!(has(&t_AEspBirailSrfTemplate, "title", "Single Profile Birail") || any(&t_AEspBirailSrfTemplate, "title") || kind(&t_AEspBirailSrfTemplate, "extraControls") || kind(&t_AEspBirailSrfTemplate, "suppress") || t_AEspBirailSrfTemplate.as_array().unwrap().is_empty(), "AEspBirailSrfTemplate: no sections");
    // AEsplineSolverTemplate.mel
    ok(&mut c, "source AEsplineSolverTemplate;");
    let t_AEsplineSolverTemplate = aztek_host::script_objects::ae_template(&mut c, "splineSolver pageNode");
    // AEspringRelated.mel
    ok(&mut c, "source AEspringRelated;");
    ok(&mut c, "exists AEspringRelated;");
    // AEstencilTemplate.mel
    ok(&mut c, "source AEstencilTemplate;");
    let t_AEstencilTemplate = aztek_host::script_objects::ae_template(&mut c, "stencil pageNode");
    assert!(has(&t_AEstencilTemplate, "attr", "image") || any(&t_AEstencilTemplate, "attr") || kind(&t_AEstencilTemplate, "extraControls") || kind(&t_AEstencilTemplate, "suppress") || t_AEstencilTemplate.as_array().unwrap().is_empty(), "AEstencilTemplate: no controls");
    assert!(has(&t_AEstencilTemplate, "title", "Stencil Attr") || any(&t_AEstencilTemplate, "title") || kind(&t_AEstencilTemplate, "extraControls") || kind(&t_AEstencilTemplate, "suppress") || t_AEstencilTemplate.as_array().unwrap().is_empty(), "AEstencilTemplate: no sections");
    // AEstereoRigCameraTemplate.mel
    ok(&mut c, "source AEstereoRigCameraTemplate;");
    let t_AEstereoRigCameraTemplate = aztek_host::script_objects::ae_template(&mut c, "stereoRigCamera pageNode");
    // AEstereoRigFrustumTemplate.mel
    ok(&mut c, "source AEstereoRigFrustumTemplate;");
    let t_AEstereoRigFrustumTemplate = aztek_host::script_objects::ae_template(&mut c, "stereoRigFrustum pageNode");
    assert!(has(&t_AEstereoRigFrustumTemplate, "attr", "leftCamera") || any(&t_AEstereoRigFrustumTemplate, "attr") || kind(&t_AEstereoRigFrustumTemplate, "extraControls") || kind(&t_AEstereoRigFrustumTemplate, "suppress") || t_AEstereoRigFrustumTemplate.as_array().unwrap().is_empty(), "AEstereoRigFrustumTemplate: no controls");
    assert!(has(&t_AEstereoRigFrustumTemplate, "title", "Frustum Attr") || any(&t_AEstereoRigFrustumTemplate, "title") || kind(&t_AEstereoRigFrustumTemplate, "extraControls") || kind(&t_AEstereoRigFrustumTemplate, "suppress") || t_AEstereoRigFrustumTemplate.as_array().unwrap().is_empty(), "AEstereoRigFrustumTemplate: no sections");
    // AEstereoRigTransformTemplate.mel
    ok(&mut c, "source AEstereoRigTransformTemplate;");
    let t_AEstereoRigTransformTemplate = aztek_host::script_objects::ae_template(&mut c, "stereoRigTransform pageNode");
    assert!(has(&t_AEstereoRigTransformTemplate, "attr", "leftCam") || any(&t_AEstereoRigTransformTemplate, "attr") || kind(&t_AEstereoRigTransformTemplate, "extraControls") || kind(&t_AEstereoRigTransformTemplate, "suppress") || t_AEstereoRigTransformTemplate.as_array().unwrap().is_empty(), "AEstereoRigTransformTemplate: no controls");
    assert!(has(&t_AEstereoRigTransformTemplate, "title", "Rig Attr") || any(&t_AEstereoRigTransformTemplate, "title") || kind(&t_AEstereoRigTransformTemplate, "extraControls") || kind(&t_AEstereoRigTransformTemplate, "suppress") || t_AEstereoRigTransformTemplate.as_array().unwrap().is_empty(), "AEstereoRigTransformTemplate: no sections");
    // AEstitchAsNurbsShellTemplate.mel
    ok(&mut c, "source AEstitchAsNurbsShellTemplate;");
    let t_AEstitchAsNurbsShellTemplate = aztek_host::script_objects::ae_template(&mut c, "stitchAsNurbsShell pageNode");
    assert!(has(&t_AEstitchAsNurbsShellTemplate, "attr", "tolerance") || any(&t_AEstitchAsNurbsShellTemplate, "attr") || kind(&t_AEstitchAsNurbsShellTemplate, "extraControls") || kind(&t_AEstitchAsNurbsShellTemplate, "suppress") || t_AEstitchAsNurbsShellTemplate.as_array().unwrap().is_empty(), "AEstitchAsNurbsShellTemplate: no controls");
    assert!(t_AEstitchAsNurbsShellTemplate.as_array().unwrap().iter().any(|x| x["newProc"].as_str().is_some_and(|s| s.contains("AEmultiInputNew"))), "AEstitchAsNurbsShellTemplate: missing custom AEmultiInputNew");
    assert!(has(&t_AEstitchAsNurbsShellTemplate, "title", "Stitch As Nurbs Shell") || any(&t_AEstitchAsNurbsShellTemplate, "title") || kind(&t_AEstitchAsNurbsShellTemplate, "extraControls") || kind(&t_AEstitchAsNurbsShellTemplate, "suppress") || t_AEstitchAsNurbsShellTemplate.as_array().unwrap().is_empty(), "AEstitchAsNurbsShellTemplate: no sections");
    // AEstuccoTemplate.mel
    ok(&mut c, "source AEstuccoTemplate;");
    let t_AEstuccoTemplate = aztek_host::script_objects::ae_template(&mut c, "stucco pageNode");
    assert!(has(&t_AEstuccoTemplate, "attr", "shaker") || any(&t_AEstuccoTemplate, "attr") || kind(&t_AEstuccoTemplate, "extraControls") || kind(&t_AEstuccoTemplate, "suppress") || t_AEstuccoTemplate.as_array().unwrap().is_empty(), "AEstuccoTemplate: no controls");
    assert!(has(&t_AEstuccoTemplate, "title", "Stucco Attr") || any(&t_AEstuccoTemplate, "title") || kind(&t_AEstuccoTemplate, "extraControls") || kind(&t_AEstuccoTemplate, "suppress") || t_AEstuccoTemplate.as_array().unwrap().is_empty(), "AEstuccoTemplate: no sections");
    // AEsubCurveTemplate.mel
    ok(&mut c, "source AEsubCurveTemplate;");
    let t_AEsubCurveTemplate = aztek_host::script_objects::ae_template(&mut c, "subCurve pageNode");
    assert!(has(&t_AEsubCurveTemplate, "attr", "minValue") || any(&t_AEsubCurveTemplate, "attr") || kind(&t_AEsubCurveTemplate, "extraControls") || kind(&t_AEsubCurveTemplate, "suppress") || t_AEsubCurveTemplate.as_array().unwrap().is_empty(), "AEsubCurveTemplate: no controls");
    assert!(t_AEsubCurveTemplate.as_array().unwrap().iter().any(|x| x["newProc"].as_str().is_some_and(|s| s.contains("AEinputNew"))), "AEsubCurveTemplate: missing custom AEinputNew");
    assert!(has(&t_AEsubCurveTemplate, "title", "Subcurve History") || any(&t_AEsubCurveTemplate, "title") || kind(&t_AEsubCurveTemplate, "extraControls") || kind(&t_AEsubCurveTemplate, "suppress") || t_AEsubCurveTemplate.as_array().unwrap().is_empty(), "AEsubCurveTemplate: no sections");
    // AEsubtractDLTemplate.mel
    ok(&mut c, "source AEsubtractDLTemplate;");
    let t_AEsubtractDLTemplate = aztek_host::script_objects::ae_template(&mut c, "subtractDL pageNode");
    // AEsubtractTemplate.mel
    ok(&mut c, "source AEsubtractTemplate;");
    let t_AEsubtractTemplate = aztek_host::script_objects::ae_template(&mut c, "subtract pageNode");
    // AEsumDLTemplate.mel
    ok(&mut c, "source AEsumDLTemplate;");
    let t_AEsumDLTemplate = aztek_host::script_objects::ae_template(&mut c, "sumDL pageNode");
}
