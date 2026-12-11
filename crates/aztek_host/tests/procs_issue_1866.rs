//! Prune Small Weights option box: setup and callback.
use aztek_host::Core;
use serde_json::json;
fn ok(c: &mut Core, s: &str) -> serde_json::Value { c.mel_checked(s).unwrap_or_else(|e| panic!("{s}: {e}")) }
#[test]
fn the_prune_options_round_trip() {
    let mut c = Core::new();
    ok(&mut c, "source performPruneWeights; performPruneWeights 1;");
    assert_eq!(ok(&mut c, "control -exists pruneWeightsBelow;"), json!(true));
    ok(&mut c, "pruneWeightSetup(\"pruneWeightOptionsLayout\", 1);");
    assert_eq!(ok(&mut c, "optionVar -q pruneWeightsBelow;"), json!(0.01));
    ok(&mut c, "floatSliderGrp -e -v 0.25 pruneWeightsBelow; pruneWeightCallback(\"pruneWeightOptionsLayout\", 0);");
    assert_eq!(ok(&mut c, "optionVar -q pruneWeightsBelow;"), json!(0.25));
    assert_eq!(ok(&mut c, "performPruneWeights 2;"), json!("doPruneSkinClusterWeightsArgList 1 { \"0.25\" }"));
}
