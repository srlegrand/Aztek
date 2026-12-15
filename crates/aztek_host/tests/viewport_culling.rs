//! Which faces the viewport draws: a shape with Double Sided off shows its front faces only, from whichever side it
//! is seen, and Backface Culling in the panel does the same to every shape. Drawn by the real program in a window of
//! its own (Vulkan, then OpenGL) from the unit scene `tests/unit_scenes/viewport/single_and_double_sided.ma`, looked
//! at from in front and from behind, with the panel's Backface Culling off and on.
//!
//! The scene: four objects in a row along X, each its own colour. A plane facing +Z with Double Sided off (red, x -6)
//! and on (green, x -2), a box open on its +Z side with Double Sided off (blue, x 2) and on (yellow, x 6). Seen from
//! +Z a plane shows its front, and through an open box's mouth the inside of its back wall is a back face. Above the
//! red plane (y 3.5) the same plane mirrored by a scale of -1 in X (orange), which winds the other way: it is drawn
//! from +Z all the same and left out from -Z, as the reference draws it.
//!
//! Needs `AZTEK_BIN` (the staged program) and a display or xvfb-run; without them the tests say so and pass.

use std::path::{Path, PathBuf};
use std::process::Command;

/// The real program, when there is one to start and somewhere for its window.
fn real_program() -> Option<String> {
    let bin = std::env::var("AZTEK_REAL_BIN").ok().or_else(|| std::env::var("AZTEK_BIN").ok()).filter(|b| Path::new(b).is_file() && !b.ends_with(".sh"))?;
    aztek_host::panel_cmds::find_program("xvfb-run").map(|_| bin)
}

fn scene(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../tests/unit_scenes/viewport/{name}.ma")).canonicalize().unwrap()
}

const W: u32 = 320;
const H: u32 = 200;

/// One picture of the unit scene `name` through `camera`, Backface Culling as `cull`, drawn with `viewport` ("vulkan" or
/// "opengl").
fn draw(bin: &str, name: &str, camera: &str, cull: bool, viewport: &str, out: &Path) -> image::RgbImage {
    let dir = out.parent().unwrap();
    std::fs::create_dir_all(dir).unwrap();
    let stem = out.file_stem().unwrap().to_string_lossy().into_owned();
    let script = dir.join(format!("{stem}.py"));
    let target = dir.join(&stem);
    std::fs::write(
        &script,
        format!(
            "import sys\nimport maya.cmds as cmds\nimport maya.mel\ncmds.file({scene:?}, open=True, force=True)\ncmds.lookThru({camera:?})\n\
             for p in cmds.getPanel(type='modelPanel') or []:\n    cmds.modelEditor(p, e=True, backfaceCulling={cull}, displayAppearance='smoothShaded', grid=False)\n\
             maya.mel.eval('headsUpDisplay -e -layoutVisibility 0')\n\
             cmds.playblast(filename={target:?}, format='image', compression='png', widthHeight=[{W}, {H}], percent=100, frame=[1], framePadding=1, showOrnaments=False, viewer=False, forceOverwrite=True, throwOnError=True)\n\
             sys.stdout.flush()\ncmds.quit(force=True, exitCode=0)\n",
            scene = scene(name).to_string_lossy().replace('\\', "/"),
            camera = camera,
            cull = if cull { "True" } else { "False" },
            target = target.to_string_lossy().replace('\\', "/"),
        ),
    )
    .unwrap();
    let mut cmd = Command::new("xvfb-run");
    cmd.args(["-a", "-s", &format!("-screen 0 {}x{}x24", W + 300, H + 300), bin, "--view-only", &format!("{W}x{H}"), "--script"]).arg(&script);
    cmd.env_remove("DISPLAY").env("AZTEK_VIEWPORT", viewport);
    let run = cmd.output().unwrap();
    let written = dir.join(format!("{stem}.1.png"));
    assert!(
        written.is_file(),
        "{viewport} {name} {camera} cull {cull}: no picture; {}\n{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    std::fs::rename(&written, out).unwrap();
    image::open(out).unwrap().to_rgb8()
}

/// Whether the object at world (x, y) is drawn: its pixel against the background's in the picture's corner. The
/// cameras are orthographic and 16 units wide; `behind` sees X the other way round.
fn drawn_at(img: &image::RgbImage, x: f64, y: f64, from_behind: bool) -> bool {
    let units = W as f64 / 16.0;
    let px = if from_behind { W as f64 / 2.0 - x * units } else { W as f64 / 2.0 + x * units };
    let p = img.get_pixel(px as u32, (H as f64 / 2.0 - y * units) as u32);
    let bg = img.get_pixel(2, H / 2);
    let d: i32 = (0..3).map(|k| (p[k] as i32 - bg[k] as i32).abs()).sum();
    d > 40
}

/// Red, green, blue or yellow by its strongest channels.
fn colour(img: &image::RgbImage, x: f64) -> &'static str {
    let px = W as f64 / 2.0 + x * W as f64 / 16.0;
    let p = img.get_pixel(px as u32, H / 2);
    let (r, g, b) = (p[0] as i32, p[1] as i32, p[2] as i32);
    if r > g + 40 && r > b + 40 {
        "red"
    } else if g > r + 40 && g > b + 40 {
        "green"
    } else if b > r + 40 && b > g + 40 {
        "blue"
    } else if r > b + 40 && g > b + 40 {
        "yellow"
    } else {
        "grey"
    }
}

fn check(viewport: &str) {
    let Some(bin) = real_program() else {
        eprintln!("viewport_culling ({viewport}): no AZTEK_BIN with xvfb-run; not run");
        return;
    };
    let dir = std::env::temp_dir().join(format!("aztek-viewport-culling-{}-{viewport}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    // (camera, Backface Culling) -> drawn for the single-sided plane, the double-sided plane, the single-sided open
    // box and the double-sided open box.
    let cases: [(&str, bool, [bool; 4]); 4] = [
        ("front", false, [true, true, false, true]),
        ("behind", false, [false, true, true, true]),
        ("front", true, [true, true, false, false]),
        ("behind", true, [false, false, true, true]),
    ];
    let mut wrong = Vec::new();
    for (camera, cull, want) in cases {
        let img = draw(&bin, "single_and_double_sided", camera, cull, viewport, &dir.join(format!("{camera}_{}.png", if cull { "cull" } else { "both" })));
        let got: Vec<bool> = [-6.0, -2.0, 2.0, 6.0].iter().map(|x| drawn_at(&img, *x, 0.0, camera == "behind")).collect();
        if got != want {
            wrong.push(format!("{camera}, Backface Culling {cull}: drawn {got:?}, wanted {want:?}"));
        }
        // The mirrored plane winds the other way on screen and is culled the right way round all the same: drawn from
        // the side it faces (+Z), and left out from behind, its Double Sided being off.
        let mirrored = drawn_at(&img, -6.0, 3.5, camera == "behind");
        if mirrored != (camera == "front") {
            wrong.push(format!("{camera}, Backface Culling {cull}: the mirrored plane drawn {mirrored}"));
        }
        if camera == "front" && !cull {
            // The planes in their own colours, lit from the front. (The inside of the double-sided box is a back face,
            // and how back faces are lit is not this test's.)
            let seen: Vec<&str> = [-6.0, -2.0].iter().map(|x| colour(&img, *x)).collect();
            if seen != ["red", "green"] {
                wrong.push(format!("{camera}: colours {seen:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{viewport}: {} (pictures in {})", wrong.join("; "), dir.display());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn single_sided_shapes_show_their_front_faces_only_with_vulkan() {
    check("vulkan");
}

#[test]
fn single_sided_shapes_show_their_front_faces_only_with_opengl() {
    check("opengl");
}

/// The unit scene `mirrored_shapes_culled.ma` (plan item 8c8): planes made facing +Z with Double Sided off, mirrored by a
/// parent's scale (x -6), half turned by two negative scales (x -2), mirrored in Z so they face -Z (x 2), mirrored in X
/// with a checker texture (x 6), and above the first, mirrored by the parent and again by itself (y 3.5). Each is drawn
/// from the side it faces only, Backface Culling off or on.
fn check_mirrored(viewport: &str) {
    let Some(bin) = real_program() else {
        eprintln!("viewport_culling mirrored ({viewport}): no AZTEK_BIN with xvfb-run; not run");
        return;
    };
    let dir = std::env::temp_dir().join(format!("aztek-viewport-mirrored-{}-{viewport}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut wrong = Vec::new();
    for camera in ["front", "behind"] {
        for cull in [false, true] {
            let img = draw(&bin, "mirrored_shapes_culled", camera, cull, viewport, &dir.join(format!("{camera}_{}.png", if cull { "cull" } else { "both" })));
            let behind = camera == "behind";
            let got: Vec<bool> = [(-6.0, 0.0), (-2.0, 0.0), (2.0, 0.0), (6.0, 0.0), (-6.0, 3.5)].iter().map(|(x, y)| drawn_at(&img, *x, *y, behind)).collect();
            let want = if behind { vec![false, false, true, false, false] } else { vec![true, true, false, true, true] };
            if got != want {
                wrong.push(format!("{camera}, Backface Culling {cull}: drawn {got:?}, wanted {want:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{viewport}: {} (pictures in {})", wrong.join("; "), dir.display());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mirrored_shapes_show_the_side_they_face_with_vulkan() {
    check_mirrored("vulkan");
}

#[test]
fn mirrored_shapes_show_the_side_they_face_with_opengl() {
    check_mirrored("opengl");
}
