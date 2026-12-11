//! Match Rotation option box: setup and callback.
use aztek_host::Core;
use serde_json::json;
fn ok(c: &mut Core, s: &str) -> serde_json::Value { c.mel_checked(s).unwrap_or_else(|e| panic!("{s}: {e}")) }
#[test]
fn the_match_rotation_options_round_trip() {
    let mut c = Core::new();
    ok(&mut c, "source performMatchRotate; performMatchRotate 1;");
    assert_eq!(ok(&mut c, "control -exists matchRotateChecks;"), json!(true));
    ok(&mut c, "performMatchRotateSetup(\"matchRotateOptions\", 1);");
    assert_eq!(ok(&mut c, "checkBoxGrp -q -v1 matchRotateChecks;"), json!(true));
    ok(&mut c, "checkBoxGrp -e -v1 1 -v2 0 -v3 1 matchRotateChecks; performMatchRotateCallback(\"matchRotateOptions\", 0);");
    assert_eq!(ok(&mut c, "optionVar -q matchRotateY;"), json!(0));
    assert_eq!(ok(&mut c, "performMatchRotate 2;"), json!("matchTransform -rotationX -rotationZ"));
}
