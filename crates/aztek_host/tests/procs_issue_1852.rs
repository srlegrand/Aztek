use aztek_host::Core;
fn ok(c:&mut Core,s:&str)->serde_json::Value{c.mel_checked(s).unwrap_or_else(|e|panic!("{s}: {e}"))}
#[test]
fn circle_setup_and_callback_make_a_circle() {
    let mut c=Core::new();
    ok(&mut c,"source performNurbsCircle;");
    ok(&mut c,"window w; columnLayout col; radioButtonGrp -nrb 3 nurbsCircleAxis; floatSliderGrp nurbsCircleRadius; floatSliderGrp nurbsCircleSweep; radioButtonGrp -nrb 2 nurbsCircleDegree; intSliderGrp nurbsCircleSections;");
    ok(&mut c,"nurbsCircleSetup(\"col\", 1); floatSliderGrp -e -v 2.5 nurbsCircleRadius; nurbsCircleCallback(\"col\", 0);");
    assert_eq!(ok(&mut c,"optionVar -q nurbsCircleRadius;").as_f64(),Some(2.5));
    let cmd=ok(&mut c,"performNurbsCircle(2);").as_str().unwrap().to_string();
    assert!(cmd.contains("circle"),"{cmd}");
}
