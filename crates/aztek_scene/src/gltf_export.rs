//! glTF 2.0 export: `.gltf` (JSON, its buffer inside it or in a sibling `.bin`, images relative or copied beside it)
//! or `.glb` (one binary file with its buffer and images inside).
//!
//! What goes out: the transform hierarchy of the objects asked for, including selected transform-only nodes,
//! intermediates and the cameras and punctual lights under them (perspective/orthographic optics and clipping,
//! `KHR_lights_punctual` colour, intensity, range and cone angles, node extras and `KHR_node_visibility`), their meshes
//! as they stand (deformed, triangulated,
//! split along hard edges, UV seams and tangent differences), normals, tangents (stored imported tangents when valid,
//! otherwise MikkTSpace tangents computed from the first exported UV set), every UV set, vertex colours, and each
//! shading group's material as metallic-roughness: base colour factor and texture, packed metallic-roughness B/G
//! texture and factors, tangent-space normal texture and scale, occlusion attribute texture and strength, emissive
//! factor/texture and `KHR_materials_emissive_strength`, alpha OPAQUE/MASK/BLEND with cutoff, double-sidedness from
//! the shape, `KHR_texture_transform` including rotation, `KHR_materials_unlit` and the clearcoat, transmission, IOR,
//! specular, sheen and anisotropy extensions. Also skins: the joints as nodes, each bound mesh in its bind pose with
//! every weight of every point (normalized, in sets of four, as painted), the joints' inverse bind matrices and the
//! skin's skeleton root. A point with more than four influences is kept in `JOINTS_1`/`WEIGHTS_1` and later sets and
//! noted, since many readers only read the first set. Lengths go from centimetres to metres.
//!
//! The format is Y up. A Z-up scene is written Y up by changing the basis of everything in it (each node's matrix,
//! the points, the normals, the bind matrices), so no node carries a turn the scene did not have: a point at Z 2 goes
//! out at Y 2. `-upAxis z` writes Z up instead, which for a Z-up scene is the data as it is.
//!
//! Blend shapes go out as morph targets: each target's full-weight deltas (times its per point weights), named in the
//! mesh's `extras.targetNames`, with the weights as they stand; the mesh goes out with every target at nothing. Each
//! target writes its `POSITION` deltas, plus `NORMAL` and `TANGENT` deltas when the base mesh has them: stored imported
//! deltas when a target came from glTF, otherwise computed relative to the base normals and tangents from the deformed
//! target shape. Targets follow the blend shapes' history order and each blend shape's target index order. In-betweens
//! are left out and noted for each target that has them. `-animation` samples every exported node's translate, rotate
//! and scale and every morph weight once a frame with LINEAR samplers, writing the channels that change: scheduled
//! character clips on the exported objects (including disabled takes) become one named glTF animation each over each
//! clip's range (cycles and scale included), while a scene without such clips samples `-startTime` to `-endTime` as
//! "Take 001". Source curve
//! interpolation and STEP/CUBICSPLINE keys are evaluated through the scene and resampled once a frame; explicit
//! `-startTime`/`-endTime` also clips clip export to that range. `-materials`, `-skins` and `-blendShapes` off leave
//! those out. Unrelated empty branches and non-mesh shapes are left out, unsupported light types are not written, and
//! unsupported attributes or lossy material mappings are reported once each in the result's `notes`. The format's
//! `KHR_lights_punctual` goes in `extensionsUsed` only when lights are written, and `KHR_node_visibility` only when a
//! node is hidden. `-quantize` writes `KHR_mesh_quantization` attributes with quantized bounds and node or skin
//! dequantization transforms, and WebP image files are written as `EXT_texture_webp` textures; both extensions go in
//! `extensionsUsed` and `extensionsRequired` only when actually used. Draco, meshopt and KTX2/Basis compression are
//! not emitted.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use aztek_geo::render_mesh::{build_render_mesh, RenderMeshOptions};
use aztek_ops::{fail, ArgType, CmdResult, CommandDef, Commands, FlagDef};
use glam::{DMat4, DQuat, DVec3};
use serde_json::{json, Map, Value};

use crate::graph::Graph;
use crate::plug::{NodeId, PlugRef, PlugValue, NO_NODE};
use crate::gltf_import::{
    ATTR_CAMERA_EXTRAS, ATTR_CAMERA_NAME, ATTR_FAR_CLIP_INFINITE, ATTR_LIGHT_EXTRAS, ATTR_LIGHT_NAME, ATTR_LIGHT_RANGE,
    ATTR_NODE_EXTRAS, LIGHTS_EXTENSION, QUANTIZATION_EXTENSION, VISIBILITY_EXTENSION, WEBP_EXTENSION,
};
use crate::session::Session;
use crate::transform::Transform;

/// Centimetres to metres.
const SCALE: f64 = 0.01;

const BYTE: u32 = 5120;
const SHORT: u32 = 5122;
const FLOAT: u32 = 5126;
const UINT: u32 = 5125;
const USHORT: u32 = 5123;
const ARRAY_BUFFER: u32 = 34962;
const ELEMENT_ARRAY_BUFFER: u32 = 34963;

/// What exportGltf writes besides the meshes and hierarchy.
#[derive(Clone, Debug)]
pub struct Options {
    pub up_z: bool,
    pub materials: bool,
    pub skins: bool,
    pub blend_shapes: bool,
    /// A .gltf buffer goes in a sibling .bin file instead of the embedded data URI.
    pub separate_buffer: bool,
    /// The first and last frame to sample, when animation goes out.
    pub animation: Option<(f64, f64)>,
    /// Whether -startTime or -endTime was given: then clips are clipped to that range too.
    pub animation_range_explicit: bool,
    /// Quantize vertex attributes with KHR_mesh_quantization.
    pub quantize: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            up_z: false,
            materials: true,
            skins: true,
            blend_shapes: true,
            separate_buffer: false,
            animation: None,
            animation_range_explicit: false,
            quantize: false,
        }
    }
}

/// A morph target's weight as the scene holds it: blendShape node and target index, and the envelope it is under.
#[derive(Clone)]
struct MorphWeight {
    blend: NodeId,
    index: i32,
}

#[derive(Default)]
struct Doc {
    opts: Option<Options>,
    /// Each glTF node carrying a mesh with morph targets, and where its weights come from.
    morphed: Vec<(usize, Vec<MorphWeight>)>,
    /// Transforms written with their world matrix: the tops of what is exported.
    tops: HashSet<NodeId>,
    animations: Vec<Value>,
    bin: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
    meshes: Vec<Value>,
    materials: Vec<Value>,
    textures: Vec<Value>,
    images: Vec<Value>,
    samplers: Vec<Value>,
    nodes: Vec<Value>,
    cameras: Vec<Value>,
    lights: Vec<Value>,
    extensions: Vec<&'static str>,
    extensions_required: Vec<&'static str>,
    skins: Vec<Value>,
    /// From the scene's axes to the file's: identity when both have the same up axis.
    basis: DMat4,
    /// Transforms written though no mesh is under them: the joints skins use, and what is above them.
    needed: HashSet<NodeId>,
    /// Transforms the caller named or selected, which are written even with nothing under them.
    explicit: HashSet<NodeId>,
    /// The glTF node of each transform written.
    node_of: HashMap<NodeId, usize>,
    /// Local and world matrices with every scheduled clip disabled, for static node transforms the clips do not own.
    rest_tf: HashMap<NodeId, (DMat4, DMat4)>,
    /// (glTF node carrying the mesh, skinCluster) for each bound mesh written with weights.
    bound: Vec<(usize, NodeId)>,
    /// The morph weights of the mesh just written, for the node that carries it.
    pending_morph: Vec<MorphWeight>,
    material_of: HashMap<NodeId, usize>,
    image_of: HashMap<String, Option<usize>>,
    texture_of: HashMap<(usize, usize), usize>,
    /// Exported mesh UV set names to their TEXCOORD indices, for material file nodes naming a set.
    uv_sets: HashMap<String, usize>,
    /// Image indices written as WebP, whose texture entries need EXT_texture_webp.
    webp_images: HashSet<usize>,
    /// Local dequantization matrices of quantized non-skinned mesh nodes, for their animation samples.
    dequant_node: HashMap<usize, DMat4>,
    /// Local dequantization matrices of quantized skinned mesh nodes, folded into their inverse bind matrices.
    dequant_skin: HashMap<usize, DMat4>,
    notes: Vec<String>,
}

impl Doc {
    fn view(&mut self, bytes: &[u8], target: Option<u32>) -> usize {
        self.view_with_stride(bytes, target, None)
    }

    fn view_with_stride(&mut self, bytes: &[u8], target: Option<u32>, stride: Option<usize>) -> usize {
        while self.bin.len() % 4 != 0 {
            self.bin.push(0);
        }
        let mut v = json!({"buffer": 0, "byteOffset": self.bin.len(), "byteLength": bytes.len()});
        if let Some(t) = target {
            v["target"] = json!(t);
        }
        if let Some(s) = stride {
            v["byteStride"] = json!(s);
        }
        self.bin.extend_from_slice(bytes);
        self.views.push(v);
        self.views.len() - 1
    }

    fn floats(&mut self, data: &[f32], width: usize, kind: &str, bounds: bool) -> usize {
        self.floats_in(data, width, kind, bounds, Some(ARRAY_BUFFER))
    }

    fn floats_in(&mut self, data: &[f32], width: usize, kind: &str, bounds: bool, target: Option<u32>) -> usize {
        let bytes: Vec<u8> = data.iter().flat_map(|f| f.to_le_bytes()).collect();
        let view = self.view(&bytes, target);
        let mut a = json!({"bufferView": view, "componentType": FLOAT, "count": data.len() / width, "type": kind});
        if bounds {
            let (mut lo, mut hi) = (vec![f32::MAX; width], vec![f32::MIN; width]);
            for row in data.chunks(width) {
                for (k, v) in row.iter().enumerate() {
                    lo[k] = lo[k].min(*v);
                    hi[k] = hi[k].max(*v);
                }
            }
            a["min"] = json!(lo);
            a["max"] = json!(hi);
        }
        self.accessors.push(a);
        self.accessors.len() - 1
    }

    /// A matrix of the scene's, in the file's axes and metres.
    fn matrix(&self, m: DMat4) -> DMat4 {
        let mut out = self.basis * m * self.basis.inverse();
        out.w_axis = (out.w_axis.truncate() * SCALE).extend(1.0);
        out
    }

    /// Data that isn't a vertex attribute: no buffer target.
    fn matrices(&mut self, data: &[DMat4]) -> usize {
        let bytes: Vec<u8> = data.iter().flat_map(|m| m.to_cols_array()).flat_map(|f| (f as f32).to_le_bytes()).collect();
        let view = self.view(&bytes, None);
        self.accessors.push(json!({"bufferView": view, "componentType": FLOAT, "count": data.len(), "type": "MAT4"}));
        self.accessors.len() - 1
    }

    fn joints(&mut self, data: &[[u16; 4]]) -> usize {
        let bytes: Vec<u8> = data.iter().flatten().flat_map(|i| i.to_le_bytes()).collect();
        let view = self.view(&bytes, Some(ARRAY_BUFFER));
        self.accessors.push(json!({"bufferView": view, "componentType": USHORT, "count": data.len(), "type": "VEC4"}));
        self.accessors.len() - 1
    }

    fn indices(&mut self, data: &[u32]) -> usize {
        let bytes: Vec<u8> = data.iter().flat_map(|i| i.to_le_bytes()).collect();
        let view = self.view(&bytes, Some(ELEMENT_ARRAY_BUFFER));
        self.accessors.push(json!({"bufferView": view, "componentType": UINT, "count": data.len(), "type": "SCALAR"}));
        self.accessors.len() - 1
    }

    /// Normalized unsigned short VEC3 positions: 8 bytes a vertex (6 bytes and 2 padding), with raw quantized bounds.
    fn quantized_positions(&mut self, rows: &[[u16; 3]], min: [u16; 3], max: [u16; 3]) -> usize {
        let mut bytes = Vec::with_capacity(rows.len() * 8);
        for row in rows {
            for v in row {
                bytes.extend_from_slice(&v.to_le_bytes());
            }
            bytes.extend_from_slice(&[0, 0]);
        }
        let view = self.view_with_stride(&bytes, Some(ARRAY_BUFFER), Some(8));
        self.accessors.push(json!({
            "bufferView": view,
            "componentType": USHORT,
            "normalized": true,
            "count": rows.len(),
            "type": "VEC3",
            "min": min,
            "max": max,
        }));
        self.accessors.len() - 1
    }

    /// Normalized byte VEC3 normals: 4 bytes a vertex (3 bytes and 1 padding).
    fn quantized_normals(&mut self, rows: &[[i8; 3]]) -> usize {
        let mut bytes = Vec::with_capacity(rows.len() * 4);
        for row in rows {
            for v in row {
                bytes.push(*v as u8);
            }
            bytes.push(0);
        }
        let view = self.view_with_stride(&bytes, Some(ARRAY_BUFFER), Some(4));
        self.accessors.push(json!({
            "bufferView": view,
            "componentType": BYTE,
            "normalized": true,
            "count": rows.len(),
            "type": "VEC3",
        }));
        self.accessors.len() - 1
    }

    /// Normalized byte VEC4 tangents: 4 bytes a vertex.
    fn quantized_tangents(&mut self, rows: &[[i8; 4]]) -> usize {
        let bytes: Vec<u8> = rows.iter().flatten().map(|v| *v as u8).collect();
        let view = self.view_with_stride(&bytes, Some(ARRAY_BUFFER), Some(4));
        self.accessors.push(json!({
            "bufferView": view,
            "componentType": BYTE,
            "normalized": true,
            "count": rows.len(),
            "type": "VEC4",
        }));
        self.accessors.len() - 1
    }

    /// Normalized unsigned short VEC2 texture coordinates: 4 bytes a vertex.
    fn quantized_uvs_u16(&mut self, rows: &[[u16; 2]]) -> usize {
        let bytes: Vec<u8> = rows.iter().flat_map(|row| row.iter().flat_map(|v| v.to_le_bytes())).collect();
        let view = self.view_with_stride(&bytes, Some(ARRAY_BUFFER), Some(4));
        self.accessors.push(json!({
            "bufferView": view,
            "componentType": USHORT,
            "normalized": true,
            "count": rows.len(),
            "type": "VEC2",
        }));
        self.accessors.len() - 1
    }

    /// Normalized signed short VEC2 texture coordinates: 4 bytes a vertex.
    fn quantized_uvs_i16(&mut self, rows: &[[i16; 2]]) -> usize {
        let bytes: Vec<u8> = rows.iter().flat_map(|row| row.iter().flat_map(|v| v.to_le_bytes())).collect();
        let view = self.view_with_stride(&bytes, Some(ARRAY_BUFFER), Some(4));
        self.accessors.push(json!({
            "bufferView": view,
            "componentType": SHORT,
            "normalized": true,
            "count": rows.len(),
            "type": "VEC2",
        }));
        self.accessors.len() - 1
    }

    fn opts(&self) -> Options {
        self.opts.clone().unwrap_or_default()
    }

    fn uses(&mut self, extension: &'static str) {
        if !self.extensions.contains(&extension) {
            self.extensions.push(extension);
        }
    }

    fn requires(&mut self, extension: &'static str) {
        self.uses(extension);
        if !self.extensions_required.contains(&extension) {
            self.extensions_required.push(extension);
        }
    }

    /// Adds a note once, in the order first raised.
    fn note(&mut self, text: impl Into<String>) {
        let text = text.into();
        if !self.notes.contains(&text) {
            self.notes.push(text);
        }
    }
}

fn base64(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    out
}

fn absolute_normal(p: &Path) -> PathBuf {
    let full = if p.is_absolute() {
        p.to_path_buf()
    } else {
        std::env::current_dir().unwrap_or_default().join(p)
    };
    aztek_core::paths::normalize(&full)
}

fn encode_uri_path(path: &Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    let mut out = String::new();
    for b in text.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// The image's path relative to the export folder when it is under it.
fn relative_inside(path: &Path, dir: &Path) -> Option<PathBuf> {
    let (path, dir) = (absolute_normal(path), absolute_normal(dir));
    let rel = path.strip_prefix(&dir).ok()?;
    if rel.as_os_str().is_empty() || rel.components().any(|c| matches!(c, std::path::Component::ParentDir | std::path::Component::RootDir | std::path::Component::Prefix(_))) {
        return None;
    }
    Some(rel.to_path_buf())
}

/// A portable URI for an image outside the export folder: the bytes go beside the .gltf under a collision-free name.
fn portable_image_uri(doc: &mut Doc, source: &Path, bytes: &[u8], out_dir: &Path) -> Option<String> {
    if let Some(rel) = relative_inside(source, out_dir) {
        return Some(encode_uri_path(&rel));
    }
    let file_name = source.file_name().map(|n| n.to_string_lossy().into_owned()).filter(|n| !n.is_empty()).unwrap_or_else(|| "image.png".into());
    let parsed = Path::new(&file_name);
    let stem = parsed.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "image".into());
    let ext = parsed.extension().map(|e| e.to_string_lossy().into_owned());
    let mut chosen = file_name;
    let mut n = 1usize;
    loop {
        let dest = out_dir.join(&chosen);
        if !dest.exists() {
            if std::fs::write(&dest, bytes).is_err() {
                doc.note(format!("{}: could not be copied beside the glTF, so it was left off its material", source.display()));
                return None;
            }
            break;
        }
        if std::fs::read(&dest).ok().as_deref() == Some(bytes) {
            break;
        }
        n += 1;
        chosen = match &ext {
            Some(e) => format!("{stem}_{n}.{e}"),
            None => format!("{stem}_{n}"),
        };
    }
    Some(encode_uri_path(Path::new(&chosen)))
}

fn image_entry(doc: &mut Doc, path: &Path, out_dir: &Path, embed: bool) -> Option<usize> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(_) => {
            doc.note(format!("{}: could not be read", path.display()));
            return None;
        }
    };
    let (mime, webp) = if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        ("image/png", false)
    } else if bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF {
        ("image/jpeg", false)
    } else if crate::gltf_import::is_webp_content(&bytes) {
        ("image/webp", true)
    } else {
        doc.note(format!("{}: not PNG, JPEG or WebP, so left off its material", path.display()));
        return None;
    };
    let index = if embed {
        let view = doc.view(&bytes, None);
        let name = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        doc.images.push(json!({"bufferView": view, "mimeType": mime, "name": name}));
        doc.images.len() - 1
    } else {
        let uri = portable_image_uri(doc, path, &bytes, out_dir)?;
        doc.images.push(json!({"uri": uri}));
        doc.images.len() - 1
    };
    if webp {
        doc.webp_images.insert(index);
    }
    Some(index)
}

/// The index of the texture for an image file. None when the format can't hold it: glTF takes PNG, JPEG and WebP
/// (WebP through `EXT_texture_webp`).
fn texture(doc: &mut Doc, t: &crate::shading::TextureRef, out_dir: &Path, embed: bool) -> Option<usize> {
    let path = PathBuf::from(t.resolved.clone()?);
    let key = aztek_core::paths::to_utf8(&absolute_normal(&path));
    let image = match doc.image_of.get(&key) {
        Some(i) => *i,
        None => {
            let made = image_entry(doc, &path, out_dir, embed);
            doc.image_of.insert(key, made);
            made
        }
    }?;
    // 10497 repeat, 33648 mirrored repeat, 33071 clamp to edge.
    let wrap = |k: usize| if t.mirror[k] { 33648 } else if t.wrap[k] { 10497 } else { 33071 };
    let sampler = json!({"magFilter": 9729, "minFilter": 9987, "wrapS": wrap(0), "wrapT": wrap(1)});
    let s = doc.samplers.iter().position(|x| *x == sampler).unwrap_or_else(|| {
        doc.samplers.push(sampler);
        doc.samplers.len() - 1
    });
    if let Some(&index) = doc.texture_of.get(&(image, s)) {
        return Some(index);
    }
    if doc.webp_images.contains(&image) {
        // WebP is emitted without a PNG/JPEG fallback, so EXT_texture_webp is required.
        doc.requires(WEBP_EXTENSION);
        doc.textures.push(json!({"sampler": s, "extensions": {WEBP_EXTENSION: {"source": image}}}));
    } else {
        doc.textures.push(json!({"source": image, "sampler": s}));
    }
    let index = doc.textures.len() - 1;
    doc.texture_of.insert((image, s), index);
    Some(index)
}

/// The material attributes the glTF material reads as colour and transparency, as `draw_material` names them.
fn material_texture_attrs(ty: &str) -> (&'static str, &'static str) {
    match ty {
        "surfaceShader" => ("outColor", "outTransparency"),
        "standardSurface" => ("baseColor", "opacity"),
        "aiStandardSurface" => ("base_color", "opacity"),
        "openPBRSurface" => ("baseColor", ""),
        "shadingMap" => ("shadingMapColor", ""),
        _ => ("color", "transparency"),
    }
}

const CH_R: u8 = 0;
const CH_G: u8 = 1;
const CH_B: u8 = 2;
const CH_A: u8 = 3;
const CH_RGB: u8 = 4;

fn channel_name(ch: u8) -> &'static str {
    match ch {
        CH_R => "R",
        CH_G => "G",
        CH_B => "B",
        CH_A => "A",
        _ => "RGB",
    }
}

#[derive(Clone, Debug)]
enum ScalarTrace {
    Const(f64),
    Map { file: NodeId, channel: u8, factor: f64 },
    Lossy { value: f64, note: Option<String> },
}

#[derive(Clone, Debug)]
enum ColorTrace {
    Const([f64; 3]),
    Map { file: NodeId, factor: [f64; 3] },
    Lossy { value: [f64; 3], note: Option<String> },
}

fn file_output(g: &Graph, src: PlugRef) -> Option<(NodeId, u8)> {
    let n = g.node(src.node)?;
    if !(n.ty().is_a("file") || n.ty().name == "aiImage") {
        return None;
    }
    let attr = g.attr(&src);
    if src.component >= 0 {
        return match attr.name.as_str() {
            "outColor" | "outTransparency" => Some((src.node, src.component.clamp(0, 2) as u8)),
            _ => None,
        };
    }
    match attr.name.as_str() {
        "outColor" => Some((src.node, CH_RGB)),
        "outAlpha" => Some((src.node, CH_A)),
        "outTransparency" => Some((src.node, CH_A)),
        _ => None,
    }
}

fn source_plug(g: &Graph, id: NodeId, name: &str) -> Option<PlugRef> {
    let i = g.node(id)?.ty().attr_index(name)? as i32;
    g.source(&PlugRef::new(id, i))
}

fn trace_scalar_source(g: &mut Graph, src: PlugRef, depth: usize) -> ScalarTrace {
    if depth > 8 {
        return ScalarTrace::Lossy { value: 0.0, note: Some("texture network is nested too deeply".into()) };
    }
    if let Some((file, ch)) = file_output(g, src) {
        if ch == CH_RGB {
            return ScalarTrace::Lossy { value: 0.0, note: Some("whole colour feeds a scalar input".into()) };
        }
        return ScalarTrace::Map { file, channel: ch, factor: 1.0 };
    }
    let Some(n) = g.node(src.node) else { return ScalarTrace::Lossy { value: 0.0, note: None } };
    let ty = n.ty().name.clone();
    if ty == "multiplyDivide" {
        let op = crate::shading::value_f(g, src.node, "operation").unwrap_or(1.0);
        if (op - 1.0).abs() > 1e-9 {
            return ScalarTrace::Lossy { value: 0.0, note: Some("multiplyDivide operation is not multiply".into()) };
        }
        let out_k = if src.component >= 0 { src.component.clamp(0, 2) as usize } else { 0 };
        let factor_vec = crate::shading::value_v(g, src.node, "input2").map(|v| [v.x, v.y, v.z]).unwrap_or([1.0; 3]);
        let Some(i1) = g.node(src.node).and_then(|n| n.ty().attr_index("input1")).map(|i| i as i32) else {
            return ScalarTrace::Lossy { value: 0.0, note: None };
        };
        let whole = g.source(&PlugRef::new(src.node, i1));
        if let Some(s) = whole {
            let inner = if let Some((file, ch)) = file_output(g, s) {
                if ch == CH_RGB {
                    ScalarTrace::Map { file, channel: out_k as u8, factor: 1.0 }
                } else {
                    ScalarTrace::Map { file, channel: ch, factor: 1.0 }
                }
            } else {
                trace_scalar_source(g, s, depth + 1)
            };
            return match inner {
                ScalarTrace::Map { file, channel, factor } => ScalarTrace::Map { file, channel, factor: factor * factor_vec[out_k] },
                ScalarTrace::Const(v) => ScalarTrace::Const(v * factor_vec[out_k]),
                ScalarTrace::Lossy { value, note } => ScalarTrace::Lossy { value: value * factor_vec[out_k], note },
            };
        }
        if let Some(s) = g.source(&PlugRef::component(src.node, i1, out_k as i32)) {
            let inner = trace_scalar_source(g, s, depth + 1);
            return match inner {
                ScalarTrace::Map { file, channel, factor } => ScalarTrace::Map { file, channel, factor: factor * factor_vec[out_k] },
                ScalarTrace::Const(v) => ScalarTrace::Const(v * factor_vec[out_k]),
                ScalarTrace::Lossy { value, note } => ScalarTrace::Lossy { value: value * factor_vec[out_k], note },
            };
        }
        return ScalarTrace::Lossy { value: 0.0, note: Some("multiplyDivide has no texture input".into()) };
    }
    ScalarTrace::Lossy { value: 0.0, note: Some(format!("{ty} is not a texture channel")) }
}

fn trace_scalar(g: &mut Graph, id: NodeId, attr: &str, default: f64) -> ScalarTrace {
    let value = crate::shading::value_f(g, id, attr).unwrap_or(default);
    let Some(src) = source_plug(g, id, attr) else { return ScalarTrace::Const(value) };
    match trace_scalar_source(g, src, 0) {
        ScalarTrace::Const(v) => ScalarTrace::Const(v),
        ScalarTrace::Map { file, channel, factor } => ScalarTrace::Map { file, channel, factor },
        ScalarTrace::Lossy { note, .. } => ScalarTrace::Lossy { value, note },
    }
}

fn trace_color_source(g: &mut Graph, src: PlugRef, depth: usize) -> ColorTrace {
    if depth > 8 {
        return ColorTrace::Lossy { value: [0.0; 3], note: Some("texture network is nested too deeply".into()) };
    }
    if let Some((file, ch)) = file_output(g, src) {
        return if ch == CH_RGB {
            ColorTrace::Map { file, factor: [1.0, 1.0, 1.0] }
        } else {
            ColorTrace::Lossy { value: [0.0; 3], note: Some(format!("only the {} channel feeds a colour", channel_name(ch))) }
        };
    }
    let Some(n) = g.node(src.node) else { return ColorTrace::Lossy { value: [0.0; 3], note: None } };
    let ty = n.ty().name.clone();
    if ty == "multiplyDivide" {
        let op = crate::shading::value_f(g, src.node, "operation").unwrap_or(1.0);
        if (op - 1.0).abs() > 1e-9 {
            return ColorTrace::Lossy { value: [0.0; 3], note: Some("multiplyDivide operation is not multiply".into()) };
        }
        let factor = crate::shading::value_v(g, src.node, "input2").map(|v| [v.x, v.y, v.z]).unwrap_or([1.0; 3]);
        let Some(i1) = g.node(src.node).and_then(|n| n.ty().attr_index("input1")).map(|i| i as i32) else {
            return ColorTrace::Lossy { value: [0.0; 3], note: None };
        };
        if let Some(s) = g.source(&PlugRef::new(src.node, i1)) {
            if let Some((file, ch)) = file_output(g, s) {
                if ch == CH_RGB {
                    return ColorTrace::Map { file, factor };
                }
            }
            let inner = trace_color_source(g, s, depth + 1);
            return match inner {
                ColorTrace::Const(v) => ColorTrace::Const([v[0] * factor[0], v[1] * factor[1], v[2] * factor[2]]),
                ColorTrace::Map { file, factor: f } => ColorTrace::Map { file, factor: [f[0] * factor[0], f[1] * factor[1], f[2] * factor[2]] },
                ColorTrace::Lossy { value, note } => ColorTrace::Lossy { value, note },
            };
        }
    }
    ColorTrace::Lossy { value: [0.0; 3], note: Some(format!("{ty} is not a texture network")) }
}

fn trace_color(g: &mut Graph, id: NodeId, attr: &str, default: [f64; 3]) -> ColorTrace {
    let value = crate::shading::value_v(g, id, attr).map(|v| [v.x, v.y, v.z]).unwrap_or(default);
    if let Some(src) = source_plug(g, id, attr) {
        return match trace_color_source(g, src, 0) {
            ColorTrace::Const(v) => ColorTrace::Const(v),
            ColorTrace::Map { file, factor } => ColorTrace::Map { file, factor },
            ColorTrace::Lossy { note, .. } => ColorTrace::Lossy { value, note },
        };
    }
    // A colour driven component by component.
    let Some(i) = g.node(id).and_then(|n| n.ty().attr_index(attr)).map(|i| i as i32) else { return ColorTrace::Const(value) };
    let comps = std::array::from_fn::<Option<PlugRef>, 3, _>(|c| g.source(&PlugRef::component(id, i, c as i32)));
    if comps.iter().any(Option::is_some) {
        let first = comps[0].and_then(|s| file_output(g, s));
        if let Some((file, _)) = first {
            let mut ok = true;
            let mut seen = [false; 3];
            for (c, comp) in comps.iter().enumerate() {
                match comp.and_then(|s| file_output(g, s)) {
                    Some((f, ch)) if f == file && ch == c as u8 => seen[c] = true,
                    _ => ok = false,
                }
            }
            if ok && seen.iter().all(|b| *b) {
                return ColorTrace::Map { file, factor: [1.0, 1.0, 1.0] };
            }
        }
        return ColorTrace::Lossy { value, note: Some("colour is driven by per-channel textures".into()) };
    }
    ColorTrace::Const(value)
}

fn alpha_of_source(g: &mut Graph, src: PlugRef, depth: usize) -> Option<(NodeId, f64)> {
    if depth > 8 {
        return None;
    }
    if let Some((file, ch)) = file_output(g, src) {
        return (ch == CH_A && g.attr(&src).name == "outAlpha").then_some((file, 1.0));
    }
    let ty = g.node(src.node)?.ty().name.clone();
    match ty.as_str() {
        "reverse" => {
            let input = source_plug(g, src.node, "input")?;
            if let Some((file, ch)) = file_output(g, input) {
                return (ch == CH_A && g.attr(&input).name == "outTransparency").then_some((file, 1.0));
            }
            alpha_of_source(g, input, depth + 1)
        }
        "multiplyDivide" => {
            let op = crate::shading::value_f(g, src.node, "operation").unwrap_or(1.0);
            if (op - 1.0).abs() > 1e-9 {
                return None;
            }
            let out_k = if src.component >= 0 { src.component.clamp(0, 2) as usize } else { 0 };
            let factor = crate::shading::value_v(g, src.node, "input2").map(|v| [v.x, v.y, v.z]).unwrap_or([1.0; 3])[out_k];
            let i1 = g.node(src.node)?.ty().attr_index("input1")? as i32;
            let s = g.source(&PlugRef::new(src.node, i1)).or_else(|| g.source(&PlugRef::component(src.node, i1, out_k as i32)))?;
            alpha_of_source(g, s, depth + 1).map(|(file, f)| (file, f * factor))
        }
        _ => None,
    }
}

fn transparency_to_alpha(g: &mut Graph, src: PlugRef, depth: usize) -> Option<(NodeId, f64)> {
    if depth > 8 {
        return None;
    }
    if let Some((file, ch)) = file_output(g, src) {
        return (ch == CH_A && g.attr(&src).name == "outTransparency").then_some((file, 1.0));
    }
    let ty = g.node(src.node)?.ty().name.clone();
    if ty == "reverse" {
        let input = source_plug(g, src.node, "input")?;
        if let Some((file, ch)) = file_output(g, input) {
            if ch == CH_A && g.attr(&input).name == "outTransparency" {
                return Some((file, 1.0));
            }
        }
        return alpha_of_source(g, input, depth + 1);
    }
    None
}

fn attr_string(g: &mut Graph, id: NodeId, names: &[&str]) -> Option<String> {
    for name in names {
        let Some(i) = g.node(id).and_then(|n| n.ty().attr_index(name)).map(|i| i as i32) else { continue };
        if let Ok(crate::plug::PlugValue::String(s)) = g.value(&PlugRef::new(id, i)) {
            if !s.is_empty() {
                return Some(s);
            }
        }
    }
    None
}

/// Converts Aztek place2dTexture repeat, offset and rotation (radians) to glTF's top-origin affine transform.
fn aztek_to_gltf_transform(repeat: [f64; 2], offset: [f64; 2], rotation: f64) -> ([f64; 2], [f64; 2], f64) {
    let (sx, sy) = (repeat[0], repeat[1]);
    let (sin, cos) = rotation.sin_cos();
    // Aztek rotates counter-clockwise in a bottom-origin frame by -rotation: R_az = [[cos, sin], [-sin, cos]].
    let px = offset[0] - 0.5;
    let py = offset[1] + sy - 0.5;
    let ox = 0.5 + cos * px + sin * py;
    let oy = 0.5 + sin * px - cos * py;
    let tidy = |x: f64| if x.abs() < 1e-12 { 0.0 } else { x };
    ([sx, sy], [tidy(ox), tidy(oy)], rotation)
}

fn file_tex_coord(doc: &Doc, g: &mut Graph, file: NodeId) -> usize {
    if file == NO_NODE {
        return 0;
    }
    let Some(i) = g.node(file).and_then(|n| n.ty().attr_index("uvSet")).map(|i| i as i32) else { return 0 };
    let name = match g.value(&PlugRef::new(file, i)) {
        Ok(crate::plug::PlugValue::String(s)) => s,
        _ => return 0,
    };
    if name.is_empty() || name == "map1" {
        return 0;
    }
    if let Some(&slot) = doc.uv_sets.get(&name) {
        return slot;
    }
    if let Some(n) = name.strip_prefix("uvSet").and_then(|x| x.parse::<usize>().ok()) {
        return n;
    }
    0
}

fn texture_info(doc: &mut Doc, g: &mut Graph, t: &crate::shading::TextureRef, out_dir: &Path, embed: bool) -> Option<Value> {
    let index = texture(doc, t, out_dir, embed)?;
    let mut info = json!({"index": index});
    let tex_coord = file_tex_coord(doc, g, t.file);
    if tex_coord > 0 {
        info["texCoord"] = json!(tex_coord);
    }
    let scale = [t.repeat[0] as f64, t.repeat[1] as f64];
    let offset = [t.offset[0] as f64, t.offset[1] as f64];
    let rotation = t.rotate_uv as f64;
    if scale != [1.0, 1.0] || offset != [0.0, 0.0] || rotation.abs() > 1e-12 {
        let (scale, offset, rotation) = aztek_to_gltf_transform(scale, offset, rotation);
        let mut transform = json!({"scale": scale, "offset": offset});
        if rotation.abs() > 1e-12 {
            transform["rotation"] = json!(rotation);
        }
        info["extensions"] = json!({"KHR_texture_transform": transform});
        doc.uses("KHR_texture_transform");
    }
    Some(info)
}

fn scalar_channel(
    g: &mut Graph,
    mat: NodeId,
    attr: &str,
    default: f64,
    expected: u8,
    name: &str,
    notes: &mut Vec<String>,
) -> (f64, Option<(NodeId, f64)>) {
    match trace_scalar(g, mat, attr, default) {
        ScalarTrace::Const(v) => (v, None),
        ScalarTrace::Map { file, channel, factor } => {
            if channel == expected {
                (factor, Some((file, factor)))
            } else {
                let value = crate::shading::value_f(g, mat, attr).unwrap_or(default);
                notes.push(format!(
                    "{name}: its {attr} texture reads the {} channel, not {}, so no texture was written for it",
                    channel_name(channel),
                    channel_name(expected)
                ));
                (value, None)
            }
        }
        ScalarTrace::Lossy { value, note } => {
            if let Some(n) = note {
                notes.push(format!("{name}: {attr} texture not written ({n})"));
            }
            (value, None)
        }
    }
}

fn color_channel(
    g: &mut Graph,
    mat: NodeId,
    attr: &str,
    default: [f64; 3],
    name: &str,
    notes: &mut Vec<String>,
) -> ([f64; 3], Option<(NodeId, [f64; 3])>) {
    match trace_color(g, mat, attr, default) {
        ColorTrace::Const(v) => (v, None),
        ColorTrace::Map { file, factor } => (factor, Some((file, factor))),
        ColorTrace::Lossy { value, note } => {
            if let Some(n) = note {
                notes.push(format!("{name}: {attr} texture not written ({n})"));
            }
            (value, None)
        }
    }
}

fn normal_map(g: &mut Graph, mat: NodeId, attr: &str, name: &str, notes: &mut Vec<String>) -> Option<(NodeId, f64)> {
    let src = source_plug(g, mat, attr)?;
    let ty = g.node(src.node)?.ty().name.clone();
    match ty.as_str() {
        "bump2d" => {
            let interp = crate::shading::value_f(g, src.node, "bumpInterp").unwrap_or(0.0) as i64;
            if interp != 1 {
                notes.push(format!("{name}: its {attr} bump is not a tangent-space normal map, so no normal texture was written"));
                return None;
            }
            let scale = crate::shading::value_f(g, src.node, "bumpDepth").unwrap_or(1.0);
            let tr = trace_scalar(g, src.node, "bumpValue", 0.0);
            if let ScalarTrace::Map { file, .. } = tr {
                return Some((file, scale));
            }
            notes.push(format!("{name}: its {attr} normal map is not fed by an image texture, so no normal texture was written"));
            None
        }
        "aiNormalMap" => {
            let tangent = crate::shading::value_f(g, src.node, "tangentSpace").unwrap_or(1.0) != 0.0;
            if !tangent {
                notes.push(format!("{name}: its {attr} normal map is not tangent space, so no normal texture was written"));
                return None;
            }
            let scale = crate::shading::value_f(g, src.node, "strength").unwrap_or(1.0);
            match trace_color(g, src.node, "input", [0.5, 0.5, 1.0]) {
                ColorTrace::Map { file, .. } => Some((file, scale)),
                _ => {
                    notes.push(format!("{name}: its {attr} normal map is not fed by an image texture, so no normal texture was written"));
                    None
                }
            }
        }
        "bump3d" | "aiBump2d" => {
            notes.push(format!("{name}: its {attr} bump is a height map, not a tangent-space normal map, so no normal texture was written"));
            None
        }
        other => {
            notes.push(format!("{name}: its {attr} comes from a {other} node, so no normal texture was written"));
            None
        }
    }
}

/// Material inputs driven by a texture or a normal/bump utility that glTF export does not write.
fn texture_channels(g: &Graph, material: NodeId, handled: &[&str]) -> Vec<String> {
    let mut out = BTreeSet::new();
    for (dst, src) in g.connections() {
        if dst.node != material {
            continue;
        }
        let Some(node) = g.node(material) else { continue };
        let Some(attr) = node.ty().attrs.get(dst.attr as usize) else { continue };
        if handled.contains(&attr.name.as_str()) {
            continue;
        }
        let driver = g.node(src.node).is_some_and(|n| {
            crate::shading::is_texture_type(n.ty())
                || matches!(n.ty().name.as_str(), "bump2d" | "aiBump2d" | "aiNormalMap" | "displacementShader")
        });
        if driver {
            out.insert(attr.name.clone());
        }
    }
    out.into_iter().collect()
}

fn material(doc: &mut Doc, s: &mut Session, sg: NodeId, double_sided: bool, out_dir: &Path, embed: bool) -> Option<usize> {
    if let Some(i) = doc.material_of.get(&sg) {
        return Some(*i);
    }
    let (scene, project) = (s.scene_path.clone(), crate::shading::project_dir(s));
    let g = &mut s.graph;
    let d = crate::shading::draw_material(g, sg, scene.as_deref(), project.as_deref())?;
    let ty = g.node(d.material)?.ty().name.clone();
    let name = g.path(d.material);
    let mat = d.material;
    let unlit = d.unlit;
    let (color_attr, trans_attr) = material_texture_attrs(&ty);
    let mut notes: Vec<String> = Vec::new();

    // Base colour texture and factor from the material's base-colour input, kept separate from the renderer's
    // transmission-tinted preview colour. A multiplyDivide with a constant input2 carries the texture factor.
    let base_weight = match ty.as_str() {
        "standardSurface" | "aiStandardSurface" => crate::shading::value_f(g, mat, "base").unwrap_or(1.0),
        "openPBRSurface" => crate::shading::value_f(g, mat, "baseWeight").unwrap_or(1.0),
        _ => 1.0,
    };
    let base_trace = trace_color(g, mat, color_attr, [0.5, 0.5, 0.5]);
    let (base_rgb, base_file) = match base_trace {
        ColorTrace::Const(c) => ([c[0] * base_weight, c[1] * base_weight, c[2] * base_weight], None),
        ColorTrace::Map { file, factor } => {
            ([factor[0] * base_weight, factor[1] * base_weight, factor[2] * base_weight], Some(file))
        }
        ColorTrace::Lossy { value, note } => {
            let baked = d.color_map.as_ref().is_some_and(|t| t.baked.is_some());
            if baked {
                notes.push(format!("{name}: its colour comes from a texture network, so no colour texture was written"));
            } else if let Some(n) = note {
                notes.push(format!("{name}: its colour texture was not written ({n})"));
            }
            (value, None)
        }
    };
    if let Some(map) = &d.color_map {
        if map.resolved.is_none() {
            notes.push(format!("{name}: its colour texture could not be resolved, so it was left off"));
        }
    }

    // Alpha: imported graphs use a reverse node from outTransparency into opacity (or outTransparency for unlit).
    let alpha_mode_attr = attr_string(g, mat, &["gltfAlphaMode", "alphaMode"]);
    let mut alpha_map: Option<(NodeId, f64)> = None;
    let const_alpha;
    let mut alpha_note = false;
    if matches!(ty.as_str(), "standardSurface" | "aiStandardSurface") {
        const_alpha = crate::shading::value_v(g, mat, "opacity").map(|v| ((v.x + v.y + v.z) / 3.0).clamp(0.0, 1.0)).unwrap_or(1.0);
        if let Some(src) = source_plug(g, mat, "opacity") {
            if let Some((file, factor)) = alpha_of_source(g, src, 0) {
                alpha_map = Some((file, factor));
            } else if file_output(g, src).is_some() || g.node(src.node).is_some() {
                alpha_note = true;
            }
        }
    } else if ty == "surfaceShader" {
        let t = crate::shading::value_v(g, mat, "outTransparency").map(|v| (v.x + v.y + v.z) / 3.0).unwrap_or(0.0);
        const_alpha = (1.0 - t).clamp(0.0, 1.0);
        if let Some(src) = source_plug(g, mat, "outTransparency") {
            if let Some((file, factor)) = transparency_to_alpha(g, src, 0) {
                alpha_map = Some((file, factor));
            } else if file_output(g, src).is_some() || g.node(src.node).is_some() {
                alpha_note = true;
            }
        }
    } else {
        let t = crate::shading::value_v(g, mat, trans_attr).map(|v| (v.x + v.y + v.z) / 3.0).unwrap_or(0.0);
        const_alpha = (1.0 - t).clamp(0.0, 1.0);
        if let Some(src) = source_plug(g, mat, trans_attr) {
            if file_output(g, src).is_some() {
                alpha_note = true;
            }
        }
    }
    let alpha_on_base = match (base_file, alpha_map.as_ref().map(|x| x.0)) {
        (Some(a), Some(b)) if a == b => alpha_map.as_ref().map(|x| x.1),
        (None, _) => None,
        (Some(_), Some(_)) => {
            alpha_note = true;
            None
        }
        _ => None,
    };
    if alpha_note {
        notes.push(format!("{name}: its transparency texture is not written"));
    }
    let inferred_blend = alpha_on_base.is_some() || alpha_map.is_some();
    let alpha_mode = match alpha_mode_attr.as_deref() {
        Some("MASK") => "MASK",
        Some("BLEND") => "BLEND",
        Some("OPAQUE") => "OPAQUE",
        _ => {
            if inferred_blend || const_alpha < 0.999 {
                "BLEND"
            } else {
                "OPAQUE"
            }
        }
    };
    let alpha_cutoff = if alpha_mode == "MASK" {
        crate::shading::value_f(g, mat, "gltfAlphaCutoff")
            .or_else(|| crate::shading::value_f(g, mat, "alphaCutoff"))
            .unwrap_or(0.5)
            .clamp(0.0, 1.0)
    } else {
        0.5
    };
    let alpha = if alpha_mode == "OPAQUE" { 1.0 } else { alpha_on_base.unwrap_or(const_alpha) };
    let base = [base_rgb[0], base_rgb[1], base_rgb[2], alpha];

    let mut pbr = Map::new();
    if let Some(file) = base_file {
        if let Some(t) = crate::shading::file_texture_ref(g, file, scene.as_deref(), project.as_deref()) {
            if let Some(info) = texture_info(doc, g, &t, out_dir, embed) {
                pbr.insert("baseColorTexture".into(), info);
            }
        } else {
            notes.push(format!("{name}: its colour texture could not be resolved, so it was left off"));
        }
    }

    // Metallic/roughness factors and packed B/G texture channels.
    let (metal_attr, rough_attr, default_metal, default_rough) = match ty.as_str() {
        "standardSurface" => ("metalness", "specularRoughness", 0.0, 0.2),
        "aiStandardSurface" => ("metalness", "specular_roughness", 0.0, 0.2),
        "openPBRSurface" => ("baseMetalness", "specularRoughness", 0.0, 0.3),
        "lambert" | "surfaceShader" => ("", "", 0.0, 1.0),
        _ => ("", "", 0.0, 0.5),
    };
    let (metallic, metal_map, roughness, rough_map) = if metal_attr.is_empty() {
        (0.0, None, 1.0, None)
    } else {
        let (m, mm) = scalar_channel(g, mat, metal_attr, default_metal, CH_B, &name, &mut notes);
        let (r, rm) = scalar_channel(g, mat, rough_attr, default_rough, CH_G, &name, &mut notes);
        (m, mm, r, rm)
    };
    let mut mr_file: Option<(NodeId, Option<(NodeId, f64)>, Option<(NodeId, f64)>)> = None;
    match (&metal_map, &rough_map) {
        (Some((mf, _)), Some((rf, _))) if mf == rf => mr_file = Some((*mf, metal_map.clone(), rough_map.clone())),
        (Some((mf, _)), Some((rf, _))) => {
            notes.push(format!("{name}: its metalness and roughness use different textures, so only the metalness texture was written"));
            mr_file = Some((*mf, metal_map.clone(), None));
            let _ = rf;
        }
        (Some((mf, _)), None) => {
            notes.push(format!("{name}: only metalness has a texture; glTF's packed metallicRoughnessTexture also multiplies roughness"));
            mr_file = Some((*mf, metal_map.clone(), None));
        }
        (None, Some((rf, _))) => {
            notes.push(format!("{name}: only roughness has a texture; glTF's packed metallicRoughnessTexture also multiplies metalness"));
            mr_file = Some((*rf, None, rough_map.clone()));
        }
        (None, None) => {}
    }
    let metallic = metallic.clamp(0.0, 1.0);
    let roughness = roughness.clamp(0.0, 1.0);
    if let Some((file, _, _)) = mr_file {
        if let Some(t) = crate::shading::file_texture_ref(g, file, scene.as_deref(), project.as_deref()) {
            if let Some(info) = texture_info(doc, g, &t, out_dir, embed) {
                pbr.insert("metallicRoughnessTexture".into(), info);
            }
        }
    }
    pbr.insert("baseColorFactor".into(), json!(base));
    pbr.insert("metallicFactor".into(), json!(metallic));
    pbr.insert("roughnessFactor".into(), json!(roughness));

    let mut m = json!({"name": name, "pbrMetallicRoughness": pbr, "doubleSided": double_sided});
    if alpha_mode == "BLEND" {
        m["alphaMode"] = json!("BLEND");
    } else if alpha_mode == "MASK" {
        m["alphaMode"] = json!("MASK");
        m["alphaCutoff"] = json!(alpha_cutoff);
    }

    let mut ext = Map::new();
    if unlit {
        ext.insert("KHR_materials_unlit".into(), json!({}));
        doc.uses("KHR_materials_unlit");
    } else {
        // Normal map with scale and transform.
        if let Some((file, scale)) = normal_map(g, mat, "normalCamera", &name, &mut notes) {
            if let Some(t) = crate::shading::file_texture_ref(g, file, scene.as_deref(), project.as_deref()) {
                if let Some(mut info) = texture_info(doc, g, &t, out_dir, embed) {
                    if (scale - 1.0).abs() > 1e-9 {
                        info["scale"] = json!(scale);
                    }
                    m["normalTexture"] = info;
                }
            }
        }
        // Occlusion on the custom attribute.
        if let Some(occ_attr) = ["occlusion", "occlusionColor", "gltfOcclusion", "ambientOcclusion"].iter().find(|a| g.node(mat).and_then(|n| n.ty().attr_index(a)).is_some()) {
            match trace_color(g, mat, occ_attr, [1.0, 1.0, 1.0]) {
                ColorTrace::Map { file, factor } => {
                    if factor.iter().any(|x| (*x - 1.0).abs() > 1e-6) {
                        notes.push(format!("{name}: its occlusion colour gain is not written"));
                    }
                    if let Some(t) = crate::shading::file_texture_ref(g, file, scene.as_deref(), project.as_deref()) {
                        if let Some(mut info) = texture_info(doc, g, &t, out_dir, embed) {
                            let strength = crate::shading::value_f(g, mat, "gltfOcclusionStrength")
                                .or_else(|| crate::shading::value_f(g, mat, "occlusionStrength"))
                                .unwrap_or(1.0)
                                .clamp(0.0, 1.0);
                            if (strength - 1.0).abs() > 1e-9 {
                                info["strength"] = json!(strength);
                            }
                            m["occlusionTexture"] = info;
                        }
                    }
                }
                ColorTrace::Lossy { note, .. } => {
                    if let Some(n) = note {
                        notes.push(format!("{name}: its occlusion is not a file texture ({n})"));
                    }
                }
                ColorTrace::Const(_) => {}
            }
        }

        // Emission factor, texture and strength.
        let meta_strength = crate::shading::value_f(g, mat, "gltfEmissiveStrength");
        let (emission_weight, emission_color_trace) = match ty.as_str() {
            "standardSurface" => (
                crate::shading::value_f(g, mat, "emission").unwrap_or(0.0),
                Some(trace_color(g, mat, "emissionColor", [1.0, 1.0, 1.0])),
            ),
            "aiStandardSurface" => (
                crate::shading::value_f(g, mat, "emission").unwrap_or(0.0),
                Some(trace_color(g, mat, "emission_color", [1.0, 1.0, 1.0])),
            ),
            "openPBRSurface" => (
                crate::shading::value_f(g, mat, "emissionLuminance").unwrap_or(0.0),
                Some(trace_color(g, mat, "emissionColor", [1.0, 1.0, 1.0])),
            ),
            _ => (
                1.0,
                if g.node(mat).and_then(|n| n.ty().attr_index("incandescence")).is_some() {
                    Some(trace_color(g, mat, "incandescence", d.incandescence.map(|c| c as f64)))
                } else {
                    None
                },
            ),
        };
        let mut emit_file = None;
        let mut emit_factor;
        if let Some(tr) = emission_color_trace {
            match tr {
                ColorTrace::Const(c) => {
                    let product = [c[0] * emission_weight, c[1] * emission_weight, c[2] * emission_weight];
                    emit_factor = if meta_strength.is_some() && product.iter().any(|x| x.abs() > 1e-12) { c } else { product };
                }
                ColorTrace::Map { file, factor } => {
                    emit_file = Some(file);
                    emit_factor = if meta_strength.is_some() {
                        factor
                    } else {
                        [factor[0] * emission_weight, factor[1] * emission_weight, factor[2] * emission_weight]
                    };
                }
                ColorTrace::Lossy { value, note } => {
                    if let Some(n) = note {
                        notes.push(format!("{name}: its emission texture was not written ({n})"));
                    }
                    emit_factor = [value[0] * emission_weight, value[1] * emission_weight, value[2] * emission_weight];
                }
            }
            let mut emit_strength = if let Some(st) = meta_strength {
                st
            } else {
                let max = emit_factor.iter().fold(0.0f64, |a, x| a.max(*x));
                if max > 1.0 {
                    emit_factor = [emit_factor[0] / max, emit_factor[1] / max, emit_factor[2] / max];
                    max
                } else {
                    1.0
                }
            };
            if emit_file.is_none() && meta_strength.is_some() {
                emit_strength = meta_strength.unwrap_or(1.0);
            }
            if let Some(file) = emit_file {
                if let Some(t) = crate::shading::file_texture_ref(g, file, scene.as_deref(), project.as_deref()) {
                    if let Some(info) = texture_info(doc, g, &t, out_dir, embed) {
                        m["emissiveTexture"] = info;
                    }
                }
            }
            if emit_factor.iter().any(|x| x.abs() > 1e-12) || emit_file.is_some() {
                m["emissiveFactor"] = json!(emit_factor.iter().map(|x| x.clamp(0.0, 1.0)).collect::<Vec<f64>>());
                if (emit_strength - 1.0).abs() > 1e-9 {
                    ext.insert("KHR_materials_emissive_strength".into(), json!({"emissiveStrength": emit_strength}));
                    doc.uses("KHR_materials_emissive_strength");
                }
            }
        }

        // Standard surface extensions: clearcoat, transmission, IOR, specular, sheen, anisotropy.
        if ty == "standardSurface" || ty == "aiStandardSurface" {
            let snake = ty == "aiStandardSurface";
            let a = |camel: &'static str, sn: &'static str| if snake { sn } else { camel };
            // Clearcoat.
            let coat_attr = a("coat", "coat");
            let coat_r_attr = a("coatRoughness", "coat_roughness");
            let (coat, coat_map) = scalar_channel(g, mat, coat_attr, 0.0, CH_R, &name, &mut notes);
            let (coat_r, coat_r_map) = scalar_channel(g, mat, coat_r_attr, 0.1, CH_G, &name, &mut notes);
            let coat_normal = normal_map(g, mat, a("coatNormal", "coat_normal"), &name, &mut notes);
            {
                // The default standardSurface coatRoughness is 0.1 while clearcoat's default is 0; an imported
                // extension with roughness 0 is kept.
                let active = coat.abs() > 1e-12 || coat_map.is_some() || coat_r_map.is_some() || coat_normal.is_some() || (coat_r - 0.1).abs() > 1e-6;
                if active {
                    let mut cc = Map::new();
                    cc.insert("clearcoatFactor".into(), json!(coat.clamp(0.0, 1.0)));
                    if let Some((file, _)) = coat_map {
                        if let Some(t) = crate::shading::file_texture_ref(g, file, scene.as_deref(), project.as_deref()) {
                            if let Some(info) = texture_info(doc, g, &t, out_dir, embed) {
                                cc.insert("clearcoatTexture".into(), info);
                            }
                        }
                    }
                    cc.insert("clearcoatRoughnessFactor".into(), json!(coat_r.clamp(0.0, 1.0)));
                    if let Some((file, _)) = coat_r_map {
                        if let Some(t) = crate::shading::file_texture_ref(g, file, scene.as_deref(), project.as_deref()) {
                            if let Some(info) = texture_info(doc, g, &t, out_dir, embed) {
                                cc.insert("clearcoatRoughnessTexture".into(), info);
                            }
                        }
                    }
                    if let Some((file, scale)) = coat_normal {
                        if let Some(t) = crate::shading::file_texture_ref(g, file, scene.as_deref(), project.as_deref()) {
                            if let Some(mut info) = texture_info(doc, g, &t, out_dir, embed) {
                                if (scale - 1.0).abs() > 1e-9 {
                                    info["scale"] = json!(scale);
                                }
                                cc.insert("clearcoatNormalTexture".into(), info);
                            }
                        }
                    }
                    ext.insert("KHR_materials_clearcoat".into(), Value::Object(cc));
                    doc.uses("KHR_materials_clearcoat");
                }
            }
            // Transmission.
            let trans_attr = a("transmission", "transmission");
            let (trans, trans_map) = scalar_channel(g, mat, trans_attr, 0.0, CH_R, &name, &mut notes);
            if trans.abs() > 1e-12 || trans_map.is_some() {
                let mut tr = Map::new();
                tr.insert("transmissionFactor".into(), json!(trans.clamp(0.0, 1.0)));
                if let Some((file, _)) = trans_map {
                    if let Some(t) = crate::shading::file_texture_ref(g, file, scene.as_deref(), project.as_deref()) {
                        if let Some(info) = texture_info(doc, g, &t, out_dir, embed) {
                            tr.insert("transmissionTexture".into(), info);
                        }
                    }
                }
                ext.insert("KHR_materials_transmission".into(), Value::Object(tr));
                doc.uses("KHR_materials_transmission");
            }
            // IOR.
            let ior = crate::shading::value_f(g, mat, a("specularIOR", "specular_IOR")).unwrap_or(1.5);
            if (ior - 1.5).abs() > 1e-6 {
                ext.insert("KHR_materials_ior".into(), json!({"ior": ior}));
                doc.uses("KHR_materials_ior");
            }
            // Specular.
            let (sf, sf_map) = scalar_channel(g, mat, a("specular", "specular"), 1.0, CH_A, &name, &mut notes);
            let (sc, sc_map) = color_channel(g, mat, a("specularColor", "specular_color"), [1.0, 1.0, 1.0], &name, &mut notes);
            if (sf - 1.0).abs() > 1e-9 || sf_map.is_some() || sc_map.is_some() || (0..3).any(|k| (sc[k] - 1.0).abs() > 1e-9) {
                let mut sp = Map::new();
                sp.insert("specularFactor".into(), json!(sf.clamp(0.0, 1.0)));
                if let Some((file, _)) = sf_map {
                    if let Some(t) = crate::shading::file_texture_ref(g, file, scene.as_deref(), project.as_deref()) {
                        if let Some(info) = texture_info(doc, g, &t, out_dir, embed) {
                            sp.insert("specularTexture".into(), info);
                        }
                    }
                }
                sp.insert("specularColorFactor".into(), json!(sc));
                if let Some((file, _)) = sc_map {
                    if let Some(t) = crate::shading::file_texture_ref(g, file, scene.as_deref(), project.as_deref()) {
                        if let Some(info) = texture_info(doc, g, &t, out_dir, embed) {
                            sp.insert("specularColorTexture".into(), info);
                        }
                    }
                }
                ext.insert("KHR_materials_specular".into(), Value::Object(sp));
                doc.uses("KHR_materials_specular");
            }
            // Sheen.
            let sheen = crate::shading::value_f(g, mat, a("sheen", "sheen")).unwrap_or(0.0);
            let sheen_trace = trace_color(g, mat, a("sheenColor", "sheen_color"), [1.0, 1.0, 1.0]);
            let sheen_r_trace = trace_scalar(g, mat, a("sheenRoughness", "sheen_roughness"), 0.3);
            let (sheen_r, sheen_r_map) = match sheen_r_trace {
                ScalarTrace::Const(v) => (v, None),
                ScalarTrace::Map { file, channel, factor } if channel == CH_A => (factor, Some((file, factor))),
                ScalarTrace::Map { channel, .. } => {
                    notes.push(format!("{name}: its sheenRoughness texture reads the {} channel, not A, so no texture was written for it", channel_name(channel)));
                    (0.3, None)
                }
                ScalarTrace::Lossy { value, note } => {
                    if let Some(n) = note {
                        notes.push(format!("{name}: sheenRoughness texture not written ({n})"));
                    }
                    (value, None)
                }
            };
            let (sheen_factor, sheen_map) = match sheen_trace {
                ColorTrace::Const(c) => (
                    [c[0] * sheen, c[1] * sheen, c[2] * sheen],
                    None,
                ),
                ColorTrace::Map { file, factor } => (
                    [factor[0] * sheen, factor[1] * sheen, factor[2] * sheen],
                    Some((file, factor)),
                ),
                ColorTrace::Lossy { value, note } => {
                    if let Some(n) = note {
                        notes.push(format!("{name}: sheen colour texture not written ({n})"));
                    }
                    ([value[0] * sheen, value[1] * sheen, value[2] * sheen], None)
                }
            };
            let sheen_active = sheen.abs() > 1e-9 || sheen_map.is_some() || sheen_r_map.is_some() || (sheen_r - 0.3).abs() > 1e-6;
            if sheen_active {
                let mut sh = Map::new();
                sh.insert("sheenColorFactor".into(), json!(sheen_factor));
                if let Some((file, _)) = sheen_map {
                    if let Some(t) = crate::shading::file_texture_ref(g, file, scene.as_deref(), project.as_deref()) {
                        if let Some(info) = texture_info(doc, g, &t, out_dir, embed) {
                            sh.insert("sheenColorTexture".into(), info);
                        }
                    }
                }
                sh.insert("sheenRoughnessFactor".into(), json!(sheen_r.clamp(0.0, 1.0)));
                if let Some((file, _)) = sheen_r_map {
                    if let Some(t) = crate::shading::file_texture_ref(g, file, scene.as_deref(), project.as_deref()) {
                        if let Some(info) = texture_info(doc, g, &t, out_dir, embed) {
                            sh.insert("sheenRoughnessTexture".into(), info);
                        }
                    }
                }
                ext.insert("KHR_materials_sheen".into(), Value::Object(sh));
                doc.uses("KHR_materials_sheen");
            }
            // Anisotropy.
            let (aniso, aniso_map) = scalar_channel(g, mat, a("specularAnisotropy", "specular_anisotropy"), 0.0, CH_B, &name, &mut notes);
            let aniso_rot = crate::shading::value_f(g, mat, a("specularRotation", "specular_rotation")).unwrap_or(0.0);
            if aniso.abs() > 1e-12 || aniso_map.is_some() || aniso_rot.abs() > 1e-12 {
                let mut an = Map::new();
                an.insert("anisotropyStrength".into(), json!(aniso.clamp(0.0, 1.0)));
                if aniso_rot.abs() > 1e-12 {
                    an.insert("anisotropyRotation".into(), json!(aniso_rot.to_radians()));
                }
                if let Some((file, _)) = aniso_map {
                    if let Some(t) = crate::shading::file_texture_ref(g, file, scene.as_deref(), project.as_deref()) {
                        if let Some(info) = texture_info(doc, g, &t, out_dir, embed) {
                            an.insert("anisotropyTexture".into(), info);
                        }
                    }
                }
                ext.insert("KHR_materials_anisotropy".into(), Value::Object(an));
                doc.uses("KHR_materials_anisotropy");
            }
        }
    }

    let handled: Vec<&str> = match ty.as_str() {
        "standardSurface" => vec![
            "baseColor", "opacity", "metalness", "specularRoughness", "normalCamera", "emission", "emissionColor",
            "coat", "coatRoughness", "coatNormal", "transmission", "specularIOR", "specular", "specularColor", "sheen",
            "sheenColor", "sheenRoughness", "specularAnisotropy", "specularRotation", "occlusion", "gltfAlphaMode",
            "gltfAlphaCutoff", "gltfEmissiveStrength", "gltfOcclusionStrength",
        ],
        "aiStandardSurface" => vec![
            "base_color", "opacity", "metalness", "specular_roughness", "normalCamera", "emission", "emission_color",
            "coat", "coat_roughness", "coat_normal", "transmission", "specular_IOR", "specular", "specular_color",
            "sheen", "sheen_color", "sheen_roughness", "specular_anisotropy", "specular_rotation", "occlusion",
            "gltfAlphaMode", "gltfAlphaCutoff", "gltfEmissiveStrength", "gltfOcclusionStrength",
        ],
        "surfaceShader" => vec!["outColor", "outTransparency", "gltfAlphaMode", "gltfAlphaCutoff"],
        _ => vec!["color", "transparency", "normalCamera", "incandescence", "occlusion", "gltfAlphaMode", "gltfAlphaCutoff", "gltfEmissiveStrength", "gltfOcclusionStrength"],
    };
    let leftover = texture_channels(g, mat, &handled);
    if !leftover.is_empty() {
        notes.push(format!("{name}: texture channels not written: {}", leftover.join(", ")));
    }
    if !notes.is_empty() {
        for n in notes {
            doc.note(n);
        }
    }
    if !ext.is_empty() {
        m["extensions"] = Value::Object(ext);
    }
    doc.materials.push(m);
    doc.material_of.insert(sg, doc.materials.len() - 1);
    Some(doc.materials.len() - 1)
}

/// A shape's mesh as a glTF mesh: one primitive per shading group, all on the same vertices.
/// The skin on a shape, with the mesh it deforms (the bind pose) when that has the points the shape ends up with.
fn bound(s: &mut Session, shape: NodeId, points: usize) -> Option<(NodeId, aztek_geo::mesh::Mesh, std::sync::Arc<crate::skin::SkinBind>)> {
    let sk = crate::skin::skin_of(&s.graph, shape)?;
    let bind = crate::skin::bind_of(&s.graph, sk)?;
    let input = s.graph.value(&crate::plug::PlugRef::new(sk, crate::skin::SK_IN as i32)).ok()?;
    let cage = input.as_mesh()?.clone();
    (cage.num_points() as usize == points && bind.weights.len() == points).then(|| (sk, (*cage).clone(), bind))
}

/// A shape's mesh with every blendShape on its history at zero weight, so skipped in-betweens and other unexported
/// parts do not leak into the base mesh. A bound mesh takes its skin input in that state, matching the bind pose the
/// skin already exports. None when the shape has no blendShape targets to neutralize.
fn blend_shape_rest(s: &mut Session, shape: NodeId, skin: Option<NodeId>) -> Option<aztek_geo::mesh::Mesh> {
    let overrides: Vec<(crate::plug::PlugRef, f64)> = {
        let g = &s.graph;
        let mut out = Vec::new();
        for bs in crate::history::history_of(g, shape) {
            if g.node(bs).is_none_or(|x| x.ty().name != "blendShape") {
                continue;
            }
            for t in crate::deform_blend::blend_of(g, bs).targets {
                out.push((crate::plug::PlugRef::element(bs, crate::deform_blend::WEIGHT as i32, t.index), 0.0));
            }
        }
        out
    };
    if overrides.is_empty() {
        return None;
    }
    s.graph
        .with_scalar_overrides(&overrides, |g| {
            if let Some(sk) = skin {
                g.evaluate();
                g.value(&crate::plug::PlugRef::new(sk, crate::skin::SK_IN as i32)).ok().and_then(|v| v.as_mesh().cloned())
            } else {
                crate::modifiers::export_mesh(g, shape)
            }
        })
        .map(|m| (*m).clone())
}

/// Quantizes a unit vector to signed normalized bytes, nudging the rounded components to the closest unit length.
fn quantize_unit_vec3(v: DVec3) -> [i8; 3] {
    let v = v.try_normalize().unwrap_or(DVec3::Z);
    let base = [
        (v.x.clamp(-1.0, 1.0) * 127.0).round() as i32,
        (v.y.clamp(-1.0, 1.0) * 127.0).round() as i32,
        (v.z.clamp(-1.0, 1.0) * 127.0).round() as i32,
    ];
    let mut best = [0i8, 0, 127];
    let mut best_err = f64::MAX;
    for dx in -1..=1 {
        for dy in -1..=1 {
            for dz in -1..=1 {
                let c = [
                    (base[0] + dx).clamp(-127, 127),
                    (base[1] + dy).clamp(-127, 127),
                    (base[2] + dz).clamp(-127, 127),
                ];
                if c == [0, 0, 0] {
                    continue;
                }
                let len = ((c[0] * c[0] + c[1] * c[1] + c[2] * c[2]) as f64).sqrt();
                let err = (len - 127.0).abs();
                if err < best_err {
                    best_err = err;
                    best = [c[0] as i8, c[1] as i8, c[2] as i8];
                }
            }
        }
    }
    best
}

/// Writes a shape's mesh. The second value is its skinCluster when the mesh went out bound: in its bind pose, with
/// JOINTS_0 and WEIGHTS_0. The third is the dequantization transform when positions went out quantized.
fn mesh(
    doc: &mut Doc,
    s: &mut Session,
    shape: NodeId,
    out_dir: &Path,
    embed: bool,
) -> Option<(usize, Option<NodeId>, Option<DMat4>)> {
    let ptr = crate::modifiers::export_mesh(&mut s.graph, shape)?;
    let mut m = (*ptr).clone();
    if m.num_faces() == 0 {
        return None;
    }
    let opts = doc.opts();
    let skin = if opts.skins { bound(s, shape, m.num_points() as usize) } else { None };
    if opts.skins && crate::skin::skin_of(&s.graph, shape).is_some() && skin.is_none() {
        doc.note(format!("{}: something after its skin changes its points, so it is written as it stands, without weights", s.graph.path(shape)));
    }
    if let Some((_, cage, _)) = &skin {
        // The bind pose is what the joints move.
        m = cage.clone();
    }
    // Blend shapes: the mesh goes out with every target at nothing, its rest shape, and each target its deltas.
    // In-betweens and any other target parts the file does not carry are neutralized with the rest of the blendShape
    // evaluation, rather than by subtracting the exported weights from the evaluated mesh.
    let morphs = if opts.blend_shapes {
        if let Some(base) = blend_shape_rest(s, shape, skin.as_ref().map(|(sk, _, _)| *sk)) {
            m = base;
        }
        morph_targets(doc, &s.graph, shape, &m)
    } else {
        Vec::new()
    };
    let groups = crate::shading::membership_of(&s.graph, shape);
    let of_face = crate::shading::face_groups(&m, &groups);
    {
        let ids = m.face_attrs_mut().get_or_add::<i32>("material");
        for (f, id) in ids.iter_mut().enumerate() {
            *id = of_face.get(f).copied().filter(|k| *k != usize::MAX).map_or(-1, |k| k as i32);
        }
    }
    // The sets in their own order: the first is TEXCOORD_0, whichever is current.
    let mut layers: Vec<usize> = Vec::new();
    for name in crate::uv_sets::all(&m) {
        if let Some(layer) = crate::uv_sets::layer(&m, &name).and_then(|l| l.strip_prefix("uv").and_then(|k| k.parse::<usize>().ok())) {
            let slot = layers.len();
            doc.uv_sets.entry(name).or_insert(slot);
            layers.push(layer);
        }
    }
    let double_sided = s.graph.node(shape).and_then(|n| n.ty().attr_index("doubleSided").map(|i| n.bool(i))).unwrap_or(true);
    let tangent_uv = layers.first().map(|&k| aztek_geo::names::uv(k as i32)).unwrap_or_default();
    let r = build_render_mesh(&m, &RenderMeshOptions { max_uv_sets: layers.len() as i32, wireframe: false, sections: true, colors: true, tangents: true, tangent_uv: tangent_uv.clone(), ..Default::default() });
    if r.positions.is_empty() || r.indices.is_empty() {
        return None;
    }
    let mut attributes = Map::new();
    let parent = s.graph.parent(shape);
    let semantic_parent = parent != NO_NODE && node_semantic(&s.graph, parent);
    let basis = if semantic_parent { DMat4::IDENTITY } else { doc.basis };
    let quantize = opts.quantize;
    let mut quantized_any = false;
    let mut dequant = None;
    let positions: Vec<f32> = r.positions.iter().flat_map(|p| (basis.transform_point3(p.as_dvec3()) * SCALE).as_vec3().to_array()).collect();
    if quantize && morphs.is_empty() {
        let count = positions.len() / 3;
        let mut lo = [f64::INFINITY; 3];
        let mut hi = [f64::NEG_INFINITY; 3];
        let mut finite = count > 0;
        for row in positions.chunks_exact(3) {
            for k in 0..3 {
                let v = row[k] as f64;
                finite &= v.is_finite();
                lo[k] = lo[k].min(v);
                hi[k] = hi[k].max(v);
            }
        }
        let extent = (0..3).map(|k| hi[k] - lo[k]).fold(0.0f64, f64::max);
        if finite && extent.is_finite() && extent > 1e-12 {
            let mut rows = Vec::with_capacity(count);
            let mut qlo = [u16::MAX; 3];
            let mut qhi = [0u16; 3];
            for row in positions.chunks_exact(3) {
                let mut q = [0u16; 3];
                for k in 0..3 {
                    let t = ((row[k] as f64 - lo[k]) / extent).clamp(0.0, 1.0);
                    let value = (t * 65535.0).round() as u16;
                    q[k] = value;
                    qlo[k] = qlo[k].min(value);
                    qhi[k] = qhi[k].max(value);
                }
                rows.push(q);
            }
            attributes.insert("POSITION".into(), json!(doc.quantized_positions(&rows, qlo, qhi)));
            let d = DMat4::from_translation(DVec3::new(lo[0], lo[1], lo[2])) * DMat4::from_scale(DVec3::splat(extent));
            dequant = Some(d);
            quantized_any = true;
        }
    }
    if !attributes.contains_key("POSITION") {
        attributes.insert("POSITION".into(), json!(doc.floats(&positions, 3, "VEC3", true)));
        if quantize && !morphs.is_empty() {
            doc.note(format!("{}: morph target positions stay float under KHR_mesh_quantization", s.graph.path(shape)));
        }
    }
    if r.normals.len() == r.positions.len() {
        let normals: Vec<DVec3> = r
            .normals
            .iter()
            .map(|n| basis.transform_vector3(n.as_dvec3()).try_normalize().unwrap_or(DVec3::Y))
            .collect();
        if quantize {
            let rows: Vec<[i8; 3]> = normals.iter().map(|n| quantize_unit_vec3(*n)).collect();
            attributes.insert("NORMAL".into(), json!(doc.quantized_normals(&rows)));
            quantized_any = true;
        } else {
            let flat: Vec<f32> = normals.iter().flat_map(|n| n.as_vec3().to_array()).collect();
            attributes.insert("NORMAL".into(), json!(doc.floats(&flat, 3, "VEC3", false)));
        }
    }
    if r.tangents.len() == r.positions.len() && attributes.contains_key("NORMAL") {
        let tangents: Vec<[f64; 4]> = r
            .tangents
            .iter()
            .map(|t| {
                let xyz = basis.transform_vector3(DVec3::new(t[0] as f64, t[1] as f64, t[2] as f64)).try_normalize().unwrap_or(DVec3::X);
                [xyz.x, xyz.y, xyz.z, if t[3] >= 0.0 { 1.0 } else { -1.0 }]
            })
            .collect();
        if quantize {
            let rows: Vec<[i8; 4]> = tangents
                .iter()
                .map(|t| {
                    let q = quantize_unit_vec3(DVec3::new(t[0], t[1], t[2]));
                    [q[0], q[1], q[2], if t[3] >= 0.0 { 127 } else { -127 }]
                })
                .collect();
            attributes.insert("TANGENT".into(), json!(doc.quantized_tangents(&rows)));
            quantized_any = true;
        } else {
            let flat: Vec<f32> = tangents.iter().flat_map(|t| [t[0] as f32, t[1] as f32, t[2] as f32, t[3] as f32]).collect();
            attributes.insert("TANGENT".into(), json!(doc.floats(&flat, 4, "VEC4", false)));
        }
    }
    let mut skinned = None;
    if let Some((sk, _, bind)) = &skin {
        // Influences are numbered by their place in the skin's joint list. Every influence goes out, normalized:
        // four a set (JOINTS_0 and WEIGHTS_0, then JOINTS_1 and WEIGHTS_1 and so on) for as many sets as the point with
        // the most influences needs. Nothing is dropped except invalid entries, and points with no usable weights fall
        // back to the first joint so the file stays valid.
        let order: HashMap<u32, u16> = crate::skin::influences(&s.graph, *sk).iter().enumerate().map(|(k, (element, _))| (*element as u32, k as u16)).collect();
        if order.is_empty() {
            doc.note(format!("{}: its skin has no joints, so it was written without weights", s.graph.path(shape)));
        } else {
            let mut unweighted = 0usize;
            let mut per_point: Vec<Vec<(u16, f32)>> = Vec::with_capacity(r.vertex_point.len());
            for &point in &r.vertex_point {
                let mut merged: std::collections::BTreeMap<u16, f64> = std::collections::BTreeMap::new();
                if let Some(weights) = bind.weights.get(point as usize) {
                    for &(element, weight) in weights {
                        if !weight.is_finite() || weight <= 0.0 {
                            continue;
                        }
                        if let Some(&joint) = order.get(&(element as u32)) {
                            *merged.entry(joint).or_default() += weight;
                        }
                    }
                }
                let sum: f64 = merged.values().sum();
                let mut w: Vec<(u16, f32)> = if sum.is_finite() && sum > 0.0 {
                    let mut entries: Vec<(u16, f64)> = merged.iter().map(|(&joint, &weight)| (joint, weight / sum)).collect();
                    entries.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
                    entries.into_iter().map(|(joint, weight)| (joint, weight as f32)).collect()
                } else {
                    unweighted += 1;
                    vec![(0, 1.0)]
                };
                // Put the f32 rounding error on the largest weight so the stored sum is 1 within the format's tolerance.
                let residual = 1.0 - w.iter().map(|x| x.1 as f64).sum::<f64>();
                if residual != 0.0 {
                    if let Some((_, largest)) = w.iter_mut().max_by(|a, b| a.1.total_cmp(&b.1)) {
                        *largest = (*largest as f64 + residual).max(0.0) as f32;
                    }
                }
                per_point.push(w);
            }
            let many = per_point.iter().filter(|w| w.len() > 4).count();
            if many > 0 {
                doc.note(format!(
                    "{}: {many} {} more than four influences; extra influences are written in JOINTS_1/WEIGHTS_1 and later sets, which many readers ignore",
                    s.graph.path(shape),
                    if many == 1 { "point has" } else { "points have" }
                ));
            }
            if unweighted > 0 {
                doc.note(format!(
                    "{}: {unweighted} {} had no usable weights and {} bound to the first joint",
                    s.graph.path(shape),
                    if unweighted == 1 { "point" } else { "points" },
                    if unweighted == 1 { "was" } else { "were" }
                ));
            }
            let sets = per_point.iter().map(|w| w.len().div_ceil(4)).max().unwrap_or(1).max(1);
            for set in 0..sets {
                let (mut joints, mut weights) = (Vec::with_capacity(per_point.len()), Vec::with_capacity(per_point.len() * 4));
                for w in &per_point {
                    let (mut j, mut x) = ([0u16; 4], [0f32; 4]);
                    for (k, (joint, weight)) in w.iter().skip(set * 4).take(4).enumerate() {
                        j[k] = *joint;
                        x[k] = *weight;
                    }
                    joints.push(j);
                    weights.extend_from_slice(&x);
                }
                attributes.insert(format!("JOINTS_{set}"), json!(doc.joints(&joints)));
                attributes.insert(format!("WEIGHTS_{set}"), json!(doc.floats(&weights, 4, "VEC4", false)));
            }
            skinned = Some(*sk);
        }
    }
    let mut slot = 0;
    for layer in layers {
        let Some(uv) = r.uvs.get(layer).filter(|u| u.len() == r.positions.len()) else { continue };
        // V runs down from the top in glTF.
        let flat: Vec<f32> = uv.iter().flat_map(|v| [v[0], 1.0 - v[1]]).collect();
        let mut wrote = false;
        if quantize {
            let (mut lo, mut hi) = (f32::INFINITY, f32::NEG_INFINITY);
            for &v in &flat {
                lo = lo.min(v);
                hi = hi.max(v);
            }
            if flat.iter().all(|v| v.is_finite()) {
                if lo >= -1e-6 && hi <= 1.0 + 1e-6 {
                    let rows: Vec<[u16; 2]> = flat
                        .chunks_exact(2)
                        .map(|row| [((row[0].clamp(0.0, 1.0) as f64) * 65535.0).round() as u16, ((row[1].clamp(0.0, 1.0) as f64) * 65535.0).round() as u16])
                        .collect();
                    attributes.insert(format!("TEXCOORD_{slot}"), json!(doc.quantized_uvs_u16(&rows)));
                    quantized_any = true;
                    wrote = true;
                } else if lo >= -1.0 - 1e-6 && hi <= 1.0 + 1e-6 {
                    let rows: Vec<[i16; 2]> = flat
                        .chunks_exact(2)
                        .map(|row| {
                            [
                                ((row[0].clamp(-1.0, 1.0) as f64) * 32767.0).round() as i16,
                                ((row[1].clamp(-1.0, 1.0) as f64) * 32767.0).round() as i16,
                            ]
                        })
                        .collect();
                    attributes.insert(format!("TEXCOORD_{slot}"), json!(doc.quantized_uvs_i16(&rows)));
                    quantized_any = true;
                    wrote = true;
                }
            }
        }
        if !wrote {
            if quantize {
                doc.note(format!("{}: TEXCOORD_{slot} outside [-1, 1] stays float under KHR_mesh_quantization", s.graph.path(shape)));
            }
            attributes.insert(format!("TEXCOORD_{slot}"), json!(doc.floats(&flat, 2, "VEC2", false)));
        }
        slot += 1;
    }
    if r.colors.len() == r.positions.len() {
        let flat: Vec<f32> = r.colors.iter().flat_map(|c| c.map(|x| x.clamp(0.0, 1.0))).collect();
        attributes.insert("COLOR_0".into(), json!(doc.floats(&flat, 4, "VEC4", false)));
    }
    let base_has_normal = attributes.contains_key("NORMAL");
    let base_has_tangent = attributes.contains_key("TANGENT");
    let mut targets = Vec::new();
    for t in &morphs {
        let flat: Vec<f32> = r.vertex_point.iter().flat_map(|&p| (basis.transform_vector3(t.deltas.get(p as usize).copied().unwrap_or(DVec3::ZERO)) * SCALE).as_vec3().to_array()).collect();
        let mut target = json!({"POSITION": doc.floats(&flat, 3, "VEC3", true)});
        let needs_normals = base_has_normal && t.normal_deltas.is_none();
        let needs_tangents = base_has_tangent && t.tangent_deltas.is_none() && !tangent_uv.is_empty();
        let target_mesh = (needs_normals || needs_tangents).then(|| {
            let mut tm = m.clone();
            for (p, d) in tm.positions_mut().iter_mut().zip(&t.deltas) {
                *p += *d;
            }
            tm
        });
        let target_corner_normals = target_mesh
            .as_ref()
            .map(|tm| aztek_geo::normals::corner_normals_current(tm, &aztek_geo::normals::CornerNormalOptions::default()));
        if base_has_normal {
            let normal_flat: Option<Vec<f32>> = if let Some(dense) = &t.normal_deltas {
                Some(
                    r.vertex_point
                        .iter()
                        .flat_map(|&p| {
                            let d = dense.get(p as usize).copied().unwrap_or(DVec3::ZERO);
                            let v = basis.transform_vector3(d);
                            [v.x as f32, v.y as f32, v.z as f32]
                        })
                        .collect(),
                )
            } else {
                let normals = target_corner_normals.as_ref().map(Vec::as_slice).unwrap_or(&[]);
                Some(
                    r.vertex_point
                        .iter()
                        .enumerate()
                        .flat_map(|(v, _)| {
                            let c = r.vertex_corner.get(v).copied().unwrap_or(0) as usize;
                            let base_n = r.normals.get(v).copied().unwrap_or(glam::Vec3::Z).as_dvec3().normalize_or_zero();
                            let target_n = normals.get(c).copied().unwrap_or(glam::Vec3::Z).as_dvec3().normalize_or_zero();
                            let d = basis.transform_vector3(target_n - base_n);
                            [d.x as f32, d.y as f32, d.z as f32]
                        })
                        .collect(),
                )
            };
            if let Some(nf) = normal_flat {
                target["NORMAL"] = json!(doc.floats(&nf, 3, "VEC3", false));
            }
        }
        if base_has_tangent {
            let tangent_flat: Option<Vec<f32>> = if let Some(dense) = &t.tangent_deltas {
                Some(
                    r.vertex_point
                        .iter()
                        .flat_map(|&p| {
                            let d = dense.get(p as usize).copied().unwrap_or(DVec3::ZERO);
                            let v = basis.transform_vector3(d);
                            [v.x as f32, v.y as f32, v.z as f32]
                        })
                        .collect(),
                )
            } else if let (Some(tm), Some(normals)) = (target_mesh.as_ref(), target_corner_normals.as_ref()) {
                let tris = aztek_geo::triangulate::triangulate(tm, &aztek_geo::triangulate::TriangulateOptions::default());
                let corner_tangents = aztek_geo::normals::corner_tangents(tm, &tris, normals, &tangent_uv, true);
                if corner_tangents.len() == tm.corner_capacity() as usize {
                    Some(
                        r.vertex_point
                            .iter()
                            .enumerate()
                            .flat_map(|(v, _)| {
                                let c = r.vertex_corner.get(v).copied().unwrap_or(0) as usize;
                                let bt = r.tangents.get(v).copied().unwrap_or([1.0, 0.0, 0.0, 1.0]);
                                let base_t = DVec3::new(bt[0] as f64, bt[1] as f64, bt[2] as f64).normalize_or_zero();
                                let tt = corner_tangents.get(c).copied().unwrap_or([1.0, 0.0, 0.0, 1.0]);
                                let target_t = DVec3::new(tt[0] as f64, tt[1] as f64, tt[2] as f64).normalize_or_zero();
                                let d = basis.transform_vector3(target_t - base_t);
                                [d.x as f32, d.y as f32, d.z as f32]
                            })
                            .collect(),
                    )
                } else {
                    None
                }
            } else {
                None
            };
            if let Some(tf) = tangent_flat {
                target["TANGENT"] = json!(doc.floats(&tf, 3, "VEC3", false));
            }
        }
        targets.push(target);
    }
    let mut primitives = Vec::new();
    for section in &r.sections {
        let (a, b) = (section.first_index as usize, (section.first_index + section.index_count) as usize);
        if a >= b || b > r.indices.len() {
            continue;
        }
        let mut p = json!({"attributes": attributes, "indices": doc.indices(&r.indices[a..b]), "mode": 4});
        if !targets.is_empty() {
            p["targets"] = json!(targets);
        }
        let sg = usize::try_from(section.material).ok().and_then(|k| groups.get(k)).map(|g| g.0).filter(|_| opts.materials);
        if let Some(i) = sg.and_then(|sg| material(doc, s, sg, double_sided, out_dir, embed)) {
            p["material"] = json!(i);
        }
        primitives.push(p);
    }
    if primitives.is_empty() {
        return None;
    }
    let mut out = json!({"name": s.graph.path(shape), "primitives": primitives});
    if !morphs.is_empty() {
        out["weights"] = json!(morphs.iter().map(|t| t.weight).collect::<Vec<_>>());
        out["extras"] = json!({"targetNames": morphs.iter().map(|t| t.name.clone()).collect::<Vec<_>>()});
    }
    doc.meshes.push(out);
    doc.pending_morph = morphs.iter().map(|t| t.source.clone()).collect();
    if quantized_any {
        doc.requires(QUANTIZATION_EXTENSION);
    }
    Some((doc.meshes.len() - 1, skinned, dequant))
}

struct Morph {
    name: String,
    /// Per point of the mesh, in its own space.
    deltas: Vec<DVec3>,
    /// Per point normal and tangent deltas from glTF, when the target came with them; None means compute them.
    normal_deltas: Option<Vec<DVec3>>,
    tangent_deltas: Option<Vec<DVec3>>,
    /// As the scene has it now, envelope included.
    weight: f64,
    source: MorphWeight,
}

/// The blend shape targets on a shape's history, as morph targets of a mesh of `m`'s points: each target's full-weight
/// deltas times its per point weights. Targets follow the blend shapes in history order and each blend shape's target
/// index order. In-betweens are not carried, and each target that has one is noted.
fn morph_targets(doc: &mut Doc, g: &Graph, shape: NodeId, m: &aztek_geo::mesh::Mesh) -> Vec<Morph> {
    let n = m.num_points() as usize;
    let mut out = Vec::new();
    for bs in crate::history::history_of(g, shape) {
        if g.node(bs).is_none_or(|x| x.ty().name != "blendShape") {
            continue;
        }
        let data = crate::deform_blend::blend_of(g, bs);
        let envelope = g.node(bs).map_or(1.0, |x| x.data().float(crate::deform::ENVELOPE));
        let aliases = g.aliases(bs);
        let alias = |index: i32| aliases.iter().find(|a| a.1 == format!("weight[{index}]")).map(|a| a.0.clone());
        let mut targets: Vec<&crate::deform_blend::BlendTarget> = data.targets.iter().collect();
        targets.sort_by_key(|t| t.index);
        for t in targets {
            let Some(hero) = t.items.iter().max_by_key(|i| i.iti) else { continue };
            if t.items.len() > 1 {
                doc.note(format!("{}: in-between shapes of {} are left out", g.path(bs), t.name));
            }
            let per_point = |p: u32| t.weights.as_ref().and_then(|w| w.get(p as usize)).copied().unwrap_or(1.0);
            let mut deltas = vec![DVec3::ZERO; n];
            for &(p, d) in &hero.deltas {
                if let Some(slot) = deltas.get_mut(p as usize) {
                    *slot = d * per_point(p);
                }
            }
            let dense = |src: &Option<Vec<(u32, DVec3)>>| -> Option<Vec<DVec3>> {
                src.as_ref().map(|list| {
                    let mut v = vec![DVec3::ZERO; n];
                    for &(p, d) in list {
                        if let Some(slot) = v.get_mut(p as usize) {
                            *slot = d * per_point(p);
                        }
                    }
                    v
                })
            };
            let normal_deltas = dense(&hero.normal_deltas);
            let tangent_deltas = dense(&hero.tangent_deltas);
            let w = g.node(bs).and_then(|x| x.data().element(crate::deform_blend::WEIGHT, t.index).map(|v| v.as_float())).unwrap_or(0.0);
            let name = alias(t.index).unwrap_or_else(|| t.name.clone());
            out.push(Morph { name, deltas, normal_deltas, tangent_deltas, weight: w * envelope, source: MorphWeight { blend: bs, index: t.index } });
        }
    }
    out
}

/// A node's own name, without the path above it or its namespace.
pub(crate) fn leaf(g: &Graph, id: NodeId) -> String {
    let path = g.path(id);
    path.rsplit('|').next().unwrap_or(&path).to_string()
}

pub(crate) fn is_transform(g: &Graph, id: NodeId) -> bool {
    g.node(id).is_some_and(|n| n.ty().is_a("transform"))
}

pub(crate) fn visible_shape(g: &Graph, id: NodeId) -> bool {
    g.node(id).is_some_and(|n| n.ty().is_a("mesh") && !n.bool(crate::transform::DagNode::INTERMEDIATE_OBJECT))
}

pub(crate) fn has_mesh_below(g: &Graph, id: NodeId) -> bool {
    g.children(id).iter().copied().any(|c| visible_shape(g, c) || (is_transform(g, c) && has_mesh_below(g, c)))
}

fn attr_f(g: &Graph, id: NodeId, name: &str) -> Option<f64> {
    let n = g.node(id)?;
    let i = n.ty().attr_index(name)?;
    match n.value(i) {
        PlugValue::Float(f) => Some(*f),
        PlugValue::Int(i) => Some(*i as f64),
        _ => None,
    }
}

fn attr_b(g: &Graph, id: NodeId, name: &str) -> Option<bool> {
    let n = g.node(id)?;
    let i = n.ty().attr_index(name)?;
    match n.value(i) {
        PlugValue::Bool(b) => Some(*b),
        _ => None,
    }
}

fn attr_v3(g: &Graph, id: NodeId, name: &str) -> Option<DVec3> {
    let n = g.node(id)?;
    let i = n.ty().attr_index(name)?;
    match n.value(i) {
        PlugValue::Vec3(v) => Some(*v),
        _ => None,
    }
}

fn attr_s(g: &Graph, id: NodeId, name: &str) -> Option<String> {
    let n = g.node(id)?;
    let i = n.ty().attr_index(name)?;
    match n.value(i) {
        PlugValue::String(s) if !s.is_empty() => Some(s.clone()),
        _ => None,
    }
}

fn extras_attr(doc: &mut Doc, g: &Graph, id: NodeId, attr: &str, path: &str) -> Option<Value> {
    let text = attr_s(g, id, attr)?;
    match serde_json::from_str::<Value>(&text) {
        Ok(v) if !v.is_null() => Some(v),
        Ok(_) => None,
        Err(_) => {
            doc.note(format!("{path}: {attr} is not valid JSON, left out"));
            None
        }
    }
}

fn gltf_light_type(ty: &str) -> Option<&'static str> {
    match ty {
        "directionalLight" => Some("directional"),
        "pointLight" => Some("point"),
        "spotLight" => Some("spot"),
        _ => None,
    }
}

fn camera_shape(g: &Graph, id: NodeId) -> bool {
    g.node(id).is_some_and(|n| n.ty().is_a("camera") && !n.bool(crate::transform::DagNode::INTERMEDIATE_OBJECT))
}

fn light_shape(g: &Graph, id: NodeId) -> bool {
    g.node(id).is_some_and(|n| n.ty().is_a("light") && !n.bool(crate::transform::DagNode::INTERMEDIATE_OBJECT))
}

fn exportable_shape(g: &Graph, id: NodeId) -> bool {
    visible_shape(g, id) || camera_shape(g, id) || (light_shape(g, id) && g.node(id).is_some_and(|n| gltf_light_type(&n.ty().name).is_some()))
}

fn has_exportable_below(g: &Graph, id: NodeId) -> bool {
    g.children(id).iter().copied().any(|c| exportable_shape(g, c) || (is_transform(g, c) && has_exportable_below(g, c)))
}

/// A transform carrying a camera or a punctual light, whose local -Z is a semantic direction.
pub(crate) fn node_semantic(g: &Graph, id: NodeId) -> bool {
    g.children(id).iter().copied().any(|c| {
        camera_shape(g, c) || (light_shape(g, c) && g.node(c).is_some_and(|n| gltf_light_type(&n.ty().name).is_some()))
    })
}

fn contains_selected(g: &Graph, id: NodeId, explicit: &HashSet<NodeId>) -> bool {
    explicit.contains(&id) || g.children(id).iter().copied().any(|c| is_transform(g, c) && contains_selected(g, c, explicit))
}

/// Notes why an empty branch under an exported transform is not in the file, or why its shapes cannot be.
fn note_omitted_transform(doc: &mut Doc, g: &Graph, id: NodeId) {
    let path = g.path(id);
    let mut lights = BTreeSet::new();
    let mut other = BTreeSet::new();
    let mut stack = vec![id];
    while let Some(x) = stack.pop() {
        if let Some(n) = g.node(x) {
            if x != id {
                if n.ty().is_a("camera") || n.ty().is_a("locator") {
                    // Cameras are exportable, so they are not in an omitted branch; locators are empties.
                } else if n.ty().is_a("light") {
                    if gltf_light_type(&n.ty().name).is_none() {
                        lights.insert(n.ty().name.clone());
                    }
                } else if !(n.ty().is_a("mesh") || n.ty().is_a("transform")) {
                    other.insert(n.ty().name.clone());
                }
            }
            for &c in g.children(x) {
                if is_transform(g, c) || crate::dag::is_shape(g, c) {
                    stack.push(c);
                }
            }
        }
    }
    for ty in &lights {
        doc.note(format!("{path}: a {ty} light is not supported by KHR_lights_punctual, so it was left out"));
    }
    for ty in &other {
        doc.note(format!("{path}: a {ty} shape is not written"));
    }
    if lights.is_empty() && other.is_empty() {
        doc.note(format!("{path}: has no meshes, cameras or lights under it, so it was left out"));
    }
}

fn write_camera(doc: &mut Doc, g: &Graph, shape: NodeId, transform: NodeId, path: &str) -> Option<usize> {
    let name = attr_s(g, shape, ATTR_CAMERA_NAME).unwrap_or_else(|| leaf(g, transform));
    let ortho = attr_b(g, shape, "orthographic").unwrap_or(false);
    let fl = attr_f(g, shape, "focalLength").unwrap_or(35.0);
    let hfa = attr_f(g, shape, "horizontalFilmAperture").unwrap_or(1.41732);
    let vfa = attr_f(g, shape, "verticalFilmAperture").unwrap_or(0.94488);
    let near = attr_f(g, shape, "nearClipPlane").unwrap_or(0.1);
    let far = attr_f(g, shape, "farClipPlane").unwrap_or(10000.0);
    let far_infinite = attr_b(g, shape, ATTR_FAR_CLIP_INFINITE).unwrap_or(false);
    let aspect = if hfa.is_finite() && vfa.is_finite() && hfa > 0.0 && vfa > 0.0 {
        hfa / vfa
    } else {
        doc.note(format!("{path}: camera film apertures are not usable, 1.5 used"));
        1.5
    };
    let mut cam = json!({"name": name});
    if let Some(extras) = extras_attr(doc, g, shape, ATTR_CAMERA_EXTRAS, path) {
        cam["extras"] = extras;
    }
    if ortho {
        let mut znear = near * SCALE;
        if !znear.is_finite() || znear < 0.0 {
            doc.note(format!("{path}: camera near clip is negative or not finite, 0 used"));
            znear = 0.0;
        }
        let zfar = far * SCALE;
        if !zfar.is_finite() || zfar <= znear {
            doc.note(format!("{path}: orthographic camera far clip is not beyond its near clip, camera left out"));
            return None;
        }
        let width = attr_f(g, shape, "orthographicWidth").unwrap_or(30.0);
        let half_width = if width.is_finite() && width > 0.0 {
            width * 0.5 * SCALE
        } else {
            doc.note(format!("{path}: camera orthographic width is not positive, 15 m used"));
            15.0
        };
        let fit = attr_f(g, shape, "filmFit").unwrap_or(1.0).round() as i64;
        let fits_width = matches!(fit, 1 | 3);
        let (xmag, ymag) = if fits_width { (half_width, half_width / aspect) } else { (half_width * aspect, half_width) };
        cam["type"] = json!("orthographic");
        cam["orthographic"] = json!({"xmag": xmag, "ymag": ymag, "znear": znear, "zfar": zfar});
    } else {
        if !fl.is_finite() || fl <= 0.0 || !vfa.is_finite() || vfa <= 0.0 {
            doc.note(format!("{path}: camera focal length or vertical film aperture is not usable, camera left out"));
            return None;
        }
        let yfov = 2.0 * (vfa * 25.4 * 0.5 / fl).atan();
        if !yfov.is_finite() || yfov <= 0.0 {
            doc.note(format!("{path}: camera vertical field of view is not usable, camera left out"));
            return None;
        }
        let mut znear = near * SCALE;
        if !znear.is_finite() || znear <= 0.0 {
            doc.note(format!("{path}: camera near clip is not positive, 0.01 m used"));
            znear = 0.01;
        }
        let mut perspective = json!({"yfov": yfov, "aspectRatio": aspect, "znear": znear});
        if !far_infinite {
            let zfar = far * SCALE;
            if zfar.is_finite() && zfar > znear {
                perspective["zfar"] = json!(zfar);
            } else {
                doc.note(format!("{path}: camera far clip is not beyond its near clip, so it was left out"));
            }
        }
        cam["type"] = json!("perspective");
        cam["perspective"] = perspective;
    }
    doc.cameras.push(cam);
    Some(doc.cameras.len() - 1)
}

fn write_light(doc: &mut Doc, g: &Graph, shape: NodeId, transform: NodeId, path: &str) -> Option<usize> {
    let ty_name = g.node(shape)?.ty().name.clone();
    let gltf_type = gltf_light_type(&ty_name)?;
    let name = attr_s(g, shape, ATTR_LIGHT_NAME).unwrap_or_else(|| leaf(g, transform));
    let mut light = json!({"name": name, "type": gltf_type});
    if let Some(extras) = extras_attr(doc, g, shape, ATTR_LIGHT_EXTRAS, path) {
        light["extras"] = extras;
    }
    let color = attr_v3(g, shape, "color").unwrap_or(DVec3::ONE);
    let mut rgb = [color.x, color.y, color.z];
    let mut bad_color = false;
    for c in &mut rgb {
        if !c.is_finite() {
            bad_color = true;
            *c = 1.0;
        } else if *c < 0.0 {
            bad_color = true;
            *c = 0.0;
        }
    }
    if bad_color {
        doc.note(format!("{path}: light color has invalid channels, clamped to a valid range"));
    }
    light["color"] = json!(rgb);
    let mut intensity = attr_f(g, shape, "intensity").unwrap_or(1.0);
    if !intensity.is_finite() {
        doc.note(format!("{path}: light intensity is not finite, 1 used"));
        intensity = 1.0;
    } else if intensity < 0.0 {
        doc.note(format!("{path}: light intensity is negative, 0 used"));
        intensity = 0.0;
    }
    light["intensity"] = json!(intensity);
    if matches!(gltf_type, "point" | "spot") {
        if let Some(range) = attr_f(g, shape, ATTR_LIGHT_RANGE) {
            if range.is_finite() && range > 0.0 {
                light["range"] = json!(range * SCALE);
            } else {
                doc.note(format!("{path}: light range is not positive, so it was left out"));
            }
        }
        let decay = attr_f(g, shape, "decayRate").unwrap_or(0.0).round() as i64;
        if decay != 2 {
            doc.note(format!("{path}: decayRate is not written; KHR_lights_punctual lights fall off with the square of distance"));
        }
    } else if attr_f(g, shape, ATTR_LIGHT_RANGE).is_some() {
        doc.note(format!("{path}: range is only written for point and spot lights, so it was left out"));
    }
    if gltf_type == "spot" {
        let mut cone = attr_f(g, shape, "coneAngle").unwrap_or(40_f64.to_radians());
        let mut penumbra = attr_f(g, shape, "penumbraAngle").unwrap_or(0.0);
        if !cone.is_finite() {
            doc.note(format!("{path}: spot cone angle is not finite, 40 degrees used"));
            cone = 40_f64.to_radians();
        }
        if !penumbra.is_finite() {
            doc.note(format!("{path}: spot penumbra angle is not finite, 0 used"));
            penumbra = 0.0;
        }
        let half = cone * 0.5;
        let (inner_angle, outer_angle) = if penumbra >= 0.0 { (half, half + penumbra) } else { (half + penumbra, half) };
        let mut outer = outer_angle;
        if outer <= 0.0 {
            doc.note(format!("{path}: spot outer cone angle is not positive, pi/4 used"));
            outer = std::f64::consts::FRAC_PI_4;
        } else if outer > std::f64::consts::FRAC_PI_2 {
            doc.note(format!("{path}: spot outer cone angle is over 90 degrees, 90 degrees used"));
            outer = std::f64::consts::FRAC_PI_2;
        }
        let mut inner = inner_angle.clamp(0.0, outer);
        if inner >= outer {
            inner = (outer - 1e-4).max(0.0);
        }
        light["spot"] = json!({"innerConeAngle": inner, "outerConeAngle": outer});
        let dropoff = attr_f(g, shape, "dropoff").unwrap_or(0.0);
        if dropoff.abs() > 1e-12 {
            doc.note(format!("{path}: spot dropoff is not written"));
        }
    }
    let emit_diffuse = attr_b(g, shape, "emitDiffuse").unwrap_or(true);
    let emit_specular = attr_b(g, shape, "emitSpecular").unwrap_or(true);
    if !emit_diffuse || !emit_specular {
        doc.note(format!("{path}: emitDiffuse and emitSpecular are not written by KHR_lights_punctual"));
    }
    doc.uses(LIGHTS_EXTENSION);
    doc.lights.push(light);
    Some(doc.lights.len() - 1)
}

/// A transform and what is under it. `matrix` is the node's own, or its world one for the top of what is exported.
fn write_transform(out: &mut Value, m: DMat4) {
    let (scale, rotation, translation) = m.to_scale_rotation_translation();
    // The change of axes leaves dust where a zero was: a hundred-millionth of a millimetre is nothing.
    let translation = translation.map(|v| if v.abs() < 1e-11 { 0.0 } else { v });
    let rebuilt = DMat4::from_scale_rotation_translation(scale, rotation, translation);
    let plain = (0..4).all(|c| (rebuilt.col(c) - m.col(c)).length() < 1e-6 * (1.0 + m.col(c).length()));
    if plain {
        if translation.length() > 0.0 {
            out["translation"] = json!(translation.to_array());
        }
        if rotation.angle_between(DQuat::IDENTITY) > 1e-9 {
            out["rotation"] = json!(rotation.normalize().to_array());
        }
        if (scale - DVec3::ONE).length() > 1e-9 {
            out["scale"] = json!(scale.to_array());
        }
    } else if m != DMat4::IDENTITY {
        // Sheared: a matrix says it where three values can't.
        out["matrix"] = json!(m.to_cols_array());
    }
}

fn node(doc: &mut Doc, s: &mut Session, id: NodeId, top: bool, out_dir: &Path, embed: bool, counts: &mut (usize, usize)) -> usize {
    let n = s.graph.node(id).unwrap();
    // In the file's axes and metres: the same turn and scale seen from there, the offset a hundredth. A node whose
    // channels clips drive keeps its authored rest/base transform in the static node, not the pose at export time.
    let base = doc.rest_tf.get(&id).map_or_else(
        || n.matrix(if top { Transform::WORLD_MATRIX } else { Transform::MATRIX }),
        |&(local, world)| if top { world } else { local },
    );
    let semantic = node_semantic(&s.graph, id);
    let parent_semantic = if top {
        false
    } else {
        let p = s.graph.parent(id);
        p != NO_NODE && node_semantic(&s.graph, p)
    };
    let mut framed: DMat4 = match (parent_semantic, semantic) {
        (false, false) => doc.basis * base * doc.basis.inverse(),
        (false, true) => doc.basis * base,
        (true, false) => base * doc.basis.inverse(),
        (true, true) => base,
    };
    framed.w_axis = (framed.w_axis.truncate() * SCALE).extend(1.0);
    let mut m: DMat4 = framed;
    let name = leaf(&s.graph, id);
    let path = s.graph.path(id);
    let mut out = json!({"name": name});
    if let Some(extras) = extras_attr(doc, &s.graph, id, ATTR_NODE_EXTRAS, &path) {
        out["extras"] = extras;
    }
    let visible = s.graph.node(id).is_some_and(|n| n.bool(crate::transform::DagNode::VISIBILITY));
    if !visible {
        let mut ext = Map::new();
        ext.insert(VISIBILITY_EXTENSION.to_string(), json!({"visible": false}));
        out["extensions"] = Value::Object(ext);
        doc.uses(VISIBILITY_EXTENSION);
    }
    let children: Vec<NodeId> = s.graph.children(id).to_vec();
    let mut mesh_shapes = Vec::new();
    let mut camera_shapes = Vec::new();
    let mut light_shapes = Vec::new();
    for &c in &children {
        if !crate::dag::is_shape(&s.graph, c) {
            continue;
        }
        let Some(sn) = s.graph.node(c) else { continue };
        if sn.bool(crate::transform::DagNode::INTERMEDIATE_OBJECT) {
            continue;
        }
        if visible_shape(&s.graph, c) {
            mesh_shapes.push(c);
        } else if sn.ty().is_a("camera") {
            camera_shapes.push(c);
        } else if sn.ty().is_a("light") {
            if gltf_light_type(&sn.ty().name).is_some() {
                light_shapes.push(c);
            } else {
                doc.note(format!("{path}: a {} light is not supported by KHR_lights_punctual, so it was left out", sn.ty().name));
            }
        } else if sn.ty().is_a("locator") {
            // A locator is a transform position in glTF: the node itself carries it and no shape is written.
        } else {
            doc.note(format!("{path}: a {} shape is not written", sn.ty().name));
        }
    }
    let transform_children_exported = children.iter().any(|&c| {
        is_transform(&s.graph, c)
            && (has_exportable_below(&s.graph, c) || doc.needed.contains(&c) || contains_selected(&s.graph, c, &doc.explicit))
    });
    // A quantized mesh's dequantization transform must not move the node's children, cameras or lights, so a mesh
    // sharing its node with any of those rides on a child node of its own instead.
    let direct_mesh_allowed =
        mesh_shapes.len() == 1 && camera_shapes.is_empty() && light_shapes.is_empty() && !transform_children_exported;
    let mut below = Vec::new();
    let mut own_skin = None;
    let mut own_node_dequant = None;
    let mut own_skin_dequant = None;
    let mut own_morph = Vec::new();
    for (k, shape) in mesh_shapes.iter().enumerate() {
        doc.pending_morph.clear();
        let Some((mesh_index, skin, dequant)) = mesh(doc, s, *shape, out_dir, embed) else {
            doc.note(format!("{}: no mesh was written, so it was left out", s.graph.path(*shape)));
            continue;
        };
        let morph = std::mem::take(&mut doc.pending_morph);
        counts.1 += 1;
        if k == 0 {
            if dequant.is_some() && skin.is_none() && !direct_mesh_allowed {
                let mut child = json!({"name": leaf(&s.graph, *shape), "mesh": mesh_index});
                write_transform(&mut child, dequant.unwrap());
                doc.nodes.push(child);
                let child_index = doc.nodes.len() - 1;
                below.push(child_index);
                doc.dequant_node.insert(child_index, dequant.unwrap());
                if !morph.is_empty() {
                    doc.morphed.push((child_index, morph));
                }
                continue;
            }
            out["mesh"] = json!(mesh_index);
            own_skin = skin;
            if let Some(d) = dequant {
                if skin.is_some() {
                    own_skin_dequant = Some(d);
                } else {
                    m *= d;
                    own_node_dequant = Some(d);
                }
            }
            if !morph.is_empty() {
                own_morph = morph;
            }
        } else {
            // glTF has one mesh to a node: a second shape rides on a node of its own.
            let mut child = json!({"name": leaf(&s.graph, *shape), "mesh": mesh_index});
            if let Some(d) = dequant {
                if skin.is_none() {
                    write_transform(&mut child, d);
                }
            }
            doc.nodes.push(child);
            let child_index = doc.nodes.len() - 1;
            below.push(child_index);
            if let Some(d) = dequant {
                if skin.is_some() {
                    doc.dequant_skin.insert(child_index, d);
                } else {
                    doc.dequant_node.insert(child_index, d);
                }
            }
            if !morph.is_empty() {
                doc.morphed.push((child_index, morph));
            }
            if let Some(sk) = skin {
                doc.bound.push((child_index, sk));
            }
        }
    }
    if let Some((&cam_shape, rest)) = camera_shapes.split_first() {
        if let Some(index) = write_camera(doc, &s.graph, cam_shape, id, &path) {
            out["camera"] = json!(index);
        }
        for &extra in rest {
            doc.note(format!("{path}: only one camera can be attached to a node, so {} was left out", leaf(&s.graph, extra)));
        }
    }
    if let Some((&light_shape, rest)) = light_shapes.split_first() {
        if let Some(index) = write_light(doc, &s.graph, light_shape, id, &path) {
            if !out.get("extensions").is_some_and(Value::is_object) {
                out["extensions"] = json!({});
            }
            out["extensions"][LIGHTS_EXTENSION] = json!({"light": index});
        }
        for &extra in rest {
            doc.note(format!("{path}: only one light can be attached to a node, so {} was left out", leaf(&s.graph, extra)));
        }
    }
    for c in children {
        // What leads to a mesh, camera or light, a selected transform, and the joints skins use.
        if is_transform(&s.graph, c) {
            if has_exportable_below(&s.graph, c) || doc.needed.contains(&c) || contains_selected(&s.graph, c, &doc.explicit) {
                below.push(node(doc, s, c, false, out_dir, embed, counts));
            } else {
                note_omitted_transform(doc, &s.graph, c);
            }
        }
    }
    write_transform(&mut out, m);
    if !below.is_empty() {
        out["children"] = json!(below);
    }
    counts.0 += 1;
    doc.nodes.push(out);
    let index = doc.nodes.len() - 1;
    doc.node_of.insert(id, index);
    if top {
        doc.tops.insert(id);
    }
    if let Some(d) = own_node_dequant {
        doc.dequant_node.insert(index, d);
    }
    if let Some(d) = own_skin_dequant {
        doc.dequant_skin.insert(index, d);
    }
    if let Some(sk) = own_skin {
        doc.bound.push((index, sk));
    }
    if !own_morph.is_empty() {
        doc.morphed.push((index, own_morph));
    }
    index
}

/// Frames from start to end inclusive, stepping one frame and keeping a fractional end.
fn animation_frames(start: f64, end: f64) -> Vec<f64> {
    if !start.is_finite() || !end.is_finite() || end < start - 1e-9 {
        return Vec::new();
    }
    let mut f = Vec::new();
    let mut t = start;
    while t < end - 1e-9 {
        f.push(t);
        t += 1.0;
    }
    f.push(end);
    f
}

struct AnimSamples {
    t: Vec<Vec<DVec3>>,
    r: Vec<Vec<DQuat>>,
    s: Vec<Vec<DVec3>>,
    w: Vec<Vec<f64>>,
}

fn sample_animation(
    basis: DMat4,
    g: &mut Graph,
    nodes: &[(NodeId, usize, bool)],
    dequant: &HashMap<usize, DMat4>,
    morphed: &[(usize, Vec<MorphWeight>)],
    frames: &[f64],
) -> AnimSamples {
    let fps = crate::anim::fps();
    let mut out = AnimSamples {
        t: vec![Vec::new(); nodes.len()],
        r: vec![Vec::new(); nodes.len()],
        s: vec![Vec::new(); nodes.len()],
        w: vec![Vec::new(); morphed.len()],
    };
    for &f in frames {
        g.at_time(f / fps, |g| {
            g.evaluate();
            for (k, &(id, _, top)) in nodes.iter().enumerate() {
                let Some(n) = g.node(id) else { continue };
                let m = n.matrix(if top { Transform::WORLD_MATRIX } else { Transform::MATRIX });
                let semantic = node_semantic(g, id);
                let parent_semantic = if top {
                    false
                } else {
                    let p = g.parent(id);
                    p != NO_NODE && node_semantic(g, p)
                };
                let mut scene = match (parent_semantic, semantic) {
                    (false, false) => basis * m * basis.inverse(),
                    (false, true) => basis * m,
                    (true, false) => m * basis.inverse(),
                    (true, true) => m,
                };
                scene.w_axis = (scene.w_axis.truncate() * SCALE).extend(1.0);
                if let Some(d) = dequant.get(&nodes[k].1) {
                    scene *= *d;
                }
                let (scale, rotation, translation) = scene.to_scale_rotation_translation();
                let mut r = rotation.normalize();
                // The short way round from the last sample, so the reader doesn't spin.
                if let Some(prev) = out.r[k].last() {
                    if prev.dot(r) < 0.0 {
                        r = -r;
                    }
                }
                out.t[k].push(translation);
                out.r[k].push(r);
                out.s[k].push(scale);
            }
            for (k, (_, ws)) in morphed.iter().enumerate() {
                for w in ws {
                    let envelope = g.node(w.blend).map_or(1.0, |x| x.data().float(crate::deform::ENVELOPE));
                    let v = g.value(&crate::plug::PlugRef::element(w.blend, crate::deform_blend::WEIGHT as i32, w.index)).ok().and_then(|v| v.scalar()).unwrap_or(0.0);
                    out.w[k].push(v * envelope);
                }
            }
        });
    }
    out
}

/// Writes one sampled take's changing channels; false when nothing changed.
fn push_sampled_animation(
    doc: &mut Doc,
    nodes: &[(NodeId, usize, bool)],
    morphed: &[(usize, Vec<MorphWeight>)],
    samples: &AnimSamples,
    frames: &[f64],
    start: f64,
    name: &str,
) -> bool {
    let fps = crate::anim::fps();
    let times: Vec<f32> = frames.iter().map(|f| ((f - start) / fps) as f32).collect();
    let mut samplers = Vec::new();
    let mut channels = Vec::new();
    let mut input = None;
    let mut add = |doc: &mut Doc, node: usize, path: &str, data: Vec<f32>, kind: &str, width: usize| {
        let i = *input.get_or_insert_with(|| doc.floats_in(&times, 1, "SCALAR", true, None));
        let o = doc.floats_in(&data, width, kind, false, None);
        samplers.push(json!({"input": i, "output": o, "interpolation": "LINEAR"}));
        channels.push(json!({"sampler": samplers.len() - 1, "target": {"node": node, "path": path}}));
    };
    let varies3 = |v: &[DVec3]| v.iter().any(|x| (*x - v[0]).length() > 1e-7);
    for (k, &(_, index, _)) in nodes.iter().enumerate() {
        if samples.t[k].is_empty() {
            continue;
        }
        if varies3(&samples.t[k]) {
            add(doc, index, "translation", samples.t[k].iter().flat_map(|v| v.as_vec3().to_array()).collect(), "VEC3", 3);
        }
        if samples.r[k].iter().any(|q| q.dot(samples.r[k][0]).abs() < 1.0 - 1e-9) {
            add(doc, index, "rotation", samples.r[k].iter().flat_map(|q| q.as_quat().to_array()).collect(), "VEC4", 4);
        }
        if varies3(&samples.s[k]) {
            add(doc, index, "scale", samples.s[k].iter().flat_map(|v| v.as_vec3().to_array()).collect(), "VEC3", 3);
        }
    }
    for (k, (index, ws)) in morphed.iter().enumerate() {
        let n = ws.len();
        if n == 0 || samples.w[k].len() < n {
            continue;
        }
        let first = &samples.w[k][..n];
        if samples.w[k].chunks(n).any(|c| c.iter().zip(first).any(|(a, b)| (a - b).abs() > 1e-7)) {
            add(doc, *index, "weights", samples.w[k].iter().map(|&x| x as f32).collect(), "SCALAR", 1);
        }
    }
    if channels.is_empty() {
        return false;
    }
    doc.animations.push(json!({"name": name, "samplers": samplers, "channels": channels}));
    true
}

/// Samples each exported node and morph weight once a frame from `start` to `end`. Character clips on the exported
/// nodes go out as one named animation each; otherwise the timeline goes out as one "Take 001" animation.
fn write_animation(doc: &mut Doc, g: &mut Graph, start: f64, end: f64, explicit_range: bool) {
    let nodes: Vec<(NodeId, usize, bool)> = {
        let mut v: Vec<(NodeId, usize, bool)> = doc.node_of.iter().map(|(&id, &i)| (id, i, doc.tops.contains(&id))).collect();
        v.sort_by_key(|x| x.1);
        v
    };
    let morphed = doc.morphed.clone();
    let basis = doc.basis;
    let exported_nodes: HashSet<NodeId> = doc.node_of.keys().copied().collect();
    let morph_blends: HashSet<NodeId> = morphed.iter().flat_map(|(_, ws)| ws.iter().map(|w| w.blend)).collect();
    let clips = crate::characters::scheduled_clips(g);
    let mut characters: Vec<NodeId> = Vec::new();
    for clip in &clips {
        if !characters.contains(&clip.character) {
            characters.push(clip.character);
        }
    }
    let mut relevant_any = false;
    for c in characters {
        let entries = crate::characters::member_entries(g, c);
        let relevant: HashSet<i32> = entries
            .iter()
            .filter(|(_, p)| exported_nodes.contains(&p.node) || (morph_blends.contains(&p.node) && p.element >= 0))
            .map(|(element, _)| *element)
            .collect();
        if relevant.is_empty() {
            continue;
        }
        relevant_any = true;
        let character_clips: Vec<_> = clips.iter().filter(|x| x.character == c).collect();
        for clip in character_clips {
            let label = if clip.name.is_empty() { "clip".to_string() } else { clip.name.clone() };
            if clip.members.is_empty() {
                doc.note(format!("clip {label}: has no curves, left out"));
                continue;
            }
            if !clip.members.iter().any(|m| relevant.contains(m)) {
                doc.note(format!("clip {label}: drives no exported channels, left out"));
                continue;
            }
            let (mut lo, mut hi) = (clip.start, clip.end);
            if explicit_range {
                lo = lo.max(start);
                hi = hi.min(end);
            }
            if !lo.is_finite() || !hi.is_finite() || hi < lo - 1e-9 {
                doc.note(format!("clip {label}: has no frames in the requested range, left out"));
                continue;
            }
            let frames = animation_frames(lo, hi);
            if frames.len() < 2 {
                doc.note(format!("clip {label}: has no frame range, left out"));
                continue;
            }
            let samples = crate::characters::with_only_clip(g, c, clip.index, |g| {
                sample_animation(basis, g, &nodes, &doc.dequant_node, &morphed, &frames)
            });
            if !push_sampled_animation(doc, &nodes, &morphed, &samples, &frames, lo, &clip.name) {
                doc.note(format!("clip {label}: no channels change, left out"));
            }
        }
    }
    if relevant_any {
        return;
    }
    let frames = animation_frames(start, end);
    if frames.len() < 2 {
        return;
    }
    let dequant = doc.dequant_node.clone();
    let samples = sample_animation(basis, g, &nodes, &dequant, &morphed, &frames);
    push_sampled_animation(doc, &nodes, &morphed, &samples, &frames, start, "Take 001");
}

/// The joints the skins under these objects use, each with everything above it.
pub(crate) fn skeletons(g: &Graph, tops: &[NodeId]) -> HashSet<NodeId> {
    let mut needed = HashSet::new();
    let mut stack: Vec<NodeId> = tops.to_vec();
    while let Some(id) = stack.pop() {
        for &c in g.children(id) {
            if is_transform(g, c) {
                stack.push(c);
            } else if visible_shape(g, c) {
                let Some(sk) = crate::skin::skin_of(g, c) else { continue };
                for (_, joint) in crate::skin::influences(g, sk) {
                    let mut at = joint;
                    while at != NO_NODE && needed.insert(at) {
                        at = g.parent(at);
                    }
                }
            }
        }
    }
    needed
}

/// The common skeleton root of a skin's joints, as its glTF node index when every joint is in what was exported.
fn common_skeleton_root(g: &Graph, joints: &[NodeId], node_of: &HashMap<NodeId, usize>) -> Option<usize> {
    let first = *joints.first()?;
    let mut chain = Vec::new();
    let mut at = first;
    while at != NO_NODE {
        chain.push(at);
        at = g.parent(at);
    }
    let others: Vec<Vec<NodeId>> = joints[1..]
        .iter()
        .map(|&joint| {
            let mut chain = Vec::new();
            let mut at = joint;
            while at != NO_NODE {
                chain.push(at);
                at = g.parent(at);
            }
            chain
        })
        .collect();
    chain.into_iter().find(|candidate| others.iter().all(|c| c.contains(candidate))).and_then(|root| node_of.get(&root).copied())
}

/// The skin objects, once every joint has its node: the joints in the skin's own order, their inverse bind matrices
/// and the skeleton root.
fn write_skins(doc: &mut Doc, g: &Graph) {
    let mut written: HashMap<NodeId, Option<usize>> = HashMap::new();
    for (node_index, sk) in doc.bound.clone() {
        let index = match written.get(&sk) {
            Some(i) => *i,
            None => {
                let made = (|| {
                    let bind = crate::skin::bind_of(g, sk)?;
                    let mut joints = Vec::new();
                    let mut joint_ids = Vec::new();
                    let mut inverse = Vec::new();
                    for (element, joint) in crate::skin::influences(g, sk) {
                        joint_ids.push(joint);
                        joints.push(*doc.node_of.get(&joint)?);
                        // A point of the mesh at the bind, seen from the joint as it stood then.
                        let pre = bind.bind_pre.get(element as usize).copied().unwrap_or(DMat4::IDENTITY);
                        let mut inv = doc.matrix(pre * bind.geom);
                        if let Some(d) = doc.dequant_skin.get(&node_index) {
                            inv *= *d;
                        }
                        inverse.push(inv);
                    }
                    if joints.is_empty() {
                        return None;
                    }
                    let accessor = doc.matrices(&inverse);
                    let mut skin = json!({"name": g.path(sk), "joints": joints, "inverseBindMatrices": accessor});
                    if let Some(skeleton) = common_skeleton_root(g, &joint_ids, &doc.node_of) {
                        skin["skeleton"] = json!(skeleton);
                    }
                    doc.skins.push(skin);
                    Some(doc.skins.len() - 1)
                })();
                if made.is_none() {
                    doc.note(format!("{}: a joint of it is not in what was exported, so its mesh went out without a skin", g.path(sk)));
                }
                written.insert(sk, made);
                made
            }
        };
        if let Some(i) = index {
            doc.nodes[node_index]["skin"] = json!(i);
        }
    }
}

/// Writes the objects (and what is under them) to `path`: `.glb` is binary, anything else JSON. Returns what was
/// written and what was left out.
pub fn export(s: &mut Session, path: &str, objects: &[NodeId], opts: &Options) -> CmdResult {
    let up_z = opts.up_z;
    let out = PathBuf::from(path);
    let glb = out.extension().is_some_and(|e| e.eq_ignore_ascii_case("glb"));
    let out_dir = out.parent().map(Path::to_path_buf).unwrap_or_default();
    s.graph.evaluate();
    // Each object once, and not one that another being exported already holds. Explicitly named or selected
    // transforms are written even when they hold no mesh, camera or light.
    let mut requested: Vec<NodeId> = Vec::new();
    let mut explicit: HashSet<NodeId> = HashSet::new();
    for &id in objects {
        let t = if is_transform(&s.graph, id) { id } else { crate::dag::transform_of(&s.graph, id) };
        if !is_transform(&s.graph, t) {
            continue;
        }
        explicit.insert(t);
        if !requested.contains(&t) {
            requested.push(t);
        }
    }
    let mut tops = requested.clone();
    let all = requested.clone();
    tops.retain(|&t| {
        let mut p = s.graph.parent(t);
        while p != NO_NODE {
            if all.contains(&p) {
                return false;
            }
            p = s.graph.parent(p);
        }
        true
    });
    // From the scene's up axis to the file's: a quarter turn about X one way or the other, or nothing.
    let basis = match (crate::world::up_z(), up_z) {
        (true, false) => DMat4::from_rotation_x(-std::f64::consts::FRAC_PI_2),
        (false, true) => DMat4::from_rotation_x(std::f64::consts::FRAC_PI_2),
        _ => DMat4::IDENTITY,
    };
    // Skeletons go out with the meshes bound to them: a joint's top-most parent is exported if nothing asked for holds it.
    let needed = if opts.skins { skeletons(&s.graph, &tops) } else { HashSet::new() };
    let rest_tf: HashMap<NodeId, (DMat4, DMat4)> = if crate::characters::scheduled_clips(&s.graph).is_empty() {
        HashMap::new()
    } else {
        let rest = crate::characters::with_all_clips_disabled(&mut s.graph, |g| {
            g.evaluate();
            let mut maps = HashMap::new();
            for id in g.nodes() {
                if let Some(n) = g.node(id) {
                    if n.ty().is_a("transform") {
                        maps.insert(id, (n.matrix(Transform::MATRIX), n.matrix(Transform::WORLD_MATRIX)));
                    }
                }
            }
            maps
        });
        s.graph.evaluate();
        rest
    };
    let mut doc = Doc { basis, needed, explicit, opts: Some(opts.clone()), rest_tf, ..Default::default() };
    let mut skeleton_tops: Vec<NodeId> = doc.needed.iter().copied().filter(|&j| s.graph.parent(j) == NO_NODE).collect();
    skeleton_tops.sort_unstable();
    for t in skeleton_tops {
        if !tops.contains(&t) {
            tops.push(t);
        }
    }
    let mut counts = (0usize, 0usize);
    let mut roots = Vec::new();
    for t in tops {
        // A joint under something that was asked for is written there, in its place.
        if doc.node_of.contains_key(&t) {
            continue;
        }
        roots.push(node(&mut doc, s, t, true, &out_dir, glb, &mut counts));
    }
    if counts.0 == 0 {
        fail!("exportGltf: nothing to export");
    }
    write_skins(&mut doc, &s.graph);
    if let Some((a, b)) = opts.animation {
        write_animation(&mut doc, &mut s.graph, a, b, opts.animation_range_explicit);
    }
    if up_z {
        doc.note("written Z up: the format is Y up, and a reader that follows it will turn the scene");
    }
    while doc.bin.len() % 4 != 0 {
        doc.bin.push(0);
    }
    let mut sibling_bin: Option<PathBuf> = None;
    let mut buffer = json!({"byteLength": doc.bin.len()});
    if !glb && !doc.views.is_empty() {
        if opts.separate_buffer {
            let bin_path = out.with_extension("bin");
            let name = bin_path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "buffer.bin".into());
            buffer["uri"] = json!(encode_uri_path(Path::new(&name)));
            sibling_bin = Some(bin_path);
        } else {
            buffer["uri"] = json!(format!("data:application/octet-stream;base64,{}", base64(&doc.bin)));
        }
    }
    let mut scene_obj = json!({"nodes": roots});
    if let Some(name) = &s.extras.more.gltf_scene_name {
        scene_obj["name"] = json!(name);
    }
    if let Some(extras) = &s.extras.more.gltf_scene_extras {
        scene_obj["extras"] = extras.clone();
    }
    let mut root = json!({
        "asset": {"version": "2.0", "generator": format!("Aztek {}", env!("CARGO_PKG_VERSION"))},
        "scene": 0,
        "scenes": [scene_obj],
        "nodes": doc.nodes,
    });
    if !doc.meshes.is_empty() {
        root["meshes"] = json!(doc.meshes);
    }
    if !doc.views.is_empty() {
        root["buffers"] = json!([buffer]);
        root["bufferViews"] = json!(doc.views);
        root["accessors"] = json!(doc.accessors);
    }
    if !doc.cameras.is_empty() {
        root["cameras"] = json!(doc.cameras);
    }
    if !doc.lights.is_empty() {
        let mut ext = Map::new();
        ext.insert(LIGHTS_EXTENSION.to_string(), json!({"lights": doc.lights}));
        root["extensions"] = Value::Object(ext);
    }
    for (key, list) in [("materials", &doc.materials), ("textures", &doc.textures), ("images", &doc.images), ("samplers", &doc.samplers), ("skins", &doc.skins), ("animations", &doc.animations)] {
        if !list.is_empty() {
            root[key] = json!(list);
        }
    }
    doc.extensions.sort_unstable();
    doc.extensions_required.sort_unstable();
    if !doc.extensions.is_empty() {
        root["extensionsUsed"] = json!(doc.extensions);
    }
    if !doc.extensions_required.is_empty() {
        root["extensionsRequired"] = json!(doc.extensions_required);
    }
    let bytes = if glb {
        let mut text = root.to_string().into_bytes();
        while text.len() % 4 != 0 {
            text.push(b' ');
        }
        let has_bin = !doc.bin.is_empty();
        let total = 12 + 8 + text.len() + if has_bin { 8 + doc.bin.len() } else { 0 };
        let mut file = Vec::with_capacity(total);
        file.extend_from_slice(b"glTF");
        file.extend_from_slice(&2u32.to_le_bytes());
        file.extend_from_slice(&(total as u32).to_le_bytes());
        file.extend_from_slice(&(text.len() as u32).to_le_bytes());
        file.extend_from_slice(b"JSON");
        file.extend_from_slice(&text);
        if has_bin {
            file.extend_from_slice(&(doc.bin.len() as u32).to_le_bytes());
            file.extend_from_slice(b"BIN\0");
            file.extend_from_slice(&doc.bin);
        }
        file
    } else {
        serde_json::to_vec_pretty(&root).unwrap_or_default()
    };
    if let Some(bin_path) = sibling_bin {
        if std::fs::write(&bin_path, &doc.bin).is_err() {
            fail!("exportGltf: can't write {}", aztek_core::paths::to_utf8(&bin_path));
        }
    }
    if std::fs::write(&out, bytes).is_err() {
        fail!("exportGltf: can't write {path}");
    }
    Ok(json!({"path": path, "nodes": counts.0, "meshes": counts.1, "cameras": doc.cameras.len(), "lights": doc.lights.len(), "materials": doc.materials.len(), "textures": doc.textures.len(), "skins": doc.skins.len(), "animations": doc.animations.len(), "notes": doc.notes}))
}

/// The commands the glTF plug-in brings.
pub const COMMANDS: &[&str] = &["exportGltf"];

pub fn register(c: &mut Commands<Session>) {
    c.register(
        CommandDef::<Session>::new(
            "exportGltf",
            "Export to glTF 2.0: a .glb file (binary, textures inside it) or a .gltf file (JSON, textures by relative path \
             and by default its buffer embedded). Images outside the output folder are copied beside the .gltf so its \
             URIs stay relative. The objects named, or the selection, with what is under them: hierarchy, meshes as they \
             stand, normals, tangents, UV sets, vertex colours, metallic-roughness materials (base colour, metalness and \
             roughness factors and packed texture channels, tangent-space normal map and scale, occlusion attribute map \
             and strength, emission factor/texture/strength, alpha OPAQUE/MASK/BLEND with cutoff, doubleSided from the \
             shape, KHR_texture_transform rotation, KHR_materials_unlit and clearcoat, transmission, IOR, specular, \
             sheen and anisotropy extensions), skins (joints, weights, bind matrices) and blend shapes (morph targets), \
             in metres. Stored tangents are kept when valid and generated from the first UV set otherwise. The file is Y \
             up, as the format is: a Z-up scene is converted, with no node added to carry the turn. -upAxis z writes Z up \
             instead. -separateBuffer writes a .gltf buffer as a sibling .bin. -quantize writes positions, normals, \
             tangents and UVs quantized with KHR_mesh_quantization, listing it in extensionsUsed and \
             extensionsRequired. WebP textures are written with EXT_texture_webp in extensionsUsed and \
             extensionsRequired, without a PNG/JPEG fallback. -animation samples transforms and morph \
             weights once a frame with LINEAR samplers: character clips on the exported objects become named animations \
             over their clip ranges (cycles and scale included, resampled from the scene curves), otherwise the timeline \
             is sampled over -startTime to -endTime as Take 001; explicit -startTime/-endTime also clip clip animations. \
             -materials, -skins and -blendShapes false leave those out. Selected transform-only nodes and intermediate \
             transforms export as nodes; selected or child cameras and lights export as perspective/orthographic \
             cameras and KHR_lights_punctual directional, point and spot lights, while unrelated empty branches and \
             non-mesh shapes are left out with notes. Node extras and KHR_node_visibility are kept, and \
             KHR_lights_punctual appears in extensionsUsed only when lights are written. -all exports every top-level \
             object except the startup cameras. Lossy or unsupported material/light mappings and empty or unsupported \
             clips are listed in the result notes.",
            |s, a| {
                let Some(path) = a.pos_str(0).map(str::to_string) else { fail!("exportGltf: path required") };
                let mut ids = Vec::new();
                for k in 1..a.positional.len() {
                    let Some(name) = a.pos_str(k) else { continue };
                    match s.graph.find(name) {
                        Ok(Some(id)) => ids.push(id),
                        _ => fail!("exportGltf: no object named {name}"),
                    }
                }
                if a.bool("all") {
                    let g = &s.graph;
                    let mut every = g.nodes();
                    every.sort_unstable();
                    ids = every
                        .into_iter()
                        .filter(|&id| is_transform(g, id) && g.parent(id) == NO_NODE && !crate::cameras::is_startup(g, id))
                        .collect();
                } else if ids.is_empty() {
                    ids = s.graph.selection().to_vec();
                }
                if ids.is_empty() {
                    fail!("exportGltf: nothing selected");
                }
                let up = a.string("upAxis", "y").to_ascii_lowercase();
                if up != "y" && up != "z" {
                    fail!("exportGltf: -upAxis is y or z");
                }
                let on = |flag: &str| a.get(flag).and_then(|v| v.as_bool()).unwrap_or(true);
                let animation = a.bool("animation").then(|| {
                    let r = crate::anim::range();
                    (a.get("startTime").and_then(|v| v.as_f64()).unwrap_or(r.min), a.get("endTime").and_then(|v| v.as_f64()).unwrap_or(r.max))
                });
                let animation_range_explicit = a.get("startTime").is_some_and(|v| !v.is_null()) || a.get("endTime").is_some_and(|v| !v.is_null());
                let opts = Options {
                    up_z: up == "z",
                    materials: on("materials"),
                    skins: on("skins"),
                    blend_shapes: on("blendShapes"),
                    separate_buffer: a.bool("separateBuffer"),
                    animation,
                    animation_range_explicit,
                    quantize: a.bool("quantize"),
                };
                export(s, &path, &ids, &opts)
            },
        )
        .positional("path objects...")
        .flag(FlagDef::new("all", "all", ArgType::Bool, Value::Null, "Every top-level object, not the selection."))
        .flag(FlagDef::new("upAxis", "up", ArgType::String, Value::Null, "The file's up axis: y (the format's, the default) or z."))
        .flag(FlagDef::new("materials", "mat", ArgType::Bool, Value::Null, "Materials and their textures (on by default)."))
        .flag(FlagDef::new("skins", "sk", ArgType::Bool, Value::Null, "Skins: joints, weights and bind matrices (on by default)."))
        .flag(FlagDef::new("blendShapes", "bs", ArgType::Bool, Value::Null, "Blend shapes as morph targets (on by default)."))
        .flag(FlagDef::new("separateBuffer", "sb", ArgType::Bool, Value::Null, "Write a .gltf buffer as a sibling .bin file instead of embedding it (off by default; ignored for .glb)."))
        .flag(FlagDef::new("quantize", "qz", ArgType::Bool, Value::Null, "Quantize mesh positions, normals, tangents and UVs with KHR_mesh_quantization (off by default)."))
        .flag(FlagDef::new("animation", "an", ArgType::Bool, Value::Null, "Transforms and morph weights sampled once a frame."))
        .flag(FlagDef::new("startTime", "st", ArgType::Float, Value::Null, "First frame of the animation (the playback start by default)."))
        .flag(FlagDef::new("endTime", "et", ArgType::Float, Value::Null, "Last frame of the animation (the playback end by default)."))
        .undoable(false),
    );
}
