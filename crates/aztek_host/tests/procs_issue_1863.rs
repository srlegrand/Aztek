//! Issue 1863: the Match Translation option box.

use aztek_host::Core;
use serde_json::{json, Value};

fn ok(c: &mut Core, src: &str) -> Value {
    c.mel_checked(src).unwrap_or_else(|e| panic!("{src}: {e}"))
}

fn int(c: &mut Core, src: &str) -> i64 {
    ok(c, src).as_i64().unwrap_or_else(|| panic!("{src} is not an int"))
}

#[test]
fn the_match_translation_options_round_trip_and_match() {
    let mut c = Core::new();
    ok(&mut c, "source performMatchTranslate; window mtWin; columnLayout mtCol; checkBoxGrp -numberOfCheckBoxes 3 matchTranslateChecks;");
    ok(&mut c, "performMatchTranslateSetup(\"mtCol\", 1);");
    assert_eq!(ok(&mut c, "checkBoxGrp -q -value1 matchTranslateChecks;"), json!(true));
    assert_eq!(ok(&mut c, "checkBoxGrp -q -value2 matchTranslateChecks;"), json!(true));
    assert_eq!(ok(&mut c, "checkBoxGrp -q -value3 matchTranslateChecks;"), json!(true));
    ok(&mut c, "checkBoxGrp -e -value3 false matchTranslateChecks; performMatchTranslateCallback(\"mtCol\", 0);");
    assert_eq!(int(&mut c, "optionVar -q matchTranslateZ;"), 0);
    assert_eq!(ok(&mut c, "performMatchTranslate(2);"), json!("matchTransform -positionX -positionY"));
    ok(&mut c, "polyCube -n moveA; polyCube -n moveB; setAttr moveA.translate -type double3 1 2 3; select moveB moveA;");
    ok(&mut c, "performMatchTranslate(0);");
    assert_eq!(ok(&mut c, "getAttr moveB.translateX;"), json!(1.0));
    assert_eq!(ok(&mut c, "getAttr moveB.translateY;"), json!(2.0));
    assert_eq!(ok(&mut c, "getAttr moveB.translateZ;"), json!(0.0));
}
