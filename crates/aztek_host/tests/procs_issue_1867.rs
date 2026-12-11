use aztek_host::Core;
fn ok(c:&mut Core,s:&str)->serde_json::Value{c.mel_checked(s).unwrap_or_else(|e|panic!("{s}: {e}"))}
#[test]
fn smooth_skin_weights_options_and_callback_save_state() {
    let mut c=Core::new();
    ok(&mut c,"source performSmoothSkinWeights;");
    ok(&mut c,"window w; columnLayout col; floatSliderGrp smoothSkinWeightsDistance; intSliderGrp smoothSkinWeightsMaxIterations; checkBoxGrp smoothSkinWeightsObeyMaxInfluences;");
    ok(&mut c,"smoothSkinWeightsSetup(\"col\", 1); floatSliderGrp -e -v 0.25 smoothSkinWeightsDistance; intSliderGrp -e -v 7 smoothSkinWeightsMaxIterations; smoothSkinWeightsCallback(\"col\", 0);");
    assert_eq!(ok(&mut c,"optionVar -q smoothSkinWeightsDistance;").as_f64(),Some(0.25));
    assert_eq!(ok(&mut c,"optionVar -q smoothSkinWeightsMaxIterations;").as_i64(),Some(7));
    assert!(ok(&mut c,"performSmoothSkinWeights(2);").as_str().unwrap().contains("doSmoothSkinWeightsArgList"));
}
