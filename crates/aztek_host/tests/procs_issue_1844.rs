//! Issue 1844: the Delete by Type > Static Channels option box.

use aztek_host::Core;
use serde_json::{json, Value};

fn ok(c: &mut Core, src: &str) -> Value {
    c.mel_checked(src).unwrap_or_else(|e| panic!("{src}: {e}"))
}

fn int(c: &mut Core, src: &str) -> i64 {
    ok(c, src).as_i64().unwrap_or_else(|| panic!("{src} is not an int"))
}

#[test]
fn the_delete_static_channels_option_box_round_trips_its_settings() {
    let mut c = Core::new();
    ok(&mut c, "source performDeleteStaticChannels; window dsWin; columnLayout dsCol; radioButtonGrp -numberOfRadioButtons 2 deleteStaticChannelsHierarchy; radioButtonGrp -numberOfRadioButtons 2 deleteStaticChannelsChannels; checkBoxGrp -numberOfCheckBoxes 1 deleteStaticChannelsDriven; checkBoxGrp -numberOfCheckBoxes 1 deleteStaticChannelsControlPoints; checkBoxGrp -numberOfCheckBoxes 1 deleteStaticChannelsShapes;");
    ok(&mut c, "deleteStaticChannelsSetup(\"dsCol\", 1);");
    assert_eq!(int(&mut c, "radioButtonGrp -q -select deleteStaticChannelsHierarchy;"), 1);
    assert_eq!(ok(&mut c, "checkBoxGrp -q -value1 deleteStaticChannelsDriven;"), json!(true));
    ok(&mut c, "radioButtonGrp -e -select 2 deleteStaticChannelsHierarchy; radioButtonGrp -e -select 2 deleteStaticChannelsChannels; checkBoxGrp -e -value1 false deleteStaticChannelsDriven; deleteStaticChannelsCallback(\"dsCol\", 0);");
    assert_eq!(int(&mut c, "optionVar -q deleteStaticChannelsHierarchy;"), 2);
    assert_eq!(int(&mut c, "optionVar -q deleteStaticChannelsChannels;"), 2);
    assert_eq!(int(&mut c, "optionVar -q deleteStaticChannelsDriven;"), 0);
    let command = ok(&mut c, "performDeleteStaticChannels(2);");
    assert!(command.as_str().unwrap_or("").contains("-hierarchy below"), "{command}");
}

#[test]
fn deleting_static_channels_removes_a_flat_curve() {
    let mut c = Core::new();
    ok(&mut c, "source performDeleteStaticChannels; polyCube -n staticBox; setKeyframe -at tx -t 1 -v 2 staticBox; setKeyframe -at tx -t 10 -v 2 staticBox; select staticBox;");
    ok(&mut c, "string $tx = \"staticBox.tx\";");
    ok(&mut c, "string $before[] = `listConnections -source true $tx`;");
    assert!(int(&mut c, "size($before);") >= 1);
    ok(&mut c, "performDeleteStaticChannels(0);");
    ok(&mut c, "string $after[] = `listConnections -source true $tx`;");
    assert_eq!(int(&mut c, "size($after);"), 0);
}
