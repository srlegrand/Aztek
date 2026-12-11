use aztek_host::Core;
fn ok(c:&mut Core,s:&str)->serde_json::Value{c.mel_checked(s).unwrap_or_else(|e|panic!("{s}: {e}"))}
#[test]
fn torus_setup_and_callback_save_their_options() {
    let mut c=Core::new();
    ok(&mut c,"source performNurbsTorus;");
    ok(&mut c,"window w; columnLayout col; radioButtonGrp -nrb 3 nurbsTorusAxis; floatSliderGrp nurbsTorusStartSweep; floatSliderGrp nurbsTorusEndSweep; floatSliderGrp nurbsTorusMinorSweep; floatSliderGrp nurbsTorusRadius; floatSliderGrp nurbsTorusHeightRatio; radioButtonGrp -nrb 2 nurbsTorusDegree; intSliderGrp nurbsTorusSections; intSliderGrp nurbsTorusSpans;");
    ok(&mut c,"nurbsTorusSetup(\"col\", 1); floatSliderGrp -e -v 4.0 nurbsTorusRadius; nurbsTorusCallback(\"col\", 0);");
    assert_eq!(ok(&mut c,"optionVar -q nurbsTorusRadius;").as_f64(),Some(4.0));
    assert!(ok(&mut c,"performNurbsTorus(2);").as_str().unwrap().contains("torus"));
}
