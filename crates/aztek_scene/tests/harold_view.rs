//! Harold in a viewport (Mantis, plan item 7a): a progressive render through the view's own camera at the view's own
//! size, started again when what the view shows changes, and every way it can go wrong a message and nothing more.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use aztek_scene::harold::view_render::{ViewCamera, ViewRender};
use aztek_scene::Session;
use glam::{DMat4, DVec3};
use serde_json::{json, Value};

/// The tests share the renderer's one switch for a failing render, and the free memory pretended to: one at a time.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

fn run(s: &mut Session, name: &str, call: Value) -> Value {
    s.run(name, call).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn set(s: &mut Session, plug: &str, v: Value) {
    run(s, "setAttr", json!({ "args": [plug, v] }));
}

/// A white ball at the origin under a point light, one sample a pixel so a render ends at once.
fn scene() -> Session {
    let mut s = Session::new();
    aztek_scene::cameras::make_defaults(&mut s.graph);
    run(&mut s, "polySphere", json!({"name": "ball", "radius": 1.0}));
    run(&mut s, "pointLight", json!({"position": [0.0, 0.0, 6.0], "intensity": 20.0}));
    set(&mut s, "defaultHaroldRenderOptions.AASamples", json!(1));
    s
}

/// Looking down -z from (0, 0, 5) at the ball, or the other way.
fn looking(at_ball: bool) -> ViewCamera {
    let eye = DVec3::new(0.0, 0.0, 5.0);
    let to_world = if at_ball { DMat4::from_translation(eye) } else { DMat4::from_translation(eye) * DMat4::from_rotation_y(std::f64::consts::PI) };
    ViewCamera { to_world, hfov: 40.0, orthographic: false, ortho_width: 30.0 }
}

fn finish(v: &ViewRender) {
    let t = Instant::now();
    while !v.status().expect("a render").done {
        assert!(t.elapsed() < Duration::from_secs(60), "the render did not end");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn brightness(rgba: &[u8], w: u32, x: u32, y: u32) -> u32 {
    let i = ((y * w + x) * 4) as usize;
    rgba[i] as u32 + rgba[i + 1] as u32 + rgba[i + 2] as u32
}

#[test]
fn a_view_renders_through_its_own_camera_at_its_own_size() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut s = scene();
    // The render settings' size is not the view's.
    set(&mut s, "defaultResolution.width", json!(640));
    set(&mut s, "defaultResolution.height", json!(480));
    let mut v = ViewRender::default();
    assert_eq!(v.update(&mut s, "persp", &looking(true), 40, 30), Ok(true));
    finish(&v);
    let p = v.picture(1).expect("a picture");
    assert_eq!((p.width, p.height, p.rgba.len()), (40, 30, 40 * 30 * 4));
    let (middle, corner) = (brightness(&p.rgba, 40, 20, 15), brightness(&p.rgba, 40, 0, 0));
    assert!(middle > corner + 60, "the ball should be lit in the middle: {middle} against {corner}");
    // Nothing new: no picture handed out again, and nothing started again.
    assert!(v.picture(1).is_none());
    assert_eq!(v.update(&mut s, "persp", &looking(true), 40, 30), Ok(false));
    // The view turned away from the ball: started again, and the middle is the background now.
    assert_eq!(v.update(&mut s, "persp", &looking(false), 40, 30), Ok(true));
    finish(&v);
    let away = v.picture(1).expect("a picture after turning");
    assert!(brightness(&away.rgba, 40, 20, 15) + 60 < middle, "turned away, the middle should not show the lit ball");
    assert_ne!(away.key, p.key);
}

#[test]
fn a_change_to_the_scene_the_frame_or_the_size_starts_it_again() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut s = scene();
    let mut v = ViewRender::default();
    let cam = looking(true);
    assert_eq!(v.update(&mut s, "persp", &cam, 16, 16), Ok(true));
    assert_eq!(v.update(&mut s, "persp", &cam, 16, 16), Ok(false));
    set(&mut s, "ball.translateX", json!(0.5));
    assert_eq!(v.update(&mut s, "persp", &cam, 16, 16), Ok(true));
    run(&mut s, "currentTime", json!({"args": [12]}));
    assert_eq!(v.update(&mut s, "persp", &cam, 16, 16), Ok(true));
    assert_eq!(v.update(&mut s, "persp", &cam, 20, 16), Ok(true));
    // A size of nothing is one pixel, not a failure.
    assert_eq!(v.update(&mut s, "persp", &cam, 0, 0), Ok(true));
    finish(&v);
    let p = v.picture(2).expect("a picture");
    assert_eq!((p.width, p.height), (1, 1));
    // Stopped, and asked again with the same: started, since nothing is running.
    v.stop();
    assert!(v.status().is_none());
    assert_eq!(v.update(&mut s, "persp", &cam, 0, 0), Ok(true));
}

#[test]
fn a_view_through_a_light_or_no_camera_still_renders() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut s = scene();
    let mut v = ViewRender::default();
    assert_eq!(v.update(&mut s, "pointLight1", &looking(true), 24, 24), Ok(true));
    finish(&v);
    let p = v.picture(3).expect("a picture through a light");
    assert!(brightness(&p.rgba, 24, 12, 12) > brightness(&p.rgba, 24, 0, 0) + 60, "the ball through the light's view");
    assert_eq!(v.update(&mut s, "noSuchCamera", &looking(true), 24, 24), Ok(true));
    finish(&v);
    assert!(v.picture(3).is_some());
    // An empty scene renders its background.
    let mut empty = Session::new();
    aztek_scene::cameras::make_defaults(&mut empty.graph);
    let mut e = ViewRender::default();
    assert_eq!(e.update(&mut empty, "persp", &looking(true), 8, 8), Ok(true));
    finish(&e);
    assert!(e.picture(4).is_some());
    // An orthographic view.
    let mut o = ViewRender::default();
    let ortho = ViewCamera { orthographic: true, ortho_width: 4.0, ..looking(true) };
    assert_eq!(o.update(&mut s, "persp", &ortho, 24, 24), Ok(true));
    finish(&o);
    let p = o.picture(5).expect("an orthographic picture");
    assert!(brightness(&p.rgba, 24, 12, 12) > brightness(&p.rgba, 24, 0, 0) + 60, "the ball in the orthographic view");
}

#[test]
fn a_picture_larger_than_the_free_memory_is_refused_once_with_both_numbers() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut s = scene();
    let mut v = ViewRender::default();
    aztek_scene::mesh_budget::pretend_free_memory(Some(8 * 1024 * 1024));
    let why = v.update(&mut s, "persp", &looking(true), 4000, 3000).expect_err("refused");
    assert!(why.contains("MB") && why.contains("8 MB is free") && why.contains("4000 by 3000"), "{why}");
    assert!(v.status().is_none(), "nothing started");
    assert_eq!(v.failure(), Some(why.as_str()));
    // Asked again the same: not tried again, and not said again.
    assert_eq!(v.update(&mut s, "persp", &looking(true), 4000, 3000), Ok(false));
    assert!(v.picture(6).is_none());
    // Smaller, it goes.
    assert_eq!(v.update(&mut s, "persp", &looking(true), 16, 16), Ok(true));
    assert!(v.failure().is_none());
    aztek_scene::mesh_budget::pretend_free_memory(None);
    finish(&v);
    assert!(v.picture(6).is_some());
}

#[test]
fn a_render_that_fails_in_its_own_thread_is_said_once_and_the_next_goes_on() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut s = scene();
    let mut v = ViewRender::default();
    aztek_render::render::fail_next_render_for_test();
    assert_eq!(v.update(&mut s, "persp", &looking(true), 16, 16), Ok(true));
    finish(&v);
    let st = v.status().unwrap();
    assert!(st.failed.as_deref().is_some_and(|w| w.contains("asked this render to fail")), "{st:?}");
    let why = v.take_render_failure().expect("the failure, once");
    assert!(why.contains("asked this render to fail"), "{why}");
    assert!(v.take_render_failure().is_none());
    // The status and the picture can still be asked for: nothing the thread held stops the caller.
    let _ = v.picture(7);
    // The next change renders as usual.
    set(&mut s, "ball.translateY", json!(0.1));
    assert_eq!(v.update(&mut s, "persp", &looking(true), 16, 16), Ok(true));
    finish(&v);
    assert!(v.status().unwrap().failed.is_none());
    assert!(v.picture(7).is_some());
}

#[test]
fn stopping_half_way_and_dropping_a_running_render_leave_the_scene_as_it_was() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut s = scene();
    set(&mut s, "defaultHaroldRenderOptions.AASamples", json!(8));
    let before = run(&mut s, "ls", json!({}));
    let mut v = ViewRender::default();
    assert_eq!(v.update(&mut s, "persp", &looking(true), 200, 150), Ok(true));
    // What the render's own translation did to the scene is not a change that starts it again.
    assert_eq!(v.update(&mut s, "persp", &looking(true), 200, 150), Ok(false));
    v.stop();
    assert!(v.status().is_none());
    assert_eq!(v.update(&mut s, "persp", &looking(true), 200, 150), Ok(true));
    drop(v);
    assert_eq!(run(&mut s, "ls", json!({})), before, "a render in the view makes and takes no nodes");
}
