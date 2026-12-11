//! Normal Constraint option box: setup, enabling and callback.
use aztek_host::Core;
use serde_json::json;
fn ok(c: &mut Core, s: &str) -> serde_json::Value { c.mel_checked(s).unwrap_or_else(|e| panic!("{s}: {e}")) }
#[test]
fn the_normal_options_round_trip() {
    let mut c = Core::new();
    ok(&mut c, "source performNormalConstraint; performNormalConstraint 1;");
    for w in ["normalConstraintWeight", "normalConstraintAim", "normalConstraintUp", "normalConstraintWorldUpType", "normalConstraintWorldUp", "normalConstraintWorldUpObject"] {
        assert_eq!(ok(&mut c, &format!("control -exists {w};")), json!(true), "{w}");
    }
    ok(&mut c, "normalConstraintSetup(\"normalConstraintOptions\", 1);");
    assert_eq!(ok(&mut c, "optionMenuGrp -q -select normalConstraintWorldUpType;"), json!(4));
    ok(&mut c, "optionMenuGrp -e -select 2 normalConstraintWorldUpType; normalConstraintEnabling(\"normalConstraintOptions\");");
    assert_eq!(ok(&mut c, "textFieldGrp -q -en normalConstraintWorldUpObject;"), json!(true));
    ok(&mut c, "textFieldGrp -e -tx upNode normalConstraintWorldUpObject; floatSliderGrp -e -v 0.5 normalConstraintWeight; normalConstraintCallback(\"normalConstraintOptions\", 0);");
    assert_eq!(ok(&mut c, "optionVar -q normalConstraintWorldUpType;"), json!(2));
    assert_eq!(ok(&mut c, "optionVar -q normalConstraintWorldUpObject;"), json!("upNode"));
    let cmd = ok(&mut c, "performNormalConstraint 2;");
    assert!(cmd.as_str().unwrap().contains("-worldUpObject upNode"), "{cmd}");
}
