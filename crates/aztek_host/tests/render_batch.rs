//! `aztek -render` renders what the application shows: a scene's USD stages, their prims and their own lights, are in
//! the picture. Before 17/12/2026 the batch render started with no built-in plug-ins, so a stage was left out of it
//! (no prims, no stage lights, the default light on). Through the program itself (`AZTEK_BIN`), since a test process
//! that made the scene has the plug-ins loaded already and would not see it; skipped when there is no program.

mod support;

use std::path::{Path, PathBuf};

use aztek_host::Core;

fn dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("aztek_render_batch_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn render(bin: &std::ffi::OsStr, home: &Path, args: &[&str]) -> i32 {
    let out = std::process::Command::new(bin)
        .args(args)
        .current_dir(home)
        .env("AZTEK_APP_DIR", home.join("user"))
        .env("AZTEK_PREFS", home.join("prefs"))
        .env("MAYA_PROJECTS_DIR", home.join("projects"))
        .env_remove("MAYA_PROJECT")
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .output()
        .unwrap();
    eprintln!("{}", String::from_utf8_lossy(&out.stderr));
    out.status.code().unwrap_or(-1)
}

fn png_in(d: &Path) -> PathBuf {
    let mut found = Vec::new();
    for e in walk(d) {
        if e.extension().is_some_and(|x| x == "png") {
            found.push(e);
        }
    }
    assert_eq!(found.len(), 1, "one picture in {d:?}: {found:?}");
    found.remove(0)
}

fn walk(d: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(d).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            out.extend(walk(&p));
        } else {
            out.push(p);
        }
    }
    out
}

/// A white ball at the origin lit by the stage's own green sun alone.
const STAGE: &str = r#"#usda 1.0
def Xform "World"
{
    def Sphere "ball" (
        prepend apiSchemas = ["MaterialBindingAPI"]
    )
    {
        double radius = 4
        rel material:binding = </World/Looks/white>
    }
    def Scope "Looks"
    {
        def Material "white"
        {
            token outputs:surface.connect = </World/Looks/white/s.outputs:surface>
            def Shader "s"
            {
                uniform token info:id = "UsdPreviewSurface"
                color3f inputs:diffuseColor = (0.9, 0.9, 0.9)
                float inputs:roughness = 1
                token outputs:surface
            }
        }
    }
    def DistantLight "sun"
    {
        float inputs:intensity = 3
        color3f inputs:color = (0, 1, 0)
        float3 xformOp:rotateXYZ = (-35, 45, 0)
        uniform token[] xformOpOrder = ["xformOp:rotateXYZ"]
    }
}
"#;

#[test]
fn a_batch_render_has_a_scenes_stage_and_its_own_lights_and_a_missing_stage_file_is_no_failure() {
    let Some(bin) = std::env::var_os("AZTEK_BIN") else {
        eprintln!("skipped: AZTEK_BIN names no program");
        return;
    };
    let d = dir("stage");
    let usda = d.join("ball.usda");
    std::fs::write(&usda, STAGE).unwrap();
    let scene = d.join("ball_scene.ma");
    let mut c = Core::new();
    c.mel_checked(&format!("mayaUsd_createStageFromFile {};", support::mel_path(&usda))).unwrap();
    c.mel_checked(&format!("file -rename {}; file -f -save -type \"mayaAscii\";", support::mel_path(&scene))).unwrap();
    drop(c);

    let out = d.join("out");
    let code = render(&bin, &d, &["-render", "-s", "1", "-e", "1", "-cam", "persp", "-x", "40", "-y", "30", "-as", "2", "-rd", &out.to_string_lossy(), "-of", "png", &scene.to_string_lossy()]);
    assert_eq!(code, 0);
    let img = image::open(png_in(&out)).unwrap().to_rgb8();
    let p = img.get_pixel(img.width() / 2, img.height() / 2).0;
    let (r, g, b) = (p[0] as f32, p[1] as f32, p[2] as f32);
    // The ball is there (not the black background) and lit green by the stage's sun, not by the default light.
    assert!(g > 40.0, "the ball is in the picture: {p:?}");
    assert!(g > 3.0 * r.max(b).max(1.0), "lit by the stage's green sun: {p:?}");

    // The wrong way: the scene's stage file not there. The render still ends well, with the stage left out.
    let text = std::fs::read_to_string(&scene).unwrap();
    let named = support::mel_path(&usda);
    let named = named.trim_matches('"');
    assert!(text.contains(named), "the scene names its stage's file");
    let lost = d.join("lost_scene.ma");
    std::fs::write(&lost, text.replace(named, &format!("{}/no/such/ball.usda", d.to_string_lossy().replace('\\', "/")))).unwrap();
    let out2 = d.join("out2");
    let code = render(&bin, &d, &["-render", "-s", "1", "-e", "1", "-cam", "persp", "-x", "40", "-y", "30", "-as", "1", "-rd", &out2.to_string_lossy(), "-of", "png", &lost.to_string_lossy()]);
    assert_eq!(code, 0);
    let img = image::open(png_in(&out2)).unwrap().to_rgb8();
    let p = img.get_pixel(img.width() / 2, img.height() / 2).0;
    assert!(p[1] < 40, "no ball without its stage: {p:?}");
    let _ = std::fs::remove_dir_all(&d);
}
