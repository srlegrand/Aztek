//! UV mapping option windows' commands: automatic and contour projections create the chosen UV set, and the Auto Seams
//! options' flags are accepted by the command.

use aztek_host::Core;
use serde_json::json;

fn ok(c: &mut Core, src: &str) -> serde_json::Value {
    c.mel_checked(src).unwrap_or_else(|e| panic!("{src}: {e}"))
}

#[test]
fn automatic_and_contour_projections_make_the_chosen_uv_set() {
    let mut c = Core::new();
    ok(&mut c, "polyCube -n box; select -r box.f[*];");
    ok(
        &mut c,
        "polyAutoProjection -planes 6 -optimize 1 -insertBeforeDeformers 1 -projectBothDirections 0 -layout 2 -layoutMethod 0 -scaleMode 1 -percentageSpace 0.2 -createNewMap 1 -uvSetName \"autoNew\" box.f[*];",
    );
    assert_eq!(ok(&mut c, "polyUVSet -q -allUVSets box;"), json!(["map1", "autoNew"]));
    assert_eq!(ok(&mut c, "polyUVSet -q -currentUVSet box;"), json!(["map1"]));

    ok(&mut c, "polyContourProjection -ibd on -m 0 -s0 0 -s1 0 -s2 0 -s3 0 -o0 0 -o1 0 -o2 0 -o3 0 -udc off -cm on -uvSetName \"contourNew\" box.f[*];");
    assert_eq!(ok(&mut c, "polyUVSet -q -allUVSets box;"), json!(["map1", "autoNew", "contourNew"]));
    assert_eq!(ok(&mut c, "polyUVSet -q -currentUVSet box;"), json!(["map1"]));
}

#[test]
fn auto_seams_accepts_the_option_window_flags() {
    let mut c = Core::new();
    ok(&mut c, "polyCube -n box; select -r box.f[*];");
    ok(
        &mut c,
        "u3dAutoSeam -fixNonManifold false -seams \"cut\" -method \"automatic\" -splitShells 0 -connectHoles true -cutPipes 1 box.f[*];",
    );
    assert_eq!(ok(&mut c, "size(`ls -type polyMapCut`);"), json!(1));
}
