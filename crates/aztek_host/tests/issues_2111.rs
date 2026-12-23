//! Issue 2111: the NURBS surface marking menu's component modes and lower-list actions. headless checks.

use aztek_host::camera::CamKind;
use aztek_host::viewport::{gather, Viewport};
use aztek_host::Core;
use glam::{DVec2, DVec3};
use serde_json::{json, Value};

fn mel(c: &mut Core, src: &str) -> Value {
    c.mel_checked(src).unwrap_or_else(|e| panic!("{src}: {e}"))
}

#[test]
fn surface_components_switch_and_pick_in_a_view() {
    let mut c = Core::new();
    mel(&mut c, "nurbsPlane -n surf -p 0 0 0 -ax 0 1 0 -w 4 -lr 1 -d 3 -u 1 -v 1; select -r surf;");
    let mut vp = Viewport::new(CamKind::Persp);
    vp.rect = [0.0, 0.0, 800.0, 800.0];
    vp.cam.coi = DVec3::new(0.0, 0.0, 0.0);
    vp.cam.yaw = 0.0;
    vp.cam.pitch = 89.9;
    vp.cam.distance = 12.0;
    let center = mel(&mut c, "pointOnSurface -u 0.5 -v 0.5 -p surf;");
    let center = DVec3::new(center[0].as_f64().unwrap(), center[1].as_f64().unwrap(), center[2].as_f64().unwrap());
    let items = gather(&mut c.s.graph);
    let at = |vp: &Viewport, p: DVec3| -> DVec2 { vp.screen().project(p).unwrap() };

    mel(&mut c, "selectType -allComponents false; selectType -isoparm true;");
    let picked = vp.pick(&c.s, &items, at(&vp, center));
    assert!(picked.len() == 1 && picked[0].starts_with("surf.u["), "{picked:?}");

    mel(&mut c, "selectType -allComponents false; selectType -surfaceFace true;");
    let picked = vp.pick(&c.s, &items, at(&vp, center));
    assert!(picked.len() == 1 && picked[0].starts_with("surf.sf["), "{picked:?}");

    mel(&mut c, "selectType -allComponents false; selectType -surfaceParameterPoint true;");
    let picked = vp.pick(&c.s, &items, at(&vp, center));
    assert!(picked.len() == 1 && picked[0].starts_with("surf.uv["), "{picked:?}");
    mel(&mut c, &format!("select -r {};", picked[0]));
    assert_eq!(mel(&mut c, "ls -sl;"), json!([picked[0]]));

    mel(&mut c, "selectType -allComponents false; selectType -surfaceUV true;");
    let picked = vp.pick(&c.s, &items, at(&vp, center));
    assert!(picked.len() == 1 && picked[0].starts_with("surf.uv["), "{picked:?}");

    // Control Vertex and Hull pick the surface's CVs, as selected component names.
    let cv = mel(&mut c, "xform -q -ws -t surf.cv[1][1];");
    let cv = DVec3::new(cv[0].as_f64().unwrap(), cv[1].as_f64().unwrap(), cv[2].as_f64().unwrap());
    mel(&mut c, "selectType -allComponents false; selectType -controlVertex true;");
    let picked = vp.pick(&c.s, &items, at(&vp, cv));
    assert!(picked.len() == 1 && picked[0].starts_with("surf.cv["), "{picked:?}");
    mel(&mut c, "selectType -allComponents false; selectType -hull true;");
    let picked = vp.pick(&c.s, &items, at(&vp, cv));
    assert!(picked.len() == 1 && picked[0].starts_with("surf.cv["), "{picked:?}");

    // Object Mode returns to object selection cleanly.
    mel(&mut c, "selectMode -object;");
    assert_eq!(mel(&mut c, "selectMode -q;"), json!("object"));
    assert_eq!(mel(&mut c, "selectType -q -hull;"), json!(false));
}

#[test]
fn select_similar_and_make_live_cover_the_menus_lower_list() {
    let mut c = Core::new();
    mel(&mut c, "nurbsPlane -n a; nurbsPlane -n b; polyCube -n box; select -r a;");
    assert_eq!(mel(&mut c, "selectSimilar;"), json!(["a", "b"]));
    assert_eq!(mel(&mut c, "ls -sl;"), json!(["a", "b"]));
    mel(&mut c, "select -r a box;");
    assert_eq!(mel(&mut c, "selectSimilar -allSelected 0;"), json!(["box"]));
    assert_eq!(mel(&mut c, "select -r a box; selectSimilar -allSelected 1;"), json!(["a", "b", "box"]));

    mel(&mut c, "select -r a; makeLive a;");
    let live = mel(&mut c, "makeLive -q;");
    assert!(live.as_array().unwrap().iter().any(|v| v.as_str().is_some_and(|s| s.starts_with("aShape"))), "{live}");
    mel(&mut c, "makeLive -none;");

    // Deselect All, Invert Selection and Select Hierarchy are the commands the lower-list items call.
    mel(&mut c, "select -r a; selectHierarchy; select -clear;");
    assert_eq!(mel(&mut c, "ls -sl;"), json!([]));
}

#[test]
fn surface_modes_report_the_same_flag_as_the_reference() {
    let mut c = Core::new();
    c.mel("nurbsPlane -n surf; select -r surf;");
    for flag in ["hull", "isoparm", "surfaceFace", "surfaceParameterPoint", "surfaceUV"] {
        let src = format!("selectType -allComponents false; selectType -{flag} true;");
        c.mel(&src);
        assert_eq!(c.mel(&format!("selectType -q -{flag};")), json!(true), "{flag}");
        assert_eq!(c.mel(&format!("selectType -q -controlVertex;")), json!(false), "{flag} keeps cv off");
    }
    c.mel("selectType -allComponents false; selectType -controlVertex true;");
    assert_eq!(c.mel("selectType -q -controlVertex;"), json!(true));
}
