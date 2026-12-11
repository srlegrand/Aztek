//! The point/gear/ramp/rigid/square/stitch/transfer/view-colour pages, swatches and Alembic UI.
use aztek_host::Core;
use serde_json::json;
fn ok(c: &mut Core, s: &str) -> serde_json::Value { c.mel_checked(s).unwrap_or_else(|e| panic!("{s}: {e}")) }
fn take() -> serde_json::Value { serde_json::Value::Array(aztek_host::script_objects::take_template()) }
fn controls(t: &serde_json::Value) -> Vec<String> {
    t.as_array().unwrap().iter().filter(|v| v["kind"] == "control").filter_map(|v| v["attr"].as_str().map(str::to_owned)).collect()
}
#[test]
fn the_attribute_pages_and_callbacks_run() {
    let mut c = Core::new();
    ok(&mut c, "source uiRes; window aeWin; columnLayout aeCol; createNode transform -n probe;");
    for p in ["AEpointConstraintTemplate", "AEpolyGearTemplate", "AErampShaderTemplate", "AErigidSolverTemplate",
        "AEsquareSrfTemplate", "AEstitchSrfTemplate", "AEtransferAttributesTemplate", "AEviewColorManagerTemplate"] {
        ok(&mut c, &format!("{p}(\"probe\");"));
        assert!(!take().as_array().unwrap().is_empty(), "{p}");
    }
    ok(&mut c, "addAttr -longName enableRestPosition -attributeType bool probe; AEenableRestPointCallback(\"probe\");");
    let t = take();
    assert!(t.as_array().unwrap().iter().any(|v| v["attr"] == "restTranslate" && v["on"] == json!(true)));
    ok(&mut c, "addAttr -longName shadowMode -attributeType long probe; setAttr probe.shadowMode 1; AErampShaderCheckShadowMode(\"probe\");");
    let t = take();
    assert!(t.as_array().unwrap().iter().any(|v| v["attr"] == "shadowColor" && v["on"] == json!(false)));
    ok(&mut c, "addAttr -longName cacheData -attributeType bool probe; checkRigidSolverIsDataCached(\"probe\");");
    ok(&mut c, "addAttr -longName continuityType1 -attributeType long probe; addAttr -longName continuityType2 -attributeType long probe; addAttr -longName continuityType3 -attributeType long probe; addAttr -longName continuityType4 -attributeType long probe; setAttr probe.continuityType2 2; curveFitCheckpointsControls(\"probe\");");
    let t = take();
    assert!(t.as_array().unwrap().iter().any(|v| v["attr"] == "curveFitCheckpoints" && v["on"] == json!(false)));
    ok(&mut c, "addAttr -longName transferUVs -attributeType bool probe; addAttr -longName transferColors -attributeType bool probe; addAttr -longName sampleSpace -attributeType long probe; setAttr probe.sampleSpace 5; checkTransferAttributesSampleSpace(\"probe\");");
    let t = take();
    assert!(t.as_array().unwrap().iter().any(|v| v["attr"] == "matchChoice" && v["on"] == json!(false)));
    ok(&mut c, "AEswatchDisplay(\"probe\");");
    assert!(take().as_array().unwrap().iter().any(|v| v["kind"] == "custom"));
    ok(&mut c, "AEshaderTypeNew(\"probe.message\");");
    assert_eq!(ok(&mut c, "optionMenuGrp -exists typeMenu;"), json!(true));
    ok(&mut c, "AEshaderTypeReplace(\"probe.message\");");
    ok(&mut c, "addAttr -longName lutFile -dataType string probe; AElutFileNew(\"probe.lutFile\"); AElutFileReplace(\"probe.lutFile\");");
    assert_eq!(ok(&mut c, "control -exists lutFileField;"), json!(true));
    ok(&mut c, "deleteUI -window aeWin;");
}
#[test]
fn the_set_components_and_alembic_ui_run() {
    let mut c = Core::new();
    ok(&mut c, "source AEsetComponentsTemplate; createNode transform -n setProbe; addAttr -longName inputComponents -attributeType message setProbe; AEsetComponentsTemplate(\"setProbe\");");
    assert!(take().as_array().unwrap().iter().any(|v| v["kind"] == "custom"));
    ok(&mut c, "window setWin; columnLayout setCol; sc_aeLayout(\"setProbe.inputComponents\");");
    assert_eq!(ok(&mut c, "control -exists sc_setSelectionButtonAE;"), json!(true));
    ok(&mut c, "deleteUI -window setWin;");
    ok(&mut c, "source AlembicCreateUI; AlembicCreateUI();");
    ok(&mut c, "window alembicWin; menu alembicMenu; buildAlembicCacheMenu(\"alembicMenu\");");
    assert!(ok(&mut c, "menu -q -ni alembicMenu;").as_i64().unwrap() >= 5);
    ok(&mut c, "performAlembicHelp(); AlembicDeleteUI();");
}
