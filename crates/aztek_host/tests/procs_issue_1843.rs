//! Issue 1843: the Delete by Type > Channels option box.

use aztek_host::Core;
use serde_json::{json, Value};

fn ok(c: &mut Core, src: &str) -> Value {
    c.mel_checked(src).unwrap_or_else(|e| panic!("{src}: {e}"))
}

fn int(c: &mut Core, src: &str) -> i64 {
    ok(c, src).as_i64().unwrap_or_else(|| panic!("{src} is not an int"))
}

#[test]
fn the_delete_channels_option_box_round_trips_its_settings() {
    let mut c = Core::new();
    ok(&mut c, "source getOptionBox; source performDeleteChannels; window delWin; columnLayout delCol; radioButtonGrp -numberOfRadioButtons 2 deleteChannelsHierarchy; radioButtonGrp -numberOfRadioButtons 2 deleteChannelsChannels; checkBoxGrp -numberOfCheckBoxes 1 deleteChannelsDriven; checkBoxGrp -numberOfCheckBoxes 1 deleteChannelsControlPoints; checkBoxGrp -numberOfCheckBoxes 1 deleteChannelsShapes;");
    ok(&mut c, "deleteChannelsSetup(\"delCol\", 1);");
    assert_eq!(int(&mut c, "radioButtonGrp -q -select deleteChannelsHierarchy;"), 1);
    assert_eq!(int(&mut c, "radioButtonGrp -q -select deleteChannelsChannels;"), 1);
    assert_eq!(ok(&mut c, "checkBoxGrp -q -value1 deleteChannelsDriven;"), json!(true));
    assert_eq!(ok(&mut c, "checkBoxGrp -q -value1 deleteChannelsControlPoints;"), json!(false));
    assert_eq!(ok(&mut c, "checkBoxGrp -q -value1 deleteChannelsShapes;"), json!(true));
    ok(&mut c, "radioButtonGrp -e -select 2 deleteChannelsHierarchy; radioButtonGrp -e -select 2 deleteChannelsChannels; checkBoxGrp -e -value1 true deleteChannelsShapes; checkBoxGrp -e -value1 false deleteChannelsDriven; deleteChannelsWidgetsEnable();");
    assert_eq!(ok(&mut c, "checkBoxGrp -q -enable deleteChannelsControlPoints;"), json!(false));
    assert_eq!(ok(&mut c, "checkBoxGrp -q -enable deleteChannelsShapes;"), json!(false));
    ok(&mut c, "deleteChannelsCallback(\"delCol\", 0);");
    assert_eq!(int(&mut c, "optionVar -q deleteChannelsHierarchy;"), 2);
    assert_eq!(int(&mut c, "optionVar -q deleteChannelsChannels;"), 2);
    assert_eq!(int(&mut c, "optionVar -q deleteChannelsDriven;"), 0);
    assert_eq!(int(&mut c, "optionVar -q deleteChannelsShapes;"), 1);
    let command = ok(&mut c, "performDeleteChannels(2);");
    assert!(command.as_str().unwrap_or("").contains("-hierarchy below"), "{command}");
}

#[test]
fn deleting_channels_removes_the_animation_curve() {
    let mut c = Core::new();
    ok(&mut c, "source performDeleteChannels; polyCube -n deleteBox; setKeyframe -at tx deleteBox; select deleteBox;");
    ok(&mut c, "string $tx = \"deleteBox.tx\";");
    ok(&mut c, "string $before[] = `listConnections -source true $tx`;");
    assert!(int(&mut c, "size($before);") >= 1);
    ok(&mut c, "performDeleteChannels(0);");
    ok(&mut c, "string $after[] = `listConnections -source true $tx`;");
    assert_eq!(int(&mut c, "size($after);"), 0);
}
