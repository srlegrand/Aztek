//! Which Channel Box channels the middle-drag slider may edit (#2236): animation sources hold a set at the current
//! frame, while locked, connected, display-layer driven and non-holding drivers such as pairBlend do not.

use std::ffi::{CStr, CString};

use aztek_host::query::channel_slideable;
use aztek_host::{aztek_free, aztek_init, aztek_mel, aztek_query, Core};
use serde_json::{json, Value};

fn ok(c: &mut Core, src: &str) -> Value {
    c.mel_checked(src).unwrap_or_else(|e| panic!("{src}: {e}"))
}

fn slideable(c: &Core, plug: &str) -> bool {
    channel_slideable(&c.s.graph, plug)
}

fn ui_query(what: &str, arg: &str) -> Value {
    let (what, arg) = (CString::new(what).unwrap(), CString::new(arg).unwrap());
    let p = aztek_query(what.as_ptr(), arg.as_ptr());
    let s = unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned();
    aztek_free(p);
    serde_json::from_str(&s).unwrap()
}

#[test]
fn channel_slideable_matches_what_set_attr_holds() {
    let mut c = Core::new();
    ok(&mut c, "polyCube -n box; polyCube -n other; select -r box;");
    assert!(slideable(&c, "box.tx"), "a plain channel slides");

    ok(&mut c, "setAttr -lock true box.tx;");
    assert!(!slideable(&c, "box.tx"), "a locked channel stays out");
    ok(&mut c, "setAttr -lock false box.tx;");

    ok(&mut c, "polyCube -n keyed; setKeyframe -t 1 -v 2 -at tx keyed; currentTime 1;");
    assert!(slideable(&c, "keyed.tx"), "a keyed channel slides at the current frame");

    ok(&mut c, "animLayer -at keyed.rx layerA; setKeyframe -al layerA -t 1 -v 4 keyed.rx;");
    assert!(slideable(&c, "keyed.rx"), "an animation layer channel slides through its blend");

    ok(&mut c, "setAttr keyed.ry 5; mute keyed.ry;");
    assert!(slideable(&c, "keyed.ry"), "a muted channel slides through its mute");

    ok(&mut c, "polyCube -n clipBox; setKeyframe -t 1 -v 0 -at tx clipBox; setKeyframe -t 10 -v 10 -at tx clipBox; character -n clipHero clipBox.tx; clip -n walkClip -s 1 -end 10 clipHero; currentTime 1;");
    assert_eq!(ok(&mut c, "nodeType `listConnections -s 1 -d 0 clipBox.tx`;"), json!("clipChannel"));
    assert!(slideable(&c, "clipBox.tx"), "a clip-channel routed channel slides");

    ok(&mut c, "polyCube -n pb; pairBlend -n pbBlend -node pb -attribute translate; setAttr pbBlend.weight 0; setKeyframe -t 1 -v 2 pb.tx; currentTime 1;");
    assert_eq!(ok(&mut c, "getAttr pb.tx;"), json!(2.0));
    ok(&mut c, "setAttr pb.tx 5;");
    assert_eq!(ok(&mut c, "getAttr pb.tx;"), json!(2.0), "pairBlend's passive set leaves the channel as it was");
    assert!(!slideable(&c, "pb.tx"), "a keyed pairBlend-driven channel stays out");

    ok(&mut c, "polyCube -n a; polyCube -n b; connectAttr a.tx b.tx;");
    assert!(!slideable(&c, "b.tx"), "a plainly connected channel stays out");

    ok(&mut c, "createDisplayLayer -n layerB b;");
    assert!(!slideable(&c, "b.overrideDisplayType"), "a display-layer driven channel stays out");

    ok(&mut c, "polyCube -n tgt; polyCube -n con; pointConstraint tgt con;");
    assert_eq!(ok(&mut c, "nodeType `listConnections -s 1 -d 0 con.tx`;"), json!("pointConstraint"));
    assert!(!slideable(&c, "con.tx"), "a constraint-driven channel stays out");

    ok(&mut c, "joint -n j1 -p 0 0 0; joint -n j2 -p 0 5 0; ikHandle -sj j1 -ee j2 -n ik;");
    assert_eq!(ok(&mut c, "nodeType `listConnections -s 1 -d 0 j1.rotateX`;"), json!("ikSolve"));
    assert!(!slideable(&c, "j1.rotateX"), "an IK-driven channel stays out");

    ok(&mut c, "polyCube -n ch; choice -at ch.tx -sa time1.outTime -t 1 ch;");
    assert_eq!(ok(&mut c, "nodeType `listConnections -s 1 -d 0 ch.tx`;"), json!("choice"));
    assert!(!slideable(&c, "ch.tx"), "a choice-driven channel stays out");

    ok(&mut c, "polyCube -n expr; expression -s \"expr.tx = 2;\" -o expr -ae 1 -uc all -n exprDriver;");
    assert_eq!(ok(&mut c, "nodeType `listConnections -s 1 -d 0 expr.tx`;"), json!("expression"));
    assert!(!slideable(&c, "expr.tx"), "an expression-driven channel stays out");
}

#[test]
fn script_picks_and_no_manipulators_keep_the_side_handle_in_step() {
    let mut c = Core::new();
    ok(&mut c, "polyCube -n box; select -r box;");
    ok(&mut c, "channelBox -e -select polyCube1.width mainChannelBox;");
    assert_eq!(c.node_manip.active_attr.as_deref(), Some("width"), "a picked side channel lights its handle");
    ok(&mut c, "channelBox -e -select box.tx mainChannelBox;");
    assert_eq!(c.node_manip.active_attr, None, "picking a main channel lets the side handle go");
    ok(&mut c, "channelBox -e -select polyCube1.width mainChannelBox;");
    assert_eq!(c.node_manip.active_attr.as_deref(), Some("width"));
    ok(&mut c, "channelBox -e -useManips none mainChannelBox;");
    assert_eq!(c.node_manip.active_attr, None, "No Manipulators clears the side handle at once");
    ok(&mut c, "channelBox -e -useManips standard mainChannelBox;");
    ok(&mut c, "channelBox -e -select polyCube1.width mainChannelBox;");
    assert_eq!(c.node_manip.active_attr.as_deref(), Some("width"));
    ok(&mut c, "select -cl;");
    assert_eq!(c.node_manip.active_attr, None, "clearing the selection clears the side handle");
}

#[test]
fn ui_channel_slideable_query_reports_each_state() {
    aztek_init();
    let scene = CString::new("file -f -new; polyCube -n plain; polyCube -n locked; setAttr -lock true locked.tx; polyCube -n keyed; setKeyframe -t 1 -v 2 -at tx keyed; currentTime 1; polyCube -n pb; pairBlend -n pbBlend -node pb -attribute translate; setAttr pbBlend.weight 0; setKeyframe -t 1 -v 2 pb.tx; currentTime 1; polyCube -n a; polyCube -n b; connectAttr a.tx b.tx; createDisplayLayer -n layerB b;").unwrap();
    aztek_free(aztek_mel(scene.as_ptr()));
    assert_eq!(
        ui_query("uiChannelSlideable", r#"["plain.tx","locked.tx","keyed.tx","pb.tx","b.tx","b.overrideDisplayType"]"#),
        json!([true, false, true, false, false, false])
    );
}
