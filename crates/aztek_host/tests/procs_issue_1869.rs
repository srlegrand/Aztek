//! Issue 1869: the Tangent Constraint option box.

use aztek_host::Core;
use serde_json::{json, Value};

fn ok(c: &mut Core, src: &str) -> Value {
    c.mel_checked(src).unwrap_or_else(|e| panic!("{src}: {e}"))
}

fn int(c: &mut Core, src: &str) -> i64 {
    ok(c, src).as_i64().unwrap_or_else(|| panic!("{src} is not an int"))
}

#[test]
fn the_tangent_constraint_options_round_trip_and_enable_the_up_fields() {
    let mut c = Core::new();
    ok(&mut c, "source performTangentConstraint; window tcWin; columnLayout tcCol; floatSliderGrp tangentConstraintWeight; floatFieldGrp -numberOfFields 3 tangentConstraintAim; floatFieldGrp -numberOfFields 3 tangentConstraintUp; optionMenuGrp tangentConstraintWorldUpType; menuItem -label \"Scene up\"; menuItem -label \"Object up\"; menuItem -label \"Object rotation up\"; menuItem -label \"Vector\"; menuItem -label \"None\"; floatFieldGrp -numberOfFields 3 tangentConstraintWorldUp; textFieldGrp tangentConstraintWorldUpObject;");
    ok(&mut c, "tangentConstraintSetup(\"tcCol\", 1);");
    assert_eq!(ok(&mut c, "floatSliderGrp -q -value tangentConstraintWeight;"), json!(1.0));
    assert_eq!(int(&mut c, "optionMenuGrp -q -select tangentConstraintWorldUpType;"), 4);
    assert_eq!(ok(&mut c, "floatFieldGrp -q -enable tangentConstraintWorldUp;"), json!(true));
    assert_eq!(ok(&mut c, "textFieldGrp -q -enable tangentConstraintWorldUpObject;"), json!(false));
    ok(&mut c, "optionMenuGrp -e -select 2 tangentConstraintWorldUpType; tangentConstraintEnabling(\"tcCol\");");
    assert_eq!(ok(&mut c, "floatFieldGrp -q -enable tangentConstraintWorldUp;"), json!(false));
    assert_eq!(ok(&mut c, "textFieldGrp -q -enable tangentConstraintWorldUpObject;"), json!(true));
    ok(&mut c, "floatSliderGrp -e -value 0.5 tangentConstraintWeight; floatFieldGrp -e -value1 0 -value2 1 -value3 0 tangentConstraintAim; optionMenuGrp -e -select 2 tangentConstraintWorldUpType; textFieldGrp -e -text \"upNode\" tangentConstraintWorldUpObject; tangentConstraintCallback(\"tcCol\", 0);");
    assert_eq!(ok(&mut c, "optionVar -q tangentConstraintWeight;"), json!(0.5));
    assert_eq!(int(&mut c, "optionVar -q tangentConstraintWorldUpType;"), 2);
    assert_eq!(ok(&mut c, "optionVar -q tangentConstraintWorldUpObject;"), json!("upNode"));
    let command = ok(&mut c, "performTangentConstraint(2);");
    let command = command.as_str().unwrap_or("");
    assert!(command.contains("-weight 0.5"), "{command}");
    assert!(command.contains("-aimVector 0 1 0"), "{command}");
    assert!(command.contains("-worldUpObject upNode"), "{command}");
}
