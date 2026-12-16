//! UsdPreviewSurface materials as lambert, blinn or standardSurface with file textures, and their bindings as shading group
//! membership.

use aztek_geo::attribute::INVALID;
use aztek_scene::plug::{NodeId, PlugValue};
use aztek_scene::components::ComponentMode;
use aztek_scene::object_sets::Member;
use aztek_scene::shading;
use glam::DVec3;
use openusd::gf;
use openusd::sdf::{self, AssetPath};
use openusd::tf::Token;
use openusd::usd::{Attribute, Prim};
use serde_json::{json, Value as J};

use crate::import::Ctx;
use crate::mesh_read::{at, constant_display_color, get_vec, token_of};
use crate::util::*;

fn result_name(v: &J) -> String {
    match v {
        J::String(s) => s.clone(),
        J::Array(a) => a.first().and_then(J::as_str).unwrap_or("").to_string(),
        _ => String::new(),
    }
}

fn find(c: &Ctx, name: &str) -> Option<NodeId> {
    c.s.graph.find(name).ok().flatten()
}

/// The first prim an attribute connects to.
fn source_of(c: &Ctx, a: &Attribute) -> Option<(Prim, String)> {
    let t = a.connections().ok()?;
    let first = t.first()?;
    let (prim, prop) = first.split_property()?;
    Some((c.stage.prim(prim).ok()?, prop.to_string()))
}

/// What feeds a shader input, as UsdShade resolves it: a connection followed through node graph outputs and the
/// interface inputs of materials and node graphs (MaterialX documents read as layers connect every shader input to
/// its material's interface) until it reaches a shader's output, or the attribute holding the value.
enum Feed {
    Shader(Prim, String),
    Value(Attribute),
}

fn feed(c: &Ctx, a: &Attribute) -> Feed {
    let mut cur = a.clone();
    // A bound on the hops, so a connection that loops back is read as no connection.
    for _ in 0..32 {
        let Some(first) = cur.connections().ok().and_then(|t| t.first().cloned()) else { return Feed::Value(cur) };
        let Some((prim_path, prop)) = first.split_property() else { return Feed::Value(cur) };
        let Ok(prim) = c.stage.prim(prim_path) else { return Feed::Value(cur) };
        let ty = prim.type_name().ok().flatten().map(|t| t.as_str().to_string()).unwrap_or_default();
        if ty != "NodeGraph" && ty != "Material" {
            return Feed::Shader(prim, prop.to_string());
        }
        cur = prim.attribute(prop);
    }
    Feed::Value(a.clone())
}

/// The shader feeding an input, if one does.
fn shader_feeding(c: &Ctx, a: &Attribute) -> Option<(Prim, String)> {
    match feed(c, a) {
        Feed::Shader(p, out) => Some((p, out)),
        Feed::Value(_) => None,
    }
}

/// The attribute holding an input's value, through interface inputs; None when a shader feeds it.
fn value_attr(c: &Ctx, a: &Attribute) -> Option<Attribute> {
    match feed(c, a) {
        Feed::Value(v) => Some(v),
        Feed::Shader(..) => None,
    }
}

/// Image readers: UsdPreviewSurface's and MaterialX's.
fn is_image(id: &str) -> bool {
    id == "UsdUVTexture" || id.starts_with("ND_image_") || id.starts_with("ND_tiledimage_")
}

fn v3f_of(a: &Attribute) -> Option<DVec3> {
    let v = a.get_at::<gf::Vec3f>(at(None)).ok().flatten()?;
    Some(DVec3::new(v.x as f64, v.y as f64, v.z as f64))
}

fn float_of(a: &Attribute) -> Option<f64> {
    a.get_at::<f32>(at(None)).ok().flatten().map(f64::from)
}

fn shader_id(p: &Prim) -> String {
    token_of(p, "info:id").unwrap_or_default()
}

/// The surface shader a Material's output reaches.
fn surface_shader(c: &Ctx, mat: &Prim) -> Option<Prim> {
    for name in ["outputs:surface", "outputs:arnold:surface", "outputs:displayColor:surface", "outputs:mtlx:surface"] {
        if let Some((p, _)) = shader_feeding(c, &mat.attribute(name)) {
            return Some(p);
        }
    }
    None
}

/// A file node reading the texture a connection comes from, placed as the shader graph places it.
fn make_texture(c: &mut Ctx, tex: &Prim) -> Result<Option<NodeId>, String> {
    let Ok(Some(asset)) = tex.attribute("inputs:file").get_at::<AssetPath>(at(None)) else { return Ok(None) };
    let path = crate::mesh_read::asset_on_disk(asset.resolved_path().unwrap_or(asset.asset_path()));
    let name = node_name(tex.path().name().unwrap_or("file"));
    let made = c.s.run("shadingNode", json!({"args": ["file"], "asTexture": true, "name": name})).map_err(|e| e.to_string())?;
    let file = find(c, &result_name(&made)).ok_or("no file node")?;
    let place_made = c.s.run("shadingNode", json!({"args": ["place2dTexture"], "asUtility": true})).map_err(|e| e.to_string())?;
    let place = find(c, &result_name(&place_made)).ok_or("no placement")?;
    shading::connect_placement(&mut c.s.graph, place, file).map_err(|e| e.to_string())?;
    let g = &mut c.s.graph;
    set_attr(g, file, "fileTextureName", PlugValue::String(path));
    let mtlx = shader_id(tex).starts_with("ND_");
    let srgb = if mtlx {
        // A MaterialX image is in its document's space (linear) unless its file names another.
        tex.attribute("inputs:file").color_space().ok().flatten().is_some_and(|t| openusd_texture_is_srgb(t.as_str()))
    } else {
        token_of(tex, "inputs:sourceColorSpace").unwrap_or_default() != "raw"
    };
    set_attr(g, file, "colorSpace", PlugValue::String(if srgb { "sRGB".into() } else { "Raw".into() }));
    let modes = if mtlx { [("inputs:uaddressmode", "wrapU", "mirrorU"), ("inputs:vaddressmode", "wrapV", "mirrorV")] } else { [("inputs:wrapS", "wrapU", "mirrorU"), ("inputs:wrapT", "wrapV", "mirrorV")] };
    for (input, wrap, mirror) in modes {
        match token_of(tex, input).or_else(|| tex.attribute(input).get_at::<String>(at(None)).ok().flatten()).as_deref() {
            Some("black" | "clamp" | "constant") => set_attr(g, place, wrap, PlugValue::Bool(false)),
            Some("mirror") => set_attr(g, place, mirror, PlugValue::Bool(true)),
            _ => {}
        }
    }
    // A UsdTransform2d between the texture and its st reader.
    if let Some((xf, _)) = source_of(c, &tex.attribute("inputs:st")) {
        if shader_id(&xf) == "UsdTransform2d" {
            let name = c.s.graph.path(place);
            let put = |c: &mut Ctx, attr: &str, v: f64| {
                let _ = c.s.run("setAttr", json!({"args": [format!("{name}.{attr}"), v]}));
            };
            if let Ok(Some(v)) = xf.attribute("inputs:scale").get_at::<gf::Vec2f>(at(None)) {
                put(c, "repeatU", v.x as f64);
                put(c, "repeatV", v.y as f64);
            }
            if let Ok(Some(v)) = xf.attribute("inputs:translation").get_at::<gf::Vec2f>(at(None)) {
                put(c, "offsetU", v.x as f64);
                put(c, "offsetV", v.y as f64);
            }
            if let Some(v) = float_of(&xf.attribute("inputs:rotation")) {
                put(c, "rotateUV", v);
            }
        }
    }
    Ok(Some(file))
}

/// A MaterialX colour space name that is sRGB encoded.
fn openusd_texture_is_srgb(space: &str) -> bool {
    let l = space.to_ascii_lowercase();
    l.contains("srgb") && !l.starts_with("lin")
}

/// The input's texture source, if it connects to an image reader.
fn texture_input(c: &Ctx, a: &Attribute) -> Option<Prim> {
    let (p, _) = shader_feeding(c, a)?;
    is_image(&shader_id(&p)).then_some(p)
}

fn connect(c: &mut Ctx, from: &str, to: &str) -> Result<(), String> {
    c.s.run("connectAttr", json!({"args": [from, to], "force": true})).map(|_| ()).map_err(|e| e.to_string())
}

/// The material type to make: asked for, or what the shader's inputs suggest.
fn material_type(c: &Ctx, sh: &Prim) -> String {
    if !c.o.preferred_material.is_empty() && c.o.preferred_material != "none" {
        return c.o.preferred_material.clone();
    }
    let val = |name: &str| value_attr(c, &sh.attribute(name));
    let spec = val("inputs:useSpecularWorkflow").and_then(|a| a.get_at::<i32>(at(None)).ok().flatten()) == Some(1);
    if spec {
        return "blinn".into();
    }
    let metallic = val("inputs:metallic").as_ref().and_then(float_of).is_some() || shader_feeding(c, &sh.attribute("inputs:metallic")).is_some();
    let rough = val("inputs:roughness").as_ref().and_then(float_of);
    if metallic || rough.is_some_and(|r| r < 1.0) {
        return "standardSurface".into();
    }
    "lambert".into()
}

fn make_group(c: &mut Ctx, name: &str) -> Result<String, String> {
    let made = c.s.run("sets", json!({"renderable": true, "noSurfaceShader": true, "empty": true, "name": name})).map_err(|e| e.to_string())?;
    Ok(result_name(&made))
}

/// The shading group for a Material prim, made once. None when the prim has no surface shader.
fn group_for(c: &mut Ctx, path: &sdf::Path) -> Result<Option<String>, String> {
    let key = path.as_str().to_string();
    if let Some(v) = c.materials.get(&key) {
        return Ok(v.clone());
    }
    let result = build_material(c, path)?;
    c.materials.insert(key, result.clone());
    Ok(result)
}

fn build_material(c: &mut Ctx, path: &sdf::Path) -> Result<Option<String>, String> {
    let mat = c.stage.prim(path.clone()).map_err(|e| e.to_string())?;
    if !mat.is_valid().unwrap_or(false) {
        return Ok(None);
    }
    let mat_name = node_name(path.name().unwrap_or("material"));
    if mat_name == shading::INITIAL_SG {
        return Ok(Some(mat_name));
    }
    let Some(sh) = surface_shader(c, &mat) else { return Ok(None) };
    if shader_id(&sh).starts_with("arnold:") {
        let Some(shader_name) = ai_node(c, &sh)? else { return Ok(None) };
        let sg = make_group(c, &mat_name)?;
        connect(c, &format!("{shader_name}.outColor"), &format!("{sg}.surfaceShader"))?;
        return Ok(Some(sg));
    }
    if shader_id(&sh).starts_with("ND_standard_surface") {
        return standard_surface(c, &mat_name, &sh).map(Some);
    }
    let ty = material_type(c, &sh);
    let name = node_name(sh.path().name().unwrap_or("surface"));
    let made = c.s.run("shadingNode", json!({"args": [ty.clone()], "asShader": true, "name": name})).map_err(|e| e.to_string())?;
    let shader_name = result_name(&made);
    let sn = find(c, &shader_name).ok_or("no shader")?;
    let sg = make_group(c, &mat_name)?;
    connect(c, &format!("{shader_name}.outColor"), &format!("{sg}.surfaceShader"))?;

    let standard = ty == "standardSurface";
    let color_attr = if standard { "baseColor" } else { "color" };
    let d = sh.attribute("inputs:diffuseColor");
    if let Some(tp) = texture_input(c, &d) {
        if let Some(file) = make_texture(c, &tp)? {
            let f = c.s.graph.path(file);
            connect(c, &format!("{f}.outColor"), &format!("{shader_name}.{color_attr}"))?;
        }
    } else if let Some(v) = value_attr(c, &d).as_ref().and_then(v3f_of) {
        set_attr(&mut c.s.graph, sn, color_attr, PlugValue::Vec3(v));
    }
    let op = sh.attribute("inputs:opacity");
    if let Some(tp) = texture_input(c, &op) {
        if let Some(file) = make_texture(c, &tp)? {
            let f = c.s.graph.path(file);
            if !standard {
                connect(c, &format!("{f}.outTransparency"), &format!("{shader_name}.transparency"))?;
            }
        }
    } else if let Some(v) = value_attr(c, &op).as_ref().and_then(float_of) {
        if standard {
            set_attr(&mut c.s.graph, sn, "opacity", PlugValue::Vec3(DVec3::splat(v)));
        } else {
            set_attr(&mut c.s.graph, sn, "transparency", PlugValue::Vec3(DVec3::splat(1.0 - v)));
        }
    }
    let val = |c: &Ctx, name: &str| value_attr(c, &sh.attribute(name));
    let emissive = val(c, "inputs:emissiveColor").as_ref().and_then(v3f_of);
    let roughness = val(c, "inputs:roughness").as_ref().and_then(float_of);
    let specular = val(c, "inputs:specularColor").as_ref().and_then(v3f_of);
    let metallic = val(c, "inputs:metallic").as_ref().and_then(float_of);
    let g = &mut c.s.graph;
    if let Some(v) = emissive {
        if standard {
            set_attr(g, sn, "emissionColor", PlugValue::Vec3(v));
            set_attr(g, sn, "emission", PlugValue::Float(1.0));
        } else {
            set_attr(g, sn, "incandescence", PlugValue::Vec3(v));
        }
    }
    if let Some(r) = roughness {
        match ty.as_str() {
            "blinn" => set_attr(g, sn, "eccentricity", PlugValue::Float(r)),
            "standardSurface" => set_attr(g, sn, "specularRoughness", PlugValue::Float(r)),
            "phong" => set_attr(g, sn, "cosinePower", PlugValue::Float((2.0 / (r * r).max(1e-4) - 2.0).max(2.0))),
            _ => {}
        }
    }
    if let Some(v) = specular {
        set_attr(g, sn, "specularColor", PlugValue::Vec3(v));
    }
    if standard {
        if let Some(m) = metallic {
            set_attr(g, sn, "metalness", PlugValue::Float(m));
        }
    }
    Ok(Some(sg))
}

/// A MaterialX standard_surface (`ND_standard_surface_surfaceshader`) as a standardSurface, whose attributes are its
/// inputs' names in camel case: values set, images read by file nodes, a normal map through a bump2d in tangent space.
/// What feeds an input from another kind of node is listed in the import's warnings and left at its value.
fn standard_surface(c: &mut Ctx, mat_name: &str, sh: &Prim) -> Result<String, String> {
    let name = node_name(sh.path().name().unwrap_or("surface"));
    let made = c.s.run("shadingNode", json!({"args": ["standardSurface"], "asShader": true, "name": name})).map_err(|e| e.to_string())?;
    let shader_name = result_name(&made);
    let sn = find(c, &shader_name).ok_or("no shader")?;
    let sg = make_group(c, mat_name)?;
    connect(c, &format!("{shader_name}.outColor"), &format!("{sg}.surfaceShader"))?;
    // One file node for each image, shared by the inputs it feeds (the chess pieces' colour feeds three).
    let mut files: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    let mut inputs: Vec<Attribute> = sh.authored_attributes().unwrap_or_default();
    inputs.sort_by_key(|a| a.name().to_string());
    for a in inputs {
        let full = a.name().to_string();
        let Some(input) = full.strip_prefix("inputs:") else { continue };
        let attr = if input == "normal" { "normalCamera".to_string() } else { camel(input) };
        if plug_of(&c.s.graph, sn, &attr).is_none() {
            continue;
        }
        match feed(c, &a) {
            Feed::Value(v) => {
                if let Some(pv) = crate::import::value_to_plug(&v) {
                    // MaterialX's colour3 opacity and the node's: both three numbers; a float given for one is spread.
                    let pv = match (pv, get_v3(&mut c.s.graph, sn, &attr).is_some()) {
                        (PlugValue::Float(f), true) => PlugValue::Vec3(DVec3::splat(f)),
                        (pv, _) => pv,
                    };
                    set_attr(&mut c.s.graph, sn, &attr, pv);
                }
            }
            Feed::Shader(src, _) => {
                let id = shader_id(&src);
                if attr == "normalCamera" && id.starts_with("ND_normalmap") {
                    let Some((img, _)) = shader_feeding(c, &src.attribute("inputs:in")).filter(|(p, _)| is_image(&shader_id(p))) else {
                        c.warnings.push(format!("{}: a normal map not read from an image", src.path()));
                        continue;
                    };
                    let Some(file) = image_file(c, &img, &mut files)? else { continue };
                    let made = c.s.run("shadingNode", json!({"args": ["bump2d"], "asUtility": true})).map_err(|e| e.to_string())?;
                    let bump = result_name(&made);
                    let _ = c.s.run("setAttr", json!({"args": [format!("{bump}.bumpInterp"), 1]}));
                    if let Some(scale) = value_attr(c, &src.attribute("inputs:scale")).as_ref().and_then(float_of) {
                        let _ = c.s.run("setAttr", json!({"args": [format!("{bump}.bumpDepth"), scale]}));
                    }
                    connect(c, &format!("{file}.outAlpha"), &format!("{bump}.bumpValue"))?;
                    connect(c, &format!("{bump}.outNormal"), &format!("{shader_name}.normalCamera"))?;
                } else if is_image(&id) {
                    let Some(file) = image_file(c, &src, &mut files)? else { continue };
                    let colour = get_v3(&mut c.s.graph, sn, &attr).is_some();
                    let plug = if colour { "outColor" } else { "outColorR" };
                    connect(c, &format!("{file}.{plug}"), &format!("{shader_name}.{attr}"))?;
                } else {
                    c.warnings.push(format!("{}: {input} is fed by {id}, which is not read", sh.path()));
                }
            }
        }
    }
    Ok(sg)
}

/// The file node reading an image shader, made once for every input it feeds.
fn image_file(c: &mut Ctx, img: &Prim, files: &mut std::collections::HashMap<String, String>) -> Result<Option<String>, String> {
    let key = img.path().as_str().to_string();
    if let Some(f) = files.get(&key) {
        return Ok(Some(f.clone()));
    }
    let Some(file) = make_texture(c, img)? else { return Ok(None) };
    let f = c.s.graph.path(file);
    files.insert(key, f.clone());
    Ok(Some(f))
}

/// The node type for a shader id from the reference renderer's USD: arnold:flat is aiFlat, arnold:standard_surface
/// aiStandardSurface, as the reference names them.
fn ai_type(id: &str) -> Option<String> {
    let id = id.strip_prefix("arnold:")?;
    aztek_scene::harold_nodes::register_types();
    let mut out = String::from("ai");
    for part in id.split('_').filter(|p| !p.is_empty()) {
        let mut ch = part.chars();
        out.extend(ch.next().map(|f| f.to_ascii_uppercase()));
        out.push_str(ch.as_str());
    }
    aztek_scene::types::find(&out).map(|_| out)
}

/// snake_case to camelCase, for the shaders whose attributes the reference's plug-in names that way (shadow_color is
/// shadowColor on aiShadowMatte).
fn camel(name: &str) -> String {
    let mut out = String::new();
    let mut up = false;
    for ch in name.chars() {
        if ch == '_' {
            up = true;
        } else if up {
            out.push(ch.to_ascii_uppercase());
            up = false;
        } else {
            out.push(ch);
        }
    }
    out
}

/// A shader prim from the reference renderer's USD (info:id arnold:...) as its node, with its inputs set and the shaders it reads made and
/// connected. Shared by every input that reads it. None for a shader with no node here.
fn ai_node(c: &mut Ctx, sh: &Prim) -> Result<Option<String>, String> {
    let key = format!("ai node {}", sh.path().as_str());
    if let Some(Some(made)) = c.materials.get(&key) {
        return Ok(Some(made.clone()));
    }
    let Some(ty) = ai_type(&shader_id(sh)) else {
        c.warnings.push(format!("{}: no node for the shader {}", sh.path(), shader_id(sh)));
        return Ok(None);
    };
    let flag = match aztek_scene::harold_nodes::classification(&ty).unwrap_or_default() {
        k if k.starts_with("texture") => "asTexture",
        k if k.starts_with("shader") => "asShader",
        _ => "asUtility",
    };
    let name = node_name(sh.path().name().unwrap_or("shader"));
    let made = c.s.run("shadingNode", json!({"args": [ty], flag: true, "name": name})).map_err(|e| e.to_string())?;
    let node_name_made = result_name(&made);
    c.materials.insert(key, Some(node_name_made.clone()));
    let Some(id) = find(c, &node_name_made) else { return Ok(None) };
    for a in sh.authored_attributes().unwrap_or_default() {
        let full = a.name().to_string();
        let Some(input) = full.strip_prefix("inputs:") else { continue };
        if input == "name" {
            continue;
        }
        let attr = [input.to_string(), camel(input)].into_iter().find(|n| plug_of(&c.s.graph, id, n).is_some());
        let Some(attr) = attr else { continue };
        if let Some((src, out)) = source_of(c, &a) {
            if shader_id(&src).starts_with("arnold:") {
                if let Some(from) = ai_node(c, &src)? {
                    let colour = get_v3(&mut c.s.graph, id, &attr).is_some();
                    let out = out.strip_prefix("outputs:").unwrap_or("out");
                    let plug = match (out, colour) {
                        ("out", true) => "outColor",
                        ("out", false) => "outAlpha",
                        ("r", _) => "outColorR",
                        ("g", _) => "outColorG",
                        ("b", _) => "outColorB",
                        ("a", _) => "outAlpha",
                        (o, _) => o,
                    };
                    if let Err(e) = connect(c, &format!("{from}.{plug}"), &format!("{node_name_made}.{attr}")) {
                        c.warnings.push(format!("{}: {e}", a.path()));
                    }
                }
            }
            continue;
        }
        if let Ok(Some(asset)) = a.get_at::<AssetPath>(at(None)) {
            let path = crate::mesh_read::asset_on_disk(asset.resolved_path().unwrap_or(asset.asset_path()));
            set_attr(&mut c.s.graph, id, &attr, PlugValue::String(path));
        } else if let Some(v) = crate::import::value_to_plug(&a) {
            set_attr(&mut c.s.graph, id, &attr, v);
        }
    }
    Ok(Some(node_name_made))
}

/// The options' background, as the reference renderer's USD writes it: a RenderSettings (or, from older writers, an ArnoldOptions) prim
/// whose arnold:global:background names an ArnoldNodeGraph, whose outputs:background reads the shader. That shader is
/// made and connected to defaultHaroldRenderOptions.background, as the reference connects it.
pub fn read_background(c: &mut Ctx) -> Result<(), String> {
    let mut found = None;
    let mut todo: Vec<Prim> = c.stage.root_prims().unwrap_or_default().iter().filter_map(|n| c.stage.prim(format!("/{}", n.as_str()).as_str()).ok()).collect();
    while let Some(p) = todo.pop() {
        let ty = p.type_name().ok().flatten().map(|t| t.as_str().to_string()).unwrap_or_default();
        if matches!(ty.as_str(), "RenderSettings" | "ArnoldOptions") {
            for name in ["arnold:global:background", "arnold:background", "background"] {
                let a = p.attribute(name);
                let target = a.get_at::<String>(at(None)).ok().flatten().or_else(|| a.connections().ok().and_then(|t| t.first().map(|x| x.prim_path().as_str().to_string())));
                if let Some(t) = target.filter(|t| !t.is_empty()) {
                    found = Some(t);
                    break;
                }
            }
            if found.is_some() {
                break;
            }
        }
        todo.extend(p.children().unwrap_or_default());
    }
    let Some(target) = found else { return Ok(()) };
    let Ok(mut prim) = c.stage.prim(target.as_str()) else { return Ok(()) };
    if !prim.is_valid().unwrap_or(false) {
        return Ok(());
    }
    if prim.type_name().ok().flatten().is_some_and(|t| t.as_str() == "ArnoldNodeGraph") {
        let Some((sh, _)) = source_of(c, &prim.attribute("outputs:background")) else { return Ok(()) };
        prim = sh;
    }
    let Some(node) = ai_node(c, &prim)? else { return Ok(()) };
    c.s.graph.without_undo(aztek_scene::harold_nodes::make_defaults);
    connect(c, &format!("{node}.outColor"), "defaultHaroldRenderOptions.background")
}

/// The material a prim is bound to, inherited down namespace.
fn bound_material(prim: &Prim) -> Option<sdf::Path> {
    let mut p = Some(prim.clone());
    while let Some(q) = p {
        if let Ok(t) = q.relationship("material:binding").targets() {
            if let Some(first) = t.first() {
                return Some(first.clone());
            }
        }
        p = q.parent();
    }
    None
}

/// `shape.f[a:b]` strings for a sorted list of faces.
/// `sets -e -forceElement sg` on a shape or some of its faces, given by id: naming a shape and finding it again by
/// that name walks every node of the same short name, which in a set of thousands of props named alike grew with
/// the square of their count.
fn assign(c: &mut Ctx, shape: NodeId, faces: Option<Vec<u32>>, sg: &str) -> Result<(), String> {
    let g = &mut c.s.graph;
    let Some(group) = g.find(sg).map_err(|e| e.to_string())? else { return Err(format!("no shading group {sg}")) };
    let member = match faces {
        None => Member::object(shape),
        Some(mut ids) => {
            ids.sort_unstable();
            ids.dedup();
            Member { node: shape, kind: ComponentMode::Face, ids, plug: None }
        }
    };
    shading::assign(g, group, &[member]).map_err(|e| e.to_string())
}

pub fn read_all(c: &mut Ctx) -> Result<(), String> {
    read_background(c)?;
    let mut meshes: Vec<(String, NodeId, Vec<u32>)> = c.meshes.iter().map(|(k, v)| (k.clone(), v.0, v.1.clone())).collect();
    meshes.sort_by(|a, b| a.0.cmp(&b.0));
    for (path, shape, face_map) in meshes {
        let prim = c.stage.prim(path.as_str()).map_err(|e| e.to_string())?;
        if let Some(m) = bound_material(&prim) {
            if let Some(sg) = group_for(c, &m)? {
                if sg != shading::INITIAL_SG {
                    assign(c, shape, None, &sg)?;
                }
            }
        } else if let Some(col) = constant_display_color(&prim) {
            let sg = display_group(c, col)?;
            assign(c, shape, None, &sg)?;
        }
        for k in prim.children().unwrap_or_default() {
            if k.type_name().ok().flatten().is_none_or(|t| t.as_str() != "GeomSubset") {
                continue;
            }
            if k.attribute("familyName").get::<Token>().ok().flatten().is_some_and(|t| t.as_str() != "materialBind") {
                continue;
            }
            let Some(m) = bound_material_on(&k) else { continue };
            let Some(sg) = group_for(c, &m)? else { continue };
            let ids = get_vec::<i32>(&k.attribute("indices"), None).unwrap_or_default();
            let faces: Vec<u32> = ids
                .iter()
                .filter_map(|&i| {
                    let f = *face_map.get(i.max(0) as usize)?;
                    (f != INVALID).then_some(f)
                })
                .collect();
            if !faces.is_empty() {
                assign(c, shape, Some(faces), &sg)?;
            }
        }
    }
    Ok(())
}

fn bound_material_on(k: &Prim) -> Option<sdf::Path> {
    k.relationship("material:binding").targets().ok().and_then(|t| t.first().cloned())
}

/// A lambert for prims with a display colour and no material; prims of one colour share it.
fn display_group(c: &mut Ctx, col: [f32; 3]) -> Result<String, String> {
    let key = col.map(f32::to_bits);
    if let Some(g) = c.display_groups.get(&key) {
        return Ok(g.clone());
    }
    let made = c.s.run("shadingNode", json!({"args": ["lambert"], "asShader": true, "name": "displayColorMat"})).map_err(|e| e.to_string())?;
    let shader = result_name(&made);
    let sn = find(c, &shader).ok_or("no shader")?;
    set_attr(&mut c.s.graph, sn, "color", PlugValue::Vec3(DVec3::new(col[0] as f64, col[1] as f64, col[2] as f64)));
    let sg = make_group(c, &format!("{shader}SG"))?;
    connect(c, &format!("{shader}.outColor"), &format!("{sg}.surfaceShader"))?;
    c.display_groups.insert(key, sg.clone());
    Ok(sg)
}
