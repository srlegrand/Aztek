//! The aim constraint option box: its setup, enabling and callback paths.

use aztek_host::Core;
use serde_json::json;

fn ok(c: &mut Core, src: &str) -> serde_json::Value {
    c.mel_checked(src).unwrap_or_else(|e| panic!("{src}: {e}"))
}

#[test]
fn the_option_box_sets_up_and_saves_the_constraint() {
    let mut c = Core::new();
    ok(&mut c, "source performAimConstraint;");
    ok(&mut c, "performAimConstraint 1;");
    for control in ["aimConstraintMaintainOffset", "aimConstraintOffset", "aimConstraintAim", "aimConstraintUp",
        "aimConstraintWorldUpType", "aimConstraintWorldUp", "aimConstraintWorldUpObject", "aimConstraintSkipAll",
        "aimConstraintSkip", "aimConstraintWeight"] {
        assert_eq!(ok(&mut c, &format!("control -exists {control};")), json!(true), "{control}");
    }
    ok(&mut c, "aimConstraintSetup(\"aimConstraintOptions\", 1);");
    assert_eq!(ok(&mut c, "optionVar -q aimConstraintWorldUpType;"), json!(4));
    assert_eq!(ok(&mut c, "floatFieldGrp -q -value1 aimConstraintAim;"), json!(1.0));
    ok(&mut c, "optionMenuGrp -e -sl 2 aimConstraintWorldUpType; aimConstraintEnabling(\"aimConstraintOptions\");");
    assert_eq!(ok(&mut c, "textFieldGrp -q -en aimConstraintWorldUpObject;"), json!(true));
    assert_eq!(ok(&mut c, "floatFieldGrp -q -en aimConstraintWorldUp;"), json!(false));
    ok(&mut c, "textFieldGrp -e -tx targetUp aimConstraintWorldUpObject; checkBoxGrp -e -v1 0 aimConstraintSkipAll; checkBoxGrp -e -v1 0 -v2 0 -v3 0 aimConstraintSkip; floatSliderGrp -e -v 0.25 aimConstraintWeight;");
    ok(&mut c, "aimConstraintCallback(\"aimConstraintOptions\", 0);");
    assert_eq!(ok(&mut c, "optionVar -q aimConstraintWorldUpObject;"), json!("targetUp"));
    assert_eq!(ok(&mut c, "optionVar -q aimConstraintWorldUpType;"), json!(2));
    assert_eq!(ok(&mut c, "optionVar -q aimConstraintWeight;"), json!(0.25));
    assert_eq!(ok(&mut c, "performAimConstraint 2;").as_str().unwrap().contains("-worldUpObject targetUp"), true);
}
