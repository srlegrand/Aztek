use aztek_host::Core;
fn ok(c:&mut Core,s:&str)->serde_json::Value{c.mel_checked(s).unwrap_or_else(|e|panic!("{s}: {e}"))}
#[test]
fn match_transform_setup_and_callback_save_the_parts() {
    let mut c=Core::new();
    ok(&mut c,"source performMatchTransform;");
    ok(&mut c,"window w; columnLayout col; checkBoxGrp -ncb 3 matchTransformChecks;");
    ok(&mut c,"performMatchTransformSetup(\"col\", 1); checkBoxGrp -e -v1 0 -v2 1 -v3 1 matchTransformChecks; performMatchTransformCallback(\"col\", 0);");
    assert_eq!(ok(&mut c,"optionVar -q matchTransformRotate;").as_i64(),Some(1));
    assert_eq!(ok(&mut c,"optionVar -q matchTransformTranslate;").as_i64(),Some(0));
    assert!(!ok(&mut c,"performMatchTransform(2);").as_str().unwrap().is_empty());
}
