//! glTF 2.0 import: `.gltf` (JSON, its buffers inside it or in files beside it) and `.glb`.
//!
//! Read: the default scene's node hierarchy (or all nodes when the file names no default scene), transform-only
//! nodes and empties, node names and `extras`, `KHR_node_visibility` visibility, perspective and orthographic cameras
//! (vertical field of view, aspect ratio, xmag/ymag, focal length and film back, near/far clipping and camera extras)
//! and `KHR_lights_punctual` directional, point and spot lights (colour, intensity, range and cone angles), triangle,
//! triangle strip and triangle fan meshes with `POSITION`, `NORMAL`, `TANGENT`,
//! `COLOR_0` and every `TEXCOORD_n` set, morph targets with their `POSITION`/`NORMAL`/`TANGENT` deltas, names and
//! default weights, and each material's metallic-roughness channels as a standard surface: base colour factor and
//! sRGB texture, metalness and roughness factors with the packed B/G texture, tangent-space normal texture and scale,
//! occlusion texture and strength (on a custom attribute), emissive factor/texture and strength, alpha modes with
//! cutoffs on metadata attributes, double-sidedness on the shapes, `KHR_texture_transform` scale/offset/rotation,
//! `KHR_materials_unlit` and the supported clearcoat, transmission, IOR, specular, sheen and anisotropy extensions.
//! Core accessors with `byteStride`, normalized integer components and sparse overrides are decoded, keeping each
//! corner's index mapping, normals, tangents, colours and UV sets. Morph targets make a blendShape deformer with one
//! target per glTF target, in target order, its names as aliases and its weights as they stand. Skins read every
//! `JOINTS_n`/`WEIGHTS_n` set, normalize weights, read column-major `inverseBindMatrices` (identity when absent), keep
//! multiple skins and make a skinCluster with the joints' bind pre-matrices, weights and bind pose. A skinned mesh uses
//! glTF's skin space: the mesh node's own and ancestor transforms are ignored for skinning, while non-skinned meshes
//! keep theirs. Core images from relative files beside the `.gltf` (percent-decoded and kept inside its folder), data
//! URIs and `.glb` bufferViews are decoded as PNG or JPEG and cached as image files, with samplers and textures shared
//! across material channels. The file is metres and Y up: lengths come in as centimetres, and into a Z-up scene
//! everything changes basis, so nothing carries a turn the file did not have. Nodes a skin names come in as joints.
//! Animations read channels targeting node translation, rotation, scale and morph weights with STEP, LINEAR and
//! CUBICSPLINE interpolation. Times convert from seconds to frames at the scene rate, each animation becomes a named
//! source clip and scheduled take on a generated character, the first take is enabled and later takes are disabled on
//! their own tracks, and the playback range spans the imported takes. Translation, scale and weights keep their keys
//! and tangents; rotation LINEAR slerps and CUBICSPLINE evaluates the quaternion Hermite spline, sampled at key and
//! frame times into Euler clip curves. Invalid samplers, channels, targets, times and counts are diagnosed
//! deterministically. Camera and light nodes keep their local -Z semantic direction when the axes change, converting
//! their transform in a Z-up scene accordingly, and lights join the default light set with inverse-square decay.
//! Skipped scenes and nodes, invalid or unsupported camera/light properties and missing references are diagnosed
//! deterministically. `KHR_mesh_quantization` accessors (normalized or raw byte, short and integer attributes with
//! their node or skin dequantization transform) and `EXT_texture_webp` images are read. `KHR_draco_mesh_compression`,
//! `EXT_meshopt_compression` and `KHR_texture_basisu` are not decoded: optional uses warn and leave the fallback data
//! in place, while required uses fail with an actionable diagnostic. Point and line primitives, and unsupported
//! material extensions or channels, are left out. Features the importer leaves out or maps lossily are logged as
//! warnings, once each and in a fixed order.
//!
//! A required extension fails the import unless it is one this importer applies (`KHR_texture_transform`, the
//! supported `KHR_materials_*` extensions, `KHR_lights_punctual`, `KHR_node_visibility`, `KHR_mesh_quantization` and
//! `EXT_texture_webp`). Malformed, duplicate or inconsistent `extensionsUsed`/`extensionsRequired` lists fail.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io::Cursor;
use std::path::{Path, PathBuf};

use aztek_ops::{fail, CmdResult, CommandDef, Commands};
use glam::{DMat3, DMat4, DQuat, DVec3};
use serde_json::Value;

use crate::anim::{Key, Keys, Tangent};
use crate::import_build::{
    build_all, clean_name, Extras, Hardness, ImpBlend, ImpCamera, ImpCustom, ImpCustomValue, ImpLight, ImpMaterial,
    ImpMesh, ImpMorphData, ImpMorphTarget, ImpNode, ImpSkin, ImpTexture, ImpTextureNode, TexUse,
};
use crate::session::Session;

/// Metres to centimetres.
const SCALE: f64 = 100.0;

/// glTF material extensions this importer applies.
const MATERIAL_EXTENSIONS: &[&str] = &[
    "KHR_texture_transform",
    "KHR_materials_unlit",
    "KHR_materials_emissive_strength",
    "KHR_materials_clearcoat",
    "KHR_materials_transmission",
    "KHR_materials_ior",
    "KHR_materials_specular",
    "KHR_materials_sheen",
    "KHR_materials_anisotropy",
];

/// Punctual lights, read and written.
pub(crate) const LIGHTS_EXTENSION: &str = "KHR_lights_punctual";
/// Node visibility, read and written on nodes whose visibility is off.
pub(crate) const VISIBILITY_EXTENSION: &str = "KHR_node_visibility";
/// Quantized mesh attributes, read and written on request.
pub(crate) const QUANTIZATION_EXTENSION: &str = "KHR_mesh_quantization";
/// WebP textures, read and written for WebP image files.
pub(crate) const WEBP_EXTENSION: &str = "EXT_texture_webp";
/// Draco-compressed geometry, not decoded.
pub(crate) const DRACO_EXTENSION: &str = "KHR_draco_mesh_compression";
/// Meshopt-compressed buffers, not decoded.
pub(crate) const MESHOPT_EXTENSION: &str = "EXT_meshopt_compression";
/// KTX2/Basis Universal textures, not decoded.
pub(crate) const BASISU_EXTENSION: &str = "KHR_texture_basisu";

/// Metadata attributes the importer keeps on nodes and shapes, and the exporter reads back.
pub(crate) const ATTR_NODE_EXTRAS: &str = "gltfExtras";
pub(crate) const ATTR_CAMERA_NAME: &str = "gltfCameraName";
pub(crate) const ATTR_CAMERA_EXTRAS: &str = "gltfCameraExtras";
pub(crate) const ATTR_FAR_CLIP_INFINITE: &str = "gltfFarClipInfinite";
pub(crate) const ATTR_LIGHT_NAME: &str = "gltfLightName";
pub(crate) const ATTR_LIGHT_EXTRAS: &str = "gltfLightExtras";
pub(crate) const ATTR_LIGHT_RANGE: &str = "gltfLightRange";

fn extension_applied(name: &str) -> bool {
    MATERIAL_EXTENSIONS.contains(&name)
        || matches!(
            name,
            LIGHTS_EXTENSION | VISIBILITY_EXTENSION | QUANTIZATION_EXTENSION | WEBP_EXTENSION
        )
}

/// What to tell the user about a compressed extension this build does not decode.
fn compressed_extension_hint(name: &str) -> Option<&'static str> {
    match name {
        DRACO_EXTENSION => Some(
            "Draco-compressed geometry is not decoded; decompress the mesh or import an uncompressed glTF",
        ),
        MESHOPT_EXTENSION => Some(
            "meshopt-compressed buffers are not decoded; provide uncompressed buffer data or convert the asset",
        ),
        BASISU_EXTENSION => Some(
            "KTX2/Basis Universal textures are not decoded; provide a PNG or JPEG fallback or convert the texture",
        ),
        _ => None,
    }
}

/// A glTF extension name: an alphanumeric prefix and an alphanumeric body, separated by an underscore.
fn valid_extension_name(name: &str) -> bool {
    let Some((prefix, rest)) = name.split_once('_') else { return false };
    !prefix.is_empty()
        && !rest.is_empty()
        && !rest.ends_with('_')
        && prefix.bytes().all(|b| b.is_ascii_alphanumeric())
        && rest.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// Reads and validates `extensionsUsed` or `extensionsRequired`: an array of unique extension names.
fn parse_extension_list(doc: &Value, key: &str) -> Result<Vec<String>, String> {
    let Some(value) = doc.get(key) else { return Ok(Vec::new()) };
    let Some(items) = value.as_array() else {
        return Err(format!("{key} is not an array"));
    };
    let mut out = Vec::with_capacity(items.len());
    let mut seen = BTreeSet::new();
    for (i, item) in items.iter().enumerate() {
        let Some(name) = item.as_str() else {
            return Err(format!("{key}[{i}] is not a string"));
        };
        if !valid_extension_name(name) {
            return Err(format!("{key}[{i}] {name:?} is not a valid extension name"));
        }
        if !seen.insert(name.to_string()) {
            return Err(format!("{key}[{i}]: duplicate extension {name}"));
        }
        out.push(name.to_string());
    }
    Ok(out)
}

/// Film back height used to translate glTF vertical field of view to a focal length, in inches (24 mm).
const FILM_HEIGHT_INCH: f64 = 0.94488;
/// Film back width used when a camera has no aspect ratio, in inches (36 mm).
const FILM_WIDTH_INCH: f64 = 1.41732;

fn unbase64(text: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0u32);
    let mut seen_pad = false;
    let mut pad = 0usize;
    let mut count = 0usize;
    for c in text.bytes() {
        if c.is_ascii_whitespace() {
            continue;
        }
        if c == b'=' {
            seen_pad = true;
            pad += 1;
            count += 1;
            if pad > 2 {
                return Err("invalid base64 padding".into());
            }
            continue;
        }
        if seen_pad {
            return Err("invalid base64 padding".into());
        }
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return Err(format!("invalid base64 byte 0x{c:02X}")),
        };
        acc = acc << 6 | v as u32;
        bits += 6;
        count += 1;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    if count % 4 == 1 || (pad > 0 && count % 4 != 0) {
        return Err("truncated base64 data".into());
    }
    Ok(out)
}

fn percent_decode_bytes(text: &str) -> Result<Vec<u8>, String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = |b: u8| match b {
                b'0'..=b'9' => Some(b - b'0'),
                b'a'..=b'f' => Some(b - b'a' + 10),
                b'A'..=b'F' => Some(b - b'A' + 10),
                _ => None,
            };
            let (Some(hi), Some(lo)) = (bytes.get(i + 1).copied().and_then(hex), bytes.get(i + 2).copied().and_then(hex)) else {
                return Err("invalid percent escape".into());
            };
            out.push(hi << 4 | lo);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    Ok(out)
}

fn percent_decode(text: &str) -> Result<String, String> {
    String::from_utf8(percent_decode_bytes(text)?).map_err(|_| "percent-decoded URI is not UTF-8".into())
}

/// A data URI's declared media type and decoded bytes.
fn parse_data_uri(uri: &str) -> Result<(Option<String>, Vec<u8>), String> {
    let rest = uri.strip_prefix("data:").ok_or("not a data URI")?;
    let (meta, payload) = rest.split_once(',').ok_or("data URI has no comma")?;
    let mut parts = meta.split(';');
    let mime = parts.next().filter(|m| !m.is_empty()).map(|m| m.to_ascii_lowercase());
    let base64 = parts.any(|p| p.eq_ignore_ascii_case("base64"));
    let bytes = if base64 { unbase64(payload)? } else { percent_decode_bytes(payload)? };
    Ok((mime, bytes))
}

fn absolute_normalized(p: &Path) -> PathBuf {
    let full = if p.is_absolute() {
        p.to_path_buf()
    } else {
        std::env::current_dir().unwrap_or_default().join(p)
    };
    aztek_core::paths::normalize(&full)
}

fn uri_scheme(uri: &str) -> bool {
    if uri.starts_with("//") {
        return true;
    }
    uri.find(':').is_some_and(|at| {
        let before = &uri[..at];
        !before.is_empty() && before.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
    })
}

/// A relative URI from a glTF file, percent-decoded and kept inside the file's folder. Returns an absolute path for
/// reading; an unsafe or malformed URI is an error string naming the reason.
fn resolve_relative_uri(base_dir: &Path, uri: &str) -> Result<PathBuf, String> {
    if uri.is_empty() {
        return Err("empty URI".into());
    }
    if uri_scheme(uri) {
        return Err("unsupported URI scheme".into());
    }
    if uri.starts_with('/') || uri.starts_with('\\') {
        return Err("absolute URI is not read".into());
    }
    let decoded = percent_decode(uri)?;
    if decoded.is_empty() || decoded.contains('\0') {
        return Err("malformed URI".into());
    }
    let decoded = decoded.replace('\\', "/");
    let base = absolute_normalized(base_dir);
    let joined = aztek_core::paths::normalize(&base.join(&decoded));
    if !joined.starts_with(&base) {
        return Err("outside the glTF folder".into());
    }
    if let Ok(root) = std::fs::canonicalize(&base) {
        if let Ok(found) = std::fs::canonicalize(&joined) {
            let found = aztek_core::paths::normalize(&found);
            let root = aztek_core::paths::normalize(&root);
            if !found.starts_with(&root) {
                return Err("outside the glTF folder".into());
            }
        }
    }
    Ok(joined)
}

fn read_external(base_dir: &Path, uri: &str) -> Result<(PathBuf, Vec<u8>), String> {
    let path = resolve_relative_uri(base_dir, uri)?;
    match std::fs::read(&path) {
        Ok(bytes) => Ok((path, bytes)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err("missing file".into()),
        Err(_) => Err("could not be read".into()),
    }
}

/// Warnings in the order first raised, without the same one twice.
#[derive(Default)]
struct Notes {
    list: Vec<String>,
    seen: HashSet<String>,
}

impl Notes {
    fn add(&mut self, text: impl Into<String>) {
        let text = text.into();
        if self.seen.insert(text.clone()) {
            self.list.push(text);
        }
    }
}

fn plural(n: usize, one: &str, many: &str) -> String {
    if n == 1 {
        format!("1 {one}")
    } else {
        format!("{n} {many}")
    }
}

fn material_name(m: &Value, k: usize) -> String {
    m["name"].as_str().map_or_else(|| format!("material{}", k + 1), str::to_string)
}

fn primitive_mode_name(mode: u64) -> Option<&'static str> {
    match mode {
        0 => Some("POINTS"),
        1 => Some("LINES"),
        2 => Some("LINE_LOOP"),
        3 => Some("LINE_STRIP"),
        4 => Some("TRIANGLES"),
        5 => Some("TRIANGLE_STRIP"),
        6 => Some("TRIANGLE_FAN"),
        _ => None,
    }
}

fn texcoord_index(name: &str) -> Option<u64> {
    let suffix = name.strip_prefix("TEXCOORD_")?;
    if suffix.is_empty() || !suffix.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    suffix.parse().ok()
}

fn indexed_attribute(name: &str, prefix: &str) -> Option<u64> {
    let suffix = name.strip_prefix(prefix)?;
    if suffix.is_empty() || !suffix.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    suffix.parse().ok()
}

fn supported_attribute(name: &str) -> bool {
    matches!(name, "POSITION" | "NORMAL" | "TANGENT" | "COLOR_0")
        || texcoord_index(name).is_some()
        || indexed_attribute(name, "JOINTS_").is_some()
        || indexed_attribute(name, "WEIGHTS_").is_some()
}

/// glTF sampler wrap modes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum GltfWrap {
    ClampToEdge,
    MirroredRepeat,
    Repeat,
}

impl GltfWrap {
    fn parse(value: &Value) -> Option<Self> {
        match value.as_u64()? {
            33071 => Some(GltfWrap::ClampToEdge),
            33648 => Some(GltfWrap::MirroredRepeat),
            10497 => Some(GltfWrap::Repeat),
            _ => None,
        }
    }

    pub fn code(self) -> u32 {
        match self {
            GltfWrap::ClampToEdge => 33071,
            GltfWrap::MirroredRepeat => 33648,
            GltfWrap::Repeat => 10497,
        }
    }

    pub fn wraps(self) -> bool {
        !matches!(self, GltfWrap::ClampToEdge)
    }

    pub fn mirrors(self) -> bool {
        matches!(self, GltfWrap::MirroredRepeat)
    }
}

/// glTF magnification filters.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GltfMagFilter {
    Nearest,
    Linear,
}

impl GltfMagFilter {
    fn parse(value: &Value) -> Option<Self> {
        match value.as_u64()? {
            9728 => Some(GltfMagFilter::Nearest),
            9729 => Some(GltfMagFilter::Linear),
            _ => None,
        }
    }

    pub fn code(self) -> u32 {
        match self {
            GltfMagFilter::Nearest => 9728,
            GltfMagFilter::Linear => 9729,
        }
    }
}

/// glTF minification filters.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GltfMinFilter {
    Nearest,
    Linear,
    NearestMipmapNearest,
    LinearMipmapNearest,
    NearestMipmapLinear,
    LinearMipmapLinear,
}

impl GltfMinFilter {
    fn parse(value: &Value) -> Option<Self> {
        match value.as_u64()? {
            9728 => Some(GltfMinFilter::Nearest),
            9729 => Some(GltfMinFilter::Linear),
            9984 => Some(GltfMinFilter::NearestMipmapNearest),
            9985 => Some(GltfMinFilter::LinearMipmapNearest),
            9986 => Some(GltfMinFilter::NearestMipmapLinear),
            9987 => Some(GltfMinFilter::LinearMipmapLinear),
            _ => None,
        }
    }

    pub fn code(self) -> u32 {
        match self {
            GltfMinFilter::Nearest => 9728,
            GltfMinFilter::Linear => 9729,
            GltfMinFilter::NearestMipmapNearest => 9984,
            GltfMinFilter::LinearMipmapNearest => 9985,
            GltfMinFilter::NearestMipmapLinear => 9986,
            GltfMinFilter::LinearMipmapLinear => 9987,
        }
    }
}

/// A parsed glTF sampler: wrap modes and filters, ready for material channel binding.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct GltfSampler {
    pub name: Option<String>,
    pub mag_filter: Option<GltfMagFilter>,
    pub min_filter: Option<GltfMinFilter>,
    pub wrap_s: GltfWrap,
    pub wrap_t: GltfWrap,
}

impl Default for GltfSampler {
    fn default() -> Self {
        GltfSampler { name: None, mag_filter: None, min_filter: None, wrap_s: GltfWrap::Repeat, wrap_t: GltfWrap::Repeat }
    }
}

impl GltfSampler {
    /// The sampler settings that affect sampling: names do not split a shared texture file node.
    fn sampling_key(&self) -> (GltfWrap, GltfWrap, Option<GltfMagFilter>, Option<GltfMinFilter>) {
        (self.wrap_s, self.wrap_t, self.mag_filter, self.min_filter)
    }
}

fn parse_sampler(value: &Value, index: usize, notes: &mut Notes) -> GltfSampler {
    let mut out = GltfSampler { name: value["name"].as_str().map(str::to_string), ..Default::default() };
    let checks = [
        ("wrapS", 0usize),
        ("wrapT", 1usize),
    ];
    for (key, slot) in checks {
        if let Some(v) = value.get(key).filter(|v| !v.is_null()) {
            if let Some(parsed) = GltfWrap::parse(v) {
                if slot == 0 {
                    out.wrap_s = parsed;
                } else {
                    out.wrap_t = parsed;
                }
            } else {
                notes.add(format!("sampler {index}: unsupported {key} {v}, repeat used"));
            }
        }
    }
    if let Some(v) = value.get("magFilter").filter(|v| !v.is_null()) {
        match GltfMagFilter::parse(v) {
            Some(f) => out.mag_filter = Some(f),
            None => notes.add(format!("sampler {index}: unsupported magFilter {v}, left out")),
        }
    }
    if let Some(v) = value.get("minFilter").filter(|v| !v.is_null()) {
        match GltfMinFilter::parse(v) {
            Some(f) => out.min_filter = Some(f),
            None => notes.add(format!("sampler {index}: unsupported minFilter {v}, left out")),
        }
    }
    out
}

/// The decoded image formats glTF defines, plus WebP through `EXT_texture_webp`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GltfImageFormat {
    Png,
    Jpeg,
    WebP,
}

impl GltfImageFormat {
    pub fn mime(self) -> &'static str {
        match self {
            GltfImageFormat::Png => "image/png",
            GltfImageFormat::Jpeg => "image/jpeg",
            GltfImageFormat::WebP => "image/webp",
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            GltfImageFormat::Png => "png",
            GltfImageFormat::Jpeg => "jpg",
            GltfImageFormat::WebP => "webp",
        }
    }
}

/// An image resource parsed from a glTF file, with its decoded core format and cached file path when it could be read.
#[derive(Clone, Debug, Default)]
pub struct GltfImage {
    pub name: Option<String>,
    pub mime_type: Option<String>,
    pub format: Option<GltfImageFormat>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub path: Option<String>,
}

/// A texture resource: its image and sampler indices, plus the shared file-node key when an image was readable.
#[derive(Clone, Debug, Default)]
pub struct GltfTexture {
    pub name: Option<String>,
    pub source: Option<usize>,
    pub sampler: Option<usize>,
    pub file_key: Option<i64>,
}

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

enum ImageDecodeError {
    Unsupported,
    Decode,
}

pub(crate) fn is_webp_content(bytes: &[u8]) -> bool {
    bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP"
}

fn decode_image(bytes: &[u8], allow_webp: bool) -> Result<(GltfImageFormat, u32, u32), ImageDecodeError> {
    use image::GenericImageView;
    let format = if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        GltfImageFormat::Png
    } else if bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF {
        GltfImageFormat::Jpeg
    } else if allow_webp && is_webp_content(bytes) {
        GltfImageFormat::WebP
    } else {
        return Err(ImageDecodeError::Unsupported);
    };
    let kind = match format {
        GltfImageFormat::Png => image::ImageFormat::Png,
        GltfImageFormat::Jpeg => image::ImageFormat::Jpeg,
        GltfImageFormat::WebP => image::ImageFormat::WebP,
    };
    let decoded = image::ImageReader::with_format(Cursor::new(bytes), kind).decode().map_err(|_| ImageDecodeError::Decode)?;
    let (width, height) = decoded.dimensions();
    if width == 0 || height == 0 {
        return Err(ImageDecodeError::Decode);
    }
    Ok((format, width, height))
}

fn clean_cache_stem(text: &str) -> String {
    let out: String = text.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' }).collect();
    if out.is_empty() { "image".into() } else { out }
}

fn cache_image_file(bytes: &[u8], format: GltfImageFormat, source_path: &str, label: &str, notes: &mut Notes) -> Option<String> {
    let dir = std::env::temp_dir().join("aztek_gltf_images");
    if std::fs::create_dir_all(&dir).is_err() {
        notes.add(format!("{label}: could not cache image file, left out"));
        return None;
    }
    let stem = Path::new(source_path).file_stem().and_then(|s| s.to_str()).map(clean_cache_stem).unwrap_or_else(|| "image".into());
    let name = format!("{stem}_{:016x}.{}", fnv1a(bytes), format.extension());
    let path = dir.join(name);
    if !path.is_file() && std::fs::write(&path, bytes).is_err() {
        notes.add(format!("{label}: could not cache image file, left out"));
        return None;
    }
    Some(aztek_core::paths::to_utf8(&path))
}

#[derive(Clone)]
struct LoadedImage {
    format: GltfImageFormat,
    width: u32,
    height: u32,
    path: String,
}

fn image_mime_supported(mime: &str, allow_webp: bool) -> bool {
    match mime.to_ascii_lowercase().as_str() {
        "image/png" | "image/jpeg" => true,
        "image/webp" => allow_webp,
        _ => false,
    }
}

fn unsupported_image_format_note(allow_webp: bool) -> &'static str {
    if allow_webp {
        "unsupported image format (PNG, JPEG and WebP are read), left out"
    } else {
        "unsupported image format (PNG and JPEG are read), left out"
    }
}

/// Loads one glTF image from its URI, data URI or bufferView, decoding PNG/JPEG and caching embedded bytes as a file.
/// `cache` deduplicates identical resource identities and reports a failure once.
fn load_image(
    file: &File,
    gltf_path: &str,
    index: usize,
    value: &Value,
    allow_webp: bool,
    cache: &mut HashMap<String, Option<LoadedImage>>,
    notes: &mut Notes,
) -> GltfImage {
    let name = value["name"].as_str().filter(|n| !n.is_empty()).map(str::to_string);
    let declared_mime = value["mimeType"].as_str().map(str::to_string);
    let mut image = GltfImage { name: name.clone(), mime_type: declared_mime.clone(), ..Default::default() };
    let label = match &name {
        Some(n) => format!("image {index} ({n})"),
        None => format!("image {index}"),
    };
    let uri = value["uri"].as_str();
    let view = value["bufferView"].as_u64();
    if uri.is_none() && view.is_none() {
        notes.add(format!("{label}: has no uri or bufferView, left out"));
        return image;
    }
    let cache_key = if let Some(uri) = uri {
        if uri.starts_with("data:") {
            format!("data:{:016x}", fnv1a(uri.as_bytes()))
        } else {
            match resolve_relative_uri(&file.base_dir, uri) {
                Ok(path) => format!("file:{}", path.to_string_lossy()),
                Err(_) => format!("uri:{uri}"),
            }
        }
    } else {
        format!("bufferView:{}", view.unwrap_or_default())
    };
    if let Some(found) = cache.get(&cache_key) {
        if let Some(loaded) = found {
            image.format = Some(loaded.format);
            image.width = Some(loaded.width);
            image.height = Some(loaded.height);
            image.path = Some(loaded.path.clone());
        }
        return image;
    }
    let loaded = (|| -> Option<LoadedImage> {
        if let Some(uri) = uri {
            if let Some(mime) = &declared_mime {
                if !image_mime_supported(mime, allow_webp) {
                    notes.add(format!("{label}: unsupported image mime type {mime}, left out"));
                    return None;
                }
            }
            let (bytes, source_label, external_path) = if uri.starts_with("data:") {
                let (mime, bytes) = match parse_data_uri(uri) {
                    Ok(v) => v,
                    Err(e) => {
                        notes.add(format!("{label}: data URI is invalid ({e}), left out"));
                        return None;
                    }
                };
                if let Some(mime) = &mime {
                    if !image_mime_supported(mime, allow_webp) {
                        notes.add(format!("{label}: unsupported image mime type {mime}, left out"));
                        return None;
                    }
                    if image.mime_type.is_none() {
                        image.mime_type = Some(mime.clone());
                    }
                }
                (bytes, "data URI".to_string(), None)
            } else {
                match read_external(&file.base_dir, uri) {
                    Ok((path, bytes)) => (bytes, uri.to_string(), Some(path)),
                    Err(reason) => {
                        notes.add(format!("{label}: {uri}: {reason}, left out"));
                        return None;
                    }
                }
            };
            let (format, width, height) = match decode_image(&bytes, allow_webp) {
                Ok(v) => v,
                Err(ImageDecodeError::Unsupported) => {
                    notes.add(format!("{label}: {source_label}: {}", unsupported_image_format_note(allow_webp)));
                    return None;
                }
                Err(ImageDecodeError::Decode) => {
                    notes.add(format!("{label}: {source_label}: could not be decoded, left out"));
                    return None;
                }
            };
            let path = match external_path {
                Some(path) => aztek_core::paths::to_utf8(&path),
                None => cache_image_file(&bytes, format, gltf_path, &label, notes)?,
            };
            Some(LoadedImage { format, width, height, path })
        } else if let Some(view_index) = view {
            if let Some(mime) = &declared_mime {
                if !image_mime_supported(mime, allow_webp) {
                    notes.add(format!("{label}: unsupported image mime type {mime}, left out"));
                    return None;
                }
            }
            let Some(view_value) = file.doc["bufferViews"].get(view_index as usize) else {
                notes.add(format!("{label}: bufferView {view_index} is missing, left out"));
                return None;
            };
            let buffer_index = view_value["buffer"].as_u64().unwrap_or(0) as usize;
            let Some(buffer) = file.buffers.get(buffer_index) else {
                notes.add(format!("{label}: bufferView {view_index} references missing buffer {buffer_index}, left out"));
                return None;
            };
            let offset = view_value["byteOffset"].as_u64().unwrap_or(0) as usize;
            let Some(length) = view_value["byteLength"].as_u64().and_then(|v| usize::try_from(v).ok()) else {
                notes.add(format!("{label}: bufferView {view_index} has no byteLength, left out"));
                return None;
            };
            let end = offset.checked_add(length);
            let Some(bytes) = end.and_then(|end| buffer.get(offset..end)) else {
                notes.add(format!("{label}: bufferView {view_index} is out of range, left out"));
                return None;
            };
            let source_label = format!("bufferView {view_index}");
            let (format, width, height) = match decode_image(bytes, allow_webp) {
                Ok(v) => v,
                Err(ImageDecodeError::Unsupported) => {
                    notes.add(format!("{label}: {source_label}: {}", unsupported_image_format_note(allow_webp)));
                    return None;
                }
                Err(ImageDecodeError::Decode) => {
                    notes.add(format!("{label}: {source_label}: could not be decoded, left out"));
                    return None;
                }
            };
            let path = cache_image_file(bytes, format, gltf_path, &label, notes)?;
            Some(LoadedImage { format, width, height, path })
        } else {
            None
        }
    })();
    if let Some(loaded) = &loaded {
        image.format = Some(loaded.format);
        image.width = Some(loaded.width);
        image.height = Some(loaded.height);
        image.path = Some(loaded.path.clone());
        if image.mime_type.is_none() {
            image.mime_type = Some(loaded.format.mime().to_string());
        }
    }
    cache.insert(cache_key, loaded);
    image
}

#[derive(Clone)]
struct TexturePlacement {
    name: String,
    key: i64,
    path: String,
    repeat: [f64; 2],
    offset: [f64; 2],
    rotate: f64,
    wrap: [bool; 2],
    mirror: [bool; 2],
    uv_set: Option<String>,
}

impl TexturePlacement {
    fn imp(&self, attr: &str, usage: TexUse) -> ImpTexture {
        ImpTexture {
            name: self.name.clone(),
            key: self.key,
            path: self.path.clone(),
            attr: attr.to_string(),
            usage,
            repeat: self.repeat,
            offset: self.offset,
            rotate: self.rotate,
            wrap: self.wrap,
            mirror: self.mirror,
            alpha_gain: 1.0,
            uv_set: self.uv_set.clone(),
        }
    }
}

struct ParsedTextures {
    images: Vec<GltfImage>,
    samplers: Vec<GltfSampler>,
    textures: Vec<GltfTexture>,
    nodes: Vec<ImpTextureNode>,
    /// Variant placements of a base texture node: (base key, repeat, offset, rotate, uvSet, variant key).
    variants: Vec<(i64, [f64; 2], [f64; 2], f64, Option<String>, i64)>,
    next_key: i64,
}

impl ParsedTextures {
    /// The shared file node for a texture at a placement, making a variant node only when the placement differs from
    /// the shared texture's own.
    fn binding(&mut self, index: usize, repeat: [f64; 2], offset: [f64; 2], rotate: f64, uv_set: Option<String>) -> Option<TexturePlacement> {
        let t = self.textures.get(index)?.clone();
        let base_key = t.file_key?;
        let src = t.source?;
        let path = self.images.get(src)?.path.clone()?;
        let effective = t.sampler.and_then(|s| self.samplers.get(s).cloned()).unwrap_or_default();
        let default = repeat == [1.0, 1.0] && offset == [0.0, 0.0] && rotate == 0.0 && uv_set.is_none();
        if default {
            if let Some(n) = self.nodes.iter().find(|n| n.key == base_key) {
                return Some(TexturePlacement {
                    name: n.name.clone(),
                    key: n.key,
                    path: n.path.clone(),
                    repeat: n.repeat,
                    offset: n.offset,
                    rotate: n.rotate,
                    wrap: n.wrap,
                    mirror: n.mirror,
                    uv_set: n.uv_set.clone(),
                });
            }
        }
        if let Some(key) = self.variants.iter().find_map(|(bk, r, o, rot, uv, key)| {
            (*bk == base_key && *r == repeat && *o == offset && *rot == rotate && *uv == uv_set).then_some(*key)
        }) {
            let n = self.nodes.iter().find(|n| n.key == key)?;
            return Some(TexturePlacement {
                name: n.name.clone(),
                key: n.key,
                path: n.path.clone(),
                repeat: n.repeat,
                offset: n.offset,
                rotate: n.rotate,
                wrap: n.wrap,
                mirror: n.mirror,
                uv_set: n.uv_set.clone(),
            });
        }
        let key = self.next_key;
        self.next_key += 1;
        let name = t.name.clone().or_else(|| self.images.get(src).and_then(|i| i.name.clone())).unwrap_or_else(|| "file1".into());
        let wrap = [effective.wrap_s.wraps(), effective.wrap_t.wraps()];
        let mirror = [effective.wrap_s.mirrors(), effective.wrap_t.mirrors()];
        let node = ImpTextureNode { name: name.clone(), key, path: path.clone(), repeat, offset, rotate, wrap, mirror, alpha_gain: 1.0, uv_set: uv_set.clone() };
        self.nodes.push(node);
        self.variants.push((base_key, repeat, offset, rotate, uv_set.clone(), key));
        Some(TexturePlacement { name, key, path, repeat, offset, rotate, wrap, mirror, uv_set })
    }
}

/// Parses core images, samplers and textures, decoding images and making shared file-node specs for channel binding.
fn parse_textures(file: &File, gltf_path: &str, allow_webp: bool, notes: &mut Notes) -> ParsedTextures {
    let doc = &file.doc;
    let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
    // Images used only by the unsupported KTX2/Basis Universal extension are left unnamed and unread; the
    // extension diagnostic names the limitation once.
    let texture_values = list(&doc["textures"]);
    let mut readable_images = HashSet::new();
    let mut basisu_images = HashSet::new();
    for t in &texture_values {
        if let Some(n) = t["source"].as_u64() {
            readable_images.insert(n as usize);
        }
        if let Some(n) = t["extensions"][WEBP_EXTENSION]["source"].as_u64() {
            readable_images.insert(n as usize);
        }
        if let Some(n) = t["extensions"][BASISU_EXTENSION]["source"].as_u64() {
            basisu_images.insert(n as usize);
        }
    }
    let mut cache = HashMap::new();
    let images: Vec<GltfImage> = list(&doc["images"])
        .iter()
        .enumerate()
        .map(|(i, v)| {
            if basisu_images.contains(&i) && !readable_images.contains(&i) {
                return GltfImage {
                    name: v["name"].as_str().filter(|n| !n.is_empty()).map(str::to_string),
                    mime_type: v["mimeType"].as_str().map(str::to_string),
                    ..Default::default()
                };
            }
            load_image(file, gltf_path, i, v, allow_webp, &mut cache, notes)
        })
        .collect();
    let samplers: Vec<GltfSampler> = list(&doc["samplers"]).iter().enumerate().map(|(i, v)| parse_sampler(v, i, notes)).collect();
    let mut nodes: Vec<ImpTextureNode> = Vec::new();
    let mut shared: HashMap<(String, (GltfWrap, GltfWrap, Option<GltfMagFilter>, Option<GltfMinFilter>)), i64> = HashMap::new();
    let mut textures: Vec<GltfTexture> = Vec::new();
    for (i, t) in texture_values.iter().enumerate() {
        let name = t["name"].as_str().filter(|n| !n.is_empty()).map(str::to_string);
        let mut source_declared = t.get("source").filter(|v| !v.is_null()).is_some();
        let mut source = match t.get("source").filter(|v| !v.is_null()) {
            Some(v) => match v.as_u64() {
                Some(n) if (n as usize) < images.len() => Some(n as usize),
                Some(n) => {
                    notes.add(format!("texture {i}: source {n} is not an image, left out"));
                    None
                }
                None => {
                    notes.add(format!("texture {i}: source {v} is not an image, left out"));
                    None
                }
            },
            None => None,
        };
        if let Some(webp) = t.get("extensions").and_then(|e| e.get(WEBP_EXTENSION)).filter(|v| !v.is_null()) {
            match webp.as_object() {
                None => notes.add(format!("texture {i}: EXT_texture_webp extension is not an object, ignored")),
                Some(obj) => match obj.get("source").filter(|v| !v.is_null()) {
                    None => notes.add(format!("texture {i}: EXT_texture_webp has no source image, ignored")),
                    Some(v) => {
                        source_declared = true;
                        match v.as_u64() {
                            Some(n) if (n as usize) < images.len() => {
                                let image = &images[n as usize];
                                if image.path.is_none() {
                                    notes.add(format!("texture {i}: EXT_texture_webp source {n} could not be loaded, ignored"));
                                } else if image.format != Some(GltfImageFormat::WebP) {
                                    notes.add(format!("texture {i}: EXT_texture_webp source {n} is not a WebP image, ignored"));
                                } else {
                                    source = Some(n as usize);
                                }
                            }
                            Some(n) => notes.add(format!("texture {i}: EXT_texture_webp source {n} is not an image, ignored")),
                            None => notes.add(format!("texture {i}: EXT_texture_webp source {v} is not an image, ignored")),
                        }
                    }
                },
            }
        }
        if source.is_none() && !source_declared {
            notes.add(format!("texture {i}: no source image, left out"));
        }
        if source_declared && source.is_none() && t.get("source").filter(|v| !v.is_null()).is_none() {
            notes.add(format!("texture {i}: no usable source image, left out"));
        }
        let sampler = match t.get("sampler").filter(|v| !v.is_null()) {
            Some(v) => match v.as_u64() {
                Some(n) if (n as usize) < samplers.len() => Some(n as usize),
                _ => {
                    notes.add(format!("texture {i}: sampler {v} is not a sampler, default sampler used"));
                    None
                }
            },
            None => None,
        };
        let mut file_key = None;
        if let Some(src) = source {
            if let Some(path) = images[src].path.clone() {
                let effective = sampler.map(|s| samplers[s].clone()).unwrap_or_default();
                let key = (path.clone(), effective.sampling_key());
                let canonical = *shared.entry(key).or_insert_with(|| {
                    let wanted = name.clone().or_else(|| images[src].name.clone()).unwrap_or_else(|| "file1".into());
                    let key = i as i64;
                    nodes.push(ImpTextureNode {
                        name: wanted,
                        key,
                        path,
                        repeat: [1.0, 1.0],
                        offset: [0.0, 0.0],
                        rotate: 0.0,
                        wrap: [effective.wrap_s.wraps(), effective.wrap_t.wraps()],
                        mirror: [effective.wrap_s.mirrors(), effective.wrap_t.mirrors()],
                        alpha_gain: 1.0,
                        uv_set: None,
                    });
                    key
                });
                file_key = Some(canonical);
            }
        }
        textures.push(GltfTexture { name, source, sampler, file_key });
    }
    let next_key = textures.len() as i64;
    ParsedTextures { images, samplers, textures, nodes, variants: Vec::new(), next_key }
}

#[derive(Clone, Copy, Debug)]
struct GltfTexTransform {
    scale: [f64; 2],
    offset: [f64; 2],
    rotation: f64,
}

impl Default for GltfTexTransform {
    fn default() -> Self {
        GltfTexTransform { scale: [1.0, 1.0], offset: [0.0, 0.0], rotation: 0.0 }
    }
}

/// Converts glTF's texture transform on top-left-origin UVs to Aztek place2dTexture's repeat, offset and rotation
/// (degrees). The file's V runs up from the bottom while glTF's runs down from the top.
fn gltf_to_aztek_transform(t: &GltfTexTransform) -> ([f64; 2], [f64; 2], f64) {
    let (sx, sy) = (t.scale[0], t.scale[1]);
    let (ox, oy) = (t.offset[0], t.offset[1]);
    let (sin, cos) = t.rotation.sin_cos();
    // Rotation the place2dTexture applies is counter-clockwise in the bottom-origin frame: R(-rotation).
    let dx = ox - 0.5;
    let dy = 0.5 - oy;
    let vx = cos * dx - sin * dy;
    let vy = sin * dx + cos * dy;
    ([sx, sy], [0.5 + vx, 0.5 + vy - sy], t.rotation.to_degrees())
}

#[derive(Clone)]
struct ParsedTextureInfo {
    texture: usize,
    repeat: [f64; 2],
    offset: [f64; 2],
    rotate: f64,
    uv_set: Option<String>,
}

fn parse_texture_info(
    info: &Value,
    field: &str,
    k: usize,
    name: &str,
    textures: &ParsedTextures,
    notes: &mut Notes,
) -> Option<ParsedTextureInfo> {
    if info.is_null() {
        return None;
    }
    let label = format!("material {k} ({name})");
    if !info.is_object() {
        notes.add(format!("{label}: {field} is not an object, left out"));
        return None;
    }
    let Some(index) = info["index"].as_u64() else {
        notes.add(format!("{label}: {field} has no texture index, left out"));
        return None;
    };
    let index = index as usize;
    if index >= textures.textures.len() {
        notes.add(format!("{label}: {field} index {index} is not a texture, left out"));
        return None;
    }
    if textures.textures[index].file_key.is_none() {
        notes.add(format!("{label}: {field} could not be bound"));
        return None;
    }
    let mut tex_coord = info["texCoord"].as_u64().map(|v| v as usize).unwrap_or(0);
    if info.get("texCoord").is_some_and(|v| !v.is_null() && v.as_u64().is_none()) {
        notes.add(format!("{label}: {field} texCoord is not a non-negative integer, 0 used"));
    }
    let mut tr = GltfTexTransform::default();
    if let Some(exts) = info["extensions"].as_object() {
        for key in exts.keys() {
            if key != "KHR_texture_transform" {
                notes.add(format!("{label}: {field} extension {key} is not read"));
            }
        }
        if let Some(ext) = exts.get("KHR_texture_transform").filter(|v| v.is_object()) {
            if let Some(v) = ext.get("scale").filter(|v| !v.is_null()) {
                match v.as_array().filter(|a| a.len() == 2).and_then(|a| Some([a[0].as_f64()?, a[1].as_f64()?])) {
                    Some(a) if a.iter().all(|x| x.is_finite()) => tr.scale = a,
                    _ => notes.add(format!("{label}: {field} KHR_texture_transform scale is not 2 numbers, [1, 1] used")),
                }
            }
            if let Some(v) = ext.get("offset").filter(|v| !v.is_null()) {
                match v.as_array().filter(|a| a.len() == 2).and_then(|a| Some([a[0].as_f64()?, a[1].as_f64()?])) {
                    Some(a) if a.iter().all(|x| x.is_finite()) => tr.offset = a,
                    _ => notes.add(format!("{label}: {field} KHR_texture_transform offset is not 2 numbers, [0, 0] used")),
                }
            }
            if let Some(v) = ext.get("rotation").filter(|v| !v.is_null()) {
                match v.as_f64().filter(|x| x.is_finite()) {
                    Some(x) => tr.rotation = x,
                    None => notes.add(format!("{label}: {field} KHR_texture_transform rotation is not a number, 0 used")),
                }
            }
            if let Some(v) = ext.get("texCoord").filter(|v| !v.is_null()) {
                match v.as_u64() {
                    Some(n) => tex_coord = n as usize,
                    None => notes.add(format!("{label}: {field} KHR_texture_transform texCoord is not a non-negative integer, ignored")),
                }
            }
        }
    }
    let (repeat, offset, rotate) = gltf_to_aztek_transform(&tr);
    let uv_set = (tex_coord > 0).then(|| format!("uvSet{tex_coord}"));
    Some(ParsedTextureInfo { texture: index, repeat, offset, rotate, uv_set })
}

fn material_extension<'a>(m: &'a Value, name: &str) -> Option<&'a Value> {
    m["extensions"].get(name).filter(|v| v.is_object())
}

fn number_value(v: &Value, default: f64, min: Option<f64>, max: Option<f64>, label: &str, notes: &mut Notes) -> f64 {
    if v.is_null() {
        return default;
    }
    let Some(x) = v.as_f64().filter(|x| x.is_finite()) else {
        notes.add(format!("{label} is not a finite number, default {default} used"));
        return default;
    };
    let mut out = x;
    let below = matches!(min, Some(lo) if out < lo);
    let above = matches!(max, Some(hi) if out > hi);
    if below || above {
        notes.add(format!("{label} is out of range, clamped"));
        out = out.clamp(min.unwrap_or(f64::NEG_INFINITY), max.unwrap_or(f64::INFINITY));
    }
    out
}

fn factor_number(v: &Value, default: f64, label: &str, notes: &mut Notes) -> f64 {
    number_value(v, default, Some(0.0), Some(1.0), label, notes)
}

fn factor_vec(v: &Value, default: [f64; 3], label: &str, notes: &mut Notes) -> [f64; 3] {
    if v.is_null() {
        return default;
    }
    let Some(a) = v.as_array() else {
        notes.add(format!("{label} is not an array of 3 numbers, defaults used"));
        return default;
    };
    let mut out = default;
    let valid = a.len() >= 3 && a.iter().take(3).all(|x| x.as_f64().is_some_and(|x| x.is_finite()));
    if !valid {
        notes.add(format!("{label} is not an array of 3 numbers, defaults used"));
        return default;
    }
    let mut clamped = false;
    for k in 0..3 {
        let x = a[k].as_f64().unwrap_or(0.0);
        if !(0.0..=1.0).contains(&x) {
            clamped = true;
        }
        out[k] = x.clamp(0.0, 1.0);
    }
    if clamped {
        notes.add(format!("{label} is out of range, clamped"));
    }
    out
}

fn factor_vec4(v: &Value, default: [f64; 4], label: &str, notes: &mut Notes) -> [f64; 4] {
    if v.is_null() {
        return default;
    }
    let Some(a) = v.as_array() else {
        notes.add(format!("{label} is not an array of 4 numbers, defaults used"));
        return default;
    };
    if a.len() < 4 || a.iter().take(4).any(|x| x.as_f64().is_none_or(|x| !x.is_finite())) {
        notes.add(format!("{label} is not an array of 4 numbers, defaults used"));
        return default;
    }
    let mut out = default;
    let mut clamped = false;
    for k in 0..4 {
        let x = a[k].as_f64().unwrap_or(0.0);
        if !(0.0..=1.0).contains(&x) {
            clamped = true;
        }
        out[k] = x.clamp(0.0, 1.0);
    }
    if clamped {
        notes.add(format!("{label} is out of range, clamped"));
    }
    out
}

/// Parses one glTF material into the importer's material form, binding its textures to file nodes and its factors,
/// alpha mode, double-sidedness and extensions to standardSurface (or surfaceShader for unlit) attributes.
fn parse_material(k: usize, m: &Value, pt: &mut ParsedTextures, notes: &mut Notes) -> ImpMaterial {
    let name = material_name(m, k);
    let label = format!("material {k} ({name})");
    let pbr = &m["pbrMetallicRoughness"];
    let base4 = factor_vec4(&pbr["baseColorFactor"], [1.0, 1.0, 1.0, 1.0], &format!("{label}: baseColorFactor"), notes);
    let metallic = factor_number(&pbr["metallicFactor"], 1.0, &format!("{label}: metallicFactor"), notes);
    let roughness = factor_number(&pbr["roughnessFactor"], 1.0, &format!("{label}: roughnessFactor"), notes);
    let alpha_raw = m["alphaMode"].as_str().unwrap_or("OPAQUE");
    let alpha_mode = match alpha_raw {
        "OPAQUE" | "MASK" | "BLEND" => alpha_raw,
        other => {
            notes.add(format!("{label}: alphaMode {other} is not OPAQUE, MASK or BLEND; OPAQUE used"));
            "OPAQUE"
        }
    };
    let alpha_cutoff = if alpha_mode == "MASK" {
        number_value(&m["alphaCutoff"], 0.5, Some(0.0), Some(1.0), &format!("{label}: alphaCutoff"), notes)
    } else {
        0.5
    };
    let alpha_factor = if alpha_mode == "OPAQUE" { 1.0 } else { base4[3] };
    if alpha_mode == "OPAQUE" && (base4[3] - 1.0).abs() > 1e-9 {
        notes.add(format!("{label}: alphaMode OPAQUE ignores baseColorFactor alpha"));
    }
    let double_sided = m["doubleSided"].as_bool().unwrap_or(false);
    if m.get("doubleSided").is_some_and(|v| !v.is_null() && v.as_bool().is_none()) {
        notes.add(format!("{label}: doubleSided is not a boolean, false used"));
    }
    let unlit = material_extension(m, "KHR_materials_unlit").is_some();

    let mut supported_ext = BTreeSet::new();
    if let Some(exts) = m["extensions"].as_object() {
        for key in exts.keys() {
            if !MATERIAL_EXTENSIONS.contains(&key.as_str()) {
                notes.add(format!("{label}: extension {key} is not read"));
            } else if key != "KHR_materials_unlit" && key != "KHR_texture_transform" {
                supported_ext.insert(key.clone());
            }
        }
    }

    let mut im = ImpMaterial {
        name: name.clone(),
        color: [base4[0], base4[1], base4[2]],
        pbr: if unlit { None } else { Some((metallic, roughness)) },
        transparency: if alpha_mode == "OPAQUE" { 0.0 } else { 1.0 - alpha_factor },
        ty: unlit.then(|| "surfaceShader".to_string()),
        double_sided: Some(double_sided),
        ..Default::default()
    };
    if alpha_mode == "MASK" {
        im.custom.push(ImpCustom { name: "gltfAlphaMode".into(), value: ImpCustomValue::String("MASK".into()) });
        im.custom.push(ImpCustom { name: "gltfAlphaCutoff".into(), value: ImpCustomValue::Float(alpha_cutoff) });
        notes.add(format!("{label}: alphaMode MASK cutoff is preserved for export but not applied by the renderer"));
    } else if alpha_mode == "BLEND" {
        im.custom.push(ImpCustom { name: "gltfAlphaMode".into(), value: ImpCustomValue::String("BLEND".into()) });
    }

    let emissive_factor = factor_vec(&m["emissiveFactor"], [0.0, 0.0, 0.0], &format!("{label}: emissiveFactor"), notes);
    let emissive_strength = if let Some(ext) = material_extension(m, "KHR_materials_emissive_strength") {
        number_value(&ext["emissiveStrength"], 1.0, Some(0.0), None, &format!("{label}: emissiveStrength"), notes)
    } else {
        1.0
    };
    let has_emissive = emissive_factor.iter().any(|x| x.abs() > 1e-12) || !m["emissiveTexture"].is_null();

    let has_metal_rough = metallic != 1.0 || roughness != 1.0 || !pbr["metallicRoughnessTexture"].is_null();
    let has_normal = !m["normalTexture"].is_null();
    let has_occlusion = !m["occlusionTexture"].is_null();
    let has_other_supported = supported_ext.iter().any(|e| e != "KHR_materials_emissive_strength");
    if unlit && (has_metal_rough || has_normal || has_occlusion || has_emissive || has_other_supported) {
        notes.add(format!("{label}: unlit material's non-base-colour channels are ignored"));
    }

    // Base colour and alpha.
    let color_attr = if unlit { "outColor" } else { "baseColor" };
    let base_info = parse_texture_info(&pbr["baseColorTexture"], "baseColorTexture", k, &name, pt, notes);
    if let Some(info) = base_info {
        if let Some(bind) = pt.binding(info.texture, info.repeat, info.offset, info.rotate, info.uv_set) {
            im.textures.push(bind.imp(color_attr, TexUse::ColorFactor([base4[0], base4[1], base4[2]])));
            if alpha_mode != "OPAQUE" {
                let (attr, usage) = if unlit {
                    ("outTransparency", TexUse::TransparencyFactor(alpha_factor))
                } else {
                    ("opacity", TexUse::Opacity(alpha_factor))
                };
                im.textures.push(bind.imp(attr, usage));
            }
        }
    }

    if !unlit {
        // Metallic and roughness map channels: B metalness, G roughness.
        let mr_info = parse_texture_info(&pbr["metallicRoughnessTexture"], "metallicRoughnessTexture", k, &name, pt, notes);
        if let Some(info) = mr_info {
            if let Some(bind) = pt.binding(info.texture, info.repeat, info.offset, info.rotate, info.uv_set) {
                im.textures.push(bind.imp("metalness", TexUse::Scalar { channel: Some(2), factor: metallic }));
                im.textures.push(bind.imp("specularRoughness", TexUse::Scalar { channel: Some(1), factor: roughness }));
            }
        }
        // Tangent-space normal map, with its scale on the bump2d.
        let normal_info = parse_texture_info(&m["normalTexture"], "normalTexture", k, &name, pt, notes);
        if let Some(info) = normal_info {
            let scale = number_value(&m["normalTexture"]["scale"], 1.0, None, None, &format!("{label}: normalTexture scale"), notes);
            if let Some(bind) = pt.binding(info.texture, info.repeat, info.offset, info.rotate, info.uv_set) {
                im.textures.push(bind.imp("normalCamera", TexUse::Normal(scale)));
            }
        }
        // Occlusion is kept on a custom colour attribute for round trips; the renderer has no AO map input.
        let occ_info = parse_texture_info(&m["occlusionTexture"], "occlusionTexture", k, &name, pt, notes);
        if let Some(info) = occ_info {
            let strength = number_value(&m["occlusionTexture"]["strength"], 1.0, Some(0.0), Some(1.0), &format!("{label}: occlusionTexture strength"), notes);
            if let Some(bind) = pt.binding(info.texture, info.repeat, info.offset, info.rotate, info.uv_set) {
                im.custom.push(ImpCustom { name: "occlusion".into(), value: ImpCustomValue::Vec3([0.0, 0.0, 0.0]) });
                im.custom.push(ImpCustom { name: "gltfOcclusionStrength".into(), value: ImpCustomValue::Float(strength) });
                im.textures.push(bind.imp("occlusion", TexUse::Color));
                notes.add(format!("{label}: occlusionTexture is stored on the occlusion attribute and is not applied by the renderer"));
            }
        }
        // Emission factor, texture and strength.
        if has_emissive {
            im.attrs.push(("emission".into(), vec![emissive_strength]));
            im.attrs.push(("emissionColor".into(), vec![emissive_factor[0], emissive_factor[1], emissive_factor[2]]));
            if material_extension(m, "KHR_materials_emissive_strength").is_some() {
                im.custom.push(ImpCustom { name: "gltfEmissiveStrength".into(), value: ImpCustomValue::Float(emissive_strength) });
            }
            let em_info = parse_texture_info(&m["emissiveTexture"], "emissiveTexture", k, &name, pt, notes);
            if let Some(info) = em_info {
                if let Some(bind) = pt.binding(info.texture, info.repeat, info.offset, info.rotate, info.uv_set) {
                    im.textures.push(bind.imp("emissionColor", TexUse::ColorFactor(emissive_factor)));
                }
            }
        }

        // KHR_materials_clearcoat.
        if let Some(ext) = material_extension(m, "KHR_materials_clearcoat") {
            let cf = factor_number(&ext["clearcoatFactor"], 0.0, &format!("{label}: clearcoatFactor"), notes);
            let cr = factor_number(&ext["clearcoatRoughnessFactor"], 0.0, &format!("{label}: clearcoatRoughnessFactor"), notes);
            im.attrs.push(("coat".into(), vec![cf]));
            im.attrs.push(("coatRoughness".into(), vec![cr]));
            let info = parse_texture_info(&ext["clearcoatTexture"], "clearcoatTexture", k, &name, pt, notes);
            if let Some(info) = info {
                if let Some(bind) = pt.binding(info.texture, info.repeat, info.offset, info.rotate, info.uv_set) {
                    im.textures.push(bind.imp("coat", TexUse::Scalar { channel: Some(0), factor: cf }));
                }
            }
            let info = parse_texture_info(&ext["clearcoatRoughnessTexture"], "clearcoatRoughnessTexture", k, &name, pt, notes);
            if let Some(info) = info {
                if let Some(bind) = pt.binding(info.texture, info.repeat, info.offset, info.rotate, info.uv_set) {
                    im.textures.push(bind.imp("coatRoughness", TexUse::Scalar { channel: Some(1), factor: cr }));
                }
            }
            let info = parse_texture_info(&ext["clearcoatNormalTexture"], "clearcoatNormalTexture", k, &name, pt, notes);
            if let Some(info) = info {
                let scale = number_value(&ext["clearcoatNormalTexture"]["scale"], 1.0, None, None, &format!("{label}: clearcoatNormalTexture scale"), notes);
                if let Some(bind) = pt.binding(info.texture, info.repeat, info.offset, info.rotate, info.uv_set) {
                    im.textures.push(bind.imp("coatNormal", TexUse::Normal(scale)));
                }
            }
        }
        // KHR_materials_transmission.
        if let Some(ext) = material_extension(m, "KHR_materials_transmission") {
            let tf = factor_number(&ext["transmissionFactor"], 0.0, &format!("{label}: transmissionFactor"), notes);
            im.attrs.push(("transmission".into(), vec![tf]));
            let info = parse_texture_info(&ext["transmissionTexture"], "transmissionTexture", k, &name, pt, notes);
            if let Some(info) = info {
                if let Some(bind) = pt.binding(info.texture, info.repeat, info.offset, info.rotate, info.uv_set) {
                    im.textures.push(bind.imp("transmission", TexUse::Scalar { channel: Some(0), factor: tf }));
                }
            }
        }
        // KHR_materials_ior.
        if let Some(ext) = material_extension(m, "KHR_materials_ior") {
            let ior = number_value(&ext["ior"], 1.5, Some(0.0), None, &format!("{label}: ior"), notes);
            im.attrs.push(("specularIOR".into(), vec![ior]));
        }
        // KHR_materials_specular.
        if let Some(ext) = material_extension(m, "KHR_materials_specular") {
            let sf = factor_number(&ext["specularFactor"], 1.0, &format!("{label}: specularFactor"), notes);
            let scf = factor_vec(&ext["specularColorFactor"], [1.0, 1.0, 1.0], &format!("{label}: specularColorFactor"), notes);
            im.attrs.push(("specular".into(), vec![sf]));
            im.attrs.push(("specularColor".into(), vec![scf[0], scf[1], scf[2]]));
            let info = parse_texture_info(&ext["specularTexture"], "specularTexture", k, &name, pt, notes);
            if let Some(info) = info {
                if let Some(bind) = pt.binding(info.texture, info.repeat, info.offset, info.rotate, info.uv_set) {
                    im.textures.push(bind.imp("specular", TexUse::Scalar { channel: None, factor: sf }));
                }
            }
            let info = parse_texture_info(&ext["specularColorTexture"], "specularColorTexture", k, &name, pt, notes);
            if let Some(info) = info {
                if let Some(bind) = pt.binding(info.texture, info.repeat, info.offset, info.rotate, info.uv_set) {
                    im.textures.push(bind.imp("specularColor", TexUse::ColorFactor(scf)));
                }
            }
        }
        // KHR_materials_sheen.
        if let Some(ext) = material_extension(m, "KHR_materials_sheen") {
            let scf = factor_vec(&ext["sheenColorFactor"], [0.0, 0.0, 0.0], &format!("{label}: sheenColorFactor"), notes);
            let sr = factor_number(&ext["sheenRoughnessFactor"], 0.0, &format!("{label}: sheenRoughnessFactor"), notes);
            let has_color_tex = !ext["sheenColorTexture"].is_null();
            let weight = if scf.iter().any(|x| x.abs() > 1e-12) || has_color_tex { 1.0 } else { 0.0 };
            im.attrs.push(("sheen".into(), vec![weight]));
            im.attrs.push(("sheenColor".into(), vec![scf[0], scf[1], scf[2]]));
            im.attrs.push(("sheenRoughness".into(), vec![sr]));
            let info = parse_texture_info(&ext["sheenColorTexture"], "sheenColorTexture", k, &name, pt, notes);
            if let Some(info) = info {
                if let Some(bind) = pt.binding(info.texture, info.repeat, info.offset, info.rotate, info.uv_set) {
                    im.textures.push(bind.imp("sheenColor", TexUse::ColorFactor(scf)));
                }
            }
            let info = parse_texture_info(&ext["sheenRoughnessTexture"], "sheenRoughnessTexture", k, &name, pt, notes);
            if let Some(info) = info {
                if let Some(bind) = pt.binding(info.texture, info.repeat, info.offset, info.rotate, info.uv_set) {
                    im.textures.push(bind.imp("sheenRoughness", TexUse::Scalar { channel: None, factor: sr }));
                }
            }
        }
        // KHR_materials_anisotropy.
        if let Some(ext) = material_extension(m, "KHR_materials_anisotropy") {
            let strength = factor_number(&ext["anisotropyStrength"], 0.0, &format!("{label}: anisotropyStrength"), notes);
            let rotation = number_value(&ext["anisotropyRotation"], 0.0, None, None, &format!("{label}: anisotropyRotation"), notes);
            im.attrs.push(("specularAnisotropy".into(), vec![strength]));
            im.attrs.push(("specularRotation".into(), vec![rotation.to_degrees()]));
            let info = parse_texture_info(&ext["anisotropyTexture"], "anisotropyTexture", k, &name, pt, notes);
            if let Some(info) = info {
                if let Some(bind) = pt.binding(info.texture, info.repeat, info.offset, info.rotate, info.uv_set) {
                    im.textures.push(bind.imp("specularAnisotropy", TexUse::Scalar { channel: Some(2), factor: strength }));
                    notes.add(format!("{label}: anisotropyTexture direction channels are not represented; its strength channel is used"));
                }
            }
        }
    }
    im
}

enum AttrFormatIssue {
    MissingQuantization,
    Invalid(String),
}

fn attribute_expected_type(attr: &str, morph: bool) -> Option<&'static str> {
    match attr {
        "POSITION" | "NORMAL" => Some("VEC3"),
        "TANGENT" => Some(if morph { "VEC3" } else { "VEC4" }),
        _ if texcoord_index(attr).is_some() => Some("VEC2"),
        _ => None,
    }
}

/// Checks an attribute accessor against core glTF and `KHR_mesh_quantization` formats.
fn attribute_format_issue(accessor: &Value, attr: &str, morph: bool, quantized: bool) -> Result<(), AttrFormatIssue> {
    let Some(expected) = attribute_expected_type(attr, morph) else { return Ok(()) };
    if accessor["type"].as_str() != Some(expected) {
        return Err(AttrFormatIssue::Invalid(format!("is not {expected}")));
    }
    let Some(component) = accessor["componentType"].as_u64() else {
        return Err(AttrFormatIssue::Invalid("has no componentType".into()));
    };
    if component == 5126 {
        return Ok(());
    }
    let normalized = accessor["normalized"].as_bool().unwrap_or(false);
    let is_uv = texcoord_index(attr).is_some();
    let (quant_ok, core_ok) = match attr {
        "POSITION" if morph => (matches!(component, 5120 | 5122), false),
        "POSITION" => (matches!(component, 5120 | 5121 | 5122 | 5123), false),
        "NORMAL" | "TANGENT" if morph => (matches!(component, 5120 | 5122) && normalized, false),
        "NORMAL" | "TANGENT" => (matches!(component, 5120 | 5122) && normalized, false),
        _ if is_uv => (matches!(component, 5120 | 5121 | 5122 | 5123), matches!(component, 5121 | 5123) && normalized),
        _ => (false, false),
    };
    if core_ok {
        return Ok(());
    }
    if !quant_ok {
        return Err(AttrFormatIssue::Invalid(format!("componentType {component} is not supported for {attr}")));
    }
    if !quantized {
        return Err(AttrFormatIssue::MissingQuantization);
    }
    Ok(())
}

fn quantized_accessor(file: &File, attr: &Value) -> bool {
    attr.as_u64()
        .and_then(|i| file.doc["accessors"].get(i as usize))
        .and_then(|a| a["componentType"].as_u64())
        .is_some_and(|c| c != 5126)
}

fn accessor_rows(
    file: &File,
    p: &Value,
    name: &str,
    count: usize,
    min_width: usize,
    quantized: bool,
    notes: &mut Notes,
    mesh: usize,
    primitive: usize,
) -> Option<Vec<Vec<f64>>> {
    let accessor = &p["attributes"][name];
    if accessor.is_null() {
        return None;
    }
    if let Some(index) = accessor.as_u64().and_then(|i| file.doc["accessors"].get(i as usize)) {
        match attribute_format_issue(index, name, false, quantized) {
            Ok(()) => {}
            Err(AttrFormatIssue::MissingQuantization) => {
                notes.add(format!("mesh {mesh} primitive {primitive}: {name} uses a quantized accessor without KHR_mesh_quantization"));
            }
            Err(AttrFormatIssue::Invalid(reason)) => {
                notes.add(format!("mesh {mesh} primitive {primitive}: {name} accessor {reason}, left out"));
                return None;
            }
        }
    }
    let rows = match file.rows(accessor) {
        Some(rows) => rows,
        None => {
            notes.add(format!("mesh {mesh} primitive {primitive}: {name} accessor could not be read, left out"));
            return None;
        }
    };
    if rows.len() != count {
        notes.add(format!(
            "mesh {mesh} primitive {primitive}: {name} accessor has {} values, not {count}; left out",
            rows.len()
        ));
        return None;
    }
    if rows.iter().any(|r| r.len() < min_width) {
        notes.add(format!("mesh {mesh} primitive {primitive}: {name} accessor could not be read, left out"));
        return None;
    }
    Some(rows)
}

/// Reads a morph target attribute accessor (VEC3 float, or quantized when the extension allows it, dense or sparse)
/// for one primitive vertex count.
fn morph_accessor_rows(
    file: &File,
    accessor: &Value,
    attr: &str,
    count: usize,
    quantized: bool,
    notes: &mut Notes,
    mesh: usize,
    primitive: usize,
    target: usize,
) -> Option<Vec<Vec<f64>>> {
    let label = format!("mesh {mesh} primitive {primitive} target {target}: {attr} accessor");
    let Some(a) = accessor.as_u64().and_then(|i| file.doc["accessors"].get(i as usize)) else {
        notes.add(format!("{label} could not be read, left out"));
        return None;
    };
    if let Err(issue) = attribute_format_issue(a, attr, true, quantized) {
        match issue {
            AttrFormatIssue::MissingQuantization => {
                notes.add(format!("mesh {mesh} primitive {primitive} target {target}: {attr} uses a quantized accessor without KHR_mesh_quantization"));
            }
            AttrFormatIssue::Invalid(_) => {
                notes.add(format!("{label} could not be read, left out"));
                return None;
            }
        }
    } else if a["type"].as_str() != Some("VEC3") {
        notes.add(format!("{label} could not be read, left out"));
        return None;
    }
    let rows = match file.rows(accessor) {
        Some(rows) => rows,
        None => {
            notes.add(format!("{label} could not be read, left out"));
            return None;
        }
    };
    if rows.len() != count {
        notes.add(format!("{label} has {} values, not {count}; left out", rows.len()));
        return None;
    }
    if rows.iter().any(|r| r.len() < 3 || r.iter().take(3).any(|x| !x.is_finite())) {
        notes.add(format!("{label} has invalid values, left out"));
        return None;
    }
    Some(rows)
}

/// Reads a `weights` array against the number of morph targets, warning on a wrong count or invalid values.
fn morph_weights(value: &Value, label: &str, target_count: usize, notes: &mut Notes) -> Option<Vec<f64>> {
    if value.is_null() {
        return None;
    }
    let Some(arr) = value.as_array() else {
        notes.add(format!("{label}: weights is not an array, left out"));
        return None;
    };
    if target_count == 0 {
        if !arr.is_empty() {
            notes.add(format!("{label}: weights has {}, but there are no morph targets; left out", plural(arr.len(), "value", "values")));
        }
        return None;
    }
    if arr.len() != target_count {
        notes.add(format!(
            "{label}: weights has {}, not {target_count}; missing weights use 0",
            plural(arr.len(), "value", "values")
        ));
    }
    let mut out = vec![0.0; target_count];
    let mut invalid = 0usize;
    for (k, item) in arr.iter().take(target_count).enumerate() {
        match item.as_f64() {
            Some(v) if v.is_finite() => out[k] = v,
            _ => invalid += 1,
        }
    }
    if invalid == 1 {
        notes.add(format!("{label}: 1 weight is invalid, 0 used"));
    } else if invalid > 1 {
        notes.add(format!("{label}: {invalid} weights are invalid, 0 used"));
    }
    Some(out)
}

/// Reads `extras.targetNames` against the number of morph targets, giving None for names that need defaults.
fn morph_names(mesh: &Value, target_count: usize, label: &str, notes: &mut Notes) -> Vec<Option<String>> {
    let mut out = vec![None; target_count];
    let names = &mesh["extras"]["targetNames"];
    if names.is_null() {
        return out;
    }
    let Some(arr) = names.as_array() else {
        notes.add(format!("{label}: extras.targetNames is not an array, left out"));
        return out;
    };
    if target_count == 0 {
        if !arr.is_empty() {
            notes.add(format!("{label}: extras.targetNames has {}, but there are no morph targets; left out", plural(arr.len(), "name", "names")));
        }
        return out;
    }
    if arr.len() != target_count {
        notes.add(format!(
            "{label}: extras.targetNames has {}, not {target_count}; missing names use defaults",
            plural(arr.len(), "name", "names")
        ));
    }
    let mut invalid = 0usize;
    for (k, item) in arr.iter().take(target_count).enumerate() {
        match item.as_str() {
            Some(s) if !s.trim().is_empty() => out[k] = Some(s.to_string()),
            _ => invalid += 1,
        }
    }
    if invalid == 1 {
        notes.add(format!("{label}: 1 target name is invalid, default used"));
    } else if invalid > 1 {
        notes.add(format!("{label}: {invalid} target names are invalid, defaults used"));
    }
    out
}

#[derive(Default)]
struct MorphAccum {
    position: BTreeMap<u32, DVec3>,
    normal: Option<BTreeMap<u32, DVec3>>,
    tangent: Option<BTreeMap<u32, DVec3>>,
}

#[derive(Clone, Copy, PartialEq)]
enum WeightKind {
    Joints,
    Weights,
}

fn weight_accessor_rows(
    file: &File,
    attr: &Value,
    name: &str,
    count: usize,
    kind: WeightKind,
    notes: &mut Notes,
    mesh: usize,
    primitive: usize,
) -> Option<Vec<Vec<f64>>> {
    let unreadable = |notes: &mut Notes| {
        notes.add(format!("mesh {mesh} primitive {primitive}: {name} accessor could not be read, left out"));
    };
    let Some(a) = attr.as_u64().and_then(|i| file.doc["accessors"].get(i as usize)) else {
        unreadable(notes);
        return None;
    };
    let ty = a["type"].as_str();
    let component = a["componentType"].as_u64();
    let normalized = a["normalized"].as_bool().unwrap_or(false);
    let format_ok = match kind {
        WeightKind::Joints => ty == Some("VEC4") && matches!(component, Some(5121 | 5123)) && !normalized,
        WeightKind::Weights => ty == Some("VEC4") && (component == Some(5126) || (matches!(component, Some(5121 | 5123)) && normalized)),
    };
    if !format_ok {
        unreadable(notes);
        return None;
    }
    let rows = match file.rows(attr) {
        Some(rows) => rows,
        None => {
            unreadable(notes);
            return None;
        }
    };
    if rows.len() != count {
        notes.add(format!(
            "mesh {mesh} primitive {primitive}: {name} accessor has {} values, not {count}; left out",
            rows.len()
        ));
        return None;
    }
    if rows.iter().any(|r| r.len() < 4) {
        unreadable(notes);
        return None;
    }
    Some(rows)
}

/// Reads every `JOINTS_n`/`WEIGHTS_n` set of a primitive, validates its joint indices and weights, merges duplicate
/// joints and normalises each point's weights to one.
fn read_skin_weights(
    file: &File,
    p: &Value,
    count: usize,
    joint_count: usize,
    notes: &mut Notes,
    mesh: usize,
    primitive: usize,
) -> Vec<Vec<(u32, f64)>> {
    let attrs = p["attributes"].as_object();
    let mut joints_by_set: BTreeMap<u64, (&str, &Value)> = BTreeMap::new();
    let mut weights_by_set: BTreeMap<u64, (&str, &Value)> = BTreeMap::new();
    if let Some(attrs) = attrs {
        for (name, attr) in attrs {
            if attr.is_null() {
                continue;
            }
            if let Some(set) = indexed_attribute(name, "JOINTS_") {
                joints_by_set.insert(set, (name.as_str(), attr));
            } else if let Some(set) = indexed_attribute(name, "WEIGHTS_") {
                weights_by_set.insert(set, (name.as_str(), attr));
            }
        }
    }
    if joints_by_set.is_empty() && weights_by_set.is_empty() {
        notes.add(format!("mesh {mesh} primitive {primitive}: no JOINTS_0/WEIGHTS_0 for its skin, weights left out"));
        return vec![Vec::new(); count];
    }
    let mut used_any = false;
    let mut invalid_joints = 0usize;
    let mut invalid_weights = 0usize;
    let mut accum: Vec<BTreeMap<u32, f64>> = vec![BTreeMap::new(); count];
    let max_set = joints_by_set.keys().chain(weights_by_set.keys()).copied().max().unwrap_or(0);
    for set in 0..=max_set {
        let joint = joints_by_set.get(&set).copied();
        let weight = weights_by_set.get(&set).copied();
        match (joint, weight) {
            (None, None) => continue,
            (Some((name, _)), None) => {
                notes.add(format!("mesh {mesh} primitive {primitive}: {name} has no WEIGHTS_{set}, left out"));
                continue;
            }
            (None, Some((name, _))) => {
                notes.add(format!("mesh {mesh} primitive {primitive}: {name} has no JOINTS_{set}, left out"));
                continue;
            }
            (Some((joint_name, joint_attr)), Some((weight_name, weight_attr))) => {
                let joint_rows = weight_accessor_rows(file, joint_attr, joint_name, count, WeightKind::Joints, notes, mesh, primitive);
                let weight_rows = weight_accessor_rows(file, weight_attr, weight_name, count, WeightKind::Weights, notes, mesh, primitive);
                let (Some(joint_rows), Some(weight_rows)) = (joint_rows, weight_rows) else { continue };
                used_any = true;
                for v in 0..count {
                    for lane in 0..4 {
                        let (j, w) = (joint_rows[v][lane], weight_rows[v][lane]);
                        if !w.is_finite() || w < 0.0 {
                            invalid_weights += 1;
                            continue;
                        }
                        if w == 0.0 {
                            continue;
                        }
                        if !j.is_finite() || j < 0.0 || j.fract() != 0.0 || j >= joint_count as f64 {
                            invalid_joints += 1;
                            continue;
                        }
                        *accum[v].entry(j as u32).or_default() += w;
                    }
                }
            }
        }
    }
    if invalid_joints == 1 {
        notes.add(format!("mesh {mesh} primitive {primitive}: 1 joint index is invalid, that influence was left out"));
    } else if invalid_joints > 1 {
        notes.add(format!(
            "mesh {mesh} primitive {primitive}: {invalid_joints} joint indices are invalid, those influences were left out"
        ));
    }
    if invalid_weights == 1 {
        notes.add(format!("mesh {mesh} primitive {primitive}: 1 weight is invalid, that influence was left out"));
    } else if invalid_weights > 1 {
        notes.add(format!("mesh {mesh} primitive {primitive}: {invalid_weights} weights are invalid, those influences were left out"));
    }
    let mut out = vec![Vec::new(); count];
    let mut unweighted = 0usize;
    for (v, map) in accum.into_iter().enumerate() {
        if map.is_empty() {
            unweighted += 1;
            continue;
        }
        let mut entries: Vec<(u32, f64)> = map.into_iter().collect();
        let sum: f64 = entries.iter().map(|x| x.1).sum();
        if !sum.is_finite() || sum <= 0.0 {
            unweighted += 1;
            continue;
        }
        for x in &mut entries {
            x.1 /= sum;
        }
        entries.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        out[v] = entries;
    }
    if used_any && unweighted == 1 {
        notes.add(format!("mesh {mesh} primitive {primitive}: 1 vertex has no weights, left unweighted"));
    } else if used_any && unweighted > 1 {
        notes.add(format!("mesh {mesh} primitive {primitive}: {unweighted} vertices have no weights, left unweighted"));
    }
    out
}

/// Every extension named in `extensionsUsed` or an `extensions` object, skipping user `extras` data.
fn collect_extensions(v: &Value, out: &mut BTreeSet<String>) {
    match v {
        Value::Object(map) => {
            if let Some(exts) = map.get("extensions").and_then(Value::as_object) {
                for name in exts.keys() {
                    out.insert(name.clone());
                }
            }
            for (key, value) in map {
                if key != "extras" {
                    collect_extensions(value, out);
                }
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_extensions(item, out);
            }
        }
        _ => {}
    }
}

struct File {
    doc: Value,
    buffers: Vec<Vec<u8>>,
    base_dir: PathBuf,
}

/// Reads a `.gltf` or `.glb` document without loading or validating its buffers yet, so extension declarations can
/// be checked before any resource error can mask an unsupported required extension.
fn load_document(path: &str) -> Result<(Value, Option<Vec<u8>>, PathBuf), String> {
    let raw = std::fs::read(path).map_err(|_| format!("can't read {path}"))?;
    let (doc, bin): (Value, Option<Vec<u8>>) = if raw.starts_with(b"glTF") {
        let word = |at: usize| raw.get(at..at + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize);
        let n = word(12).ok_or("the file is cut short")?;
        let json = raw.get(20..20 + n).ok_or("the file is cut short")?;
        let doc = serde_json::from_slice(json).map_err(|e| format!("its JSON does not read: {e}"))?;
        let at = 20 + n;
        let bin = word(at).and_then(|m| raw.get(at + 8..at + 8 + m)).map(<[u8]>::to_vec);
        (doc, bin)
    } else {
        (serde_json::from_slice(&raw).map_err(|e| format!("its JSON does not read: {e}"))?, None)
    };
    let dir = Path::new(path).parent().map(Path::to_path_buf).unwrap_or_default();
    Ok((doc, bin, dir))
}

/// Loads and validates every buffer after the document's extension declarations have been accepted.
fn load_buffers(doc: &Value, mut bin: Option<Vec<u8>>, dir: &Path) -> Result<Vec<Vec<u8>>, String> {
    let mut buffers = Vec::new();
    for (i, b) in doc["buffers"].as_array().map(Vec::as_slice).unwrap_or(&[]).iter().enumerate() {
        let bytes = match b["uri"].as_str() {
            Some(uri) if uri.starts_with("data:") => parse_data_uri(uri).map_err(|e| format!("buffer {i}: malformed data URI ({e})"))?.1,
            Some(uri) => {
                let (_, bytes) = read_external(dir, uri).map_err(|e| format!("buffer {i} ({uri}): {e}"))?;
                bytes
            }
            // A .glb's own buffer.
            None => bin.take().unwrap_or_default(),
        };
        if let Some(declared) = b["byteLength"].as_u64() {
            if bytes.len() < declared as usize {
                return Err(format!("buffer {i}: has {} bytes, not {declared}", bytes.len()));
            }
        }
        buffers.push(bytes);
    }
    Ok(buffers)
}

#[derive(Clone, Copy, Debug)]
struct Component {
    size: usize,
    kind: u8,
}

fn component_type(ty: u64) -> Option<Component> {
    Some(match ty {
        5120 => Component { size: 1, kind: 0 },
        5121 => Component { size: 1, kind: 1 },
        5122 => Component { size: 2, kind: 2 },
        5123 => Component { size: 2, kind: 3 },
        5125 => Component { size: 4, kind: 4 },
        5126 => Component { size: 4, kind: 5 },
        _ => return None,
    })
}

fn align4(n: usize) -> usize {
    (n + 3) & !3
}

#[derive(Clone, Copy)]
struct Layout {
    width: usize,
    /// Columns of a matrix, 0 for a scalar or vector.
    cols: usize,
    /// Components in one matrix column.
    rows: usize,
    col_stride: usize,
    elem_size: usize,
}

impl Layout {
    fn of(ty: &str, size: usize) -> Option<Layout> {
        let vector = |width: usize| Layout { width, cols: 0, rows: 0, col_stride: 0, elem_size: size * width };
        let matrix = |cols: usize, rows: usize| {
            let col_stride = align4(rows * size);
            Layout { width: cols * rows, cols, rows, col_stride, elem_size: cols * col_stride }
        };
        Some(match ty {
            "SCALAR" => vector(1),
            "VEC2" => vector(2),
            "VEC3" => vector(3),
            "VEC4" => vector(4),
            "MAT2" => matrix(2, 2),
            "MAT3" => matrix(3, 3),
            "MAT4" => matrix(4, 4),
            _ => return None,
        })
    }

    fn at(&self, k: usize, size: usize) -> usize {
        if self.cols == 0 {
            k * size
        } else {
            (k / self.rows) * self.col_stride + (k % self.rows) * size
        }
    }
}

fn raw_component(bytes: &[u8], comp: Component) -> Option<f64> {
    Some(match comp.kind {
        0 => bytes.first().copied()? as i8 as f64,
        1 => bytes.first().copied()? as f64,
        2 => i16::from_le_bytes(bytes.get(..2)?.try_into().ok()?) as f64,
        3 => u16::from_le_bytes(bytes.get(..2)?.try_into().ok()?) as f64,
        4 => u32::from_le_bytes(bytes.get(..4)?.try_into().ok()?) as f64,
        _ => f32::from_le_bytes(bytes.get(..4)?.try_into().ok()?) as f64,
    })
}

fn decode_component(bytes: &[u8], comp: Component, normalized: bool) -> Option<f64> {
    let v = raw_component(bytes, comp)?;
    if !normalized {
        return Some(v);
    }
    Some(match comp.kind {
        0 => (v / 127.0).max(-1.0),
        1 => v / 255.0,
        2 => (v / 32767.0).max(-1.0),
        3 => v / 65535.0,
        4 => v / 4294967295.0,
        _ => v,
    })
}

fn read_u32(bytes: &[u8], offset: usize, comp: Component) -> Option<u32> {
    let end = offset.checked_add(comp.size)?;
    let b = bytes.get(offset..end)?;
    Some(match comp.kind {
        1 => b[0] as u32,
        3 => u16::from_le_bytes([b[0], b[1]]) as u32,
        4 => u32::from_le_bytes([b[0], b[1], b[2], b[3]]),
        _ => return None,
    })
}

impl File {
    fn read_row(&self, buffer: &[u8], start: usize, comp: Component, normalized: bool, layout: Layout) -> Option<Vec<f64>> {
        let mut row = Vec::with_capacity(layout.width);
        for k in 0..layout.width {
            let at = start.checked_add(layout.at(k, comp.size))?;
            let end = at.checked_add(comp.size)?;
            let b = buffer.get(at..end)?;
            row.push(decode_component(b, comp, normalized)?);
        }
        Some(row)
    }

    fn sparse(&self, rows: &mut [Vec<f64>], sparse: &Value, comp: Component, normalized: bool, layout: Layout) -> Option<()> {
        let count = sparse["count"].as_u64()? as usize;
        if count > rows.len() {
            return None;
        }
        let indices = &sparse["indices"];
        let idx_view = self.doc["bufferViews"].get(indices["bufferView"].as_u64()? as usize)?;
        let idx_buffer = self.buffers.get(idx_view["buffer"].as_u64().unwrap_or(0) as usize)?;
        let idx_comp = component_type(indices["componentType"].as_u64()?)?;
        if !matches!(idx_comp.kind, 1 | 3 | 4) {
            return None;
        }
        let idx_base = idx_view["byteOffset"].as_u64().unwrap_or(0).checked_add(indices["byteOffset"].as_u64().unwrap_or(0))? as usize;
        let idx_stride = idx_view["byteStride"].as_u64().map_or(idx_comp.size, |s| s as usize);
        let values = &sparse["values"];
        let val_view = self.doc["bufferViews"].get(values["bufferView"].as_u64()? as usize)?;
        let val_buffer = self.buffers.get(val_view["buffer"].as_u64().unwrap_or(0) as usize)?;
        let val_base = val_view["byteOffset"].as_u64().unwrap_or(0).checked_add(values["byteOffset"].as_u64().unwrap_or(0))? as usize;
        let val_stride = val_view["byteStride"].as_u64().map_or(layout.elem_size, |s| s as usize);
        if val_stride < layout.elem_size {
            return None;
        }
        for k in 0..count {
            let idx_at = idx_base.checked_add(k.checked_mul(idx_stride)?)?;
            let target = read_u32(idx_buffer, idx_at, idx_comp)? as usize;
            if target >= rows.len() {
                return None;
            }
            let val_at = val_base.checked_add(k.checked_mul(val_stride)?)?;
            rows[target] = self.read_row(val_buffer, val_at, comp, normalized, layout)?;
        }
        Some(())
    }

    /// An accessor's values as rows of numbers, with byteStride, normalized integer components and sparse overrides.
    fn rows(&self, accessor: &Value) -> Option<Vec<Vec<f64>>> {
        let a = self.doc["accessors"].get(accessor.as_u64()? as usize)?;
        let count = a["count"].as_u64()? as usize;
        let comp = component_type(a["componentType"].as_u64()?)?;
        let layout = Layout::of(a["type"].as_str()?, comp.size)?;
        let normalized = a["normalized"].as_bool().unwrap_or(false);
        let mut out = match a.get("bufferView").and_then(Value::as_u64) {
            Some(view_index) => {
                let view = self.doc["bufferViews"].get(view_index as usize)?;
                let buffer = self.buffers.get(view["buffer"].as_u64().unwrap_or(0) as usize)?;
                let start = view["byteOffset"].as_u64().unwrap_or(0).checked_add(a["byteOffset"].as_u64().unwrap_or(0))? as usize;
                let stride = view["byteStride"].as_u64().map_or(layout.elem_size, |s| s as usize);
                if stride < layout.elem_size {
                    return None;
                }
                let mut rows = Vec::with_capacity(count);
                for i in 0..count {
                    let at = start.checked_add(i.checked_mul(stride)?)?;
                    rows.push(self.read_row(buffer, at, comp, normalized, layout)?);
                }
                rows
            }
            None => vec![vec![0.0; layout.width]; count],
        };
        if let Some(sparse) = a.get("sparse").filter(|v| !v.is_null()) {
            self.sparse(&mut out, sparse, comp, normalized, layout)?;
        }
        Some(out)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum AnimInterp {
    Step,
    Linear,
    Cubic,
}

#[derive(Clone, Copy)]
enum AnimTarget {
    Translate { node: usize, axis: usize },
    Rotate { node: usize, axis: usize },
    Scale { node: usize, axis: usize },
    Weight { node: usize, target: usize },
}

struct ParsedTake {
    name: String,
    start: f64,
    end: f64,
    curves: Vec<(AnimTarget, Keys)>,
}

struct ParsedSampler {
    times_sec: Vec<f64>,
    interp: AnimInterp,
    output: usize,
}

/// Seconds to frames, snapping float32-near integer frames to the exact frame.
fn sec_to_frame(sec: f64, fps: f64) -> f64 {
    let frame = sec * fps;
    let r = frame.round();
    // glTF times are float32: 13/24 s arrives as 0.5416666865348816, which becomes 13.0000004768 frames. A key
    // that close to an integer frame is on that frame, and STEP keys must hit it inclusively.
    if (frame - r).abs() < 1e-3 {
        r
    } else {
        frame
    }
}

fn anim_accessor_ok(accessor: &Value, ty: &str) -> bool {
    accessor["type"].as_str() == Some(ty)
        && accessor["componentType"].as_u64() == Some(5126)
        && !accessor["normalized"].as_bool().unwrap_or(false)
}

fn parse_animation_sampler(file: &File, value: &Value, si: usize, label: &str, notes: &mut Notes) -> Option<ParsedSampler> {
    let label = format!("{label} sampler {si}");
    if !value.is_object() {
        notes.add(format!("{label}: is not an object, sampler left out"));
        return None;
    }
    let interp = match value.get("interpolation") {
        None | Some(Value::Null) => AnimInterp::Linear,
        Some(Value::String(s)) => match s.as_str() {
            "STEP" => AnimInterp::Step,
            "LINEAR" => AnimInterp::Linear,
            "CUBICSPLINE" => AnimInterp::Cubic,
            other => {
                notes.add(format!("{label}: unsupported interpolation {other}, sampler left out"));
                return None;
            }
        },
        Some(other) => {
            notes.add(format!("{label}: interpolation is not a string ({other}), sampler left out"));
            return None;
        }
    };
    let Some(input) = value.get("input").filter(|v| !v.is_null()) else {
        notes.add(format!("{label}: input accessor is missing, sampler left out"));
        return None;
    };
    let Some(input_index) = input.as_u64() else {
        notes.add(format!("{label}: input accessor is not an index, sampler left out"));
        return None;
    };
    let Some(accessor) = file.doc["accessors"].get(input_index as usize) else {
        notes.add(format!("{label}: input accessor {input_index} is not an accessor, sampler left out"));
        return None;
    };
    if !anim_accessor_ok(accessor, "SCALAR") {
        notes.add(format!("{label}: input accessor is not SCALAR float, sampler left out"));
        return None;
    }
    let Some(rows) = file.rows(input) else {
        notes.add(format!("{label}: input accessor could not be read, sampler left out"));
        return None;
    };
    if rows.is_empty() {
        notes.add(format!("{label}: input accessor has no times, sampler left out"));
        return None;
    }
    let mut times_sec = Vec::with_capacity(rows.len());
    for row in &rows {
        let Some(t) = row.first().copied() else {
            notes.add(format!("{label}: input accessor could not be read, sampler left out"));
            return None;
        };
        if !t.is_finite() {
            notes.add(format!("{label}: input times are not finite, sampler left out"));
            return None;
        }
        times_sec.push(t);
    }
    if times_sec.iter().any(|&t| t < 0.0) {
        notes.add(format!("{label}: input times are negative, sampler left out"));
        return None;
    }
    if times_sec.windows(2).any(|w| w[1] <= w[0]) {
        notes.add(format!("{label}: input times are not strictly increasing, sampler left out"));
        return None;
    }
    let Some(output) = value.get("output").filter(|v| !v.is_null()) else {
        notes.add(format!("{label}: output accessor is missing, sampler left out"));
        return None;
    };
    let Some(output_index) = output.as_u64() else {
        notes.add(format!("{label}: output accessor is not an index, sampler left out"));
        return None;
    };
    if file.doc["accessors"].get(output_index as usize).is_none() {
        notes.add(format!("{label}: output accessor {output_index} is not an accessor, sampler left out"));
        return None;
    }
    Some(ParsedSampler { times_sec, interp, output: output_index as usize })
}

fn mesh_morph_target_count(doc: &Value, mesh_index: usize) -> usize {
    let Some(primitives) = doc["meshes"].get(mesh_index).and_then(|m| m["primitives"].as_array()) else { return 0 };
    primitives
        .iter()
        .map(|p| p.get("targets").and_then(Value::as_array).map_or(0, Vec::len))
        .max()
        .unwrap_or(0)
}

fn scene_euler(q: DQuat, left: DMat3, right: DMat3, reference: &mut DVec3) -> DVec3 {
    if !q.is_finite() || q.length_squared() < 1e-24 {
        return *reference;
    }
    let m = left * DMat3::from_quat(q.normalize()) * right;
    let e = crate::transform::euler_near(&m, crate::transform::RotateOrder::Xyz, *reference);
    *reference = e;
    e
}

fn slerp_short(a: DQuat, mut b: DQuat, s: f64) -> DQuat {
    if a.dot(b) < 0.0 {
        b = -b;
    }
    let dot = a.dot(b).clamp(-1.0, 1.0);
    if dot > 0.9995 {
        let q = DQuat::from_xyzw(a.x + (b.x - a.x) * s, a.y + (b.y - a.y) * s, a.z + (b.z - a.z) * s, a.w + (b.w - a.w) * s);
        return if q.length_squared() > 1e-24 { q.normalize() } else { a };
    }
    let theta = dot.acos();
    let sin = theta.sin();
    if sin.abs() < 1e-12 {
        return a;
    }
    let w0 = ((1.0 - s) * theta).sin() / sin;
    let w1 = (s * theta).sin() / sin;
    let q = DQuat::from_xyzw(a.x * w0 + b.x * w1, a.y * w0 + b.y * w1, a.z * w0 + b.z * w1, a.w * w0 + b.w * w1);
    if q.length_squared() > 1e-24 {
        q.normalize()
    } else {
        a
    }
}

fn eval_quat_linear(times: &[f64], quats: &[DQuat], t: f64) -> DQuat {
    let i = times.partition_point(|x| *x <= t);
    if i == 0 {
        return quats[0];
    }
    if i >= times.len() {
        return *quats.last().unwrap();
    }
    let (t0, t1) = (times[i - 1], times[i]);
    let s = if (t1 - t0).abs() < 1e-12 { 0.0 } else { ((t - t0) / (t1 - t0)).clamp(0.0, 1.0) };
    slerp_short(quats[i - 1], quats[i], s)
}

fn eval_quat_cubic(times: &[f64], values: &[[f64; 4]], ins: &[[f64; 4]], outs: &[[f64; 4]], t: f64) -> DQuat {
    let i = times.partition_point(|x| *x <= t);
    if i == 0 {
        return DQuat::from_xyzw(values[0][0], values[0][1], values[0][2], values[0][3]).normalize();
    }
    if i >= times.len() {
        let v = values[times.len() - 1];
        return DQuat::from_xyzw(v[0], v[1], v[2], v[3]).normalize();
    }
    let (t0, t1) = (times[i - 1], times[i]);
    let dt = t1 - t0;
    if dt <= 1e-12 {
        let v = values[i];
        return DQuat::from_xyzw(v[0], v[1], v[2], v[3]).normalize();
    }
    let s = ((t - t0) / dt).clamp(0.0, 1.0);
    let (s2, s3) = (s * s, s * s * s);
    let h00 = 2.0 * s3 - 3.0 * s2 + 1.0;
    let h10 = s3 - 2.0 * s2 + s;
    let h01 = -2.0 * s3 + 3.0 * s2;
    let h11 = s3 - s2;
    let (v0, v1, out0, in1) = (values[i - 1], values[i], outs[i - 1], ins[i]);
    let mut comp = [0.0f64; 4];
    for c in 0..4 {
        comp[c] = h00 * v0[c] + h10 * dt * out0[c] + h01 * v1[c] + h11 * dt * in1[c];
    }
    let q = DQuat::from_xyzw(comp[0], comp[1], comp[2], comp[3]);
    if q.is_finite() && q.length_squared() > 1e-24 {
        q.normalize()
    } else {
        let v = values[i];
        DQuat::from_xyzw(v[0], v[1], v[2], v[3]).normalize()
    }
}

fn sample_frames(times: &[f64]) -> Vec<f64> {
    let (Some(&lo), Some(&hi)) = (times.first(), times.last()) else { return Vec::new() };
    let mut out = times.to_vec();
    if lo <= hi {
        let mut f = lo.ceil();
        while f <= hi + 1e-9 {
            out.push(f);
            f += 1.0;
        }
    }
    out.sort_by(f64::total_cmp);
    out.dedup_by(|a, b| (*a - *b).abs() < 1e-7);
    out
}

fn vec3_keys(times: &[f64], values: &[[f64; 3]], interp: AnimInterp, ins: &[[f64; 3]], outs: &[[f64; 3]]) -> [Keys; 3] {
    let mut out = [Keys::default(), Keys::default(), Keys::default()];
    for (k, &t) in times.iter().enumerate() {
        for axis in 0..3 {
            let key = match interp {
                AnimInterp::Step => Key::new(t, values[k][axis], Tangent::Step, Tangent::Step),
                AnimInterp::Linear => Key::new(t, values[k][axis], Tangent::Linear, Tangent::Linear),
                AnimInterp::Cubic => {
                    let mut key = Key::new(t, values[k][axis], Tangent::Fixed, Tangent::Fixed);
                    key.in_slope = ins[k][axis];
                    key.out_slope = outs[k][axis];
                    key
                }
            };
            out[axis].keys.push(key);
        }
    }
    out
}

fn parse_animations(file: &File, gltf_nodes: &[Value], basis: DMat4, local_mats: &[DMat4], semantic: &[bool], parent_semantic: &[bool], fps: f64, notes: &mut Notes) -> Vec<ParsedTake> {
    let doc = &file.doc;
    let animations = doc["animations"].as_array().cloned().unwrap_or_default();
    let basis3 = DMat3::from_mat4(basis);
    let scale_to_scene = |v: DVec3| -> DVec3 {
        let m = basis3 * DMat3::from_diagonal(v) * basis3.transpose();
        DVec3::new(m.x_axis.x, m.y_axis.y, m.z_axis.z)
    };
    let tangent_to_scene = |v: DVec3, factor: f64| -> DVec3 {
        let m = basis3 * DMat3::from_diagonal(v) * basis3.transpose();
        DVec3::new(m.x_axis.x, m.y_axis.y, m.z_axis.z) * factor
    };
    let mut takes = Vec::new();
    for (ai, anim) in animations.iter().enumerate() {
        let raw_name = anim.get("name").and_then(Value::as_str).filter(|s| !s.trim().is_empty()).map(str::to_string);
        let label = match &raw_name {
            Some(n) => format!("animation {ai} ({n})"),
            None => format!("animation {ai}"),
        };
        let name = raw_name.unwrap_or_else(|| format!("Take {:03}", ai + 1));
        if !anim.is_object() {
            notes.add(format!("{label}: is not an object, left out"));
            continue;
        }
        let samplers_raw = anim.get("samplers").and_then(Value::as_array).cloned().unwrap_or_default();
        let channels_raw = anim.get("channels").and_then(Value::as_array).cloned().unwrap_or_default();
        if channels_raw.is_empty() {
            notes.add(format!("{label}: has no channels, left out"));
            continue;
        }
        if samplers_raw.is_empty() {
            notes.add(format!("{label}: has no samplers, left out"));
            continue;
        }
        let samplers: Vec<Option<ParsedSampler>> = samplers_raw
            .iter()
            .enumerate()
            .map(|(si, s)| parse_animation_sampler(file, s, si, &label, notes))
            .collect();
        let mut seen: HashSet<(usize, &'static str)> = HashSet::new();
        let mut curves: Vec<(AnimTarget, Keys)> = Vec::new();
        for (ci, channel) in channels_raw.iter().enumerate() {
            let clabel = format!("{label} channel {ci}");
            let Some(obj) = channel.as_object() else {
                notes.add(format!("{clabel}: is not an object, left out"));
                continue;
            };
            let Some(si) = obj.get("sampler").and_then(Value::as_u64) else {
                notes.add(format!("{clabel}: sampler index is missing, left out"));
                continue;
            };
            let si = si as usize;
            if si >= samplers.len() {
                notes.add(format!("{clabel}: sampler {si} is not in the animation, left out"));
                continue;
            }
            let Some(sampler) = samplers[si].as_ref() else { continue };
            let Some(target) = obj.get("target").filter(|v| v.is_object()) else {
                notes.add(format!("{clabel}: target is missing, left out"));
                continue;
            };
            let Some(path) = target.get("path").and_then(Value::as_str) else {
                notes.add(format!("{clabel}: target path is missing, left out"));
                continue;
            };
            let (kind, static_path) = match path {
                "translation" => (0u8, "translation"),
                "rotation" => (1, "rotation"),
                "scale" => (2, "scale"),
                "weights" => (3, "weights"),
                other => {
                    notes.add(format!("{clabel}: target path {other} is not supported, left out"));
                    continue;
                }
            };
            let node_value = target.get("node").filter(|v| !v.is_null());
            let node = match node_value {
                None => {
                    notes.add(format!("{clabel}: target node is missing, left out"));
                    continue;
                }
                Some(v) => match v.as_u64() {
                    Some(n) if (n as usize) < gltf_nodes.len() => n as usize,
                    Some(n) => {
                        notes.add(format!("{clabel}: target node {n} is not a node, left out"));
                        continue;
                    }
                    None => {
                        notes.add(format!("{clabel}: target node {v} is not a node, left out"));
                        continue;
                    }
                },
            };
            if seen.contains(&(node, static_path)) {
                notes.add(format!("{clabel}: duplicate target node {node} path {static_path}, left out"));
                continue;
            }
            let node_semantic = semantic.get(node).copied().unwrap_or(false);
            let parent_sem = parent_semantic.get(node).copied().unwrap_or(false);
            let left3 = if parent_sem { DMat3::IDENTITY } else { basis3 };
            let right3 = if node_semantic { DMat3::IDENTITY } else { basis3.transpose() };
            let scale_unchanged = node_semantic || parent_sem;
            let targets = if kind == 3 {
                let count = gltf_nodes[node]["mesh"].as_u64().map_or(0, |m| mesh_morph_target_count(doc, m as usize));
                if count == 0 {
                    notes.add(format!("{clabel}: node {node} has no morph targets, left out"));
                    continue;
                }
                count
            } else {
                1
            };
            let (expect_type, width) = match kind {
                0 | 2 => ("VEC3", 3usize),
                1 => ("VEC4", 4),
                _ => ("SCALAR", 1),
            };
            let output_ref = Value::from(sampler.output as u64);
            let Some(output_acc) = doc["accessors"].get(sampler.output) else { continue };
            if !anim_accessor_ok(output_acc, expect_type) {
                notes.add(format!("{clabel}: output accessor is not {expect_type} float, left out"));
                continue;
            }
            let mult = if sampler.interp == AnimInterp::Cubic { 3 } else { 1 };
            let Some(expected) = sampler.times_sec.len().checked_mul(mult).and_then(|v| v.checked_mul(targets)) else {
                notes.add(format!("{clabel}: output accessor count is too large, left out"));
                continue;
            };
            let Some(rows) = file.rows(&output_ref) else {
                notes.add(format!("{clabel}: output accessor could not be read, left out"));
                continue;
            };
            if rows.len() != expected {
                notes.add(format!("{clabel}: output accessor has {} values, not {expected}; left out", rows.len()));
                continue;
            }
            if rows.iter().any(|r| r.len() < width || r.iter().take(width).any(|x| !x.is_finite())) {
                notes.add(format!("{clabel}: output accessor has invalid values, left out"));
                continue;
            }
            let times: Vec<f64> = sampler.times_sec.iter().map(|&t| sec_to_frame(t, fps)).collect();
            let nkeys = times.len();
            if kind == 0 || kind == 2 {
                let mut values = Vec::with_capacity(nkeys);
                let mut ins = Vec::with_capacity(nkeys);
                let mut outs = Vec::with_capacity(nkeys);
                for i in 0..nkeys {
                    if sampler.interp == AnimInterp::Cubic {
                        let r_in = &rows[i * 3];
                        let r_val = &rows[i * 3 + 1];
                        let r_out = &rows[i * 3 + 2];
                        let raw = |r: &[f64]| DVec3::new(r[0], r[1], r[2]);
                        if kind == 0 {
                            values.push((left3 * raw(r_val) * SCALE).to_array());
                            ins.push((left3 * raw(r_in) * (SCALE / fps)).to_array());
                            outs.push((left3 * raw(r_out) * (SCALE / fps)).to_array());
                        } else if scale_unchanged {
                            values.push(raw(r_val).to_array());
                            ins.push((raw(r_in) / fps).to_array());
                            outs.push((raw(r_out) / fps).to_array());
                        } else {
                            values.push(scale_to_scene(raw(r_val)).to_array());
                            ins.push(tangent_to_scene(raw(r_in), 1.0 / fps).to_array());
                            outs.push(tangent_to_scene(raw(r_out), 1.0 / fps).to_array());
                        }
                    } else {
                        let r = &rows[i];
                        let raw = DVec3::new(r[0], r[1], r[2]);
                        values.push(if kind == 0 {
                            (left3 * raw * SCALE).to_array()
                        } else if scale_unchanged {
                            raw.to_array()
                        } else {
                            scale_to_scene(raw).to_array()
                        });
                    }
                }
                let keys = vec3_keys(&times, &values, sampler.interp, &ins, &outs);
                for (axis, k) in keys.into_iter().enumerate() {
                    let target = if kind == 0 {
                        AnimTarget::Translate { node, axis }
                    } else {
                        AnimTarget::Scale { node, axis }
                    };
                    curves.push((target, k));
                }
                seen.insert((node, static_path));
                continue;
            }
            if kind == 3 {
                for target_index in 0..targets {
                    let mut keys = Keys::default();
                    for i in 0..nkeys {
                        let key = if sampler.interp == AnimInterp::Cubic {
                            let in_v = rows[(i * 3) * targets + target_index][0];
                            let value = rows[(i * 3 + 1) * targets + target_index][0];
                            let out_v = rows[(i * 3 + 2) * targets + target_index][0];
                            let mut key = Key::new(times[i], value, Tangent::Fixed, Tangent::Fixed);
                            key.in_slope = in_v / fps;
                            key.out_slope = out_v / fps;
                            key
                        } else if sampler.interp == AnimInterp::Step {
                            Key::new(times[i], rows[i * targets + target_index][0], Tangent::Step, Tangent::Step)
                        } else {
                            Key::new(times[i], rows[i * targets + target_index][0], Tangent::Linear, Tangent::Linear)
                        };
                        keys.keys.push(key);
                    }
                    curves.push((AnimTarget::Weight { node, target: target_index }, keys));
                }
                seen.insert((node, static_path));
                continue;
            }
            // Rotation: quaternion keys in the file's axes. STEP keeps its keys; LINEAR is slerped and CUBICSPLINE is
            // the quaternion Hermite spline, both sampled at key and whole frame times into Euler curves because clip
            // curves interpolate axes independently.
            let mut quats = Vec::with_capacity(nkeys);
            let mut ins = Vec::with_capacity(nkeys);
            let mut outs = Vec::with_capacity(nkeys);
            let mut raw_values = Vec::with_capacity(nkeys);
            for i in 0..nkeys {
                let (val_row, in_row, out_row) = if sampler.interp == AnimInterp::Cubic {
                    (&rows[i * 3 + 1], Some(&rows[i * 3]), Some(&rows[i * 3 + 2]))
                } else {
                    (&rows[i], None, None)
                };
                let raw_val = [val_row[0], val_row[1], val_row[2], val_row[3]];
                let q = DQuat::from_xyzw(raw_val[0], raw_val[1], raw_val[2], raw_val[3]);
                if !q.is_finite() || q.length_squared() < 1e-24 {
                    notes.add(format!("{clabel}: output accessor has an invalid rotation quaternion, left out"));
                    quats.clear();
                    break;
                }
                raw_values.push(raw_val);
                quats.push(q.normalize());
                if let (Some(ri), Some(ro)) = (in_row, out_row) {
                    ins.push([ri[0], ri[1], ri[2], ri[3]]);
                    outs.push([ro[0], ro[1], ro[2], ro[3]]);
                }
            }
            if quats.len() != nkeys {
                continue;
            }
            let rest_rot = local_mats.get(node).map_or(DQuat::IDENTITY, |m| m.to_scale_rotation_translation().1);
            let mut reference = crate::transform::matrix_to_euler(&DMat3::from_quat(rest_rot), crate::transform::RotateOrder::Xyz);
            let mut curve_keys = [Keys::default(), Keys::default(), Keys::default()];
            if sampler.interp == AnimInterp::Step {
                for i in 0..nkeys {
                    let e = scene_euler(quats[i], left3, right3, &mut reference);
                    for axis in 0..3 {
                        curve_keys[axis].keys.push(Key::new(times[i], e[axis], Tangent::Step, Tangent::Step));
                    }
                }
            } else {
                let sample_times = sample_frames(&times);
                let key_times_sec: Vec<f64> = times.iter().map(|&f| f / fps).collect();
                let scene_ref = &mut reference;
                for t in sample_times {
                    let q = if sampler.interp == AnimInterp::Linear {
                        eval_quat_linear(&key_times_sec, &quats, t / fps)
                    } else {
                        eval_quat_cubic(&key_times_sec, &raw_values, &ins, &outs, t / fps)
                    };
                    let e = scene_euler(q, left3, right3, scene_ref);
                    for axis in 0..3 {
                        curve_keys[axis].keys.push(Key::new(t, e[axis], Tangent::Linear, Tangent::Linear));
                    }
                }
            }
            for (axis, k) in curve_keys.into_iter().enumerate() {
                curves.push((AnimTarget::Rotate { node, axis }, k));
            }
            seen.insert((node, static_path));
        }
        if curves.is_empty() {
            notes.add(format!("{label}: has no usable channels, left out"));
            continue;
        }
        let start = curves.iter().filter_map(|(_, k)| k.keys.first().map(|x| x.t)).fold(f64::MAX, f64::min);
        let end = curves.iter().filter_map(|(_, k)| k.keys.last().map(|x| x.t)).fold(f64::MIN, f64::max);
        takes.push(ParsedTake { name, start, end, curves });
    }
    takes
}

/// The file's up axis as the import is told it: Y (the format's), Z, or none for no conversion at all.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FileUp {
    Y,
    Z,
    AsIs,
}

struct GltfSkin {
    joints: Vec<usize>,
    /// Inverse bind matrices in the scene's axes and centimetres, one per joint.
    ibm_scene: Vec<DMat4>,
}

#[derive(Clone)]
struct GltfCamera {
    name: Option<String>,
    extras: Option<Value>,
    camera: ImpCamera,
    far_infinite: bool,
}

#[derive(Clone)]
struct GltfLight {
    name: Option<String>,
    extras: Option<Value>,
    light: ImpLight,
}

fn finite_f64(v: &Value) -> Option<f64> {
    v.as_f64().filter(|x| x.is_finite())
}

/// Warns once for each property of an object that is not one of the known ones.
fn unknown_properties(obj: &serde_json::Map<String, Value>, allowed: &[&str], label: &str, notes: &mut Notes) {
    let mut keys: Vec<&String> = obj.keys().filter(|k| !allowed.contains(&k.as_str()) && !matches!(k.as_str(), "extensions" | "extras")).collect();
    keys.sort();
    for key in keys {
        notes.add(format!("{label}: property {key} is not read"));
    }
}

fn parse_camera_entry(index: usize, value: &Value, notes: &mut Notes) -> Option<GltfCamera> {
    let label = format!("camera {index}");
    let Some(obj) = value.as_object() else {
        notes.add(format!("{label}: is not an object, left out"));
        return None;
    };
    unknown_properties(obj, &["name", "type", "perspective", "orthographic"], &label, notes);
    let name = obj.get("name").and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_string);
    let extras = obj.get("extras").filter(|v| !v.is_null()).cloned();
    let Some(ty) = obj.get("type").and_then(Value::as_str) else {
        notes.add(format!("{label}: type is missing or not a string, left out"));
        return None;
    };
    match ty {
        "perspective" => {
            if obj.get("orthographic").is_some() {
                notes.add(format!("{label}: orthographic property is not read for a perspective camera"));
            }
            let Some(p) = obj.get("perspective").and_then(Value::as_object) else {
                notes.add(format!("{label}: perspective is missing or not an object, left out"));
                return None;
            };
            unknown_properties(p, &["aspectRatio", "yfov", "zfar", "znear"], &format!("{label} perspective"), notes);
            let yfov = p.get("yfov").and_then(finite_f64);
            let znear = p.get("znear").and_then(finite_f64);
            let Some(yfov) = yfov.filter(|v| *v > 0.0 && *v < std::f64::consts::PI) else {
                notes.add(format!("{label}: perspective yfov is missing or not between 0 and pi, left out"));
                return None;
            };
            let Some(znear) = znear.filter(|v| *v > 0.0) else {
                notes.add(format!("{label}: perspective znear is missing or not positive, left out"));
                return None;
            };
            let aspect = match p.get("aspectRatio").filter(|v| !v.is_null()) {
                None => None,
                Some(v) => match finite_f64(v) {
                    Some(a) if a > 0.0 => Some(a),
                    _ => {
                        notes.add(format!("{label}: perspective aspectRatio is not a positive number, ignored"));
                        None
                    }
                },
            };
            let zfar = match p.get("zfar").filter(|v| !v.is_null()) {
                None => None,
                Some(v) => match finite_f64(v) {
                    Some(z) if z > znear => Some(z),
                    Some(_) => {
                        notes.add(format!("{label}: perspective zfar is not greater than znear, ignored"));
                        None
                    }
                    None => {
                        notes.add(format!("{label}: perspective zfar is not a number, ignored"));
                        None
                    }
                },
            };
            let vfa = FILM_HEIGHT_INCH;
            let hfa = aspect.map_or(FILM_WIDTH_INCH, |a| vfa * a);
            let focal = vfa * 25.4 * 0.5 / (yfov * 0.5).tan();
            if !focal.is_finite() || focal <= 0.0 {
                notes.add(format!("{label}: perspective yfov gives no usable focal length, left out"));
                return None;
            }
            Some(GltfCamera {
                name,
                extras,
                camera: ImpCamera {
                    orthographic: false,
                    focal_length: focal,
                    horizontal_film_aperture: hfa,
                    vertical_film_aperture: vfa,
                    near_clip: znear * SCALE,
                    far_clip: zfar.map(|z| z * SCALE),
                    orthographic_width: 30.0,
                },
                far_infinite: zfar.is_none(),
            })
        }
        "orthographic" => {
            if obj.get("perspective").is_some() {
                notes.add(format!("{label}: perspective property is not read for an orthographic camera"));
            }
            let Some(o) = obj.get("orthographic").and_then(Value::as_object) else {
                notes.add(format!("{label}: orthographic is missing or not an object, left out"));
                return None;
            };
            unknown_properties(o, &["xmag", "ymag", "zfar", "znear"], &format!("{label} orthographic"), notes);
            let xmag = o.get("xmag").and_then(finite_f64).filter(|v| *v > 0.0);
            let ymag = o.get("ymag").and_then(finite_f64).filter(|v| *v > 0.0);
            let znear = o.get("znear").and_then(finite_f64).filter(|v| *v >= 0.0);
            let zfar = o.get("zfar").and_then(finite_f64);
            let (Some(xmag), Some(ymag), Some(znear)) = (xmag, ymag, znear) else {
                notes.add(format!("{label}: orthographic xmag, ymag and znear are missing or invalid, left out"));
                return None;
            };
            let Some(zfar) = zfar.filter(|z| *z > znear) else {
                notes.add(format!("{label}: orthographic zfar is missing or not greater than znear, left out"));
                return None;
            };
            let vfa = FILM_HEIGHT_INCH;
            let hfa = vfa * (xmag / ymag);
            Some(GltfCamera {
                name,
                extras,
                camera: ImpCamera {
                    orthographic: true,
                    focal_length: 35.0,
                    horizontal_film_aperture: hfa,
                    vertical_film_aperture: vfa,
                    near_clip: znear * SCALE,
                    far_clip: Some(zfar * SCALE),
                    orthographic_width: 2.0 * xmag * SCALE,
                },
                far_infinite: false,
            })
        }
        other => {
            notes.add(format!("{label}: type {other} is not supported, left out"));
            None
        }
    }
}

fn parse_cameras(doc: &Value, notes: &mut Notes) -> Vec<Option<GltfCamera>> {
    match doc.get("cameras") {
        None => Vec::new(),
        Some(Value::Array(list)) => list.iter().enumerate().map(|(i, v)| parse_camera_entry(i, v, notes)).collect(),
        Some(_) => {
            notes.add("cameras is not an array, ignored");
            Vec::new()
        }
    }
}

fn parse_light_entry(index: usize, value: &Value, notes: &mut Notes) -> Option<GltfLight> {
    let label = format!("light {index}");
    let Some(obj) = value.as_object() else {
        notes.add(format!("{label}: is not an object, left out"));
        return None;
    };
    unknown_properties(obj, &["name", "color", "intensity", "type", "range", "spot"], &label, notes);
    let Some(ty) = obj.get("type").and_then(Value::as_str) else {
        notes.add(format!("{label}: type is missing or not a string, left out"));
        return None;
    };
    let aztek_type = match ty {
        "directional" => "directionalLight",
        "point" => "pointLight",
        "spot" => "spotLight",
        other => {
            notes.add(format!("{label}: type {other} is not supported, left out"));
            return None;
        }
    };
    let name = obj.get("name").and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_string);
    let extras = obj.get("extras").filter(|v| !v.is_null()).cloned();
    let color = match obj.get("color").filter(|v| !v.is_null()) {
        None => [1.0, 1.0, 1.0],
        Some(v) => {
            let parsed = v.as_array().filter(|a| a.len() == 3).and_then(|a| a.iter().map(finite_f64).collect::<Option<Vec<_>>>());
            match parsed {
                Some(c) if c.iter().all(|x| *x >= 0.0) => [c[0], c[1], c[2]],
                _ => {
                    notes.add(format!("{label}: color is not three non-negative numbers, white used"));
                    [1.0, 1.0, 1.0]
                }
            }
        }
    };
    let intensity = match obj.get("intensity").filter(|v| !v.is_null()) {
        None => 1.0,
        Some(v) => match finite_f64(v) {
            Some(i) if i >= 0.0 => i,
            _ => {
                notes.add(format!("{label}: intensity is not a non-negative number, 1 used"));
                1.0
            }
        },
    };
    let range = match obj.get("range").filter(|v| !v.is_null()) {
        None => None,
        Some(_) if ty == "directional" => {
            notes.add(format!("{label}: range applies only to point and spot lights, ignored"));
            None
        }
        Some(v) => match finite_f64(v) {
            Some(r) if r > 0.0 => Some(r * SCALE),
            _ => {
                notes.add(format!("{label}: range is not a positive number, ignored"));
                None
            }
        },
    };
    let (mut cone_angle, mut penumbra_angle) = (40.0f64, 0.0f64);
    if ty != "spot" && obj.get("spot").is_some() {
        notes.add(format!("{label}: spot applies only to spot lights, ignored"));
    }
    if ty == "spot" {
        let (inner, outer) = match obj.get("spot").filter(|v| v.is_object()) {
            Some(v) => {
                let sp = v.as_object().unwrap();
                unknown_properties(sp, &["innerConeAngle", "outerConeAngle"], &format!("{label} spot"), notes);
                let inner = match sp.get("innerConeAngle").filter(|v| !v.is_null()) {
                    None => 0.0,
                    Some(v) => match finite_f64(v).filter(|a| *a >= 0.0 && *a <= std::f64::consts::FRAC_PI_2) {
                        Some(a) => a,
                        None => {
                            notes.add(format!("{label}: spot innerConeAngle is invalid, 0 used"));
                            0.0
                        }
                    },
                };
                let outer = match sp.get("outerConeAngle").filter(|v| !v.is_null()) {
                    None => std::f64::consts::FRAC_PI_4,
                    Some(v) => match finite_f64(v).filter(|a| *a > 0.0 && *a <= std::f64::consts::FRAC_PI_2) {
                        Some(a) => a,
                        None => {
                            notes.add(format!("{label}: spot outerConeAngle is invalid, pi/4 used"));
                            std::f64::consts::FRAC_PI_4
                        }
                    },
                };
                if inner >= outer {
                    notes.add(format!("{label}: spot innerConeAngle is not less than outerConeAngle, clamped"));
                    ((outer * 0.999999).max(0.0), outer)
                } else {
                    (inner, outer)
                }
            }
            None => {
                notes.add(format!("{label}: spot is missing or not an object, default angles used"));
                (0.0, std::f64::consts::FRAC_PI_4)
            }
        };
        cone_angle = (2.0 * inner.to_degrees()).max(0.0);
        penumbra_angle = (outer - inner).to_degrees();
    }
    Some(GltfLight {
        name,
        extras,
        light: ImpLight {
            ty: aztek_type.to_string(),
            color,
            intensity,
            decay_rate: 2,
            cone_angle,
            penumbra_angle,
            range,
        },
    })
}

fn parse_lights(doc: &Value, notes: &mut Notes) -> Vec<Option<GltfLight>> {
    let ext = &doc["extensions"][LIGHTS_EXTENSION];
    if ext.is_null() {
        return Vec::new();
    }
    let Some(obj) = ext.as_object() else {
        notes.add("KHR_lights_punctual extension is not an object, ignored");
        return Vec::new();
    };
    match obj.get("lights") {
        Some(Value::Array(list)) => list.iter().enumerate().map(|(i, v)| parse_light_entry(i, v, notes)).collect(),
        Some(_) => {
            notes.add("KHR_lights_punctual lights is not an array, ignored");
            Vec::new()
        }
        None => Vec::new(),
    }
}

pub fn import(s: &mut Session, path: &str) -> CmdResult {
    import_with(s, path, FileUp::Y)
}

pub fn import_with(s: &mut Session, path: &str, file_up: FileUp) -> CmdResult {
    let (parsed_doc, bin, base_dir) = match load_document(path) {
        Ok(f) => f,
        Err(e) => fail!("importGltf: {e}"),
    };

    // Extension declarations are validated before any resource is read: malformed and duplicate lists fail,
    // required extensions must be listed as used, and only the extensions this importer applies can satisfy one.
    let used = match parse_extension_list(&parsed_doc, "extensionsUsed") {
        Ok(v) => v,
        Err(e) => fail!("importGltf: {e}"),
    };
    let required = match parse_extension_list(&parsed_doc, "extensionsRequired") {
        Ok(v) => v,
        Err(e) => fail!("importGltf: {e}"),
    };
    let used_set: BTreeSet<&str> = used.iter().map(String::as_str).collect();
    let mut unsupported_required: Vec<&String> = required.iter().filter(|name| !extension_applied(name)).collect();
    unsupported_required.sort();
    if !unsupported_required.is_empty() {
        let mut message = format!(
            "importGltf: unsupported required extension{}: {}",
            if unsupported_required.len() == 1 { "" } else { "s" },
            unsupported_required.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")
        );
        let hints: Vec<String> = unsupported_required
            .iter()
            .filter_map(|name| compressed_extension_hint(name).map(|hint| format!("{name}: {hint}")))
            .collect();
        if !hints.is_empty() {
            message.push_str(&format!(" ({})", hints.join("; ")));
        }
        fail!("{message}");
    }
    for name in &required {
        if !used_set.contains(name.as_str()) {
            fail!("importGltf: extensionsRequired names {name}, which is not in extensionsUsed");
        }
    }

    let buffers = match load_buffers(&parsed_doc, bin, &base_dir) {
        Ok(b) => b,
        Err(e) => fail!("importGltf: {e}"),
    };
    let file = File { doc: parsed_doc, buffers, base_dir };
    let doc = &file.doc;
    let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let gltf_nodes = list(&doc["nodes"]);

    let mut notes = Notes::default();
    let mut all_extensions = BTreeSet::new();
    collect_extensions(doc, &mut all_extensions);
    for name in &used {
        all_extensions.insert(name.clone());
    }
    let allow_webp = used_set.contains(WEBP_EXTENSION) || all_extensions.contains(WEBP_EXTENSION);
    let quantized = used_set.contains(QUANTIZATION_EXTENSION) || all_extensions.contains(QUANTIZATION_EXTENSION);

    // The file's axes to the scene's: a quarter turn about X one way or the other, or nothing when they agree or the
    // file is to come in as it is.
    let basis = match (file_up, crate::world::up_z()) {
        (FileUp::Y, true) => DMat4::from_rotation_x(std::f64::consts::FRAC_PI_2),
        (FileUp::Z, false) => DMat4::from_rotation_x(-std::f64::consts::FRAC_PI_2),
        _ => DMat4::IDENTITY,
    };
    let to_scene = |m: DMat4| {
        let mut out = basis * m * basis.inverse();
        out.w_axis = (out.w_axis.truncate() * SCALE).extend(1.0);
        out
    };
    let mut parent: Vec<Option<usize>> = vec![None; gltf_nodes.len()];
    for (k, n) in gltf_nodes.iter().enumerate() {
        for c in list(&n["children"]) {
            if let Some(slot) = c.as_u64().and_then(|c| parent.get_mut(c as usize)) {
                *slot = Some(k);
            }
        }
    }
    // Without a default scene keep the previous all-nodes import. Otherwise propagate membership
    // from the selected roots in the parent-first world matrix pass below.
    let scenes = list(&doc["scenes"]);
    let meta_scene: Option<&Value> = if doc.get("scene").is_some() {
        doc["scene"].as_u64().and_then(|i| scenes.get(i as usize))
    } else if scenes.len() == 1 {
        scenes.first()
    } else {
        None
    };
    let scene_name = meta_scene.and_then(|s| s["name"].as_str()).filter(|n| !n.is_empty()).map(str::to_string);
    let scene_extras = meta_scene.and_then(|s| s.get("extras")).filter(|v| !v.is_null()).cloned();
    let mut included = vec![doc.get("scene").is_none(); gltf_nodes.len()];
    if let Some(scene) = doc.get("scene") {
        let Some(selected) = scene.as_u64().and_then(|i| doc["scenes"].get(i as usize)).filter(|s| s.is_object()) else {
            fail!("importGltf: invalid default scene {scene}");
        };
        for root in list(&selected["nodes"]) {
            let Some(i) = root.as_u64().map(|i| i as usize).filter(|&i| i < parent.len() && parent[i].is_none()) else {
                fail!("importGltf: scene {scene} has invalid root {root}");
            };
            included[i] = true;
        }
        s.extras.more.gltf_scene_name = scene_name.clone();
        s.extras.more.gltf_scene_extras = scene_extras.clone();
        if !included.iter().any(|&yes| yes) {
            return Ok(Value::Array(Vec::new()));
        }
        if scenes.len() > 1 {
            notes.add(format!(
                "scenes other than the default scene are not read: {} left out",
                plural(scenes.len() - 1, "scene", "scenes")
            ));
        }
    } else if !scenes.is_empty() {
        let mut roots = vec![false; gltf_nodes.len()];
        for scene in &scenes {
            for root in list(&scene["nodes"]) {
                if let Some(i) = root.as_u64().map(|i| i as usize).filter(|&i| i < roots.len()) {
                    roots[i] = true;
                }
            }
        }
        let mut in_any = vec![false; gltf_nodes.len()];
        for k in 0..gltf_nodes.len() {
            let mut at = Some(k);
            while let Some(x) = at {
                if roots[x] {
                    in_any[k] = true;
                    break;
                }
                at = parent[x];
            }
        }
        let orphans = in_any.iter().filter(|&&yes| !yes).count();
        if orphans > 0 {
            notes.add(format!("nodes not listed in any scene are read: {}", plural(orphans, "node", "nodes")));
        }
    }
    if doc.get("scene").is_none() {
        s.extras.more.gltf_scene_name = scene_name;
        s.extras.more.gltf_scene_extras = scene_extras;
    }

    // Cameras and lights, then the nodes that attach them. Camera and light nodes keep their local -Z semantic
    // direction, so their local transforms and the transforms of their children convert differently from ordinary
    // geometry nodes.
    let parsed_cameras = parse_cameras(doc, &mut notes);
    let parsed_lights = parse_lights(doc, &mut notes);
    let mut node_cameras: Vec<Option<usize>> = vec![None; gltf_nodes.len()];
    let mut node_lights: Vec<Option<usize>> = vec![None; gltf_nodes.len()];
    let mut node_visibility: Vec<Option<bool>> = vec![None; gltf_nodes.len()];
    let mut semantic = vec![false; gltf_nodes.len()];
    for (k, n) in gltf_nodes.iter().enumerate() {
        let label_name = n["name"].as_str().map_or_else(|| format!("node{}", k + 1), str::to_string);
        if let Some(cam_value) = n.get("camera").filter(|v| !v.is_null()) {
            match cam_value.as_u64().map(|i| i as usize) {
                Some(ci) if ci < parsed_cameras.len() => {
                    if parsed_cameras[ci].is_some() {
                        node_cameras[k] = Some(ci);
                        semantic[k] = true;
                    } else if included[k] {
                        notes.add(format!("node {k} ({label_name}): camera {ci} could not be read, ignored"));
                    }
                }
                Some(ci) if included[k] => notes.add(format!("node {k} ({label_name}): camera {ci} does not exist, ignored")),
                Some(_) => {}
                None if included[k] => notes.add(format!("node {k} ({label_name}): camera index {cam_value} is invalid, ignored")),
                None => {}
            }
        }
        if let Some(exts) = n.get("extensions").and_then(Value::as_object) {
            if let Some(light_ext) = exts.get(LIGHTS_EXTENSION) {
                if let Some(obj) = light_ext.as_object() {
                    match obj.get("light").filter(|v| !v.is_null()) {
                        Some(v) => match v.as_u64().map(|i| i as usize) {
                            Some(li) if li < parsed_lights.len() => {
                                if parsed_lights[li].is_some() {
                                    node_lights[k] = Some(li);
                                    semantic[k] = true;
                                } else if included[k] {
                                    notes.add(format!("node {k} ({label_name}): light {li} could not be read, ignored"));
                                }
                            }
                            Some(li) if included[k] => notes.add(format!("node {k} ({label_name}): light {li} does not exist, ignored")),
                            Some(_) => {}
                            None if included[k] => notes.add(format!("node {k} ({label_name}): light index {v} is invalid, ignored")),
                            None => {}
                        },
                        None if included[k] => notes.add(format!("node {k} ({label_name}): KHR_lights_punctual has no light index, ignored")),
                        None => {}
                    }
                } else if included[k] {
                    notes.add(format!("node {k} ({label_name}): KHR_lights_punctual extension is not an object, ignored"));
                }
            }
            if let Some(vis_ext) = exts.get(VISIBILITY_EXTENSION) {
                match vis_ext.as_object() {
                    Some(obj) => match obj.get("visible") {
                        None => {}
                        Some(Value::Bool(false)) => node_visibility[k] = Some(false),
                        Some(Value::Bool(true)) => {}
                        Some(_) if included[k] => notes.add(format!("node {k} ({label_name}): KHR_node_visibility visible is not a boolean, ignored")),
                        Some(_) => {}
                    },
                    None if included[k] => notes.add(format!("node {k} ({label_name}): KHR_node_visibility extension is not an object, ignored")),
                    None => {}
                }
            }
        }
    }

    let nums = |v: &Value| -> Vec<f64> { list(v).iter().filter_map(Value::as_f64).collect() };
    let basis3 = DMat3::from_mat4(basis);
    let local_mats: Vec<DMat4> = gltf_nodes
        .iter()
        .enumerate()
        .map(|(k, n)| {
            let m = nums(&n["matrix"]);
            let raw = if m.len() == 16 {
                DMat4::from_cols_array(&m.try_into().unwrap())
            } else {
                let (t, r, sc) = (nums(&n["translation"]), nums(&n["rotation"]), nums(&n["scale"]));
                DMat4::from_scale_rotation_translation(
                    if sc.len() == 3 { DVec3::new(sc[0], sc[1], sc[2]) } else { DVec3::ONE },
                    if r.len() == 4 { DQuat::from_xyzw(r[0], r[1], r[2], r[3]).normalize() } else { DQuat::IDENTITY },
                    if t.len() == 3 { DVec3::new(t[0], t[1], t[2]) } else { DVec3::ZERO },
                )
            };
            let parent_semantic = parent[k].and_then(|p| semantic.get(p).copied()).unwrap_or(false);
            let mut out = match (parent_semantic, semantic[k]) {
                (false, false) => basis * raw * basis.inverse(),
                (false, true) => basis * raw,
                (true, false) => raw * basis.inverse(),
                (true, true) => raw,
            };
            out.w_axis = (out.w_axis.truncate() * SCALE).extend(1.0);
            out
        })
        .collect();
    let mut node_world = vec![DMat4::IDENTITY; gltf_nodes.len()];
    let mut placed = vec![false; gltf_nodes.len()];
    let mut placed_count = 0usize;
    while placed_count < gltf_nodes.len() {
        let before = placed_count;
        for k in 0..gltf_nodes.len() {
            if placed[k] || parent[k].is_some_and(|p| p < gltf_nodes.len() && !placed[p]) {
                continue;
            }
            let world = match parent[k] {
                Some(p) if p < gltf_nodes.len() => node_world[p] * local_mats[k],
                _ => local_mats[k],
            };
            if let Some(p) = parent[k] {
                included[k] = included[p];
            }
            node_world[k] = world;
            placed[k] = true;
            placed_count += 1;
        }
        if placed_count == before {
            break;
        }
    }
    if doc.get("scene").is_some() {
        let outside = included.iter().filter(|&&yes| !yes).count();
        if outside > 0 {
            notes.add(format!("nodes outside the default scene are not read: {} left out", plural(outside, "node", "nodes")));
        }
    }

    // Unsupported extensions, resources and materials.
    let mut extensions = all_extensions.clone();
    for name in MATERIAL_EXTENSIONS {
        extensions.remove(*name);
    }
    extensions.remove(LIGHTS_EXTENSION);
    extensions.remove(VISIBILITY_EXTENSION);
    extensions.remove(QUANTIZATION_EXTENSION);
    extensions.remove(WEBP_EXTENSION);
    let mut material_extensions = BTreeSet::new();
    for m in list(&doc["materials"]) {
        collect_extensions(&m, &mut material_extensions);
    }
    for name in &material_extensions {
        extensions.remove(name);
    }
    for name in [DRACO_EXTENSION, MESHOPT_EXTENSION, BASISU_EXTENSION] {
        if extensions.remove(name) {
            if let Some(hint) = compressed_extension_hint(name) {
                notes.add(format!("{name}: not supported, ignored; {hint}"));
            }
        }
    }
    if !extensions.is_empty() {
        notes.add(format!("extensions not read: {}", extensions.into_iter().collect::<Vec<_>>().join(", ")));
    }

    // Images, samplers and textures: image resources are decoded and cached, file nodes are shared by image and
    // sampler, and each material's channels are then bound onto its shading graph.
    let mut parsed_textures = parse_textures(&file, path, allow_webp, &mut notes);
    let materials: Vec<ImpMaterial> = list(&doc["materials"])
        .iter()
        .enumerate()
        .map(|(k, m)| parse_material(k, m, &mut parsed_textures, &mut notes))
        .collect();

    // File nodes are created eagerly. Drop only placements used exclusively by omitted nodes,
    // preserving shared textures and standalone resources with no material assignment.
    if included.contains(&false) {
        let texture_keys = |selected: bool| {
            let meshes: HashSet<_> = gltf_nodes.iter().zip(&included)
                .filter(|(_, keep)| **keep == selected)
                .filter_map(|(node, _)| node["mesh"].as_u64())
                .collect();
            let mut keys = HashSet::new();
            for mesh in meshes {
                for primitive in doc["meshes"][mesh as usize]["primitives"].as_array().into_iter().flatten() {
                    if let Some(mat) = primitive["material"].as_u64().and_then(|i| materials.get(i as usize)) {
                        keys.extend(mat.textures.iter().map(|t| t.key));
                    }
                }
            }
            for &(base, _, _, _, _, variant) in &parsed_textures.variants {
                if keys.contains(&variant) {
                    keys.insert(base);
                }
            }
            keys
        };
        let omitted = texture_keys(false);
        let kept = texture_keys(true);
        parsed_textures.nodes.retain(|t| !omitted.contains(&t.key) || kept.contains(&t.key));
    }

    // Skins: their joints, inverse bind matrices and skeleton roots.
    let mut parsed_skins: Vec<Option<GltfSkin>> = Vec::new();
    let ancestor_or_self = |node: usize, ancestor: usize| -> bool {
        let mut at = Some(node);
        while let Some(x) = at {
            if x == ancestor {
                return true;
            }
            at = parent.get(x).copied().flatten();
        }
        false
    };
    for (si, skin) in list(&doc["skins"]).iter().enumerate() {
        let raw_joints = list(&skin["joints"]);
        if raw_joints.is_empty() {
            notes.add(format!("skin {si}: no joints, left out"));
            parsed_skins.push(None);
            continue;
        }
        let mut joints = Vec::with_capacity(raw_joints.len());
        let mut joints_ok = true;
        for j in &raw_joints {
            match j.as_u64().filter(|&n| (n as usize) < gltf_nodes.len()) {
                Some(n) => joints.push(n as usize),
                None => {
                    notes.add(format!("skin {si}: joint index {j} is not a node, left out"));
                    joints_ok = false;
                    break;
                }
            }
        }
        if !joints_ok {
            parsed_skins.push(None);
            continue;
        }
        let mut ibm_scene = Vec::with_capacity(joints.len());
        let ibm_value = &skin["inverseBindMatrices"];
        if ibm_value.is_null() {
            // Missing inverse bind matrices are identity per glTF.
            ibm_scene.resize(joints.len(), DMat4::IDENTITY);
        } else {
            let accessor = ibm_value.as_u64().and_then(|i| doc["accessors"].get(i as usize));
            let format_ok = accessor.is_some_and(|a| {
                a["type"].as_str() == Some("MAT4")
                    && a["componentType"].as_u64() == Some(5126)
                    && !a["normalized"].as_bool().unwrap_or(false)
            });
            let mut valid = true;
            if !format_ok {
                notes.add(format!("skin {si}: inverseBindMatrices accessor could not be read, identity matrices used"));
                valid = false;
            } else {
                match file.rows(ibm_value) {
                    Some(rows) if rows.len() < joints.len() => {
                        notes.add(format!(
                            "skin {si}: inverseBindMatrices accessor has {}, not {}; identity matrices used",
                            plural(rows.len(), "matrix", "matrices"),
                            joints.len()
                        ));
                        valid = false;
                    }
                    Some(rows) if rows.iter().take(joints.len()).any(|r| r.len() < 16 || r.iter().take(16).any(|x| !x.is_finite())) => {
                        notes.add(format!("skin {si}: inverseBindMatrices accessor has invalid values, identity matrices used"));
                        valid = false;
                    }
                    Some(rows) => {
                        for r in rows.iter().take(joints.len()) {
                            let mut values = [0.0f64; 16];
                            values.copy_from_slice(&r[..16]);
                            ibm_scene.push(to_scene(DMat4::from_cols_array(&values)));
                        }
                    }
                    None => {
                        notes.add(format!("skin {si}: inverseBindMatrices accessor could not be read, identity matrices used"));
                        valid = false;
                    }
                }
            }
            if !valid {
                ibm_scene = vec![DMat4::IDENTITY; joints.len()];
            }
        }
        if let Some(skel) = skin.get("skeleton").filter(|v| !v.is_null()) {
            match skel.as_u64().filter(|&n| (n as usize) < gltf_nodes.len()) {
                Some(n) => {
                    let root = n as usize;
                    if !joints.iter().all(|&j| ancestor_or_self(j, root)) {
                        notes.add(format!("skin {si}: skeleton node {root} is not above every joint, ignored"));
                    }
                }
                None => notes.add(format!("skin {si}: skeleton node {skel} is not a node, ignored")),
            }
        }
        parsed_skins.push(Some(GltfSkin { joints, ibm_scene }));
    }

    // Animation takes: channels and samplers are parsed into frames in the scene's axes and units.
    let parent_semantic: Vec<bool> = (0..gltf_nodes.len()).map(|k| parent[k].and_then(|p| semantic.get(p).copied()).unwrap_or(false)).collect();
    let parsed_animations = parse_animations(&file, &gltf_nodes, basis, &local_mats, &semantic, &parent_semantic, crate::anim::fps(), &mut notes);

    // Primitive modes, missing positions and attributes the importer does not carry.
    let mut unsupported_attributes = BTreeSet::new();
    for (mi, mesh) in list(&doc["meshes"]).iter().enumerate() {
        let primitives = list(&mesh["primitives"]);
        for (pi, p) in primitives.iter().enumerate() {
            let mode = p["mode"].as_u64().unwrap_or(4);
            if !matches!(mode, 4 | 5 | 6) {
                let label = primitive_mode_name(mode).map_or_else(|| format!("mode {mode}"), |name| format!("mode {mode} ({name})"));
                notes.add(format!("mesh {mi} primitive {pi}: {label} is not triangles, left out"));
                continue;
            }
            if p["attributes"]["POSITION"].as_u64().is_none() {
                notes.add(format!("mesh {mi} primitive {pi}: no POSITION attribute, left out"));
            }
            if let Some(attrs) = p["attributes"].as_object() {
                for name in attrs.keys() {
                    if !supported_attribute(name) {
                        unsupported_attributes.insert(name.clone());
                    }
                }
            }
        }
    }
    if !unsupported_attributes.is_empty() {
        notes.add(format!("vertex attributes not read: {}", unsupported_attributes.into_iter().collect::<Vec<_>>().join(", ")));
    }

    let mesh_of = |index: usize, skin_joint_count: Option<usize>, node_weights: Option<&Value>, node_label: &str, mesh_basis: DMat3, notes: &mut Notes| -> Option<ImpMesh> {
        let mesh_value = &doc["meshes"][index];
        let primitives = list(&mesh_value["primitives"]);
        let mut out = ImpMesh::default();
        let mut morph_acc: Vec<MorphAccum> = Vec::new();
        let mut primitive_target_counts: Vec<(usize, usize)> = Vec::new();
        let mut all_uv_indices = BTreeSet::new();
        for p in &primitives {
            if !matches!(p["mode"].as_u64().unwrap_or(4), 4 | 5 | 6) {
                continue;
            }
            if let Some(attrs) = p["attributes"].as_object() {
                for name in attrs.keys() {
                    if let Some(n) = texcoord_index(name) {
                        all_uv_indices.insert(n);
                    }
                }
            }
        }
        let mut uv_sets: BTreeMap<u64, Vec<[f32; 2]>> = all_uv_indices.iter().map(|&n| (n, Vec::new())).collect();
        let mut present_uvs = BTreeSet::new();
        let mut normals: Vec<[f32; 3]> = Vec::new();
        let mut tangents: Vec<[f32; 4]> = Vec::new();
        let mut colors: Vec<[f32; 4]> = Vec::new();
        let (mut any_normals, mut any_tangents, mut any_colors) = (false, false, false);
        for (pi, p) in primitives.iter().enumerate() {
            let mode = p["mode"].as_u64().unwrap_or(4);
            if !matches!(mode, 4 | 5 | 6) {
                continue;
            }
            let pos_attr = &p["attributes"]["POSITION"];
            if let Some(accessor) = pos_attr.as_u64().and_then(|i| doc["accessors"].get(i as usize)) {
                match attribute_format_issue(accessor, "POSITION", false, quantized) {
                    Ok(()) => {}
                    Err(AttrFormatIssue::MissingQuantization) => {
                        notes.add(format!(
                            "mesh {index} primitive {pi}: POSITION uses a quantized accessor without KHR_mesh_quantization"
                        ));
                    }
                    Err(AttrFormatIssue::Invalid(reason)) => {
                        notes.add(format!("mesh {index} primitive {pi}: POSITION accessor {reason}, left out"));
                        continue;
                    }
                }
            }
            let positions = match file.rows(pos_attr) {
                Some(rows) if rows.iter().all(|r| r.len() >= 3) => rows,
                _ => {
                    if pos_attr.as_u64().is_some() {
                        notes.add(format!("mesh {index} primitive {pi}: POSITION accessor could not be read, left out"));
                    }
                    continue;
                }
            };
            let count = positions.len();
            let base = out.points.len() as u32;
            out.points.extend(positions.iter().map(|r| mesh_basis * DVec3::new(r[0], r[1], r[2]) * SCALE));
            let raw_targets: &[Value] = match p.get("targets") {
                None => &[],
                Some(v) if v.is_null() => &[],
                Some(Value::Array(a)) => a.as_slice(),
                Some(_) => {
                    notes.add(format!("mesh {index} primitive {pi}: targets is not an array, left out"));
                    &[]
                }
            };
            primitive_target_counts.push((pi, raw_targets.len()));
            if raw_targets.len() > morph_acc.len() {
                morph_acc.resize_with(raw_targets.len(), MorphAccum::default);
            }
            for (ti, t) in raw_targets.iter().enumerate() {
                if !t.is_object() {
                    notes.add(format!("mesh {index} primitive {pi}: target {ti} is not an object, left out"));
                    continue;
                }
                let Some(target_attrs) = t.as_object() else { continue };
                for (attr, accessor) in target_attrs {
                    match attr.as_str() {
                        "POSITION" => {
                            if let Some(rows) = morph_accessor_rows(&file, accessor, "POSITION", count, quantized, notes, index, pi, ti) {
                                for (v, r) in rows.iter().enumerate() {
                                    let d = mesh_basis * DVec3::new(r[0], r[1], r[2]) * SCALE;
                                    if d.length_squared() > 0.0 {
                                        morph_acc[ti].position.insert(base + v as u32, d);
                                    }
                                }
                            }
                        }
                        "NORMAL" => {
                            if p["attributes"]["NORMAL"].as_u64().is_none() {
                                notes.add(format!("mesh {index} primitive {pi} target {ti}: NORMAL delta has no base NORMAL, left out"));
                                continue;
                            }
                            if let Some(rows) = morph_accessor_rows(&file, accessor, "NORMAL", count, quantized, notes, index, pi, ti) {
                                let map = morph_acc[ti].normal.get_or_insert_with(BTreeMap::new);
                                for (v, r) in rows.iter().enumerate() {
                                    let d = mesh_basis * DVec3::new(r[0], r[1], r[2]);
                                    if d.length_squared() > 0.0 {
                                        map.insert(base + v as u32, d);
                                    }
                                }
                            }
                        }
                        "TANGENT" => {
                            if p["attributes"]["TANGENT"].as_u64().is_none() {
                                notes.add(format!("mesh {index} primitive {pi} target {ti}: TANGENT delta has no base TANGENT, left out"));
                                continue;
                            }
                            if let Some(rows) = morph_accessor_rows(&file, accessor, "TANGENT", count, quantized, notes, index, pi, ti) {
                                let map = morph_acc[ti].tangent.get_or_insert_with(BTreeMap::new);
                                for (v, r) in rows.iter().enumerate() {
                                    let d = mesh_basis * DVec3::new(r[0], r[1], r[2]);
                                    if d.length_squared() > 0.0 {
                                        map.insert(base + v as u32, d);
                                    }
                                }
                            }
                        }
                        other => {
                            notes.add(format!("mesh {index} primitive {pi} target {ti}: {other} delta is not read, left out"));
                        }
                    }
                }
            }
            if let Some(joint_count) = skin_joint_count {
                out.weights.extend(read_skin_weights(&file, p, count, joint_count, notes, index, pi));
            }
            let normal_rows = accessor_rows(&file, p, "NORMAL", count, 3, quantized, notes, index, pi);
            let tangent_rows = accessor_rows(&file, p, "TANGENT", count, 4, quantized, notes, index, pi);
            let color_rows = accessor_rows(&file, p, "COLOR_0", count, 3, quantized, notes, index, pi);
            let normal_quantized = quantized_accessor(&file, &p["attributes"]["NORMAL"]);
            let tangent_quantized = quantized_accessor(&file, &p["attributes"]["TANGENT"]);
            let mut prim_uvs: BTreeMap<u64, Vec<[f32; 2]>> = BTreeMap::new();
            let mut tex_names: Vec<(u64, String)> = p["attributes"]
                .as_object()
                .map(|attrs| attrs.keys().filter_map(|name| texcoord_index(name).map(|n| (n, name.clone()))).collect())
                .unwrap_or_default();
            tex_names.sort();
            for (n, name) in tex_names {
                if let Some(rows) = accessor_rows(&file, p, &name, count, 2, quantized, notes, index, pi) {
                    prim_uvs.insert(n, rows.iter().map(|r| [r[0] as f32, 1.0 - r[1] as f32]).collect());
                    present_uvs.insert(n);
                }
            }
            let raw: Vec<u32> = if p.get("indices").is_some_and(|v| !v.is_null()) {
                match file.rows(&p["indices"]) {
                    Some(rows) => rows.iter().map(|r| r.first().copied().unwrap_or(0.0).max(0.0) as u32).collect(),
                    None => {
                        notes.add(format!("mesh {index} primitive {pi}: indices could not be read, so the points were used in order"));
                        (0..count as u32).collect()
                    }
                }
            } else {
                (0..count as u32).collect()
            };
            let mut tris: Vec<[u32; 3]> = Vec::new();
            match mode {
                4 => {
                    for tri in raw.chunks_exact(3) {
                        tris.push([tri[0], tri[1], tri[2]]);
                    }
                }
                5 => {
                    for k in 0..raw.len().saturating_sub(2) {
                        // Strip triangles alternate winding so each faces the same way.
                        tris.push(if k % 2 == 0 { [raw[k], raw[k + 1], raw[k + 2]] } else { [raw[k + 1], raw[k], raw[k + 2]] });
                    }
                }
                6 => {
                    for k in 1..raw.len().saturating_sub(1) {
                        tris.push([raw[0], raw[k], raw[k + 1]]);
                    }
                }
                _ => {}
            }
            let material = p["material"].as_u64().map_or(usize::MAX, |m| m as usize);
            for tri in tris {
                out.sizes.push(3);
                out.face_material.push(material);
                for &i in &tri {
                    out.indices.push(base + i);
                    let at = i as usize;
                    let n = normal_rows.as_ref().and_then(|rows| rows.get(at)).map(|r| {
                        let mut raw = DVec3::new(r[0], r[1], r[2]);
                        if normal_quantized {
                            raw = raw.normalize_or_zero();
                        }
                        let v = mesh_basis * raw;
                        [v.x as f32, v.y as f32, v.z as f32]
                    });
                    any_normals |= n.is_some();
                    normals.push(n.unwrap_or([0.0, 0.0, 1.0]));
                    let t = tangent_rows.as_ref().and_then(|rows| rows.get(at)).map(|r| {
                        let mut raw = DVec3::new(r[0], r[1], r[2]);
                        if tangent_quantized {
                            raw = raw.normalize_or_zero();
                        }
                        let v = mesh_basis * raw;
                        let w = if tangent_quantized {
                            if r[3] < 0.0 { -1.0 } else { 1.0 }
                        } else {
                            r[3]
                        };
                        [v.x as f32, v.y as f32, v.z as f32, w as f32]
                    });
                    any_tangents |= t.is_some();
                    tangents.push(t.unwrap_or([1.0, 0.0, 0.0, 1.0]));
                    let c = color_rows.as_ref().and_then(|rows| rows.get(at)).map(|r| {
                        [r[0] as f32, r[1] as f32, r[2] as f32, r.get(3).copied().unwrap_or(1.0) as f32]
                    });
                    any_colors |= c.is_some();
                    colors.push(c.unwrap_or([1.0; 4]));
                    for (n, dst) in uv_sets.iter_mut() {
                        let st = prim_uvs.get(n).and_then(|v| v.get(at)).copied().unwrap_or([0.0, 0.0]);
                        dst.push(st);
                    }
                }
            }
        }
        if any_normals {
            out.normals = Some(normals);
            out.keep_normals = true;
            out.hardness = Some(Hardness::FromNormals);
        }
        if any_tangents {
            out.tangents = Some(tangents);
        }
        if any_colors {
            out.colors.push((String::new(), colors));
        }
        for (n, values) in uv_sets {
            if present_uvs.contains(&n) && !values.is_empty() {
                out.uvs.push((String::new(), values));
            }
        }
        let max_targets = primitive_target_counts.iter().map(|x| x.1).max().unwrap_or(0).max(morph_acc.len());
        for &(pi, count) in &primitive_target_counts {
            if count != max_targets {
                notes.add(format!(
                    "mesh {index} primitive {pi}: has {}, not {max_targets}; missing targets are zero",
                    plural(count, "morph target", "morph targets")
                ));
            }
        }
        let has_names = !mesh_value["extras"]["targetNames"].is_null();
        let has_weights = !mesh_value["weights"].is_null();
        let has_node_weights = node_weights.is_some_and(|v| !v.is_null());
        if max_targets > 0 || has_names || has_weights || has_node_weights {
            let label = format!("mesh {index}");
            let mut names = morph_names(mesh_value, max_targets, &label, notes);
            let mesh_weights = morph_weights(&mesh_value["weights"], &label, max_targets, notes);
            let weights = match node_weights {
                Some(v) if !v.is_null() => morph_weights(v, node_label, max_targets, notes).or(mesh_weights),
                _ => mesh_weights,
            };
            if max_targets > 0 {
                names.resize(morph_acc.len(), None);
                let mut weights = weights.unwrap_or_else(|| vec![0.0; morph_acc.len()]);
                weights.resize(morph_acc.len(), 0.0);
                let targets = morph_acc
                    .into_iter()
                    .map(|a| ImpMorphTarget {
                        deltas: a.position.into_iter().collect(),
                        normal_deltas: a.normal.map(|m| m.into_iter().collect()),
                        tangent_deltas: a.tangent.map(|m| m.into_iter().collect()),
                    })
                    .collect();
                out.morph = Some(ImpMorphData { names, weights, targets });
            }
        }
        (!out.sizes.is_empty()).then_some(out)
    };
    let mut joints = vec![false; gltf_nodes.len()];
    for skin in parsed_skins.iter().flatten() {
        for &j in &skin.joints {
            joints[j] = true;
        }
    }
    // Keep file indices for lookups and diagnostics. build_all expects compact indices, including
    // forward references to parents and joints that appear after their meshes.
    let mut index = vec![None; gltf_nodes.len()];
    for (new, old) in (0..gltf_nodes.len()).filter(|&i| included[i]).enumerate() {
        index[old] = Some(new);
    }
    let mut nodes = Vec::new();
    let mut extras = Extras { textures: parsed_textures.nodes, ..Default::default() };
    for (k, n) in gltf_nodes.iter().enumerate() {
        let Some(id) = index[k] else { continue };
        let name = n["name"].as_str().map_or_else(|| format!("node{}", k + 1), str::to_string);
        let mut skin_joint_count = None;
        let mut node_skin = None;
        if let Some(skin_value) = n.get("skin").filter(|v| !v.is_null()) {
            match skin_value.as_u64().map(|i| i as usize) {
                Some(si) if si < parsed_skins.len() => {
                    if let Some(sk) = &parsed_skins[si] {
                        if n["mesh"].as_u64().is_none() {
                            notes.add(format!("node {k} ({name}): skin without a mesh, ignored"));
                        } else if let Some(influences) = sk.joints.iter().map(|&j| index[j]).collect::<Option<Vec<_>>>() {
                            skin_joint_count = Some(sk.joints.len());
                            node_skin = Some((sk, influences));
                        } else {
                            notes.add(format!("node {k} ({name}): skin {si} has joints outside the default scene, left unbound"));
                        }
                    }
                }
                Some(si) => notes.add(format!("node {k} ({name}): skin {si} does not exist, left unbound")),
                None => notes.add(format!("node {k} ({name}): skin index {skin_value} is invalid, left unbound")),
            }
        }
        let node_label = format!("node {k} ({name})");
        let mesh_basis = if semantic[k] { DMat3::IDENTITY } else { basis3 };
        let mut mesh = n["mesh"].as_u64().and_then(|m| mesh_of(m as usize, skin_joint_count, n.get("weights"), &node_label, mesh_basis, &mut notes));
        if let Some(m) = &mut mesh {
            if let Some(morph) = m.morph.take() {
                let targets = morph
                    .targets
                    .into_iter()
                    .enumerate()
                    .map(|(i, t)| (morph.names.get(i).cloned().flatten(), t))
                    .collect();
                extras.blends.push(ImpBlend { mesh: id, targets, weights: morph.weights });
            }
        }
        let mut shape_custom = Vec::new();
        let mut camera = None;
        if let Some(ci) = node_cameras[k] {
            if let Some(parsed) = &parsed_cameras[ci] {
                camera = Some(parsed.camera.clone());
                if let Some(cname) = &parsed.name {
                    shape_custom.push(ImpCustom { name: ATTR_CAMERA_NAME.into(), value: ImpCustomValue::String(cname.clone()) });
                }
                if let Some(cam_extras) = &parsed.extras {
                    shape_custom.push(ImpCustom { name: ATTR_CAMERA_EXTRAS.into(), value: ImpCustomValue::String(cam_extras.to_string()) });
                }
                if parsed.far_infinite {
                    shape_custom.push(ImpCustom { name: ATTR_FAR_CLIP_INFINITE.into(), value: ImpCustomValue::Bool(true) });
                }
            }
        }
        let mut light = None;
        if let Some(li) = node_lights[k] {
            if let Some(parsed) = &parsed_lights[li] {
                light = Some(parsed.light.clone());
                if let Some(lname) = &parsed.name {
                    shape_custom.push(ImpCustom { name: ATTR_LIGHT_NAME.into(), value: ImpCustomValue::String(lname.clone()) });
                }
                if let Some(light_extras) = &parsed.extras {
                    shape_custom.push(ImpCustom { name: ATTR_LIGHT_EXTRAS.into(), value: ImpCustomValue::String(light_extras.to_string()) });
                }
                if let Some(range) = parsed.light.range {
                    shape_custom.push(ImpCustom { name: ATTR_LIGHT_RANGE.into(), value: ImpCustomValue::Float(range) });
                }
            }
        }
        let mut custom = Vec::new();
        if let Some(node_extras) = n.get("extras").filter(|v| !v.is_null()) {
            custom.push(ImpCustom { name: ATTR_NODE_EXTRAS.into(), value: ImpCustomValue::String(node_extras.to_string()) });
        }
        let parent_id = parent[k].and_then(|p| index[p]);
        nodes.push(ImpNode {
            name,
            parent: parent_id,
            joint: joints[k],
            matrix: local_mats[k],
            mesh,
            parts: None,
            existing: None,
            camera,
            light,
            shape_custom,
            custom,
            visible: node_visibility[k],
        });
        if let Some((sk, influences)) = node_skin {
            let geom = node_world[k];
            let geom_inv = if geom.determinant().abs() > 1e-15 {
                let inv = geom.inverse();
                if inv.is_finite() { inv } else { DMat4::IDENTITY }
            } else {
                DMat4::IDENTITY
            };
            for (slot, &joint_node) in sk.joints.iter().enumerate() {
                let joint_id = influences[slot];
                if extras.bind_pose.iter().any(|x| x.0 == joint_id) {
                    continue;
                }
                let ibm = sk.ibm_scene[slot];
                // glTF ignores the skinned mesh node and its ancestors, so an inverse bind matrix maps skin/world
                // space to joint bind space and its inverse is the joint's bind world matrix by itself.
                let bind_world = if ibm.determinant().abs() > 1e-15 {
                    let inv = ibm.inverse();
                    if inv.is_finite() { inv } else { node_world[joint_node] }
                } else {
                    node_world[joint_node]
                };
                extras.bind_pose.push((joint_id, bind_world));
            }
            if let Some(mesh) = &nodes[id].mesh {
                let weights = mesh.weights.clone();
                if weights.len() == mesh.points.len() && weights.iter().any(|w| !w.is_empty()) {
                    // The skin deforms glTF skin/world-space positions as `joint * inverseBind * position` without
                    // the mesh node or ancestor transforms. Aztek's skinCluster works in mesh-local space and its
                    // output then passes through the mesh node's world matrix, so store the node's world matrix as
                    // `geom` and fold its inverse into `bind_pre`; the effective skin matrix and exported inverse
                    // bind matrices stay exactly the glTF ones.
                    let bind_pre: Vec<DMat4> = sk.ibm_scene.iter().map(|ibm| *ibm * geom_inv).collect();
                    extras.skins.push(ImpSkin {
                        mesh: id,
                        influences,
                        bind_pre,
                        geom,
                        weights,
                        normalize: true,
                    });
                }
            }
        }
    }
    if nodes.is_empty() {
        fail!("importGltf: the file has no nodes");
    }
    s.graph.open_chunk("Import glTF");
    let made = build_all(s, nodes, materials, extras);
    s.graph.close_chunk();
    let made = made?;
    if !parsed_animations.is_empty() {
        let ids = crate::import_build::LAST_BUILT.with(|l| l.borrow().clone());
        let blend_of_node = |node_id: crate::plug::NodeId| -> Option<crate::plug::NodeId> {
            let shape = crate::components::as_mesh(&s.graph, node_id)?;
            crate::history::history_of(&s.graph, shape)
                .into_iter()
                .find(|&h| s.graph.node(h).is_some_and(|n| n.ty().name == "blendShape"))
        };
        let stem = Path::new(path).file_stem().and_then(|s| s.to_str()).unwrap_or("gltf");
        let character_name = format!("{}Character", clean_name(stem, "gltf"));
        let mut takes: Vec<crate::characters::ImportedTake> = Vec::new();
        let mut lo = f64::MAX;
        let mut hi = f64::MIN;
        for (take_index, take) in parsed_animations.into_iter().enumerate() {
            let mut curves = Vec::new();
            for (target, keys) in take.curves {
                let plug = match target {
                    AnimTarget::Translate { node, axis } => {
                        Some(crate::plug::PlugRef::component(ids[node], crate::transform::Transform::TRANSLATE as i32, axis as i32))
                    }
                    AnimTarget::Rotate { node, axis } => {
                        Some(crate::plug::PlugRef::component(ids[node], crate::transform::Transform::ROTATE as i32, axis as i32))
                    }
                    AnimTarget::Scale { node, axis } => {
                        Some(crate::plug::PlugRef::component(ids[node], crate::transform::Transform::SCALE as i32, axis as i32))
                    }
                    AnimTarget::Weight { node, target } => blend_of_node(ids[node]).map(|bs| {
                        crate::plug::PlugRef::element(bs, crate::deform_blend::WEIGHT as i32, target as i32)
                    }),
                };
                let Some(plug) = plug else { continue };
                curves.push((plug, crate::plug::Data::to_json(&keys)));
            }
            if curves.is_empty() {
                continue;
            }
            lo = lo.min(take.start);
            hi = hi.max(take.end);
            takes.push(crate::characters::ImportedTake {
                name: take.name,
                start: take.start,
                end: take.end,
                curves,
                enabled: takes.is_empty(),
                track: take_index as i64,
            });
        }
        if !takes.is_empty() {
            s.graph.open_chunk("Import glTF animation");
            let r = crate::characters::add_imported_takes(&mut s.graph, &character_name, &takes);
            s.graph.close_chunk();
            r?;
            if lo.is_finite() && hi.is_finite() {
                let max = if hi <= lo { lo + 1.0 } else { hi };
                s.run("playbackOptions", serde_json::json!({"minTime": lo, "maxTime": max}))?;
            }
        }
    }
    for n in notes.list {
        log::warn!("importGltf: {n}");
    }
    Ok(made)
}

/// The command the glTF plug-in brings for reading.
pub const COMMANDS: &[&str] = &["importGltf"];

pub fn register(c: &mut Commands<Session>) {
    c.register(
        CommandDef::<Session>::new(
            "importGltf",
            "Import a glTF 2.0 file (.gltf or .glb): the default scene's node hierarchy (or all nodes when none is \
             named), transform-only nodes, empties and their names, extras and KHR_node_visibility visibility, \
             perspective and orthographic cameras (field of view, aspect ratio, xmag/ymag, focal length, film back, \
             clipping and extras) as camera nodes, KHR_lights_punctual directional, point and spot lights (colour, \
             intensity, range and cone angles) as light nodes, triangle, triangle strip and triangle fan meshes with \
             POSITION, NORMAL, TANGENT, COLOR_0 and every TEXCOORD set, morph targets as blendShape targets with their \
             names and default weights, skins with every JOINTS/WEIGHTS set, bind matrices and bind pose, and \
             metallic-roughness materials as standard surfaces (base colour texture and factor, packed metallic-roughness \
             B/G channels and factors, tangent-space normal map and scale, occlusion attribute and strength, emissive \
             factor/texture and KHR_materials_emissive_strength, alpha OPAQUE/MASK/BLEND with cutoff, doubleSided, \
             KHR_texture_transform including rotation, KHR_materials_unlit and clearcoat, transmission, IOR, specular, \
             sheen and anisotropy extensions), or surfaceShader for unlit. Core images from relative files beside the \
             glTF, data URIs and .glb bufferViews are decoded as PNG, JPEG or EXT_texture_webp WebP and cached as image \
             files; samplers and textures are shared and missing, unreadable and unsupported resources are reported. \
             Core accessors with byteStride, normalized integer components, sparse overrides and KHR_mesh_quantization \
             byte/short attributes are read; animations read node translation, \
             rotation, scale and morph-weight channels with STEP, LINEAR and CUBICSPLINE interpolation, one named source \
             clip and scheduled take per glTF animation on a character (first take enabled, others disabled on their \
             tracks, playback range spanning the takes), with LINEAR slerp and CUBICSPLINE quaternion Hermite rotation \
             sampled into Euler clip curves and invalid channels, accessors, times and counts reported deterministically; \
             point and line primitives are reported and left out. Lengths come in as centimetres and the file's Y up \
             becomes the scene's up axis (-upAxis says otherwise); camera and light orientation follows the same axis \
             change. Skipped scenes/nodes, unsupported or invalid camera and light properties and missing references \
             are reported deterministically, as are unsupported or lossy material mappings. extensionsUsed and \
             extensionsRequired are validated: supported extensions are accepted, optional unsupported extensions \
             warn and are ignored, and unsupported required extensions (including KHR_draco_mesh_compression, \
             EXT_meshopt_compression and KHR_texture_basisu, which are not decoded) fail with actionable errors. \
             Returns the top nodes made.",
            |s, a| {
                let Some(path) = a.pos_str(0).map(str::to_string) else { fail!("importGltf: path required") };
                let up = match a.get("upAxis").and_then(serde_json::Value::as_str).unwrap_or("y").to_ascii_lowercase().as_str() {
                    "y" => FileUp::Y,
                    "z" => FileUp::Z,
                    "none" | "asis" => FileUp::AsIs,
                    _ => fail!("importGltf: -upAxis is y, z or none"),
                };
                import_with(s, &path, up)
            },
        )
        .positional("path")
        .flag(aztek_ops::FlagDef::new("upAxis", "up", aztek_ops::ArgType::String, serde_json::Value::Null, "The file's up axis: y (the format's, the default), z, or none to bring it in with no conversion.")),
    );
}


#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn samplers_parse_wrap_modes_and_filters_with_deterministic_warnings() {
        let mut notes = Notes::default();
        let sampler = parse_sampler(
            &json!({"name": "mirror", "wrapS": 33648, "wrapT": 33071, "magFilter": 9728, "minFilter": 9985}),
            0,
            &mut notes,
        );
        assert_eq!(sampler.name.as_deref(), Some("mirror"));
        assert_eq!(sampler.wrap_s, GltfWrap::MirroredRepeat);
        assert_eq!(sampler.wrap_t, GltfWrap::ClampToEdge);
        assert_eq!(sampler.mag_filter, Some(GltfMagFilter::Nearest));
        assert_eq!(sampler.min_filter, Some(GltfMinFilter::LinearMipmapNearest));
        assert!(sampler.wrap_s.mirrors() && sampler.wrap_s.wraps());
        assert!(!sampler.wrap_t.wraps());
        assert!(notes.list.is_empty(), "{:?}", notes.list);

        let defaults = parse_sampler(&json!({}), 1, &mut notes);
        assert_eq!(defaults, GltfSampler::default());
        assert_eq!(defaults.wrap_s, GltfWrap::Repeat);
        assert_eq!(defaults.wrap_t, GltfWrap::Repeat);
        assert_eq!(defaults.mag_filter, None);
        assert_eq!(defaults.min_filter, None);

        let bad = parse_sampler(&json!({"wrapS": 1234, "wrapT": 4321, "magFilter": 1, "minFilter": 2}), 2, &mut notes);
        assert_eq!(bad.wrap_s, GltfWrap::Repeat);
        assert_eq!(bad.wrap_t, GltfWrap::Repeat);
        assert_eq!(bad.mag_filter, None);
        assert_eq!(bad.min_filter, None);
        assert_eq!(
            notes.list,
            [
                "sampler 2: unsupported wrapS 1234, repeat used",
                "sampler 2: unsupported wrapT 4321, repeat used",
                "sampler 2: unsupported magFilter 1, left out",
                "sampler 2: unsupported minFilter 2, left out",
            ]
        );
        assert_eq!(GltfMagFilter::Linear.code(), 9729);
        assert_eq!(GltfMinFilter::LinearMipmapLinear.code(), 9987);
        assert_eq!(GltfWrap::Repeat.code(), 10497);
    }

    #[test]
    fn texture_transform_converts_gltf_uvs_to_place2d_offsets_and_rotation() {
        let plain = gltf_to_aztek_transform(&GltfTexTransform::default());
        assert_eq!(plain, ([1.0, 1.0], [0.0, 0.0], 0.0));
        let scaled = gltf_to_aztek_transform(&GltfTexTransform { scale: [2.0, 3.0], offset: [0.0, 0.0], rotation: 0.0 });
        assert_eq_f64(scaled.0, [2.0, 3.0]);
        assert_eq_f64(scaled.1, [0.0, -2.0]);
        assert_eq!(scaled.2, 0.0);
        let rotated = gltf_to_aztek_transform(&GltfTexTransform { scale: [2.0, 3.0], offset: [0.1, 0.2], rotation: 0.5 });
        assert_eq_f64(rotated.0, [2.0, 3.0]);
        assert_eq_f64(rotated.1, [0.005139313662589989, -2.428495446874569]);
        assert!((rotated.2.to_radians() - 0.5).abs() < 1e-12);
    }

    fn assert_eq_f64(got: [f64; 2], want: [f64; 2]) {
        assert!((got[0] - want[0]).abs() < 1e-9 && (got[1] - want[1]).abs() < 1e-9, "{got:?} against {want:?}");
    }

    #[test]
    fn relative_uris_are_percent_decoded_and_cannot_leave_the_gltf_folder() {
        let dir = std::env::temp_dir().join(format!("aztek_gltf_uri_test_{}", std::process::id()));
        let base = dir.join("asset");
        std::fs::create_dir_all(base.join("textures")).unwrap();
        std::fs::write(base.join("textures/my image.png"), b"x").unwrap();
        std::fs::write(dir.join("outside.png"), b"x").unwrap();

        let found = resolve_relative_uri(&base, "textures/my%20image.png").unwrap();
        assert_eq!(found, aztek_core::paths::normalize(&base.join("textures/my image.png")));
        assert_eq!(resolve_relative_uri(&base, "textures/../textures/my%20image.png").unwrap(), found);
        assert_eq!(resolve_relative_uri(&base, "../outside.png").unwrap_err(), "outside the glTF folder");
        assert_eq!(resolve_relative_uri(&base, "/tmp/outside.png").unwrap_err(), "absolute URI is not read");
        assert_eq!(resolve_relative_uri(&base, "https://example.com/a.png").unwrap_err(), "unsupported URI scheme");
        assert_eq!(resolve_relative_uri(&base, "textures/%ZZ.png").unwrap_err(), "invalid percent escape");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn float32_near_integer_frame_times_snap_to_the_frame() {
        // Blender writes 13/24 s as float32 0.5416666865348816, which is 13.0000004768 frames at 24 fps.
        assert_eq!(sec_to_frame(0.5416666865348816, 24.0), 13.0);
        assert_eq!(sec_to_frame(0.0416666679084301, 24.0), 1.0);
        assert_eq!(sec_to_frame(1.0416666269302368, 24.0), 25.0);
        assert_eq!(sec_to_frame(12.5 / 24.0, 24.0), 12.5, "a real fractional frame is not snapped");
        assert!((sec_to_frame(0.5, 30.0) - 15.0).abs() < 1e-12);
    }

    #[test]
    fn data_uris_decode_base64_and_plain_payloads() {
        let (mime, bytes) = parse_data_uri("data:image/png;base64,AAECAw==").unwrap();
        assert_eq!(mime.as_deref(), Some("image/png"));
        assert_eq!(bytes, [0, 1, 2, 3]);
        let (mime, bytes) = parse_data_uri("data:application/octet-stream,%00%41%ff").unwrap();
        assert_eq!(mime.as_deref(), Some("application/octet-stream"));
        assert_eq!(bytes, [0, 65, 255]);
        assert!(parse_data_uri("data:image/png;base64,****").is_err());
        assert!(parse_data_uri("data:image/png").is_err());
        assert!(unbase64("AAAA====").is_err());
    }
}
