//! Lights into Harold's: the reference's six and the four ai lights, with their exposure, samples, radius, shadows and weights.
//! The reference's decay rate is not used: light falls off with the square of distance, as in the reference's renderer, unless aiDecayType asks for
//! none.

use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex};

use aztek_render::geom::vis;
use aztek_render::lights::{BarnDoor, BlockerShape, Filter, Gobo, GoboMode, GoboWrap, Ies, Light, Shape, Slide};
use aztek_render::math::Frame;
use aztek_render::scene::Scene;
use aztek_render::shader::{Input, Material, ShadeCtx, Standard};
use aztek_render::texture::{ColorSpace, TextureKey};
use glam::{Mat4, Vec2, Vec3};

use super::materials::MatBuilder;
use super::network::NetBuilder;
use super::network::{get_b, get_f, get_s, get_v};
use crate::graph::Graph;
use crate::plug::{NodeId, PlugRef};
use crate::transform::DagNode;

fn world(g: &Graph, id: NodeId) -> Mat4 {
    g.node(id).map(|n| n.data().matrix(DagNode::WORLD_MATRIX).as_mat4()).unwrap_or(Mat4::IDENTITY)
}

/// The dome's image: the file node feeding its colour.
fn dome_image(mb: &mut MatBuilder, id: NodeId) -> Option<TextureKey> {
    let p = super::network::attr(mb.nb.g, id, "color")?;
    let src = mb.nb.g.source(&p)?;
    let n = src.node;
    let ty = mb.nb.g.node(n)?.ty().name.clone();
    let attr = match ty.as_str() {
        "file" => "fileTextureName",
        "aiImage" => "filename",
        _ => {
            mb.nb.warn(format!("sky dome colour from {ty}: only an image file is honoured"));
            return None;
        }
    };
    let written = get_s(mb.nb.g, n, attr);
    let resolved = crate::shading::resolve_texture(&written, mb.nb.scene_path.as_deref(), mb.nb.project.as_deref())?;
    let space = ColorSpace::parse(&get_s(mb.nb.g, n, "colorSpace"));
    Some(TextureKey { path: resolved.display().to_string(), space })
}

pub fn translate(mb: &mut MatBuilder, scene: &mut Scene, warnings: &mut Vec<String>) -> Vec<(Light, NodeId)> {
    let mut out = Vec::new();
    let physical = mb.nb.g.find(super::settings::OPTIONS).ok().flatten().is_some_and(|o| get_b(mb.nb.g, o, "physicalLights", false));
    let shapes = crate::lights::all_shapes(mb.nb.g);
    for shape in shapes {
        if !super::visible(mb.nb.g, shape) {
            continue;
        }
        let g = &mut *mb.nb.g;
        let Some(ty) = g.node(shape).map(|n| n.ty().name.clone()) else { continue };
        let name = g.node(shape).map(|n| n.name().to_string()).unwrap_or_default();
        let w = world(g, shape);
        let pos = w.transform_point3(Vec3::ZERO);
        let fwd = w.transform_vector3(-Vec3::Z).normalize_or_zero();
        let exposure = get_f(g, shape, "aiExposure", 0.0) as f32;
        let intensity = get_f(g, shape, "intensity", 1.0) as f32;
        let color = get_v(g, shape, "color", Vec3::ONE) * intensity * 2f32.powf(exposure);
        let radius = get_f(g, shape, "aiRadius", 0.0) as f32;
        let normalize = get_b(g, shape, "aiNormalize", true) && get_b(g, shape, "normalize", true);
        // The reference's six lights light as the viewport lights them, unless physical lights are asked for.
        if !physical && !ty.starts_with("ai") {
            if let Some(sl) = crate::lights::scene_light(g, shape) {
                let angle = get_f(g, shape, "aiAngle", 0.0) as f32;
                let mut l = viewport_light(&sl, &name, radius, angle, exposure);
                let (decay, diffuse, specular) = (l.decay, l.diffuse, l.specular);
                fill_common(g, shape, &mut l, scene);
                l.decay = decay;
                l.diffuse = diffuse * get_f(g, shape, "aiDiffuse", 1.0) as f32;
                l.specular = specular * get_f(g, shape, "aiSpecular", 1.0) as f32;
                out.push((l, shape));
                continue;
            }
        }
        let shape_of = match ty.as_str() {
            "pointLight" => Shape::Point { pos, radius },
            "spotLight" => {
                let cone = get_f(g, shape, "coneAngle", 40_f64.to_radians()) as f32 * 0.5;
                let pen = get_f(g, shape, "penumbraAngle", 0.0) as f32;
                let (outer, inner) = if pen >= 0.0 { (cone + pen, cone) } else { (cone, (cone + pen).max(0.0)) };
                Shape::Spot { pos, radius, frame: Frame::from_n(fwd), cos_outer: outer.min(3.1).cos(), cos_inner: inner.cos(), dropoff: get_f(g, shape, "dropoff", 0.0) as f32 }
            }
            "directionalLight" => {
                let angle = get_f(g, shape, "aiAngle", 0.0).to_radians() as f32;
                Shape::Distant { dir: -fwd, cos_half: (angle * 0.5).cos() }
            }
            "ambientLight" => Shape::Ambient { pos, shade: get_f(g, shape, "ambientShade", 0.45) as f32 },
            "volumeLight" => {
                let Some(sl) = crate::lights::scene_light(g, shape) else { continue };
                Shape::Volume { pos, to_unit: w.inverse(), shape: sl.volume_shape, mode: sl.volume_dir, ambient: sl.volume_ambient, axis: fwd }
            }
            "areaLight" | "aiAreaLight" => {
                let kind = if ty == "aiAreaLight" { get_f(g, shape, "aiTranslator", 0.0) as i64 } else { 0 };
                match kind {
                    1 => {
                        let s = w.to_scale_rotation_translation().0;
                        Shape::Disk { center: pos, frame: Frame::from_nt(fwd, w.transform_vector3(Vec3::X).normalize_or_zero()), radius: s.x.abs().max(s.y.abs()), two_sided: false }
                    }
                    2 => {
                        let a = w.transform_point3(Vec3::new(0.0, -1.0, 0.0));
                        let b = w.transform_point3(Vec3::new(0.0, 1.0, 0.0));
                        let s = w.to_scale_rotation_translation().0;
                        Shape::Cylinder { a, b, radius: s.x.abs().max(s.z.abs()) }
                    }
                    _ => {
                        let corner = w.transform_point3(Vec3::new(-1.0, -1.0, 0.0));
                        let u = w.transform_point3(Vec3::new(1.0, -1.0, 0.0)) - corner;
                        let v = w.transform_point3(Vec3::new(-1.0, 1.0, 0.0)) - corner;
                        Shape::Quad { corner, u, v, n: fwd, two_sided: false, spread: get_f(g, shape, "aiSpread", 1.0) as f32 }
                    }
                }
            }
            "aiSkyDomeLight" => {
                let key = dome_image(mb, shape);
                let g = &mut *mb.nb.g;
                let format = get_f(g, shape, "format", 2.0) as i64;
                if format != 2 {
                    warnings.push(format!("{name}: only the latlong format is honoured"));
                }
                let image = key.as_ref().and_then(|k| scene.textures.image(&k.path, k.space));
                // The dome turns with its transform.
                let (_, r, _) = w.to_scale_rotation_translation();
                let dome_color = if image.is_some() { Vec3::ONE * intensity * 2f32.powf(exposure) } else { color };
                let mut l = Light::new(&name, Shape::Dome { to_local: Mat4::from_quat(r.inverse()), image, dist: None, source: key }, dome_color);
                fill_common(g, shape, &mut l, scene);
                l.camera = get_f(g, shape, "camera", 1.0) as f32;
                out.push((l, shape));
                continue;
            }
            "aiPhotometricLight" => {
                let file = get_s(g, shape, "aiFilename");
                let ies = std::fs::read_to_string(&file).ok().and_then(|t| Ies::parse(&t)).map(Arc::new);
                if ies.is_none() {
                    warnings.push(format!("{name}: IES profile {file} not read"));
                }
                let mut l = Light::new(&name, Shape::Spot { pos, radius, frame: Frame::from_n(fwd), cos_outer: -1.0, cos_inner: -1.0, dropoff: 0.0 }, color);
                l.ies = ies;
                fill_common(g, shape, &mut l, scene);
                out.push((l, shape));
                continue;
            }
            "aiMeshLight" => {
                // The mesh it lights from: what feeds inMesh, found among the instances by name.
                let src = super::network::attr(g, shape, "inMesh").and_then(|p| g.source(&p)).map(|s| s.node);
                let Some(src) = src else {
                    warnings.push(format!("{name}: mesh light with no mesh"));
                    continue;
                };
                let path = g.path(src);
                let Some(inst) = scene.geo.instances.iter().position(|i| i.name == path) else { continue };
                let area_norm = normalize;
                // The mesh glows with the light's colour; normalised, its total is that of one unit of area.
                let mut st = Standard { base: Input::c(0.0), specular: Input::c(0.0), emission: Input::c(1.0), emission_color: Input::Const(color), ..Default::default() };
                let _ = area_norm;
                st.thin_walled = false;
                scene.materials.push(Material::Standard(Box::new(st)));
                scene.material_names.push(format!("{name}_emission"));
                let m = (scene.materials.len() - 1) as u32;
                let i = &mut scene.geo.instances[inst];
                i.shaders = vec![m; i.shaders.len().max(1)];
                if !get_b(g, shape, "lightVisible", false) {
                    i.visibility &= !vis::CAMERA;
                }
                let mut l = Light::new(&name, Shape::Mesh { inst: inst as u32, tris: Vec::new(), cdf: Vec::new(), area: 0.0 }, Vec3::ONE);
                fill_common(g, shape, &mut l, scene);
                out.push((l, shape));
                continue;
            }
            _ => continue,
        };
        let area = match &shape_of {
            Shape::Quad { u, v, .. } => u.cross(*v).length(),
            Shape::Disk { radius, .. } => std::f32::consts::PI * radius * radius,
            Shape::Cylinder { a, b, radius } => std::f32::consts::TAU * radius * (*b - *a).length(),
            _ => 1.0,
        };
        let c = if matches!(shape_of, Shape::Quad { .. } | Shape::Disk { .. } | Shape::Cylinder { .. }) && normalize { color / area.max(1e-6) } else { color };
        let mut l = Light::new(&name, shape_of, c);
        fill_common(g, shape, &mut l, scene);
        if ty == "areaLight" || ty == "aiAreaLight" {
            l.camera = get_f(g, shape, "camera", 0.0) as f32;
        }
        out.push((l, shape));
    }
    for (l, shape) in out.iter_mut() {
        l.filters = filters_of(mb, *shape, warnings);
    }
    out
}

/// A light from outside the graph (a UsdLux light of a stage) as Harold's, by UsdLux's meaning: the colour times
/// intensity times two to the exposure is what a surface light gives off (its radiance), unless `normalize` asks for
/// the same total whatever its size; a distant light's is what it gives a surface facing it.
/// A dome's image is looked for where USD found it, else as a file texture's image is (beside the scene, in the
/// project's images).
pub fn from_external(e: &super::external::ExtLight, scene: &mut Scene, warnings: &mut Vec<String>, scene_path: Option<&str>, project: Option<&str>) -> Light {
    use super::external::LightKind;
    let w = e.world.as_mat4();
    let pos = w.transform_point3(Vec3::ZERO);
    let fwd = w.transform_vector3(-Vec3::Z).normalize_or_zero();
    let c = e.color * e.intensity * 2f32.powf(e.exposure);
    let pi = std::f32::consts::PI;
    let area = |a: f32| if e.normalize { 1.0 } else { a.max(1e-8) };
    let (shape, color, camera) = match &e.kind {
        LightKind::Sphere { radius, cone } => {
            let r = radius.max(0.0);
            match cone {
                Some((angle, softness)) if *angle < 90.0 => {
                    let outer = angle.to_radians().min(3.1);
                    let inner = outer * (1.0 - softness.clamp(0.0, 1.0));
                    // A spot's radius is a disc facing down the beam.
                    let k = if r > 0.0 { area(pi * r * r) } else { 1.0 };
                    (Shape::Spot { pos, radius: r, frame: Frame::from_n(fwd), cos_outer: outer.cos(), cos_inner: inner.cos(), dropoff: 0.0 }, c * k, 0.0)
                }
                _ => {
                    let k = if r > 0.0 { area(pi * r * r) } else { 1.0 };
                    (Shape::Point { pos, radius: r }, c * k, 0.0)
                }
            }
        }
        LightKind::Distant { angle } => (Shape::Distant { dir: -fwd, cos_half: (angle.to_radians() * 0.5).cos() }, c, 0.0),
        LightKind::Rect { width, height } => {
            let corner = w.transform_point3(Vec3::new(-width * 0.5, -height * 0.5, 0.0));
            let u = w.transform_point3(Vec3::new(width * 0.5, -height * 0.5, 0.0)) - corner;
            let v = w.transform_point3(Vec3::new(-width * 0.5, height * 0.5, 0.0)) - corner;
            let a = u.cross(v).length();
            (Shape::Quad { corner, u, v, n: fwd, two_sided: false, spread: 1.0 }, if e.normalize { c / a.max(1e-8) } else { c }, 0.0)
        }
        LightKind::Disk { radius } => {
            let s = w.to_scale_rotation_translation().0;
            let r = radius * s.x.abs().max(s.y.abs());
            let a = pi * r * r;
            (Shape::Disk { center: pos, frame: Frame::from_nt(fwd, w.transform_vector3(Vec3::X).normalize_or_zero()), radius: r, two_sided: false }, if e.normalize { c / a.max(1e-8) } else { c }, 0.0)
        }
        LightKind::Cylinder { radius, length } => {
            let a = w.transform_point3(Vec3::new(-length * 0.5, 0.0, 0.0));
            let b = w.transform_point3(Vec3::new(length * 0.5, 0.0, 0.0));
            let s = w.to_scale_rotation_translation().0;
            let r = radius * s.y.abs().max(s.z.abs());
            let area_of = std::f32::consts::TAU * r * (b - a).length();
            (Shape::Cylinder { a, b, radius: r }, if e.normalize { c / area_of.max(1e-8) } else { c }, 0.0)
        }
        LightKind::Dome { texture } => {
            // As UsdLux reads a dome's image: a float image (HDR, EXR) holds linear values, any other sRGB.
            let space_of = |t: &str| {
                let ext = std::path::Path::new(t).extension().and_then(|x| x.to_str()).unwrap_or("").to_ascii_lowercase();
                if matches!(ext.as_str(), "hdr" | "exr") { ColorSpace::Linear } else { ColorSpace::Srgb }
            };
            let found = |t: &String| if std::path::Path::new(t).is_file() { Some(t.clone()) } else { crate::shading::resolve_texture(t, scene_path, project).map(|p| p.display().to_string()) };
            let key = texture.as_ref().filter(|t| !t.is_empty()).map(|t| TextureKey { path: found(t).unwrap_or_else(|| t.clone()), space: space_of(t) });
            let image = key.as_ref().and_then(|k| scene.textures.image(&k.path, k.space));
            if key.is_some() && image.is_none() {
                warnings.push(format!("{}: dome texture {} not read", e.name, key.as_ref().map_or("", |k| k.path.as_str())));
            }
            let (_, r, _) = w.to_scale_rotation_translation();
            (Shape::Dome { to_local: Mat4::from_quat(r.inverse()), image, dist: None, source: key }, c, 1.0)
        }
    };
    let mut l = Light::new(&e.name, shape, color);
    l.cast_shadows = e.shadows;
    l.shadow_color = e.shadow_color;
    l.diffuse = e.diffuse;
    l.specular = e.specular;
    l.camera = camera;
    l
}

/// How many texels across a gobo's slide is baked at when it is a texture rather than one colour.
pub const SLIDE_SIZE: u32 = 256;

/// A spot light's space (rotation and position alone, so scale does not bend the cone) and the tangent of half its
/// cone. None for any other light.
fn spot_space(g: &mut Graph, light: NodeId) -> Option<(Mat4, f32)> {
    if !g.node(light).is_some_and(|n| n.ty().name == "spotLight") {
        return None;
    }
    let (_, r, t) = world(g, light).to_scale_rotation_translation();
    let to_light = Mat4::from_rotation_translation(r.normalize(), t).inverse();
    let cone = (get_f(g, light, "coneAngle", 40_f64.to_radians()) as f32).clamp(1e-4, 3.1);
    to_light.is_finite().then_some((to_light, (cone * 0.5).tan()))
}

/// A gobo's slide: its colour, or the texture on `slidemap` baked on a grid through the same network the materials
/// use.
fn slide_of(mb: &mut MatBuilder, gobo: NodeId) -> Slide {
    slide_from(mb.nb, gobo)
}

fn slide_from(nb: &mut NetBuilder, gobo: NodeId) -> Slide {
    let input = nb.input(gobo, "slidemap");
    if let Input::Const(c) = input {
        return Slide::plain(if c.is_finite() { c.max(Vec3::ZERO) } else { Vec3::ONE });
    }
    let n = SLIDE_SIZE;
    let mut texels = Vec::with_capacity((n * n) as usize);
    let mut ctx = ShadeCtx { footprint: 1.0 / n as f32, ..Default::default() };
    for y in 0..n {
        for x in 0..n {
            ctx.uv = Vec2::new((x as f32 + 0.5) / n as f32, (y as f32 + 0.5) / n as f32);
            ctx.p = ctx.uv.extend(0.0);
            ctx.p_obj = ctx.p;
            let c = nb.net.eval(input, &ctx, &nb.textures);
            texels.push(if c.is_finite() { c.max(Vec3::ZERO).to_array() } else { [1.0; 3] });
        }
    }
    Slide { w: n, h: n, texels }
}

/// Slides the views have baked, by what they were baked from. Few gobos are in a scene; the oldest goes past this.
const VIEW_SLIDES_KEPT: usize = 16;

/// A gobo's slide as the viewport's lighting takes it: baked as a render bakes it, and kept while nothing feeding
/// `slidemap` changes, so a frame does not bake it again. Moving the light or the camera bakes nothing. An image file
/// is found from `scene` and `project` as a render finds it.
pub fn view_slide(g: &mut Graph, gobo: NodeId, scene: Option<&str>, project: Option<&str>) -> Arc<Slide> {
    static KEPT: Mutex<Vec<(u64, Arc<Slide>)>> = Mutex::new(Vec::new());
    let Some(p) = super::network::attr(g, gobo, "slidemap") else { return Arc::new(Slide::plain(Vec3::ZERO)) };
    let sources: Vec<NodeId> = std::iter::once(p).chain((0..3).map(|k| PlugRef::component(p.node, p.attr, k))).filter_map(|q| g.source(&q)).map(|s| s.node).collect();
    if sources.is_empty() {
        let c = get_v(g, gobo, "slidemap", Vec3::ONE);
        return Arc::new(Slide::plain(if c.is_finite() { c.max(Vec3::ZERO) } else { Vec3::ONE }));
    }
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (g.structure(), gobo, SLIDE_SIZE, scene, project).hash(&mut h);
    for src in &sources {
        super::swatch::signature(g, *src).hash(&mut h);
    }
    // The connections into slidemap itself: which output of which node.
    for q in std::iter::once(p).chain((0..3).map(|k| PlugRef::component(p.node, p.attr, k))) {
        g.source(&q).map(|s| (q.component, s.node, s.attr, s.component, s.element)).hash(&mut h);
    }
    let key = h.finish();
    if let Some((_, s)) = KEPT.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(k, _)| *k == key) {
        return s.clone();
    }
    let tex = super::swatch::textures();
    let mut net = aztek_render::shader::Network::default();
    let slide = {
        let mut nb = super::swatch::builder(g, &mut net, scene, project, tex);
        Arc::new(slide_from(&mut nb, gobo))
    };
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    if kept.len() >= VIEW_SLIDES_KEPT {
        kept.remove(0);
    }
    kept.push((key, slide.clone()));
    slide
}

/// A gobo on a spot light whose space and half cone tangent are `spot`, with its slide.
fn gobo_of(g: &mut Graph, f: NodeId, spot: (Mat4, f32), slide: Slide) -> Filter {
    let (to_light, tan_half) = spot;
    let wrap = |g: &mut Graph, a: &str| match get_f(g, f, a, 0.0) as i64 {
        1 => GoboWrap::Black,
        2 => GoboWrap::Clamp,
        3 => GoboWrap::Mirror,
        _ => GoboWrap::Periodic,
    };
    let mode = match get_f(g, f, "filterMode", 0.0) as i64 {
        1 => GoboMode::Replace,
        2 => GoboMode::Add,
        3 => GoboMode::Sub,
        4 => GoboMode::Mix,
        _ => GoboMode::Blend,
    };
    let offset = get_v(g, f, "offset", Vec3::ZERO);
    let (rotate, density) = ((get_f(g, f, "rotate", 0.0) as f32).to_radians(), get_f(g, f, "density", 0.0) as f32);
    let scale = Vec2::new(get_f(g, f, "scaleS", 1.0) as f32, get_f(g, f, "scaleT", 1.0) as f32);
    let wraps = [wrap(g, "wrapS"), wrap(g, "wrapT")];
    Filter::Gobo(Box::new(Gobo { to_light, tan_half, slide, rotate, offset: Vec2::new(offset.x, offset.y), scale, wrap: wraps, density, mode }))
}

/// The filters whose messages feed a light's aiFilters, in the order of its elements. A node there that is not a
/// filter Harold knows, or a gobo or barn door on a light that is not a spot, is said once and passed over.
pub fn filters_of(mb: &mut MatBuilder, light: NodeId, warnings: &mut Vec<String>) -> Vec<Filter> {
    let mut out = Vec::new();
    let g = &mut *mb.nb.g;
    let Some(array) = super::network::attr(g, light, "aiFilters") else { return out };
    let sources: Vec<NodeId> = g.elements(&array).iter().filter_map(|e| g.source(e)).map(|s| s.node).collect();
    let light_name = g.node(light).map(|n| n.name().to_string()).unwrap_or_default();
    let spot = spot_space(g, light);
    for f in sources {
        let g = &mut *mb.nb.g;
        let Some(ty) = g.node(f).map(|n| n.ty().name.clone()) else { continue };
        let fname = g.node(f).map(|n| n.name().to_string()).unwrap_or_default();
        match ty.as_str() {
            "aiGobo" | "aiBarndoor" if spot.is_none() => {
                let what = if ty == "aiGobo" { "a gobo" } else { "barn doors" };
                warnings.push(format!("{light_name}: {what} ({fname}) act only on a spot light, and are passed over"));
            }
            "aiGobo" => {
                let slide = slide_of(mb, f);
                out.push(gobo_of(&mut *mb.nb.g, f, spot.unwrap(), slide));
            }
            "aiBarndoor" => out.push(barndoor_of(g, f, spot.unwrap())),
            _ => {
                if let Some(flt) = filter_of(g, f, &ty, &light_name, warnings) {
                    out.push(flt);
                }
            }
        }
    }
    out
}

/// Barn doors over a spot light whose space and half cone tangent are `spot`.
fn barndoor_of(g: &mut Graph, f: NodeId, spot: (Mat4, f32)) -> Filter {
    let (to_light, tan_half) = spot;
    let mut side = |a: &str, b: &str, e: &str, da: f64, db: f64| [get_f(g, f, a, da) as f32, get_f(g, f, b, db) as f32, get_f(g, f, e, 0.0) as f32];
    let top = side("barndoorTopLeft", "barndoorTopRight", "barndoorTopEdge", 0.0, 0.0);
    let right = side("barndoorRightTop", "barndoorRightBottom", "barndoorRightEdge", 1.0, 1.0);
    let bottom = side("barndoorBottomLeft", "barndoorBottomRight", "barndoorBottomEdge", 1.0, 1.0);
    let left = side("barndoorLeftTop", "barndoorLeftBottom", "barndoorLeftEdge", 0.0, 0.0);
    Filter::BarnDoor(Box::new(BarnDoor { to_light, tan_half, top, right, bottom, left }))
}

/// The filters the viewport's own lighting takes from a light's aiFilters, in their order, as Harold reads them: the
/// decay, the blocker, the gobo and the barn doors. A gobo or barn door on a light that is not a spot, and a filter
/// Harold does not know, are passed over without a word, since the view asks every frame; a render says them.
pub fn view_filters(g: &mut Graph, light: NodeId, scene: Option<&str>, project: Option<&str>) -> Vec<Filter> {
    let mut out = Vec::new();
    let Some(array) = super::network::attr(g, light, "aiFilters") else { return out };
    let sources: Vec<NodeId> = g.elements(&array).iter().filter_map(|e| g.source(e)).map(|s| s.node).collect();
    if sources.is_empty() {
        return out;
    }
    let spot = spot_space(g, light);
    let mut quiet = Vec::new();
    for f in sources {
        let Some(ty) = g.node(f).map(|n| n.ty().name.clone()) else { continue };
        match ty.as_str() {
            "aiBarndoor" => {
                if let Some(sp) = spot {
                    out.push(barndoor_of(g, f, sp));
                }
            }
            "aiGobo" => {
                if let Some(sp) = spot {
                    let slide = (*view_slide(g, f, scene, project)).clone();
                    out.push(gobo_of(g, f, sp, slide));
                }
            }
            "aiLightDecay" | "aiLightBlocker" => {
                if let Some(flt) = filter_of(g, f, &ty, "", &mut quiet) {
                    out.push(flt);
                }
            }
            _ => {}
        }
    }
    out
}

/// A blocker or decay filter; other types are said and passed over.
fn filter_of(g: &mut Graph, f: NodeId, ty: &str, light_name: &str, warnings: &mut Vec<String>) -> Option<Filter> {
    match ty {
        "aiLightDecay" => {
            let near = get_b(g, f, "useNearAtten", false).then(|| (get_f(g, f, "nearStart", 0.0) as f32, get_f(g, f, "nearEnd", 0.0) as f32));
            let far = get_b(g, f, "useFarAtten", false).then(|| (get_f(g, f, "farStart", 0.0) as f32, get_f(g, f, "farEnd", 0.0) as f32));
            (near.is_some() || far.is_some()).then_some(Filter::Decay { near, far })
        }
        "aiLightBlocker" => {
            let to_local = world(g, f).inverse();
            if !to_local.is_finite() {
                let name = g.node(f).map(|n| n.name().to_string()).unwrap_or_default();
                warnings.push(format!("{name}: a light blocker scaled to nothing blocks nothing"));
                return None;
            }
            let shape = match get_f(g, f, "geometryType", 0.0) as i64 {
                1 => BlockerShape::Sphere,
                2 => BlockerShape::Plane,
                3 => BlockerShape::Cylinder,
                _ => BlockerShape::Box,
            };
            Some(Filter::Blocker {
                to_local,
                shape,
                density: get_f(g, f, "density", 0.0) as f32,
                roundness: get_f(g, f, "roundness", 0.0) as f32,
                width_edge: get_f(g, f, "widthEdge", 0.0) as f32,
                height_edge: get_f(g, f, "heightEdge", 0.0) as f32,
                ramp: get_f(g, f, "ramp", 0.0) as f32,
                axis: get_f(g, f, "axis", 0.0).clamp(0.0, 2.0) as u8,
                color: get_v(g, f, "shader", Vec3::ZERO).max(Vec3::ZERO),
            })
        }
        other => {
            warnings.push(format!("{light_name}: light filter {other} is not honoured"));
            None
        }
    }
}

/// One of the reference's lights as the viewport lights it. The viewport's matte surface takes colour times light times
/// the cosine, where the renderer's divides by pi: so the light's colour here is pi times the viewport's. Lights with a
/// surface are sized so that, far off, they light as the viewport's single point of them does.
pub fn viewport_light(sl: &crate::lights::SceneLight, name: &str, radius: f32, angle_deg: f32, exposure: f32) -> Light {
    use crate::lights::Kind;
    let w = sl.world.as_mat4();
    let pos = w.transform_point3(Vec3::ZERO);
    let axis = w.transform_vector3(-Vec3::Z).normalize_or_zero();
    let c = Vec3::from_array(sl.color) * std::f32::consts::PI * 2f32.powf(exposure);
    let shape = match sl.kind {
        Kind::Ambient => Shape::Ambient { pos, shade: sl.ambient_shade as f32 },
        Kind::Directional => Shape::Distant { dir: -axis, cos_half: (angle_deg.to_radians() * 0.5).cos() },
        Kind::Point => Shape::Point { pos, radius },
        Kind::Spot => {
            let (outer, inner) = crate::lights::spot_cones(sl);
            Shape::Spot { pos, radius, frame: Frame::from_n(axis), cos_outer: outer as f32, cos_inner: inner as f32, dropoff: sl.dropoff as f32 }
        }
        Kind::Area => {
            let corner = w.transform_point3(Vec3::new(-1.0, -1.0, 0.0));
            let u = w.transform_point3(Vec3::new(1.0, -1.0, 0.0)) - corner;
            let v = w.transform_point3(Vec3::new(-1.0, 1.0, 0.0)) - corner;
            let area = u.cross(v).length().max(1e-9);
            // The viewport's light is pi c from the nearest point; spread over the area, times the half sides when
            // the light isn't normalised.
            let k = if sl.by_area { u.length() * v.length() * 0.25 } else { 1.0 };
            let mut l = Light::new(name, Shape::Quad { corner, u, v, n: axis, two_sided: false, spread: 1.0 }, c * k / area);
            l.decay = sl.decay as f32;
            l.diffuse = sl.diffuse as i32 as f32;
            l.specular = sl.specular as i32 as f32;
            l.filters = sl.filters.clone();
            return l;
        }
        Kind::Volume => Shape::Volume { pos, to_unit: w.inverse(), shape: sl.volume_shape, mode: sl.volume_dir, ambient: sl.volume_ambient, axis },
    };
    let mut l = Light::new(name, shape, c);
    // Decay: point and spot lights by their rate; directional, ambient and volume lights don't fall off.
    l.decay = if matches!(sl.kind, Kind::Point | Kind::Spot) { sl.decay as f32 } else { 0.0 };
    // The all-round part of ambient and volume lights is taken whatever emitDiffuse says, as the viewport does.
    l.diffuse = if sl.diffuse || matches!(sl.kind, Kind::Ambient) { 1.0 } else { 0.0 };
    l.specular = sl.specular as i32 as f32;
    // The viewport filters the lights that come from one way; ambient and volume lights it leaves unfiltered.
    if !matches!(sl.kind, Kind::Ambient | Kind::Volume) {
        l.filters = sl.filters.clone();
    }
    l
}

fn fill_common(g: &mut Graph, shape: NodeId, l: &mut Light, scene: &mut Scene) {
    l.samples = get_f(g, shape, "aiSamples", 1.0).max(0.0) as u32;
    l.cast_shadows = get_b(g, shape, "aiCastShadows", true);
    l.shadow_color = get_v(g, shape, "shadowColor", Vec3::ZERO);
    l.shadow_density = get_f(g, shape, "aiShadowDensity", 1.0) as f32;
    let emit_d = get_b(g, shape, "emitDiffuse", true);
    let emit_s = get_b(g, shape, "emitSpecular", true);
    l.diffuse = get_f(g, shape, "aiDiffuse", 1.0) as f32 * if emit_d { 1.0 } else { 0.0 };
    l.specular = get_f(g, shape, "aiSpecular", 1.0) as f32 * if emit_s { 1.0 } else { 0.0 };
    l.sss = get_f(g, shape, "aiSss", 1.0) as f32;
    l.transmission = get_f(g, shape, "aiTransmission", 1.0) as f32;
    l.volume = get_f(g, shape, "aiVolume", 1.0) as f32;
    l.max_bounces = get_f(g, shape, "aiMaxBounces", 999.0).max(0.0) as u32;
    l.decay = if get_f(g, shape, "aiDecayType", 1.0) as i64 == 0 { 0.0 } else { 2.0 };
    let group = get_s(g, shape, "aiAov");
    l.group = scene.group_index(&group);
}

/// Surfaces that glow are lights too: each instance with an emitting material gets a mesh light over the triangles of
/// that material, so they are sampled directly rather than found by chance.
pub fn emissive(scene: &mut Scene) {
    let emits = |m: &Material| match m {
        Material::Standard(s) => !matches!(s.emission, Input::Const(v) if v.x <= 0.0) && !matches!(s.emission_color, Input::Const(v) if v.max_element() <= 0.0),
        _ => false,
    };
    let mut add = Vec::new();
    for (ii, inst) in scene.geo.instances.iter().enumerate() {
        if inst.light.is_some() || scene.lights.iter().any(|l| matches!(l.shape, Shape::Mesh { inst: i, .. } if i as usize == ii)) {
            continue;
        }
        let mesh = &scene.geo.meshes[inst.mesh as usize];
        let glowing: Vec<usize> = inst.shaders.iter().enumerate().filter(|(_, &m)| scene.materials.get(m as usize).is_some_and(emits)).map(|(k, _)| k).collect();
        if glowing.is_empty() {
            continue;
        }
        let tris: Vec<u32> = (0..mesh.tris.len() as u32).filter(|&t| glowing.contains(&(mesh.tri_shader[t as usize] as usize))).collect();
        if tris.is_empty() {
            continue;
        }
        add.push(Light::new(&format!("{}_glow", inst.name), Shape::Mesh { inst: ii as u32, tris, cdf: Vec::new(), area: 0.0 }, Vec3::ONE));
    }
    scene.lights.extend(add);
}
