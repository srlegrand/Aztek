//! Issue 1859: the Match Pivots option box.

use aztek_host::Core;
use serde_json::{json, Value};

fn ok(c: &mut Core, src: &str) -> Value {
    c.mel_checked(src).unwrap_or_else(|e| panic!("{src}: {e}"))
}

fn int(c: &mut Core, src: &str) -> i64 {
    ok(c, src).as_i64().unwrap_or_else(|| panic!("{src} is not an int"))
}

#[test]
fn the_match_pivots_options_round_trip_and_match() {
    let mut c = Core::new();
    ok(&mut c, "source performMatchPivots; window mpWin; columnLayout mpCol; checkBoxGrp -numberOfCheckBoxes 2 matchPivotsChecks;");
    ok(&mut c, "performMatchPivotsSetup(\"mpCol\", 1);");
    assert_eq!(ok(&mut c, "checkBoxGrp -q -value1 matchPivotsChecks;"), json!(true));
    assert_eq!(ok(&mut c, "checkBoxGrp -q -value2 matchPivotsChecks;"), json!(true));
    ok(&mut c, "checkBoxGrp -e -value2 false matchPivotsChecks; performMatchPivotsCallback(\"mpCol\", 0);");
    assert_eq!(int(&mut c, "optionVar -q matchPivotsScale;"), 0);
    assert_eq!(ok(&mut c, "performMatchPivots(2);"), json!("matchTransform -rotatePivot"));
    ok(&mut c, "polyCube -n pivotA; polyCube -n pivotB; xform -rotatePivot 1 2 3 pivotA; select pivotB pivotA;");
    ok(&mut c, "performMatchPivots(0);");
    assert_eq!(ok(&mut c, "getAttr pivotB.rotatePivot;"), json!([1.0, 2.0, 3.0]));
}
