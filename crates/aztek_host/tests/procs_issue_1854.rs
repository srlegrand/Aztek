use aztek_host::Core;
fn ok(c:&mut Core,s:&str)->serde_json::Value{c.mel_checked(s).unwrap_or_else(|e|panic!("{s}: {e}"))}
#[test]
fn cube_setup_and_callback_save_their_options() {
    let mut c=Core::new();
    ok(&mut c,"source performNurbsCube;");
    ok(&mut c,"window w; columnLayout col; radioButtonGrp -nrb 3 nurbsCubeAxis; floatSliderGrp nurbsCubeWidth; floatSliderGrp nurbsCubeLengthRatio; floatSliderGrp nurbsCubeHeightRatio; radioButtonGrp -nrb 2 nurbsCubeDegree; intSliderGrp nurbsCubePatchesU; intSliderGrp nurbsCubePatchesV;");
    ok(&mut c,"nurbsCubeSetup(\"col\", 1); floatSliderGrp -e -v 3.0 nurbsCubeWidth; nurbsCubeCallback(\"col\", 0);");
    assert_eq!(ok(&mut c,"optionVar -q nurbsCubeWidth;").as_f64(),Some(3.0));
    assert!(ok(&mut c,"performNurbsCube(2);").as_str().unwrap().contains("nurbsCube"));
}
