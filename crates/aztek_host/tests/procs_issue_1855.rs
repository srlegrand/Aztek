//! Issue 1855: the NURBS cylinder option box.

use aztek_host::Core;
use serde_json::{json, Value};

fn ok(c: &mut Core, src: &str) -> Value {
    c.mel_checked(src).unwrap_or_else(|e| panic!("{src}: {e}"))
}

fn int(c: &mut Core, src: &str) -> i64 {
    ok(c, src).as_i64().unwrap_or_else(|| panic!("{src} is not an int"))
}

#[test]
fn the_nurbs_cylinder_option_box_round_trips_and_creates() {
    let mut c = Core::new();
    ok(&mut c, "source performNurbsCylinder; window ncWin; columnLayout ncCol; radioButtonGrp -numberOfRadioButtons 3 nurbsCylinderAxis; floatSliderGrp nurbsCylinderStartSweep; floatSliderGrp nurbsCylinderEndSweep; floatSliderGrp nurbsCylinderRadius; floatSliderGrp nurbsCylinderHeightRatio; radioButtonGrp -numberOfRadioButtons 2 nurbsCylinderDegree; intSliderGrp nurbsCylinderSections; intSliderGrp nurbsCylinderSpans;");
    ok(&mut c, "nurbsCylinderSetup(\"ncCol\", 1);");
    assert_eq!(int(&mut c, "radioButtonGrp -q -select nurbsCylinderAxis;"), 2);
    assert_eq!(ok(&mut c, "floatSliderGrp -q -value nurbsCylinderEndSweep;"), json!(360.0));
    assert_eq!(int(&mut c, "intSliderGrp -q -value nurbsCylinderSections;"), 8);
    ok(&mut c, "radioButtonGrp -e -select 3 nurbsCylinderAxis; radioButtonGrp -e -select 1 nurbsCylinderDegree; floatSliderGrp -e -value 2.5 nurbsCylinderRadius; intSliderGrp -e -value 12 nurbsCylinderSections; nurbsCylinderCallback(\"ncCol\", 0);");
    assert_eq!(int(&mut c, "optionVar -q nurbsCylinderAxis;"), 3);
    assert_eq!(ok(&mut c, "optionVar -q nurbsCylinderRadius;"), json!(2.5));
    assert_eq!(int(&mut c, "optionVar -q nurbsCylinderSections;"), 12);
    let command = ok(&mut c, "performNurbsCylinder(2);");
    let command = command.as_str().unwrap_or("");
    assert!(command.contains("-ax 0 0 1"), "{command}");
    assert!(command.contains("-r 2.5"), "{command}");
    assert!(command.contains("-s 12"), "{command}");
    ok(&mut c, "performNurbsCylinder(0);");
    assert_eq!(int(&mut c, "size(`ls -type nurbsSurface`);"), 1);
}
