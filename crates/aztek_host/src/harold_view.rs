//! The render view's side of the C interface: status (which also restarts an interactive render after an edit), the
//! image of an AOV or a kept snapshot for display, and batch rendering from the command line with no window.

use std::ffi::c_char;

use aztek_scene::harold::{commands, Request};
use aztek_scene::Session;
use serde_json::json;

use crate::{cstr, out_json, with};

/// The render view's poll: status as JSON. An interactive render restarts here when the scene changed.
#[no_mangle]
pub extern "C" fn aztek_render_status() -> *mut c_char {
    with(|h| {
        let t = std::time::Instant::now();
        let restarted = commands::tick(&mut h.core.s);
        let mut v = commands::status(&h.core.s);
        // A run of layers starting its next layer is not an interactive restart.
        if restarted && h.core.s.extras.harold.ipr {
            v["restartSeconds"] = json!(t.elapsed().as_secs_f64());
        }
        out_json(v)
    })
}

/// An AOV of the current render, or a kept snapshot (index >= 0), as 8 bit RGBA for display after exposure (stops) and
/// gamma. Null when there is nothing. Given back to aztek_image_free with its size.
#[no_mangle]
pub extern "C" fn aztek_render_image(aov: *const c_char, snapshot: i32, exposure: f64, gamma: f64, width: *mut i32, height: *mut i32) -> *mut u8 {
    let aov = cstr(aov);
    let img = with(|h| commands::image(&h.core.s, if aov.is_empty() { "RGBA" } else { &aov }, (snapshot >= 0).then_some(snapshot as usize)));
    let Some((w, h, px)) = img else { return std::ptr::null_mut() };
    let data = aov == "Z" || aov == "N";
    if !data {
        with(|h| aztek_scene::color_mgt::sync(&mut h.core.s.graph));
    }
    let px = if aov == "Z" {
        // Depth as grey, near white, for looking at.
        let far = px.iter().map(|p| p.x).filter(|z| z.is_finite()).fold(0.0f32, f32::max).max(1e-6);
        px.iter().map(|p| if p.x.is_finite() { glam::Vec4::new(1.0 - p.x / far, 1.0 - p.x / far, 1.0 - p.x / far, 1.0) } else { glam::Vec4::ZERO }).collect()
    } else if aov == "N" {
        px.iter().map(|p| (p.truncate() * 0.5 + glam::Vec3::splat(0.5)).extend(1.0)).collect()
    } else {
        px
    };
    // Colour through the scene's view transform, as the reference's Render View shows it; depth and normals as values.
    let bytes = if data { aztek_render::output::to_rgba8(&px, exposure as f32, gamma as f32) } else { aztek_render::output::view_rgba8(&px, exposure as f32, gamma as f32) };
    unsafe {
        *width = w as i32;
        *height = h as i32;
    }
    Box::into_raw(bytes.into_boxed_slice()) as *mut u8
}

fn usage() -> i32 {
    eprintln!(
        "aztek -render [options] file.ma\n  -s start  -e end  -b by      frames (default: the render settings', or the current frame)\n  -cam name                    camera\n  -x width  -y height          resolution\n  -rd dir                      output folder\n  -im prefix                   file name prefix, tokens <Scene> <Camera> <RenderLayer> <AOV>\n  -of format                   exr, png, tif, jpg or tga\n  -as n                        camera (AA) samples\n  -rl names                    render layers, comma between names (masterLayer is the default layer);\n                               every renderable layer without it, each into a folder of its own\n  -usdRenderSettings name      a USD stage's render settings to render by (proxy,/Render/settings, or the\n                               proxy alone for its default ones): their camera, size and products; -s -e -b\n                               give the frames (default: the current frame) and -rd the folder of relative\n                               product names"
    );
    2
}

/// Batch rendering: `aztek -render -s 1 -e 10 -cam persp file.ma`. Runs with no display; returns the exit code.
#[no_mangle]
pub extern "C" fn aztek_render_batch(argc: i32, argv: *const *const c_char) -> i32 {
    let args: Vec<String> = (0..argc.max(0) as usize).map(|i| cstr(unsafe { *argv.add(i) })).collect();
    let mut file = None;
    let (mut start, mut end, mut by) = (None, None, 1.0);
    let mut req = Request::default();
    let (mut dir, mut prefix, mut format, mut aa, mut layers) = (None, None, None, None, None::<String>);
    let mut stage_settings = None::<String>;
    let mut i = 1;
    while i < args.len() {
        let a = args[i].as_str();
        let next = args.get(i + 1).cloned();
        let take = |i: &mut usize| {
            *i += 1;
            next.clone()
        };
        match a {
            "-render" | "-r" | "-batch" => {}
            "-s" => start = take(&mut i).and_then(|x| x.parse::<f64>().ok()),
            "-e" => end = take(&mut i).and_then(|x| x.parse::<f64>().ok()),
            "-b" => by = take(&mut i).and_then(|x| x.parse::<f64>().ok()).unwrap_or(1.0),
            "-cam" | "-camera" => req.camera = take(&mut i),
            "-x" => req.width = take(&mut i).and_then(|x| x.parse().ok()),
            "-y" => req.height = take(&mut i).and_then(|x| x.parse().ok()),
            "-rd" => dir = take(&mut i),
            "-im" => prefix = take(&mut i),
            "-of" => format = take(&mut i),
            "-as" => aa = take(&mut i).and_then(|x| x.parse::<i64>().ok()),
            "-rl" | "-renderLayer" => match take(&mut i) {
                // Several -rl add up, as the names in one do.
                Some(l) => layers = Some(layers.map_or(l.clone(), |was| format!("{was},{l}"))),
                None => {
                    eprintln!("aztek -render: -rl wants the names of render layers");
                    return usage();
                }
            },
            "-usdRenderSettings" | "-urs" => match take(&mut i) {
                Some(n) => stage_settings = Some(n),
                None => {
                    eprintln!("aztek -render: -usdRenderSettings wants a proxy shape, or proxy,/path of its RenderSettings prim");
                    return usage();
                }
            },
            "-h" | "-help" | "--help" => return usage(),
            other if other.starts_with('-') => {
                eprintln!("aztek -render: unknown option {other}");
                return usage();
            }
            other => file = Some(other.to_string()),
        }
        i += 1;
    }
    let Some(file) = file else { return usage() };
    crate::core::install_logger();
    let mut s = Session::new();
    // As the application: the built-in plug-ins it loads at start, so a scene's USD stages, Humanoid IK and the rest
    // are read as nodes and rendered, not left as unknown nodes.
    crate::builtin_plugins::load_defaults(&mut s);
    // As the application: with no project named the project is the default one, so textures written by a name under
    // it are found and images given no folder go to its images, not to the folder the render was started in.
    if let Err(e) = crate::default_project::start(&mut s) {
        eprintln!("Harold: {e}");
    }
    let t = std::time::Instant::now();
    match aztek_scene::ma_file::open_scene(&mut s, &file) {
        Ok(w) => eprintln!("Harold: opened {file} in {:.1}s ({} warnings)", t.elapsed().as_secs_f64(), w.len()),
        Err(e) => {
            eprintln!("Harold: {file}: {e}");
            return 1;
        }
    }
    if let Some(name) = stage_settings {
        return render_by_stage(&mut s, &name, (start, end, by), dir.as_deref(), &req, layers.is_some() || prefix.is_some() || format.is_some() || aa.is_some());
    }
    let set = |s: &mut Session, plug: &str, v: serde_json::Value| {
        if let Err(e) = s.run("setAttr", json!({"args": [plug, v]})) {
            eprintln!("Harold: {plug}: {e}");
        }
    };
    if let Some(p) = prefix {
        set(&mut s, "defaultRenderGlobals.imageFilePrefix", json!(p));
    }
    if let Some(f) = format {
        set(&mut s, "defaultHaroldDriver.ai_translator", json!(f.to_lowercase()));
    }
    if let Some(n) = aa {
        set(&mut s, "defaultHaroldRenderOptions.AASamples", json!(n));
    }
    if let Some(d) = &dir {
        // The output folder by way of the prefix: an absolute prefix keeps it.
        let (_, common, _) = aztek_scene::harold::settings::read(&mut s.graph, &mut Vec::new());
        let p = if common.prefix.is_empty() { "<Scene>".to_string() } else { common.prefix };
        set(&mut s, "defaultRenderGlobals.imageFilePrefix", json!(format!("{}/{p}", d.trim_end_matches('/'))));
    }
    let fps = aztek_scene::anim::fps();
    let frames: Vec<f64> = match (start, end) {
        (Some(a), Some(b)) => {
            let mut v = Vec::new();
            let mut x = a;
            while x <= b + 1e-9 {
                v.push(x);
                x += by.abs().max(1e-3);
            }
            v
        }
        (Some(a), None) => vec![a],
        _ => {
            let (_, common, _) = aztek_scene::harold::settings::read(&mut s.graph, &mut Vec::new());
            if common.animation {
                let mut v = Vec::new();
                let mut x = common.start;
                while x <= common.end + 1e-9 {
                    v.push(x);
                    x += common.by;
                }
                v
            } else {
                vec![s.graph.time() * fps]
            }
        }
    };
    let layers = match commands::batch_layers(&s.graph, layers.as_deref()) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("Harold: -rl: {e}");
            return 1;
        }
    };
    if layers.len() > 1 {
        let names: Vec<String> = layers.iter().map(|&l| commands::layer_file_name(&s.graph, l)).collect();
        eprintln!("Harold: rendering {} render layers: {}", layers.len(), names.join(", "));
    }
    match commands::render_layers(&mut s, &req, &frames, &layers) {
        Ok(files) => {
            for l in &s.extras.harold.log {
                eprintln!("Harold: {l}");
            }
            for f in files {
                println!("{f}");
            }
            0
        }
        Err(e) => {
            eprintln!("Harold: {e}");
            1
        }
    }
}

/// `aztek -render -usdRenderSettings name`: the scene rendered by a stage's render settings, each product to its file.
/// Prints the files written; returns the exit code.
fn render_by_stage(s: &mut Session, name: &str, (start, end, by): (Option<f64>, Option<f64>, f64), dir: Option<&str>, req: &Request, other: bool) -> i32 {
    if req.camera.is_some() || req.width.is_some() || req.height.is_some() || other {
        eprintln!("Harold: the stage's render settings name the camera, size, products and AOVs: -cam, -x, -y, -im, -of, -as and -rl are not used with -usdRenderSettings");
    }
    let (shape, settings) = match aztek_usd::render_settings::find(&mut s.graph, name) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("Harold: -usdRenderSettings: {e}");
            return 1;
        }
    };
    if by <= 0.0 || !by.is_finite() {
        eprintln!("Harold: -b must be more than 0");
        return 1;
    }
    let frames: Vec<f64> = match (start, end) {
        (Some(a), Some(b)) if b < a => {
            eprintln!("Harold: the last frame ({b}) is before the first ({a})");
            return 1;
        }
        (Some(a), Some(b)) => {
            let mut v = Vec::new();
            let mut x = a;
            while x <= b + 1e-9 && v.len() < 100_000 {
                v.push(x);
                x += by;
            }
            v
        }
        (Some(a), None) => vec![a],
        _ => vec![s.graph.time() * aztek_scene::anim::fps()],
    };
    let at = aztek_usd::render_settings::Where { numbered: None, images: dir.map(std::path::PathBuf::from) };
    eprintln!("Harold: rendering {} frame{} by {name}'s {}", frames.len(), if frames.len() == 1 { "" } else { "s" }, settings.path);
    match aztek_usd::render_settings::render_with(s, shape, &settings, &frames, &at) {
        Ok(files) => {
            for l in &s.extras.harold.log {
                eprintln!("Harold: {l}");
            }
            for f in files {
                println!("{f}");
            }
            0
        }
        Err(e) => {
            eprintln!("Harold: {e}");
            1
        }
    }
}
