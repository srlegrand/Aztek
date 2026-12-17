//! A stage's render settings, products and render vars (UsdRender's `RenderSettings`, `RenderProduct` and `RenderVar`
//! prims), read as a renderer reads them, and Harold rendering a stage by them: through the settings' camera, at their
//! resolution, each product written to its file with the AOVs its vars name.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use aztek_ops::{ArgType, Args, CmdResult, CommandDef, Commands, FlagDef};
use aztek_render::camera::{Camera, FilmFit};
use aztek_scene::graph::Graph;
use aztek_scene::harold::{self, Request};
use aztek_scene::plug::NodeId;
use aztek_scene::session::Session;
use glam::{Mat4, Vec2};
use openusd::gf;
use openusd::sdf;
use openusd::tf::Token;
use openusd::usd::{Prim, PrimPredicate, Stage};
use serde_json::{json, Value as J};

use crate::mesh_read::{f64_of, token_of};
use crate::prims::{self, err, Target};
use crate::stages::{self, Entry};

/// The largest side a stage's settings may ask for: past it the settings are refused rather than tried.
pub const MAX_SIDE: u32 = 16384;

/// One render var: what a product's layer holds.
#[derive(Clone, Debug, PartialEq)]
pub struct Var {
    pub path: String,
    /// The prim's own name: the layer's name in the file.
    pub name: String,
    pub source: String,
    pub source_type: String,
    pub data_type: String,
    /// The Harold AOV it is, or None when Harold has nothing for it.
    pub aov: Option<String>,
}

/// One render product: a file and what goes in it.
#[derive(Clone, Debug, PartialEq)]
pub struct Product {
    pub path: String,
    /// `productName`, the file it writes, with any frame token in it.
    pub name: String,
    pub product_type: String,
    /// Its own camera and resolution where it sets them, else None and the settings' hold.
    pub camera: Option<String>,
    pub resolution: Option<(u32, u32)>,
    pub vars: Vec<Var>,
}

/// One render settings prim.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub path: String,
    pub resolution: (u32, u32),
    pub pixel_aspect: f32,
    pub conform: String,
    pub camera: Option<String>,
    pub disable_motion_blur: bool,
    pub disable_depth_of_field: bool,
    pub products: Vec<Product>,
    /// The stage's `renderSettingsPrimPath` names it.
    pub default: bool,
    /// Set but not honoured, in a few words each.
    pub unread: Vec<String>,
}

impl Settings {
    /// Its products as rendered: its own, or when it has none one product named after it with the beauty.
    pub fn products_to_render(&self) -> Vec<Product> {
        if !self.products.is_empty() {
            return self.products.clone();
        }
        let leaf = self.path.rsplit('/').next().unwrap_or("render").to_string();
        vec![Product { path: String::new(), name: format!("{leaf}.exr"), product_type: "raster".into(), camera: None, resolution: None, vars: vec![beauty()] }]
    }

    /// A product's camera and resolution: its own where it sets them, else the settings'.
    pub fn camera_of(&self, p: &Product) -> Option<String> {
        p.camera.clone().or_else(|| self.camera.clone())
    }

    pub fn resolution_of(&self, p: &Product) -> (u32, u32) {
        p.resolution.unwrap_or(self.resolution)
    }
}

/// The beauty as a var, for a product that names none.
fn beauty() -> Var {
    Var { path: String::new(), name: "color".into(), source: "color".into(), source_type: "raw".into(), data_type: "color4f".into(), aov: Some("RGBA".into()) }
}

/// The Harold AOV a render var's source names, as renderers that read USD name them: Hydra's (`color`, `depth`,
/// `normal`, `primId`), the reference renderer's own AOV names, and the light path expressions for the beauty and its
/// diffuse, specular and transmission parts.
pub fn harold_aov(source: &str, source_type: &str) -> Option<String> {
    let s = source.trim();
    if source_type == "lpe" {
        let compact: String = s.chars().filter(|c| !c.is_whitespace()).collect();
        return match compact.as_str() {
            "C.*" | "C.*O" | "C.*L" | "CL" => Some("RGBA"),
            "C<RD>.*" | "C<RD>.*L" | "CD.*" => Some("diffuse"),
            "C<RS>.*" | "C<RS>.*L" | "CS.*" | "C<RG>.*" => Some("specular"),
            "C<TS>.*" | "C<TS>.*L" => Some("transmission"),
            "C<TD>.*" | "C<TD>.*L" => Some("sss"),
            "CO" | "C<L.'emission'>" => Some("emission"),
            _ => None,
        }
        .map(str::to_string);
    }
    if source_type == "primvar" {
        return None;
    }
    let found = match s.to_ascii_lowercase().as_str() {
        "color" | "ci" | "rgba" | "rgb" | "beauty" | "c" => "RGBA",
        "a" | "alpha" => "A",
        "depth" | "z" => "Z",
        "normal" | "n" => "N",
        "p" | "position" => "P",
        "albedo" => "albedo",
        "primid" | "instanceid" | "elementid" | "id" | "object_id" => "ID",
        _ => return aztek_render::film::AOV_NAMES.iter().find(|n| **n == s).map(|n| n.to_string()),
    };
    Some(found.to_string())
}

fn targets(prim: &Prim, name: &str) -> Vec<String> {
    prim.relationship(name).targets().ok().unwrap_or_default().iter().map(|p| p.as_str().to_string()).collect()
}

/// A prim's `resolution`, its schema's fallback (2048 x 1080) among them when `authored` is false.
fn resolution_of(prim: &Prim, authored: bool) -> Option<(u32, u32)> {
    let a = prim.attribute("resolution");
    if authored && !a.has_authored_value().unwrap_or(false) {
        return None;
    }
    let v = a.get::<gf::Vec2i>().ok().flatten()?;
    Some((v.x.max(0) as u32, v.y.max(0) as u32))
}

fn bool_of(prim: &Prim, name: &str) -> Option<bool> {
    prim.attribute(name).get::<bool>().ok().flatten()
}

fn tokens_of(prim: &Prim, name: &str) -> Option<Vec<String>> {
    prim.attribute(name).get::<Vec<Token>>().ok().flatten().map(|v| v.iter().map(|t| t.as_str().to_string()).collect())
}

fn string_of(prim: &Prim, name: &str) -> Option<String> {
    let a = prim.attribute(name);
    a.get::<String>().ok().flatten().or_else(|| a.get::<Token>().ok().flatten().map(|t| t.as_str().to_string()))
}

fn type_of(prim: &Prim) -> String {
    prim.type_name().ok().flatten().map_or(String::new(), |t| t.as_str().to_string())
}

fn read_var(stage: &Stage, path: &str) -> Option<Var> {
    let prim = stage.prim(sdf::Path::new(path).ok()?).ok()?;
    if type_of(&prim) != "RenderVar" {
        return None;
    }
    let name = path.rsplit('/').next().unwrap_or(path).to_string();
    let source = string_of(&prim, "sourceName").filter(|x| !x.is_empty()).unwrap_or_else(|| name.clone());
    let source_type = token_of(&prim, "sourceType").unwrap_or_else(|| "raw".into());
    let data_type = token_of(&prim, "dataType").unwrap_or_else(|| "color3f".into());
    let aov = harold_aov(&source, &source_type);
    Some(Var { path: path.to_string(), name, source, source_type, data_type, aov })
}

/// What the stage's `renderSettingsPrimPath` names, if anything.
pub fn default_path(stage: &Stage) -> Option<String> {
    match stage.stage_metadata("renderSettingsPrimPath").ok().flatten()? {
        openusd::vt::Value::String(s) if !s.is_empty() => Some(s),
        openusd::vt::Value::Token(t) if !t.as_str().is_empty() => Some(t.as_str().to_string()),
        _ => None,
    }
}

/// Settings that differ from what Harold does, said in a few words each.
fn unread_of(prim: &Prim, conform: &str) -> Vec<String> {
    let mut out = Vec::new();
    if conform == "adjustPixelAspectRatio" {
        out.push("adjustPixelAspectRatio (read as cropAperture)".into());
    }
    if let Some(v) = prim.attribute("dataWindowNDC").get::<gf::Vec4f>().ok().flatten() {
        if (v.x, v.y, v.z, v.w) != (0.0, 0.0, 1.0, 1.0) {
            out.push("dataWindowNDC".into());
        }
    }
    if let Some(p) = tokens_of(prim, "includedPurposes") {
        if p.iter().any(|x| x == "proxy" || x == "guide") {
            out.push("includedPurposes (render purpose drawn)".into());
        }
    }
    if let Some(p) = tokens_of(prim, "materialBindingPurposes") {
        if p.iter().any(|x| x == "preview") {
            out.push("materialBindingPurposes".into());
        }
    }
    out
}

/// One settings prim as read, its products and their vars with it.
pub fn read_settings(stage: &Stage, path: &str, default: Option<&str>) -> Option<Settings> {
    let prim = stage.prim(sdf::Path::new(path).ok()?).ok()?;
    if type_of(&prim) != "RenderSettings" {
        return None;
    }
    let conform = token_of(&prim, "aspectRatioConformPolicy").unwrap_or_else(|| "expandAperture".into());
    let mut unread = unread_of(&prim, &conform);
    let mut products = Vec::new();
    for p in targets(&prim, "products") {
        let Ok(sp) = sdf::Path::new(&p) else { continue };
        let Ok(pp) = stage.prim(sp) else {
            unread.push(format!("{} (no such product)", p.rsplit('/').next().unwrap_or(&p)));
            continue;
        };
        if type_of(&pp) != "RenderProduct" {
            unread.push(format!("{} (not a RenderProduct)", p.rsplit('/').next().unwrap_or(&p)));
            continue;
        }
        let leaf = p.rsplit('/').next().unwrap_or(&p).to_string();
        let name = string_of(&pp, "productName").filter(|x| !x.is_empty()).unwrap_or(leaf);
        let mut vars = Vec::new();
        let ordered = targets(&pp, "orderedVars");
        if ordered.is_empty() {
            // A product that names no vars holds the beauty.
            vars.push(beauty());
        }
        for v in ordered {
            match read_var(stage, &v) {
                Some(var) => vars.push(var),
                None => unread.push(format!("{} (not a RenderVar)", v.rsplit('/').next().unwrap_or(&v))),
            }
        }
        for v in vars.iter().filter(|v| v.aov.is_none()) {
            unread.push(format!("{} ({} {})", v.name, v.source_type, v.source));
        }
        let camera = targets(&pp, "camera").into_iter().next();
        let product_type = token_of(&pp, "productType").unwrap_or_else(|| "raster".into());
        if product_type != "raster" {
            unread.push(format!("{} ({}, not written)", p.rsplit('/').next().unwrap_or(&p), product_type));
        }
        products.push(Product { path: p.clone(), name, product_type, camera, resolution: resolution_of(&pp, true), vars });
    }
    let pixel_aspect = f64_of(&prim, "pixelAspectRatio", None).unwrap_or(1.0) as f32;
    Some(Settings {
        path: path.to_string(),
        resolution: resolution_of(&prim, false).unwrap_or((2048, 1080)),
        pixel_aspect: if pixel_aspect > 0.0 && pixel_aspect.is_finite() { pixel_aspect } else { 1.0 },
        camera: targets(&prim, "camera").into_iter().next(),
        disable_motion_blur: bool_of(&prim, "disableMotionBlur").or_else(|| bool_of(&prim, "instantaneousShutter")).unwrap_or(false),
        disable_depth_of_field: bool_of(&prim, "disableDepthOfField").unwrap_or(false),
        conform,
        products,
        default: default == Some(path),
        unread,
    })
}

/// Every render settings prim of a stage, the one `renderSettingsPrimPath` names first.
pub fn read_stage(entry: &Entry) -> Vec<Settings> {
    let mut paths = Vec::new();
    if entry.stage.traverse(PrimPredicate::DEFAULT, |p| paths.push(p.clone())).is_err() {
        return Vec::new();
    }
    let default = default_path(&entry.stage);
    let mut out: Vec<Settings> = paths.iter().filter_map(|p| read_settings(&entry.stage, p.as_str(), default.as_deref())).collect();
    out.sort_by_key(|s| !s.default);
    out
}

type Key = (i64, u64);

thread_local! {
    static READS: RefCell<HashMap<NodeId, (Key, Rc<Vec<Settings>>)>> = RefCell::new(HashMap::new());
}

/// A proxy's render settings, read again only when its stage changed.
pub fn of_proxy(g: &mut Graph, shape: NodeId) -> Rc<Vec<Settings>> {
    let Ok(entry) = stages::entry_of(g, shape) else {
        READS.with(|r| r.borrow_mut().remove(&shape));
        return Rc::new(Vec::new());
    };
    let key: Key = (entry.id, entry.version.get());
    if let Some(l) = READS.with(|r| r.borrow().get(&shape).filter(|(k, _)| *k == key).map(|(_, l)| l.clone())) {
        return l;
    }
    let read = Rc::new(read_stage(&entry));
    READS.with(|r| r.borrow_mut().insert(shape, (key, read.clone())));
    read
}

/// The last read of a proxy's render settings, for those that only look (the Context View).
pub fn last_read(shape: NodeId) -> Option<Rc<Vec<Settings>>> {
    READS.with(|r| r.borrow().get(&shape).map(|(_, l)| l.clone()))
}

/// How UsdRender's `aspectRatioConformPolicy` fits the camera's aperture to the image, as Harold's film fit.
pub fn film_fit(conform: &str) -> FilmFit {
    match conform {
        "cropAperture" | "adjustPixelAspectRatio" => FilmFit::Fill,
        "adjustApertureWidth" => FilmFit::Vertical,
        "adjustApertureHeight" => FilmFit::Horizontal,
        _ => FilmFit::Overscan,
    }
}

/// A Camera prim as Harold's camera, where it stands in the world at the stage's time: its lens in millimetres as
/// UsdGeom has it (an orthographic one's aperture in tenths of a unit), its depth of field when it has an `fStop`.
pub fn camera(g: &mut Graph, shape: NodeId, path: &str, conform: &str, dof: bool) -> Result<Camera, String> {
    let entry = stages::entry_of(g, shape)?;
    let sp = sdf::Path::new(path).map_err(|e| format!("{path}: {e}"))?;
    let prim = entry.stage.prim(sp.clone()).map_err(|_| format!("{path}: no such prim"))?;
    if !prim.is_valid().unwrap_or(false) || !prim.is_defined().unwrap_or(false) {
        return Err(format!("{path}: no such prim"));
    }
    if type_of(&prim) != "Camera" {
        return Err(format!("{path} is not a Camera prim"));
    }
    let time = stages::time_of(g, shape);
    let t = Target { shape, entry: entry.clone(), path: sp };
    let world = prims::world_of(g, &t, time);
    let (_, r, tr) = world.to_scale_rotation_translation();
    const INCH: f64 = 25.4;
    let f = |n: &str, d: f64| f64_of(&prim, n, Some(time)).unwrap_or(d);
    let ha = f("horizontalAperture", 20.955);
    let va = f("verticalAperture", 15.2908);
    let f_stop = f("fStop", 0.0);
    let ortho = token_of(&prim, "projection").as_deref() == Some("orthographic");
    Ok(Camera {
        name: path.rsplit('/').next().unwrap_or(path).to_string(),
        xforms: vec![Mat4::from_rotation_translation(r.as_quat(), tr.as_vec3())],
        orthographic: ortho,
        ortho_width: (ha / 10.0) as f32,
        focal_mm: f("focalLength", 50.0) as f32,
        h_aperture: (ha / INCH) as f32,
        v_aperture: (va / INCH) as f32,
        film_offset: Vec2::new((f("horizontalApertureOffset", 0.0) / INCH) as f32, (f("verticalApertureOffset", 0.0) / INCH) as f32),
        film_fit: film_fit(conform),
        lens_squeeze: 1.0,
        dof: dof && f_stop > 0.0 && !ortho,
        f_stop: if f_stop > 0.0 { f_stop as f32 } else { 5.6 },
        focus_distance: f("focusDistance", 5.0).max(1e-3) as f32,
        units_per_cm: 1.0,
        near: 0.0,
    })
}

/// A product's file for a frame: `$F4`, `$F` and a run of `#` give the frame's number, a name with no extension is an
/// EXR, and a relative name goes in the images folder. With `numbered` and no frame token, the frame's number goes
/// before the extension.
pub fn product_path(name: &str, frame: f64, numbered: bool, images: &Path) -> PathBuf {
    let n = frame.round() as i64;
    let mut text = name.to_string();
    let had_token = text.contains("$F") || text.contains('#');
    for k in (1..=9).rev() {
        text = text.replace(&format!("$F{k}"), &format!("{n:0k$}"));
    }
    text = text.replace("$F", &n.to_string());
    if let Some(start) = text.find('#') {
        let len = text[start..].chars().take_while(|c| *c == '#').count();
        text.replace_range(start..start + len, &format!("{n:0len$}"));
    }
    let mut p = PathBuf::from(&text);
    if p.extension().is_none() {
        p.set_extension("exr");
    }
    if numbered && !had_token {
        let stem = p.file_stem().and_then(|x| x.to_str()).unwrap_or("image").to_string();
        let ext = p.extension().and_then(|x| x.to_str()).unwrap_or("exr").to_string();
        p.set_file_name(format!("{stem}.{n:04}.{ext}"));
    }
    if p.is_relative() {
        images.join(p)
    } else {
        p
    }
}

/// The settings a name gives: `proxy,/Render/settings`, or the proxy alone for its default settings (the one the
/// stage's `renderSettingsPrimPath` names, else its only one).
pub fn find(g: &mut Graph, name: &str) -> Result<(NodeId, Settings), String> {
    let (proxy, prim) = match prims::split_name(name) {
        Some((p, path)) => (p.to_string(), Some(path.to_string())),
        None => (name.to_string(), None),
    };
    let shape = stages::proxy_named(g, &proxy).ok_or_else(|| format!("no proxy shape named '{proxy}'"))?;
    stages::entry_of(g, shape)?;
    let all = of_proxy(g, shape);
    let found = match prim {
        Some(p) => all.iter().find(|s| s.path == p).cloned().ok_or_else(|| format!("{p} is not a RenderSettings prim of {proxy}"))?,
        None => match (all.iter().find(|s| s.default), all.as_slice()) {
            (Some(s), _) => s.clone(),
            (None, [one]) => one.clone(),
            (None, []) => return Err(format!("{proxy}'s stage has no RenderSettings prim")),
            (None, many) => return Err(format!("{proxy}'s stage has {} RenderSettings prims and names none in renderSettingsPrimPath: name one ({})", many.len(), many.iter().map(|s| s.path.as_str()).collect::<Vec<_>>().join(", "))),
        },
    };
    Ok((shape, found))
}

/// Memory a render of this size and these layers wants, in bytes: the film's sums and its samples' bookkeeping, and
/// the copies written out.
pub fn memory_needed(w: u32, h: u32, layers: usize) -> u64 {
    let px = w as u64 * h as u64;
    px * (layers as u64 + 1) * 16 * 3 + px * 32
}

/// Renders the stage by its settings at each frame, every raster product to its file. Returns the files written. The
/// scene's time is put back however it ends.
pub fn render(s: &mut Session, shape: NodeId, settings: &Settings, frames: &[f64]) -> Result<Vec<String>, String> {
    render_with(s, shape, settings, frames, &Where::default())
}

/// Where a render by a stage's settings writes, past what the settings say.
#[derive(Clone, Debug, Default)]
pub struct Where {
    /// Number the files even for one frame: a share of a longer range, as a task of a job renders, so that no two
    /// tasks write the same file. None: numbered when there are several frames.
    pub numbered: Option<bool>,
    /// The folder a relative product name goes in. None: the images folder (the project's, else the scene's).
    pub images: Option<PathBuf>,
}

/// `render`, with where the files go given.
pub fn render_with(s: &mut Session, shape: NodeId, settings: &Settings, frames: &[f64], at: &Where) -> Result<Vec<String>, String> {
    if frames.is_empty() {
        return Err(format!("{}: no frame to render", settings.path));
    }
    let products: Vec<Product> = settings.products_to_render().into_iter().filter(|p| p.product_type == "raster").collect();
    if products.is_empty() {
        return Err(format!("{}: no raster product to write", settings.path));
    }
    // Everything checked before a frame is rendered: a camera for each product, sizes, memory.
    for p in &products {
        let cam = settings.camera_of(p).ok_or_else(|| format!("{}: no camera (set the settings' or the product's camera)", if p.path.is_empty() { &settings.path } else { &p.path }))?;
        camera(&mut s.graph, shape, &cam, &settings.conform, !settings.disable_depth_of_field)?;
        let (w, h) = settings.resolution_of(p);
        if w == 0 || h == 0 || w > MAX_SIDE || h > MAX_SIDE {
            return Err(format!("{}: a resolution of {w} x {h} is not rendered (each side 1 to {MAX_SIDE})", p.name));
        }
        if p.vars.iter().all(|v| v.aov.is_none()) {
            return Err(format!("{}: none of its render vars is one Harold makes", p.name));
        }
        let need = memory_needed(w, h, p.vars.len());
        if let Some(free) = aztek_scene::mesh_budget::free_memory() {
            if need > free {
                return Err(format!("{}: {w} x {h} needs about {} MB and {} MB is free", p.name, need / (1 << 20), free / (1 << 20)));
            }
        }
    }
    let fps = aztek_scene::anim::fps();
    let original = s.graph.time();
    let images = at.images.clone().unwrap_or_else(|| harold::commands::images_dir(s));
    let numbered = at.numbered.unwrap_or(frames.len() > 1);
    let mut written = Vec::new();
    let result = (|| -> Result<(), String> {
        for &fr in frames {
            s.graph.set_time(fr / fps);
            s.graph.evaluate();
            for p in &products {
                let cam_path = settings.camera_of(p).unwrap_or_default();
                let cam = camera(&mut s.graph, shape, &cam_path, &settings.conform, !settings.disable_depth_of_field)?;
                let (w, h) = settings.resolution_of(p);
                let aovs: Vec<String> = p.vars.iter().filter_map(|v| v.aov.clone()).filter(|a| a != "RGBA").collect();
                let req = Request { width: Some(w), height: Some(h), aovs, camera_shot: Some(cam), no_motion: settings.disable_motion_blur, ..Default::default() };
                let file = product_path(&p.name, fr, numbered, &images);
                let files = render_one(s, &req, settings.pixel_aspect, p, &file)?;
                s.extras.harold.log.push(format!("{} frame {fr}: {}", settings.path, files.join(", ")));
                written.extend(files);
            }
        }
        Ok(())
    })();
    s.graph.set_time(original);
    s.graph.evaluate();
    result?;
    s.extras.harold.last_paths = written.clone();
    Ok(written)
}

/// One product of one frame: translated, rendered and written, a panic in any of it a failure and nothing more.
fn render_one(s: &mut Session, req: &Request, pixel_aspect: f32, p: &Product, file: &Path) -> Result<Vec<String>, String> {
    let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<Vec<String>, String> {
        let mut tr = std::mem::take(&mut s.extras.harold.translator);
        let r = harold::translate(s, &mut tr, req);
        s.extras.harold.translator = tr;
        let (mut scene, common) = r?;
        scene.options.pixel_aspect = pixel_aspect;
        for w in &scene.warnings {
            log::warn!("Harold: {w}");
        }
        let threads = scene.options.threads;
        let (film, _) = aztek_render::render::render(Arc::new(scene), threads);
        let mut layers: Vec<(String, Vec<glam::Vec4>)> = Vec::new();
        for v in &p.vars {
            let Some(aov) = &v.aov else { continue };
            let Some(i) = film.index_of(aov) else { continue };
            let name = match aov.as_str() {
                "RGBA" => "RGBA".to_string(),
                "Z" => "Z".to_string(),
                _ => v.name.clone(),
            };
            if !layers.iter().any(|(n, _)| *n == name) {
                layers.push((name, film.pixels(i)));
            }
        }
        let fmt = aztek_render::output::Format::of_path(file).unwrap_or(aztek_render::output::Format::Exr);
        if let Some(parent) = file.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        aztek_render::output::write_layers_with(film.width, film.height, layers, file, fmt, common.half, &s.extras.harold.exr_attributes)
    }));
    match caught {
        Ok(r) => r.map_err(|e| format!("{}: {e}", p.name)),
        Err(panic) => {
            let why = panic.downcast_ref::<String>().cloned().or_else(|| panic.downcast_ref::<&str>().map(|x| x.to_string())).unwrap_or_else(|| "a panic".into());
            Err(format!("{}: Harold failed ({why}); the scene is as it was", p.name))
        }
    }
}

/// The settings as JSON for scripts and the Context View.
pub fn settings_json(s: &Settings) -> J {
    let var = |v: &Var| json!({"path": v.path, "name": v.name, "sourceName": v.source, "sourceType": v.source_type, "dataType": v.data_type, "aov": v.aov});
    let products: Vec<J> = s
        .products
        .iter()
        .map(|p| {
            let (w, h) = s.resolution_of(p);
            json!({"path": p.path, "productName": p.name, "productType": p.product_type, "camera": s.camera_of(p), "resolution": [w, h], "vars": p.vars.iter().map(var).collect::<Vec<_>>()})
        })
        .collect();
    json!({
        "path": s.path, "default": s.default, "resolution": [s.resolution.0, s.resolution.1], "pixelAspectRatio": s.pixel_aspect,
        "aspectRatioConformPolicy": s.conform, "camera": s.camera, "disableMotionBlur": s.disable_motion_blur,
        "disableDepthOfField": s.disable_depth_of_field, "products": products, "notHonoured": s.unread,
    })
}

/// The settings in a few words, for a row: `1920 x 1080  shotCam  2 products`.
pub fn settings_text(s: &Settings) -> String {
    let cam = s.camera.as_deref().map_or("no camera".to_string(), |c| c.rsplit('/').next().unwrap_or(c).to_string());
    let n = s.products.len();
    let products = if n == 0 { "no products, one beauty".to_string() } else { format!("{n} product{}", if n == 1 { "" } else { "s" }) };
    format!("{} x {}  {cam}  {products}", s.resolution.0, s.resolution.1)
}

/// A product in a few words: `beauty.####.exr  color, albedo, normal`.
pub fn product_text(s: &Settings, p: &Product) -> String {
    let vars: Vec<String> = p.vars.iter().map(|v| if v.aov.is_some() { v.name.clone() } else { format!("{} (not made)", v.name) }).collect();
    let mut t = format!("{}  {}", p.name, if vars.is_empty() { "nothing".to_string() } else { vars.join(", ") });
    if p.resolution.is_some() || p.camera.is_some() {
        let (w, h) = s.resolution_of(p);
        let cam = s.camera_of(p).unwrap_or_default();
        t.push_str(&format!("  ({w} x {h}, {})", cam.rsplit('/').next().unwrap_or("")));
    }
    t
}

fn frames_of(s: &Session, a: &Args) -> Vec<f64> {
    let now = s.graph.time() * aztek_scene::anim::fps();
    let start = a.get("startFrame").and_then(J::as_f64);
    let end = a.get("endFrame").and_then(J::as_f64);
    let by = a.get("byFrame").and_then(J::as_f64).filter(|x| *x > 0.0).unwrap_or(1.0);
    match (start, end) {
        (Some(a0), Some(b0)) => {
            let mut out = Vec::new();
            let mut x = a0;
            while x <= b0 + 1e-9 && out.len() < 100_000 {
                out.push(x);
                x += by;
            }
            out
        }
        (Some(a0), None) => vec![a0],
        _ => vec![now],
    }
}

/// usdRenderSettings: a stage's render settings. With a proxy, `-list` gives its settings prims (the default first);
/// with `proxy,/path` or the proxy alone for its default, `-query` gives them as JSON and `-render` renders by them.
fn run(s: &mut Session, a: &Args) -> CmdResult {
    if a.bool("create") {
        return crate::render_settings_edit::create(s, a);
    }
    if a.bool("addProduct") {
        return crate::render_settings_edit::add_product_cmd(s, a);
    }
    if a.get("removeProduct").is_some_and(|v| !v.is_null()) {
        return crate::render_settings_edit::remove_product_cmd(s, a);
    }
    if a.bool("edit") {
        return crate::render_settings_edit::edit(s, a);
    }
    let name = a.pos_str(0).map(str::to_string).ok_or_else(|| err("usdRenderSettings: name a proxy shape or proxy,/path"))?;
    if a.bool("list") {
        let proxy = prims::split_name(&name).map_or(name.as_str(), |(p, _)| p).to_string();
        let shape = stages::proxy_named(&s.graph, &proxy).ok_or_else(|| err(format!("usdRenderSettings: no proxy shape named '{proxy}'")))?;
        stages::entry_of(&mut s.graph, shape).map_err(|e| err(format!("usdRenderSettings: {e}")))?;
        let all = of_proxy(&mut s.graph, shape);
        return Ok(json!(all.iter().map(|x| x.path.clone()).collect::<Vec<_>>()));
    }
    let (shape, settings) = find(&mut s.graph, &name).map_err(|e| err(format!("usdRenderSettings: {e}")))?;
    if a.bool("render") {
        let frames = frames_of(s, a);
        let at = Where {
            numbered: a.bool("numbered").then_some(true),
            images: a.get("imagesFolder").and_then(J::as_str).filter(|d| !d.is_empty()).map(PathBuf::from),
        };
        let files = render_with(s, shape, &settings, &frames, &at).map_err(|e| {
            log::error!("usdRenderSettings: {e}");
            err(format!("usdRenderSettings: {e}"))
        })?;
        return Ok(json!(files));
    }
    Ok(settings_json(&settings))
}

pub fn register(c: &mut Commands<Session>) {
    let f = |n: &str, sn: &str, ty: ArgType, d: &str| FlagDef::new(n, sn, ty, J::Null, d);
    c.register(
        CommandDef::new(
            "usdRenderSettings",
            "A stage's render settings (RenderSettings, RenderProduct and RenderVar prims). Name proxy,/path, or the proxy alone for the one renderSettingsPrimPath names. -list gives the proxy's settings prims, -query (the default) gives one as JSON, -render renders by it: through its camera at its resolution, each product to its file (relative names in the images folder) with the AOVs its vars name, and returns the files written. -create makes settings from the scene's render settings and camera with a product of the scene's AOVs; -addProduct and -removeProduct add and take out products; -edit with -setting changes a settings or product prim's values. Edits are on the stage's edit target and undo as one step.",
            run,
        )
        .positional("proxy or proxy,/path")
        .flag(f("list", "ls", ArgType::Bool, "The proxy's RenderSettings prims, the default first."))
        .flag(f("query", "q", ArgType::Bool, "The settings, their products and vars, as JSON."))
        .flag(f("render", "r", ArgType::Bool, "Render by them."))
        .flag(f("startFrame", "sf", ArgType::Float, "The first frame to render."))
        .flag(f("endFrame", "ef", ArgType::Float, "The last frame to render."))
        .flag(f("byFrame", "bf", ArgType::Float, "The step between frames."))
        .flag(f("create", "c", ArgType::Bool, "Make settings from the scene's own: its resolution, pixel aspect, motion blur, its render camera written into the stage under the settings (Cameras), and one product of the scene's AOVs. Name the proxy, or select the stage. The stage's first settings become its default. Returns proxy,/path."))
        .flag(f("name", "n", ArgType::String, "With -create: the settings prim's name (settings)."))
        .flag(f("parent", "p", ArgType::String, "With -create: the prim the settings, products, vars and cameras go under (/Render)."))
        .flag(f("camera", "cam", ArgType::String, "With -create: a Camera prim of the stage to render through, instead of the scene's camera."))
        .flag(f("sceneCamera", "sc", ArgType::String, "With -create: the scene camera to write into the stage, instead of the scene's render camera."))
        .flag(f("addProduct", "ap", ArgType::Bool, "Add a product of the scene's AOVs to the settings named. Returns proxy,/path."))
        .flag(f("removeProduct", "rp", ArgType::String, "Take this product out of the settings named; the prim stays."))
        .flag(f("edit", "e", ArgType::Bool, "Change a settings or product prim's values, given with -setting."))
        .flag(FlagDef::new("setting", "st", ArgType::Any, J::Null, "With -edit: a setting's name and its new value; give the flag again for more. Settings: resolution (\"1920 1080\"), pixelAspectRatio, aspectRatioConformPolicy, camera (a Camera prim, empty to clear), disableMotionBlur, disableDepthOfField, default. Products: productName, camera and resolution (empty: the settings'), orderedVars (AOV names).").multi(2))
        .flag(f("product", "pr", ArgType::String, "With -edit on a product: the settings it is reached through, where several list it."))
        .flag(f("numbered", "nb", ArgType::Bool, "Number the files with the frame even when one frame is rendered, as a share of a longer range is."))
        .flag(f("imagesFolder", "if", ArgType::String, "The folder relative product names are written in, in place of the images folder."))
        .undoable(false),
    );
}
