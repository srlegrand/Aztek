//! Making and editing a stage's render settings: a `RenderSettings` prim made from the scene's own render settings and
//! camera, a `RenderProduct` of the scene's AOVs, and a settings or product prim's values changed one by one, as the
//! Lighting context's rows edit them. Everything authors on the stage's edit target as one step of the scene's undo.

use aztek_ops::{Args, CmdResult};
use aztek_render::camera::FilmFit;
use aztek_scene::graph::Graph;
use aztek_scene::harold::{self, settings as hsettings};
use aztek_scene::plug::NodeId;
use aztek_scene::session::Session;
use glam::DMat4;
use openusd::gf;
use openusd::sdf;
use openusd::usd::{Prim, Stage};
use openusd::vt::Value;
use serde_json::{json, Value as J};

use crate::prims::{self, err, Target};
use crate::render_settings::{self as rs, Settings, MAX_SIDE};
use crate::stages;

/// The conform policies UsdRender knows.
pub const CONFORM: &[&str] = &["expandAperture", "cropAperture", "adjustApertureWidth", "adjustApertureHeight", "adjustPixelAspectRatio"];

/// What a settings row offers to edit, by the attribute's own name: [name, kind, text].
pub fn settings_fields(s: &Settings) -> Vec<J> {
    vec![
        json!(["resolution", "text", format!("{} {}", s.resolution.0, s.resolution.1)]),
        json!(["pixelAspectRatio", "text", crate_fmt(s.pixel_aspect as f64)]),
        json!(["aspectRatioConformPolicy", "text", s.conform]),
        json!(["camera", "text", s.camera.clone().unwrap_or_default()]),
        json!(["disableMotionBlur", "bool", if s.disable_motion_blur { "1" } else { "0" }]),
        json!(["disableDepthOfField", "bool", if s.disable_depth_of_field { "1" } else { "0" }]),
        json!(["default", "bool", if s.default { "1" } else { "0" }]),
    ]
}

/// What a product row offers to edit: its file, its own camera and resolution (empty: the settings'), its vars by name.
pub fn product_fields(p: &rs::Product) -> Vec<J> {
    vec![
        json!(["productName", "text", p.name]),
        json!(["camera", "text", p.camera.clone().unwrap_or_default()]),
        json!(["resolution", "text", p.resolution.map_or(String::new(), |(w, h)| format!("{w} {h}"))]),
        json!(["orderedVars", "text", p.vars.iter().filter(|v| !v.path.is_empty()).map(|v| v.name.clone()).collect::<Vec<_>>().join(" ")]),
    ]
}

fn crate_fmt(x: f64) -> String {
    let t = format!("{x:.4}");
    let t = t.trim_end_matches('0').trim_end_matches('.');
    if t.is_empty() || t == "-" {
        "0".into()
    } else {
        t.to_string()
    }
}

/// A prim name from any text: letters, digits and underscores, not starting with a digit.
pub fn ident(text: &str) -> String {
    let mut out: String = text.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).collect();
    if out.is_empty() || out.starts_with(|c: char| c.is_ascii_digit()) {
        out.insert(0, '_');
    }
    out
}

fn exists(stage: &Stage, path: &str) -> bool {
    sdf::Path::new(path).ok().and_then(|p| stage.prim(p).ok()).is_some_and(|p| p.is_valid().unwrap_or(false) && p.is_defined().unwrap_or(false))
}

fn type_at(stage: &Stage, path: &str) -> String {
    sdf::Path::new(path)
        .ok()
        .and_then(|p| stage.prim(p).ok())
        .filter(|p| p.is_valid().unwrap_or(false))
        .and_then(|p| p.type_name().ok().flatten())
        .map_or(String::new(), |t| t.as_str().to_string())
}

/// `parent/name`, or `parent/name1`, `name2` and on where that is taken.
fn free_path(stage: &Stage, parent: &str, name: &str) -> String {
    let base = format!("{}/{}", parent.trim_end_matches('/'), name);
    if !exists(stage, &base) {
        return base;
    }
    (1..).map(|k| format!("{base}{k}")).find(|p| !exists(stage, p)).unwrap_or(base)
}

fn parent_of(path: &str) -> String {
    match path.rsplit_once('/') {
        Some(("", _)) | None => "/".to_string(),
        Some((p, _)) => p.to_string(),
    }
}

fn prim_at(stage: &Stage, path: &str) -> Result<Prim, String> {
    let sp = sdf::Path::new(path).map_err(|e| format!("{path}: {e}"))?;
    stage.prim(sp).map_err(|e| format!("{path}: {e}"))
}

fn define(stage: &Stage, path: &str, ty: &str) -> Result<Prim, String> {
    let sp = sdf::Path::new(path).map_err(|e| format!("{path}: {e}"))?;
    let p = stage.define_prim(sp).map_err(|e| format!("{path}: {e}"))?;
    p.set_type_name(ty).map_err(|e| format!("{path}: {e}"))
}

/// A schema attribute, uniform as UsdRender declares most of them.
fn put(prim: &Prim, name: &str, ty: &str, v: Value, uniform: bool) -> Result<(), String> {
    let mut b = prim.attribute_builder(name, ty).custom(false);
    if uniform {
        b = b.variability(sdf::Variability::Uniform);
    }
    b.set(v).build().map_err(|e| format!("{name}: {e}"))?;
    Ok(())
}

fn rel(prim: &Prim, name: &str, targets: &[String]) -> Result<(), String> {
    let paths: Vec<sdf::Path> = targets.iter().map(|t| sdf::Path::new(t).map_err(|e| format!("{t}: {e}"))).collect::<Result<_, _>>()?;
    prim.relationship_builder(name).custom(false).set_targets(paths).build().map_err(|e| format!("{name}: {e}"))?;
    Ok(())
}

/// Clears this layer's own opinion of an attribute or relationship, so the settings' (or the schema's) is used again.
/// An opinion on a weaker layer cannot be taken away from here, and is said so.
fn clear(stage: &Stage, prim: &Prim, name: &str, is_rel: bool) -> Result<(), String> {
    if is_rel {
        let r = prim.relationship(name);
        if r.targets().ok().unwrap_or_default().is_empty() {
            return Ok(());
        }
        r.clone().clear_targets().map_err(|e| format!("{name}: {e}"))?;
        if !prim.relationship(name).targets().ok().unwrap_or_default().is_empty() {
            return Err(format!("{name} is set on a weaker layer than {}: set the edit target to it", stage.edit_target().layer_identifier()));
        }
        return Ok(());
    }
    let a = prim.attribute(name);
    if !a.has_authored_value().unwrap_or(false) {
        return Ok(());
    }
    a.clone().clear().map_err(|e| format!("{name}: {e}"))?;
    if prim.attribute(name).has_authored_value().unwrap_or(false) {
        return Err(format!("{name} is set on a weaker layer than {}: set the edit target to it", stage.edit_target().layer_identifier()));
    }
    Ok(())
}

/// The data type a var of a Harold AOV holds.
fn data_type_of(aov: &str) -> &'static str {
    match aov {
        "RGBA" => "color4f",
        "Z" | "A" => "float",
        "N" => "normal3f",
        "P" => "point3f",
        "ID" => "int",
        _ => "color3f",
    }
}

/// A RenderVar for an AOV name under `vars`: one already there that gives the same Harold AOV (whatever its name or
/// how its source is written, a light path expression among them), else a new one named after the AOV.
fn var_for(stage: &Stage, vars: &str, name: &str) -> Result<String, String> {
    let source = if name == "RGBA" || name == "beauty" { "color" } else { name };
    let aov = rs::harold_aov(source, "raw").ok_or_else(|| format!("{name} is not an AOV Harold makes ({})", aztek_render::film::AOV_NAMES.join(", ")))?;
    if exists(stage, vars) {
        for child in prim_at(stage, vars)?.children().map_err(|e| format!("{vars}: {e}"))? {
            let path = child.path().as_str().to_string();
            if type_at(stage, &path) != "RenderVar" {
                continue;
            }
            let leaf = path.rsplit('/').next().unwrap_or("").to_string();
            let src = child.attribute("sourceName").get::<String>().ok().flatten().filter(|x| !x.is_empty()).unwrap_or(leaf);
            let ty = child.attribute("sourceType").get::<openusd::tf::Token>().ok().flatten().map_or("raw".to_string(), |t| t.as_str().to_string());
            if rs::harold_aov(&src, &ty).as_deref() == Some(aov.as_str()) {
                return Ok(path);
            }
        }
    } else {
        define(stage, vars, "Scope")?;
    }
    let path = free_path(stage, vars, &ident(source));
    let p = define(stage, &path, "RenderVar")?;
    put(&p, "sourceName", "string", Value::String(source.to_string()), true)?;
    put(&p, "sourceType", "token", Value::Token("raw".into()), true)?;
    put(&p, "dataType", "token", Value::Token(data_type_of(&aov).into()), true)?;
    Ok(path)
}

/// The stage a name gives, or for no name the selected stage, else the scene's only one.
fn stage_of(g: &mut Graph, name: Option<&str>) -> Result<NodeId, String> {
    if let Some(n) = name {
        let proxy = prims::split_name(n).map_or(n, |(p, _)| p);
        return stages::proxy_named(g, proxy).ok_or_else(|| format!("no proxy shape named '{proxy}'"));
    }
    let picked: Vec<NodeId> = g.selection().iter().filter_map(|&id| stages::proxy_named(g, &g.path(id))).collect();
    if let [one] = picked.as_slice() {
        return Ok(*one);
    }
    if picked.len() > 1 {
        return Err("several stages are selected: select one, or name it".into());
    }
    let all = stages::all_proxies(g);
    match all.as_slice() {
        [one] => Ok(*one),
        [] => Err("the scene has no USD stage".into()),
        _ => Err("the scene has several USD stages: select one, or name it".into()),
    }
}

/// The scene's camera as Camera prim values: the transform under the stage's, the lens in millimetres.
struct SceneCamera {
    name: String,
    world: DMat4,
    ortho: bool,
    ortho_width: f64,
    focal: f64,
    h_ap: f64,
    v_ap: f64,
    h_off: f64,
    v_off: f64,
    f_stop: f64,
    focus: f64,
    near: f64,
    far: f64,
    fit: FilmFit,
}

fn scene_camera(g: &mut Graph, name: Option<&str>) -> Result<SceneCamera, String> {
    let shape = harold::find_camera(g, name).ok_or_else(|| match name {
        Some(n) => format!("no camera named '{n}'"),
        None => "the scene has no camera to render through".to_string(),
    })?;
    let c = harold::camera_at(g, shape);
    let xf = match g.parent(shape) {
        aztek_scene::plug::NO_NODE => shape,
        p => p,
    };
    let label = g.node(xf).map(|n| n.name().to_string()).unwrap_or_else(|| c.name.clone());
    let get = |g: &mut Graph, a: &str, d: f64| harold::network::get_f(g, shape, a, d);
    const INCH: f64 = 25.4;
    Ok(SceneCamera {
        name: ident(&label),
        world: {
            // Pulled, so a camera moved since the last evaluation stands where it is now; its scale left out, as Harold
            // leaves it out.
            let (_, r, t) = aztek_scene::rig::world(g, xf).to_scale_rotation_translation();
            DMat4::from_rotation_translation(r, t)
        },
        ortho: c.orthographic,
        ortho_width: c.ortho_width as f64,
        focal: c.focal_mm as f64,
        h_ap: c.h_aperture as f64 * INCH,
        v_ap: c.v_aperture as f64 * INCH,
        h_off: c.film_offset.x as f64 * INCH,
        v_off: c.film_offset.y as f64 * INCH,
        f_stop: if c.dof { c.f_stop as f64 } else { 0.0 },
        focus: c.focus_distance as f64,
        near: get(g, "nearClipPlane", 0.1),
        far: get(g, "farClipPlane", 10000.0),
        fit: c.film_fit,
    })
}

fn conform_of(fit: FilmFit) -> &'static str {
    match fit {
        FilmFit::Fill => "cropAperture",
        FilmFit::Horizontal => "adjustApertureHeight",
        FilmFit::Vertical => "adjustApertureWidth",
        FilmFit::Overscan => "expandAperture",
    }
}

/// Writes the scene's camera as a Camera prim at `path`: `local` is where it stands in the scene, under the stage's
/// transform and the prims above it.
fn write_camera(stage: &Stage, path: &str, cam: &SceneCamera, local: &DMat4, time: f64) -> Result<(), String> {
    let p = if type_at(stage, path) == "Camera" { prim_at(stage, path)? } else { define(stage, path, "Camera")? };
    prims::set_local(&p, local, time)?;
    put(&p, "projection", "token", Value::Token((if cam.ortho { "orthographic" } else { "perspective" }).into()), false)?;
    put(&p, "focalLength", "float", Value::Float(cam.focal as f32), false)?;
    let (ha, va) = if cam.ortho { (cam.ortho_width * 10.0, cam.ortho_width * 10.0 * cam.v_ap / cam.h_ap.max(1e-6)) } else { (cam.h_ap, cam.v_ap) };
    put(&p, "horizontalAperture", "float", Value::Float(ha as f32), false)?;
    put(&p, "verticalAperture", "float", Value::Float(va as f32), false)?;
    put(&p, "horizontalApertureOffset", "float", Value::Float(cam.h_off as f32), false)?;
    put(&p, "verticalApertureOffset", "float", Value::Float(cam.v_off as f32), false)?;
    put(&p, "fStop", "float", Value::Float(cam.f_stop as f32), false)?;
    put(&p, "focusDistance", "float", Value::Float(cam.focus as f32), false)?;
    put(&p, "clippingRange", "float2", Value::Vec2f(gf::vec2f(cam.near as f32, cam.far as f32)), false)?;
    Ok(())
}

/// A product of the scene's AOVs for the settings at `settings`: the beauty and every AOV the scene's Harold has on,
/// written in the scene's image format, named after the settings. Returns the product's path.
fn add_product(stage: &Stage, settings: &str, aovs: &[String], format: &str) -> Result<String, String> {
    let parent = parent_of(settings);
    let leaf = settings.rsplit('/').next().unwrap_or("render").to_string();
    let products = format!("{}/Products", parent.trim_end_matches('/'));
    if !exists(stage, &products) {
        define(stage, &products, "Scope")?;
    }
    let path = free_path(stage, &products, &leaf);
    let vars_scope = format!("{}/Vars", parent.trim_end_matches('/'));
    let mut vars = vec![var_for(stage, &vars_scope, "color")?];
    for a in aovs {
        if a == "RGBA" || a == "beauty" {
            continue;
        }
        let v = var_for(stage, &vars_scope, a)?;
        if !vars.contains(&v) {
            vars.push(v);
        }
    }
    let p = define(stage, &path, "RenderProduct")?;
    let ext = match format {
        "jpeg" | "jpg" => "jpg",
        "png" => "png",
        "tif" | "tiff" => "tif",
        _ => "exr",
    };
    let product_leaf = path.rsplit('/').next().unwrap_or(&leaf).to_string();
    put(&p, "productName", "token", Value::Token(format!("{product_leaf}.{ext}").as_str().into()), true)?;
    put(&p, "productType", "token", Value::Token("raster".into()), true)?;
    rel(&p, "orderedVars", &vars)?;
    let sp = prim_at(stage, settings)?;
    let mut list: Vec<String> = sp.relationship("products").targets().ok().unwrap_or_default().iter().map(|x| x.as_str().to_string()).collect();
    list.push(path.clone());
    rel(&sp, "products", &list)?;
    Ok(path)
}

/// `usdRenderSettings -create`: settings from the scene's own, through the scene's render camera written into the
/// stage (or a Camera prim of the stage named with `-camera`), with one product of the scene's AOVs. The stage's first
/// settings become its default. Returns `proxy,/path`.
pub fn create(s: &mut Session, a: &Args) -> CmdResult {
    let shape = stage_of(&mut s.graph, a.pos_str(0)).map_err(|e| err(format!("usdRenderSettings: {e}")))?;
    let entry = stages::entry_of(&mut s.graph, shape).map_err(|e| err(format!("usdRenderSettings: {e}")))?;
    entry.check_target().map_err(|e| err(format!("usdRenderSettings: {e}")))?;
    let parent = a.string("parent", "/Render");
    let parent = if parent.starts_with('/') { parent.trim_end_matches('/').to_string() } else { format!("/{}", parent.trim_end_matches('/')) };
    if parent.len() < 2 || sdf::Path::new(&parent).is_err() {
        return Err(err(format!("usdRenderSettings: -parent {parent} is not a prim path")));
    }
    let name = ident(&a.string("name", "settings"));
    let stage_cam = a.get("camera").and_then(J::as_str).filter(|x| !x.is_empty()).map(str::to_string);
    if let Some(c) = &stage_cam {
        if type_at(&entry.stage, c) != "Camera" {
            return Err(err(format!("usdRenderSettings: {c} is not a Camera prim of the stage")));
        }
    }
    let scene_cam = if stage_cam.is_none() {
        let named = a.get("sceneCamera").and_then(J::as_str).filter(|x| !x.is_empty()).map(str::to_string);
        Some(scene_camera(&mut s.graph, named.as_deref()).map_err(|e| err(format!("usdRenderSettings: {e}")))?)
    } else {
        None
    };
    let mut warnings = Vec::new();
    let (opts, common, motion) = hsettings::read(&mut s.graph, &mut warnings);
    if opts.width > MAX_SIDE || opts.height > MAX_SIDE {
        return Err(err(format!("usdRenderSettings: the scene's resolution {} x {} is past {MAX_SIDE}", opts.width, opts.height)));
    }
    let no_default = rs::default_path(&entry.stage).is_none_or(|d| !exists(&entry.stage, &d));
    // Where the camera goes under the stage: worked out before the edit, which holds the session.
    let time = stages::time_of(&mut s.graph, shape);
    let cams = format!("{parent}/Cameras");
    let local = match &scene_cam {
        Some(c) => {
            let probe = sdf::Path::new(&format!("{cams}/{}", c.name)).map_err(|e| err(format!("usdRenderSettings: {e}")))?;
            let t = Target { shape, entry: entry.clone(), path: probe };
            prims::parent_world(&mut s.graph, &t, time).inverse() * c.world
        }
        None => DMat4::IDENTITY,
    };
    let made = entry
        .edit(s, "usdRenderSettings", |st| -> Result<String, String> {
            if !exists(st, &parent) {
                define(st, &parent, "Scope")?;
            }
            let path = free_path(st, &parent, &name);
            let camera = match (&stage_cam, &scene_cam) {
                (Some(c), _) => c.clone(),
                (None, Some(c)) => {
                    if !exists(st, &cams) {
                        define(st, &cams, "Scope")?;
                    }
                    let at = format!("{cams}/{}", c.name);
                    let at = if exists(st, &at) && type_at(st, &at) != "Camera" { free_path(st, &cams, &c.name) } else { at };
                    write_camera(st, &at, c, &local, time)?;
                    at
                }
                (None, None) => unreachable!(),
            };
            let p = define(st, &path, "RenderSettings")?;
            put(&p, "resolution", "int2", Value::Vec2i(gf::vec2i(opts.width as i32, opts.height as i32)), true)?;
            put(&p, "pixelAspectRatio", "float", Value::Float(opts.pixel_aspect.max(1e-3)), true)?;
            let conform = scene_cam.as_ref().map_or("expandAperture", |c| conform_of(c.fit));
            put(&p, "aspectRatioConformPolicy", "token", Value::Token(conform.into()), true)?;
            put(&p, "disableMotionBlur", "bool", Value::Bool(!motion.enabled), true)?;
            let dof = scene_cam.as_ref().is_some_and(|c| c.f_stop > 0.0);
            put(&p, "disableDepthOfField", "bool", Value::Bool(!dof), true)?;
            rel(&p, "camera", &[camera])?;
            add_product(st, &path, &opts.aovs, &common.format)?;
            if no_default {
                st.set_stage_metadata("renderSettingsPrimPath", Value::String(path.clone())).map_err(|e| format!("renderSettingsPrimPath: {e}"))?;
            }
            Ok(path)
        })
        .map_err(|e| err(format!("usdRenderSettings: {e}")))?;
    Ok(json!(prims::name_of(&s.graph, shape, &made)))
}

/// `usdRenderSettings -addProduct proxy,/settings`: one more product of the scene's AOVs. Returns `proxy,/path`.
pub fn add_product_cmd(s: &mut Session, a: &Args) -> CmdResult {
    let name = a.pos_str(0).ok_or_else(|| err("usdRenderSettings: -addProduct names the settings: proxy,/path"))?.to_string();
    let (shape, settings) = rs::find(&mut s.graph, &name).map_err(|e| err(format!("usdRenderSettings: {e}")))?;
    let entry = stages::entry_of(&mut s.graph, shape).map_err(|e| err(format!("usdRenderSettings: {e}")))?;
    entry.check_target().map_err(|e| err(format!("usdRenderSettings: {e}")))?;
    let mut warnings = Vec::new();
    let (opts, common, _) = hsettings::read(&mut s.graph, &mut warnings);
    let path = entry.edit(s, "usdRenderSettings", |st| add_product(st, &settings.path, &opts.aovs, &common.format)).map_err(|e| err(format!("usdRenderSettings: {e}")))?;
    Ok(json!(prims::name_of(&s.graph, shape, &path)))
}

/// `usdRenderSettings -removeProduct product proxy,/settings`: takes a product out of the settings' list. The product
/// prim stays, for any other settings that list it.
pub fn remove_product_cmd(s: &mut Session, a: &Args) -> CmdResult {
    let name = a.pos_str(0).ok_or_else(|| err("usdRenderSettings: -removeProduct names the settings: proxy,/path"))?.to_string();
    let product = a.get("removeProduct").and_then(J::as_str).unwrap_or_default().to_string();
    let product = prims::split_name(&product).map_or(product.as_str(), |(_, p)| p).to_string();
    let (shape, settings) = rs::find(&mut s.graph, &name).map_err(|e| err(format!("usdRenderSettings: {e}")))?;
    if !settings.products.iter().any(|p| p.path == product) {
        return Err(err(format!("usdRenderSettings: {product} is not one of {}'s products", settings.path)));
    }
    let entry = stages::entry_of(&mut s.graph, shape).map_err(|e| err(format!("usdRenderSettings: {e}")))?;
    entry.check_target().map_err(|e| err(format!("usdRenderSettings: {e}")))?;
    let rest: Vec<String> = settings.products.iter().map(|p| p.path.clone()).filter(|p| *p != product).collect();
    entry
        .edit(s, "usdRenderSettings", |st| {
            let sp = prim_at(st, &settings.path)?;
            rel(&sp, "products", &rest)
        })
        .map_err(|e| err(format!("usdRenderSettings: {e}")))?;
    Ok(J::Null)
}

/// The `-setting` pairs of a command, as MEL and Python give them.
fn pairs_of(a: &Args) -> Result<Vec<(String, String)>, String> {
    let flat: Vec<J> = match a.flags.get("setting") {
        None | Some(J::Null) => Vec::new(),
        Some(J::Array(v)) if !v.is_empty() && v.iter().all(|x| x.as_array().is_some_and(|p| p.len() == 2)) => v.iter().flat_map(|x| x.as_array().unwrap().clone()).collect(),
        Some(J::Array(v)) => v.clone(),
        Some(v) => vec![v.clone()],
    };
    if flat.len() % 2 != 0 {
        return Err("-setting takes a name and a value".into());
    }
    let text = |v: &J| match v {
        J::String(x) => x.clone(),
        J::Bool(b) => if *b { "1".into() } else { "0".into() },
        J::Null => String::new(),
        other => other.to_string(),
    };
    Ok(flat.chunks(2).map(|c| (text(&c[0]), text(&c[1]))).collect())
}

fn parse_bool(name: &str, v: &str) -> Result<bool, String> {
    match v.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "on" | "yes" => Ok(true),
        "0" | "false" | "off" | "no" | "" => Ok(false),
        _ => Err(format!("{name} takes 1 or 0, not '{v}'")),
    }
}

fn parse_resolution(v: &str) -> Result<(u32, u32), String> {
    let nums: Vec<&str> = v.split(|c: char| c.is_whitespace() || c == ',' || c == 'x' || c == 'X').filter(|x| !x.is_empty()).collect();
    let bad = || format!("resolution takes a width and a height (1 to {MAX_SIDE} each), not '{v}'");
    let [w, h] = nums.as_slice() else { return Err(bad()) };
    let (w, h) = (w.parse::<u32>().map_err(|_| bad())?, h.parse::<u32>().map_err(|_| bad())?);
    if w == 0 || h == 0 || w > MAX_SIDE || h > MAX_SIDE {
        return Err(bad());
    }
    Ok((w, h))
}

fn camera_path(stage: &Stage, v: &str) -> Result<String, String> {
    let c = v.trim();
    let c = prims::split_name(c).map_or(c, |(_, p)| p);
    if type_at(stage, c) != "Camera" {
        return Err(format!("camera: {c} is not a Camera prim of the stage"));
    }
    Ok(c.to_string())
}

/// One settings prim's values from `-setting` pairs, every one checked before any is written.
fn edit_settings(stage: &Stage, path: &str, pairs: &[(String, String)]) -> Result<(), String> {
    enum Do {
        Attr(&'static str, &'static str, Value),
        Camera(Option<String>),
        Default(bool),
    }
    let mut todo = Vec::new();
    for (k, v) in pairs {
        todo.push(match k.as_str() {
            "resolution" => {
                let (w, h) = parse_resolution(v)?;
                Do::Attr("resolution", "int2", Value::Vec2i(gf::vec2i(w as i32, h as i32)))
            }
            "pixelAspectRatio" => {
                let x: f32 = v.trim().parse().map_err(|_| format!("pixelAspectRatio takes a number, not '{v}'"))?;
                if !(x > 0.0 && x.is_finite() && x <= 100.0) {
                    return Err(format!("pixelAspectRatio takes a number above 0 and up to 100, not '{v}'"));
                }
                Do::Attr("pixelAspectRatio", "float", Value::Float(x))
            }
            "aspectRatioConformPolicy" => {
                let t = v.trim();
                if !CONFORM.contains(&t) {
                    return Err(format!("aspectRatioConformPolicy is one of {}, not '{v}'", CONFORM.join(", ")));
                }
                Do::Attr("aspectRatioConformPolicy", "token", Value::Token(t.into()))
            }
            "disableMotionBlur" => Do::Attr("disableMotionBlur", "bool", Value::Bool(parse_bool(k, v)?)),
            "disableDepthOfField" => Do::Attr("disableDepthOfField", "bool", Value::Bool(parse_bool(k, v)?)),
            "camera" if v.trim().is_empty() => Do::Camera(None),
            "camera" => Do::Camera(Some(camera_path(stage, v)?)),
            "default" => Do::Default(parse_bool(k, v)?),
            other => return Err(format!("{other} is not a setting of render settings (resolution, pixelAspectRatio, aspectRatioConformPolicy, camera, disableMotionBlur, disableDepthOfField, default)")),
        });
    }
    let p = prim_at(stage, path)?;
    for d in todo {
        match d {
            Do::Attr(n, ty, v) => put(&p, n, ty, v, true)?,
            Do::Camera(Some(c)) => rel(&p, "camera", &[c])?,
            Do::Camera(None) => clear(stage, &p, "camera", true)?,
            Do::Default(true) => stage.set_stage_metadata("renderSettingsPrimPath", Value::String(path.to_string())).map_err(|e| format!("default: {e}"))?,
            Do::Default(false) => {
                if rs::default_path(stage).as_deref() == Some(path) {
                    stage.set_stage_metadata("renderSettingsPrimPath", Value::String(String::new())).map_err(|e| format!("default: {e}"))?;
                }
            }
        }
    }
    Ok(())
}

/// One product prim's values from `-setting` pairs. `settings` is the settings it was reached through: new vars go in
/// the `Vars` scope beside them.
fn edit_product(stage: &Stage, path: &str, settings: &str, current: &rs::Product, pairs: &[(String, String)]) -> Result<(), String> {
    enum Do {
        Name(String),
        Camera(Option<String>),
        Resolution(Option<(u32, u32)>),
        Vars(Vec<String>),
    }
    let mut todo = Vec::new();
    for (k, v) in pairs {
        todo.push(match k.as_str() {
            "productName" => {
                let t = v.trim();
                if t.is_empty() {
                    return Err("productName takes a file name".into());
                }
                Do::Name(t.to_string())
            }
            "camera" if v.trim().is_empty() => Do::Camera(None),
            "camera" => Do::Camera(Some(camera_path(stage, v)?)),
            "resolution" if v.trim().is_empty() => Do::Resolution(None),
            "resolution" => Do::Resolution(Some(parse_resolution(v)?)),
            "orderedVars" => {
                let names: Vec<String> = v.split(|c: char| c.is_whitespace() || c == ',').filter(|x| !x.is_empty()).map(str::to_string).collect();
                if names.is_empty() {
                    return Err("orderedVars takes the names of one or more AOVs (color for the beauty)".into());
                }
                for n in &names {
                    let known = current.vars.iter().any(|x| x.name == *n && !x.path.is_empty());
                    if !known && rs::harold_aov(if n == "beauty" { "color" } else { n }, "raw").is_none() {
                        return Err(format!("orderedVars: {n} is not an AOV Harold makes ({})", aztek_render::film::AOV_NAMES.join(", ")));
                    }
                }
                Do::Vars(names)
            }
            other => return Err(format!("{other} is not a setting of a render product (productName, camera, resolution, orderedVars)")),
        });
    }
    let p = prim_at(stage, path)?;
    let vars_scope = format!("{}/Vars", parent_of(settings).trim_end_matches('/'));
    for d in todo {
        match d {
            Do::Name(n) => put(&p, "productName", "token", Value::Token(n.as_str().into()), true)?,
            Do::Camera(Some(c)) => rel(&p, "camera", &[c])?,
            Do::Camera(None) => clear(stage, &p, "camera", true)?,
            Do::Resolution(Some((w, h))) => put(&p, "resolution", "int2", Value::Vec2i(gf::vec2i(w as i32, h as i32)), true)?,
            Do::Resolution(None) => clear(stage, &p, "resolution", false)?,
            Do::Vars(names) => {
                let mut list = Vec::new();
                for n in names {
                    let path = match current.vars.iter().find(|x| x.name == n && !x.path.is_empty()) {
                        Some(v) => v.path.clone(),
                        None => var_for(stage, &vars_scope, &n)?,
                    };
                    if !list.contains(&path) {
                        list.push(path);
                    }
                }
                rel(&p, "orderedVars", &list)?;
            }
        }
    }
    Ok(())
}

/// `usdRenderSettings -edit -setting name value proxy,/path`: a settings or product prim's values, as the Lighting
/// context's rows edit them. A product is named through the settings that list it (`-product`), or alone.
pub fn edit(s: &mut Session, a: &Args) -> CmdResult {
    let name = a.pos_str(0).ok_or_else(|| err("usdRenderSettings: -edit names a settings or product prim: proxy,/path"))?.to_string();
    let pairs = pairs_of(a).map_err(|e| err(format!("usdRenderSettings: {e}")))?;
    if pairs.is_empty() {
        return Err(err("usdRenderSettings: -edit needs one or more -setting name value"));
    }
    let (proxy, path) = prims::split_name(&name).map(|(x, y)| (x.to_string(), y.to_string())).ok_or_else(|| err(format!("usdRenderSettings: {name} is not proxy,/path")))?;
    let shape = stages::proxy_named(&s.graph, &proxy).ok_or_else(|| err(format!("usdRenderSettings: no proxy shape named '{proxy}'")))?;
    let entry = stages::entry_of(&mut s.graph, shape).map_err(|e| err(format!("usdRenderSettings: {e}")))?;
    entry.check_target().map_err(|e| err(format!("usdRenderSettings: {e}")))?;
    let all = rs::of_proxy(&mut s.graph, shape);
    match type_at(&entry.stage, &path).as_str() {
        "RenderSettings" => {
            entry.edit(s, "usdRenderSettings", |st| edit_settings(st, &path, &pairs)).map_err(|e| err(format!("usdRenderSettings: {e}")))?;
        }
        "RenderProduct" => {
            let through = a.get("product").and_then(J::as_str).map(|x| prims::split_name(x).map_or(x, |(_, p)| p).to_string());
            let owner = all.iter().find(|st| through.as_deref().is_none_or(|t| t == st.path) && st.products.iter().any(|p| p.path == path));
            let found = owner.and_then(|st| st.products.iter().find(|p| p.path == path).map(|p| (st.path.clone(), p.clone())));
            // A product no settings lists: its new vars go in the Vars scope beside it.
            let (settings_path, current) = found.unwrap_or_else(|| (path.clone(), rs::Product { path: path.clone(), name: String::new(), product_type: "raster".into(), camera: None, resolution: None, vars: Vec::new() }));
            entry.edit(s, "usdRenderSettings", |st| edit_product(st, &path, &settings_path, &current, &pairs)).map_err(|e| err(format!("usdRenderSettings: {e}")))?;
        }
        "" => return Err(err(format!("usdRenderSettings: no prim {path} in {proxy}'s stage"))),
        other => return Err(err(format!("usdRenderSettings: {path} is a {other}, not a RenderSettings or RenderProduct prim"))),
    }
    Ok(J::Null)
}
