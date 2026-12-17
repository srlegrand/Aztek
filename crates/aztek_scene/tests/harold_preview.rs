//! Harold's live preview (Mantis, plan item 6.1f): the Lighting context's picture of the scene through the render
//! camera, progressive, started again when the scene changes, and every way it can go wrong a status and nothing more.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use aztek_scene::Session;
use serde_json::{json, Value};

/// The tests share the free memory pretended to: one at a time.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

fn run(s: &mut Session, name: &str, call: Value) -> Value {
    s.run(name, call).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn set(s: &mut Session, plug: &str, v: Value) {
    run(s, "setAttr", json!({ "args": [plug, v] }));
}

/// A white ball at the origin under a point light, a camera `shot` five units back looking at it, one sample a pixel
/// so a render ends at once, and a square picture in the render settings.
fn scene() -> Session {
    let mut s = Session::new();
    aztek_scene::cameras::make_defaults(&mut s.graph);
    run(&mut s, "polySphere", json!({"name": "ball", "radius": 1.0}));
    run(&mut s, "pointLight", json!({"position": [0.0, 0.0, 6.0], "intensity": 20.0}));
    let made = run(&mut s, "camera", json!({}));
    let cam = made.as_array().and_then(|a| a.first()).and_then(Value::as_str).expect("a camera").to_string();
    run(&mut s, "rename", json!({"args": [cam, "shot"]}));
    set(&mut s, "shot.translateZ", json!(5.0));
    set(&mut s, "defaultHaroldRenderOptions.AASamples", json!(1));
    set(&mut s, "defaultResolution.width", json!(200));
    set(&mut s, "defaultResolution.height", json!(100));
    s
}

fn preview(s: &mut Session, flags: Value) -> Value {
    run(s, "haroldPreview", flags)
}

/// Asks until the render is done; the last picture handed out on the way.
fn finish(s: &mut Session, flags: Value) -> (Value, Option<String>) {
    let t = Instant::now();
    let mut file = None;
    loop {
        let r = preview(s, flags.clone());
        if let Some(f) = r["file"].as_str() {
            file = Some(f.to_string());
        }
        if r["status"] != "rendering" {
            return (r, file);
        }
        assert!(t.elapsed() < Duration::from_secs(60), "the preview did not end");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// The picture of a .ppm file: width, height, RGB bytes.
fn read_ppm(path: &str) -> (u32, u32, Vec<u8>) {
    let bytes = std::fs::read(path).expect("the picture");
    let text = String::from_utf8_lossy(&bytes[..20.min(bytes.len())]).to_string();
    let mut parts = text.split_whitespace();
    assert_eq!(parts.next(), Some("P6"));
    let w: u32 = parts.next().unwrap().parse().unwrap();
    let h: u32 = parts.next().unwrap().parse().unwrap();
    let head = format!("P6\n{w} {h}\n255\n").len();
    (w, h, bytes[head..].to_vec())
}

fn brightness(rgb: &[u8], w: u32, x: u32, y: u32) -> u32 {
    let i = ((y * w + x) * 3) as usize;
    rgb[i] as u32 + rgb[i + 1] as u32 + rgb[i + 2] as u32
}

#[test]
fn the_preview_looks_through_the_render_camera_at_the_render_settings_shape() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut s = scene();
    let (r, file) = finish(&mut s, json!({"width": 40}));
    assert_eq!(r["status"], "done", "{r}");
    assert_eq!(r["camera"], "shot", "the render camera, not the startup one: {r}");
    // 200 by 100 in the render settings: 40 wide is 20 high.
    assert_eq!((r["width"].as_u64(), r["height"].as_u64()), (Some(40), Some(20)));
    let file = file.expect("a picture");
    let (w, h, rgb) = read_ppm(&file);
    assert_eq!((w, h), (40, 20));
    let (middle, corner) = (brightness(&rgb, w, 20, 10), brightness(&rgb, w, 0, 0));
    assert!(middle > corner + 60, "the ball lit in the middle: {middle} against {corner}");
    // Nothing changed: no new picture, and the render is not started again.
    let again = preview(&mut s, json!({"width": 40}));
    assert_eq!(again["status"], "done");
    assert!(again.get("file").is_none(), "{again}");
    // A camera asked by name, and a height asked.
    let (p, f) = finish(&mut s, json!({"id": "persp", "camera": "persp", "width": 16, "height": 16}));
    assert_eq!((p["camera"].as_str(), p["status"].as_str()), (Some("persp"), Some("done")));
    let (pw, ph, _) = read_ppm(&f.expect("a picture"));
    assert_eq!((pw, ph), (16, 16));
    let _ = std::fs::remove_file(file);
}

#[test]
fn a_change_to_the_scene_starts_it_again_and_the_picture_follows() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut s = scene();
    let (_, before) = finish(&mut s, json!({"width": 40}));
    let (_, _, lit) = read_ppm(&before.expect("a picture"));
    // The ball moved out of the camera's sight: started again, and the middle is the background now.
    set(&mut s, "ball.translateX", json!(30.0));
    let (r, after) = finish(&mut s, json!({"width": 40}));
    assert_eq!(r["status"], "done");
    let (w, _, dark) = read_ppm(&after.expect("a new picture after the change"));
    assert!(brightness(&dark, w, 20, 10) + 60 < brightness(&lit, w, 20, 10), "the ball gone from the middle");
    // The light turned off: the change is seen too.
    set(&mut s, "ball.translateX", json!(0.0));
    set(&mut s, "pointLightShape1.intensity", json!(0.0));
    let (_, off) = finish(&mut s, json!({"width": 40}));
    let (_, _, unlit) = read_ppm(&off.expect("a picture with the light off"));
    assert!(brightness(&unlit, w, 20, 10) + 60 < brightness(&lit, w, 20, 10), "unlit with the light off");
    // A new frame starts it again, even with nothing animated.
    run(&mut s, "currentTime", json!({"args": [7]}));
    let r = preview(&mut s, json!({"width": 40}));
    assert!(r["status"] == "rendering" || r.get("file").is_some(), "started again on a new frame: {r}");
}

#[test]
fn no_camera_a_wrong_camera_and_a_scene_with_nothing_are_a_status() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    // No camera at all.
    let mut bare = Session::new();
    for _ in 0..2 {
        let r = preview(&mut bare, json!({}));
        assert_eq!(r["status"], "failed");
        assert!(r["message"].as_str().unwrap().contains("no camera"), "{r}");
    }
    // A camera made afterwards is found.
    run(&mut bare, "camera", json!({}));
    let (r, _) = finish(&mut bare, json!({"width": 8}));
    assert_eq!(r["status"], "done", "{r}");
    // A name that is not a camera, and one not in the scene.
    let mut s = scene();
    for name in ["ball", "noSuchNode"] {
        let r = preview(&mut s, json!({"camera": name}));
        assert_eq!(r["status"], "failed");
        assert!(r["message"].as_str().unwrap().contains("not a camera"), "{r}");
    }
    // An empty scene with its startup cameras renders its background.
    let mut empty = Session::new();
    aztek_scene::cameras::make_defaults(&mut empty.graph);
    let (r, f) = finish(&mut empty, json!({"width": 8}));
    assert_eq!(r["status"], "done");
    assert!(f.is_some());
}

#[test]
fn a_picture_too_large_for_the_free_memory_is_refused_and_a_smaller_one_goes() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut s = scene();
    aztek_scene::mesh_budget::pretend_free_memory(Some(8 * 1024 * 1024));
    let r = preview(&mut s, json!({"width": 4000, "height": 3000}));
    assert_eq!(r["status"], "failed");
    let why = r["message"].as_str().unwrap();
    assert!(why.contains("8 MB is free") && why.contains("4000 by 3000"), "{why}");
    // Asked again the same: still refused, not tried again.
    assert_eq!(preview(&mut s, json!({"width": 4000, "height": 3000}))["status"], "failed");
    let (r, f) = finish(&mut s, json!({"width": 16}));
    aztek_scene::mesh_budget::pretend_free_memory(None);
    assert_eq!(r["status"], "done", "{r}");
    assert!(f.is_some());
    // Sizes past the limits are held to them, not refused.
    let r = preview(&mut s, json!({"id": "huge", "width": 1_000_000, "height": -5}));
    assert_eq!((r["width"].as_u64(), r["height"].as_u64()), (Some(4096), Some(8)), "{r}");
    preview(&mut s, json!({"id": "huge", "stop": true}));
}

#[test]
fn previews_are_kept_apart_by_id_and_stop_when_asked() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut s = scene();
    let (a, _) = finish(&mut s, json!({"id": "a", "width": 12}));
    let (b, _) = finish(&mut s, json!({"id": "b", "width": 24}));
    assert_eq!((a["width"].as_u64(), b["width"].as_u64()), (Some(12), Some(24)));
    // a is still done and has nothing new: b did not start it again.
    assert!(preview(&mut s, json!({"id": "a", "width": 12})).get("file").is_none());
    let st = preview(&mut s, json!({"id": "a", "stop": true}));
    assert_eq!((st["status"].as_str(), st["was"].as_bool()), (Some("stopped"), Some(true)));
    // Stopping twice, or one never started, is nothing.
    assert_eq!(preview(&mut s, json!({"id": "a", "stop": true}))["was"], false);
    assert_eq!(preview(&mut s, json!({"id": "never", "stop": true}))["was"], false);
    // Asked again after a stop: a new render and a picture.
    let (_, f) = finish(&mut s, json!({"id": "a", "width": 12}));
    assert!(f.is_some());
    assert_eq!(preview(&mut s, json!({"stopAll": true}))["stopped"], 2);
    // Opening another scene while a preview runs: the next call renders the new one.
    preview(&mut s, json!({"width": 12}));
    run(&mut s, "file", json!({"new": true, "force": true}));
    let (r, _) = finish(&mut s, json!({"width": 12}));
    assert!(r["status"] == "done" || r["status"] == "failed", "{r}");
}

/// A camera to world matrix, column by column: at `at`, looking down -z.
fn eye(at: [f64; 3]) -> Value {
    json!([1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, at[0], at[1], at[2], 1.0])
}

/// The picture of a .pam file: width, height, RGBA bytes.
fn read_pam(path: &str) -> (u32, u32, Vec<u8>) {
    let bytes = std::fs::read(path).expect("the picture");
    let end = bytes.windows(7).position(|w| w == b"ENDHDR\n").expect("a PAM header");
    let head = String::from_utf8_lossy(&bytes[..end]).to_string();
    assert!(head.starts_with("P7\n") && head.contains("DEPTH 4") && head.contains("TUPLTYPE RGB_ALPHA"), "{head}");
    let num = |k: &str| head.lines().find_map(|l| l.strip_prefix(k)).and_then(|v| v.trim().parse::<u32>().ok()).unwrap();
    (num("WIDTH "), num("HEIGHT "), bytes[end + 7..].to_vec())
}

#[test]
fn a_preview_looks_from_a_place_of_its_own_and_keeps_its_alpha_in_a_pam() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut s = scene();
    let file = std::env::temp_dir().join(format!("aztek_view_preview_{}.pam", std::process::id()));
    let f = file.to_string_lossy().to_string();
    // From five units back: the ball in the middle, the corners empty and see-through.
    let (r, got) = finish(&mut s, json!({"id": "eye", "camera": "persp", "viewMatrix": eye([0.0, 0.0, 5.0]), "horizontalFieldOfView": 40.0, "width": 32, "height": 24, "file": f}));
    assert_eq!(r["status"], "done", "{r}");
    assert_eq!(got.as_deref(), Some(f.as_str()));
    let (w, h, px) = read_pam(&f);
    assert_eq!((w, h, px.len()), (32, 24, 32 * 24 * 4));
    let alpha = |x: u32, y: u32| px[((y * w + x) * 4 + 3) as usize];
    assert_eq!(alpha(16, 12), 255, "the ball covers the middle");
    assert_eq!(alpha(0, 0), 0, "nothing in the corner");
    // Moved to the side, the ball leaves the middle: the place given is the place looked from, not the camera's.
    let (r, _) = finish(&mut s, json!({"id": "eye", "camera": "persp", "viewMatrix": eye([6.0, 0.0, 5.0]), "horizontalFieldOfView": 40.0, "width": 32, "height": 24, "file": f}));
    assert_eq!(r["status"], "done", "{r}");
    let (_, _, px) = read_pam(&f);
    assert_eq!(px[((12 * 32 + 16) * 4 + 3) as usize], 0, "the middle is empty from the side");
    // A name that is no camera renders through the render camera moved to the place given.
    let (r, _) = finish(&mut s, json!({"id": "eye", "camera": "pointLight1", "viewMatrix": eye([0.0, 0.0, 5.0]), "width": 16, "height": 16, "file": f}));
    assert_eq!(r["status"], "done", "{r}");
    // Orthographic, and as a string of numbers.
    let text = "1 0 0 0 0 1 0 0 0 0 1 0 0 0 5 1";
    let (r, _) = finish(&mut s, json!({"id": "eye", "camera": "persp", "viewMatrix": text, "orthographic": true, "orthographicWidth": 3.0, "width": 16, "height": 16, "file": f}));
    assert_eq!(r["status"], "done", "{r}");
    let _ = std::fs::remove_file(&file);
    preview(&mut s, json!({"id": "eye", "stop": true}));
}

#[test]
fn a_place_that_is_wrong_is_a_status_and_nothing_more() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut s = scene();
    for (flags, says) in [
        (json!({"id": "bad", "viewMatrix": [1.0, 2.0, 3.0]}), "16 numbers"),
        (json!({"id": "bad", "viewMatrix": "one two"}), "16 numbers"),
        (json!({"id": "bad", "viewMatrix": vec![0.0; 16]}), "cannot be inverted"),
        (json!({"id": "bad", "viewMatrix": eye([0.0, 0.0, 5.0]), "horizontalFieldOfView": 0.0}), "between 0 and 180"),
        (json!({"id": "bad", "viewMatrix": eye([0.0, 0.0, 5.0]), "horizontalFieldOfView": 200.0}), "between 0 and 180"),
    ] {
        let r = preview(&mut s, flags.clone());
        assert_eq!(r["status"], "failed", "{flags}: {r}");
        assert!(r["message"].as_str().unwrap_or("").contains(says), "{flags}: {r}");
    }
    // A place with no camera node at all in the scene, and a name that is nothing.
    let (r, _) = finish(&mut s, json!({"id": "bad", "camera": "nothing", "viewMatrix": eye([0.0, 0.0, 5.0]), "width": 8, "height": 8}));
    assert_eq!(r["status"], "done", "{r}");
    preview(&mut s, json!({"id": "bad", "stop": true}));
}
