//! Copy Skin Weights option box: setup, UI-to-optionVar and the built command.
use aztek_host::Core;
use serde_json::json;
fn ok(c: &mut Core, s: &str) -> serde_json::Value { c.mel_checked(s).unwrap_or_else(|e| panic!("{s}: {e}")) }
#[test]
fn the_copy_options_round_trip() {
    let mut c = Core::new();
    ok(&mut c, "source performCopySkinWeights; performCopySkinWeights 1;");
    for w in ["copySkinWeightsSurfaceAssociation", "copySkinWeightsInfluenceAssociation1", "copySkinWeightsInfluenceAssociation2", "copySkinWeightsInfluenceAssociation3", "copySkinWeightsNormalize"] {
        assert_eq!(ok(&mut c, &format!("control -exists {w};")), json!(true), "{w}");
    }
    ok(&mut c, "copySkinWeightsSetup(\"copySkinWeightsOptionsLayout\", 1);");
    assert_eq!(ok(&mut c, "optionMenuGrp -q -select copySkinWeightsSurfaceAssociation;"), json!(1));
    assert_eq!(ok(&mut c, "checkBoxGrp -q -value1 copySkinWeightsNormalize;"), json!(false));
    ok(&mut c, "optionMenuGrp -e -select 2 copySkinWeightsSurfaceAssociation; optionMenuGrp -e -select 3 copySkinWeightsInfluenceAssociation1; checkBoxGrp -e -v1 1 copySkinWeightsNormalize; copySkinWeightsCallback(\"copySkinWeightsOptionsLayout\", 0);");
    assert_eq!(ok(&mut c, "optionVar -q copySkinWeightsSurfaceAssociation;"), json!(2));
    assert_eq!(ok(&mut c, "optionVar -q copySkinWeightsInfluenceAssociation1;"), json!(3));
    assert_eq!(ok(&mut c, "optionVar -q copySkinWeightsNormalize;"), json!(1));
    let cmd = ok(&mut c, "performCopySkinWeights 2;");
    assert!(cmd.as_str().unwrap().contains("-surfaceAssociation rayCast"), "{cmd}");
    assert!(cmd.as_str().unwrap().contains("-normalize"), "{cmd}");
}
