//! What a view draws over Harold's picture (Mantis plan item 7.1b): the selected object's wire, selected faces' tint,
//! components and the grid, which used to be hidden under the picture. The view draws only in a window, so this runs
//! `tools/ui_checks/harold_selection_over_picture.py` on the real program under Xvfb and reads the pixels. Needs
//! AZTEK_BIN and xvfb-run; without them it says so and passes. The same runs with the views drawing with OpenGL (plan
//! item 7.1d).

use std::path::PathBuf;
use std::process::Command;

fn repo(sub: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..").join(sub)
}

#[test]
fn the_unit_scene_is_kept_with_its_script() {
    for ext in ["ma", "aza", "azb", "mel"] {
        let p = repo(&format!("tests/unit_scenes/viewport/selection_over_harold.{ext}"));
        assert!(p.is_file(), "{} is missing", p.display());
    }
}

fn run_check(opengl: bool) {
    let name = if opengl { "with OpenGL" } else { "with Vulkan" };
    let Some(bin) = std::env::var_os("AZTEK_BIN") else {
        eprintln!("Harold's picture {name}: no AZTEK_BIN, not run");
        return;
    };
    if Command::new("xvfb-run").arg("--help").output().is_err() {
        eprintln!("Harold's picture {name}: no xvfb-run, not run");
        return;
    }
    let mut cmd = Command::new("xvfb-run");
    cmd.args(["-a", "-s", "-screen 0 1920x1080x24", "python3"]).arg(repo("tools/ui_checks/harold_selection_over_picture.py"));
    if opengl {
        cmd.arg("--opengl");
    }
    let out = cmd.arg(&bin).env_remove("AZTEK_HO_PICTURES").output().unwrap();
    assert!(
        out.status.success(),
        "the check {name} failed ({:?}):\n{}\n{}",
        out.status,
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

/// Harold's picture in a view that draws with OpenGL, where there is no Vulkan: the picture, the selection and the
/// grid over it, as with Vulkan.
#[test]
fn the_selection_and_the_grid_show_over_harolds_picture_with_opengl() {
    run_check(true);
}

#[test]
fn the_selection_and_the_grid_show_over_harolds_picture() {
    run_check(false);
}
