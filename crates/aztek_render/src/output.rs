//! Writing images: OpenEXR with every AOV as channels of one part (`diffuse_direct.R` and so on, the beauty as plain R,
//! G, B, A), through the pure Rust exr crate; PNG, TIFF, JPEG and TGA as 8 bits, sRGB encoded. With colour management's
//! output transform on, the beauty is written through it instead, in every format, as the reference writes it.

use std::path::Path;

use glam::Vec4;

use crate::film::Film;
use crate::texture::linear_to_srgb;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Exr,
    Png,
    Tiff,
    Jpeg,
    Tga,
}

impl Format {
    pub fn from_name(s: &str) -> Option<Format> {
        Some(match s.to_ascii_lowercase().trim_start_matches('.') {
            "exr" | "openexr" => Format::Exr,
            "png" => Format::Png,
            "tif" | "tiff" => Format::Tiff,
            "jpg" | "jpeg" => Format::Jpeg,
            "tga" | "targa" => Format::Tga,
            _ => return None,
        })
    }
    pub fn extension(self) -> &'static str {
        match self {
            Format::Exr => "exr",
            Format::Png => "png",
            Format::Tiff => "tif",
            Format::Jpeg => "jpg",
            Format::Tga => "tga",
        }
    }
    pub fn of_path(p: &Path) -> Option<Format> {
        Format::from_name(p.extension()?.to_str()?)
    }
}

/// 8 bit sRGB from linear, after exposure (stops) and a display gamma on top of sRGB (1 leaves it).
pub fn to_rgba8(px: &[Vec4], exposure: f32, gamma: f32) -> Vec<u8> {
    let k = 2f32.powf(exposure);
    let g = if gamma > 0.0 { 1.0 / gamma } else { 1.0 };
    let mut out = Vec::with_capacity(px.len() * 4);
    for p in px {
        for c in [p.x, p.y, p.z] {
            let v = linear_to_srgb((c * k).max(0.0)).min(1.0).powf(g);
            out.push((v * 255.0 + 0.5) as u8);
        }
        out.push((p.w.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
    }
    out
}

/// 8 bits of display values, after a display gamma (1 leaves them).
fn display_rgba8(px: &[Vec4], gamma: f32) -> Vec<u8> {
    let g = if gamma > 0.0 { 1.0 / gamma } else { 1.0 };
    let mut out = Vec::with_capacity(px.len() * 4);
    for p in px {
        for c in [p.x, p.y, p.z] {
            out.push((c.clamp(0.0, 1.0).powf(g) * 255.0 + 0.5) as u8);
        }
        out.push((p.w.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
    }
    out
}

/// 8 bits as the Render View shows a picture: through colour management's view transform, after exposure (stops) and
/// a display gamma; with colour management off, the values as they are.
pub fn view_rgba8(px: &[Vec4], exposure: f32, gamma: f32) -> Vec<u8> {
    display_rgba8(&crate::color::current().view(px, exposure), gamma)
}

/// Writes one image of pixels in 8 bits.
pub fn write_ldr(path: &Path, w: u32, h: u32, px: &[Vec4], fmt: Format) -> Result<(), String> {
    write_ldr_bytes(path, w, h, to_rgba8(px, 0.0, 1.0), fmt, px)
}

fn write_ldr_bytes(path: &Path, w: u32, h: u32, mut bytes: Vec<u8>, fmt: Format, px: &[Vec4]) -> Result<(), String> {
    // Eight bit images are seen as they are, not composited: opaque, the background already in them. EXR keeps alpha.
    for a in bytes.iter_mut().skip(3).step_by(4) {
        *a = 255;
    }
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    match fmt {
        Format::Jpeg => {
            let rgb: Vec<u8> = bytes.chunks(4).flat_map(|c| [c[0], c[1], c[2]]).collect();
            // AW_JPEG_Q_FACTOR, as the reference names it: 1 to 100.
            match std::env::var("AW_JPEG_Q_FACTOR").ok().and_then(|v| v.trim().parse::<u8>().ok()).filter(|q| (1..=100).contains(q)) {
                Some(quality) => {
                    let file = std::fs::File::create(path).map_err(|e| e.to_string())?;
                    let mut out = std::io::BufWriter::new(file);
                    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality).encode(&rgb, w, h, image::ExtendedColorType::Rgb8).map_err(|e| e.to_string())
                }
                None => image::save_buffer_with_format(path, &rgb, w, h, image::ColorType::Rgb8, image::ImageFormat::Jpeg).map_err(|e| e.to_string()),
            }
        }
        Format::Png => image::save_buffer_with_format(path, &bytes, w, h, image::ColorType::Rgba8, image::ImageFormat::Png).map_err(|e| e.to_string()),
        Format::Tiff => image::save_buffer_with_format(path, &bytes, w, h, image::ColorType::Rgba8, image::ImageFormat::Tiff).map_err(|e| e.to_string()),
        Format::Tga => image::save_buffer_with_format(path, &bytes, w, h, image::ColorType::Rgba8, image::ImageFormat::Tga).map_err(|e| e.to_string()),
        Format::Exr => write_exr(path, w, h, &[("RGBA".to_string(), px.to_vec())], false),
    }
}

/// Writes AOVs as channels of one EXR. `half` stores 16 bit floats.
pub fn write_exr(path: &Path, w: u32, h: u32, layers: &[(String, Vec<Vec4>)], half: bool) -> Result<(), String> {
    write_exr_with(path, w, h, layers, half, &[])
}

/// As `write_exr`, with text attributes of the caller's own in the file's header: name and value each, the value as
/// UTF-8. A name the header already uses is left as it is.
pub fn write_exr_with(path: &Path, w: u32, h: u32, layers: &[(String, Vec<Vec4>)], half: bool, attributes: &[(String, String)]) -> Result<(), String> {
    use exr::prelude::*;
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let mut channels: Vec<AnyChannel<FlatSamples>> = Vec::new();
    for (name, px) in layers {
        let prefix = if name == "RGBA" || name == "beauty" { String::new() } else { format!("{name}.") };
        let names: &[&str] = if matches!(name.as_str(), "Z") { &["Z"] } else { &["R", "G", "B", "A"] };
        for (k, c) in names.iter().enumerate() {
            let data: Vec<f32> = px.iter().map(|p| p[k]).collect();
            let label = if name == "Z" { "Z".to_string() } else { format!("{prefix}{c}") };
            let samples = if half { FlatSamples::F16(data.iter().map(|&x| f16::from_f32(x)).collect()) } else { FlatSamples::F32(data) };
            channels.push(AnyChannel::new(label.as_str(), samples));
        }
    }
    let channels = AnyChannels::sort(channels.into());
    let mut own = LayerAttributes::named("harold");
    for (name, value) in attributes {
        if name.is_empty() || name.len() > 31 || !name.is_ascii() {
            return Err(format!("{}: {name:?} is not a header attribute's name (1 to 31 ASCII characters, what every reader takes)", path.display()));
        }
        own.other.entry(Text::from_slice_unchecked(name.as_bytes())).or_insert_with(|| AttributeValue::Text(Text::from_slice_unchecked(value.as_bytes())));
    }
    let layer = Layer::new((w as usize, h as usize), own, Encoding::FAST_LOSSLESS, channels);
    let image = Image::from_layer(layer);
    image.write().to_file(path).map_err(|e| e.to_string())
}

/// The text attributes in an EXR's header that are not the format's own, by name: what `write_exr_with` was handed,
/// and whatever another program wrote the same way.
pub fn exr_attributes(path: &Path) -> Result<Vec<(String, String)>, String> {
    use exr::meta::attribute::AttributeValue;
    let meta = exr::meta::MetaData::read_from_file(path, false).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut found: Vec<(String, String)> = Vec::new();
    for header in &meta.headers {
        for (name, value) in header.own_attributes.other.iter().chain(header.shared_attributes.other.iter()) {
            if let AttributeValue::Text(text) = value {
                let name = String::from_utf8_lossy(name.bytes()).into_owned();
                if !found.iter().any(|(n, _)| *n == name) {
                    found.push((name, String::from_utf8_lossy(text.bytes()).into_owned()));
                }
            }
        }
    }
    found.sort();
    Ok(found)
}

/// Writes a film: every AOV into one EXR, or for 8 bit formats the beauty to `path` and each AOV beside it with its
/// name before the extension.
pub fn write_film(film: &Film, path: &Path, fmt: Format, half: bool, extra: &[(String, Vec<Vec4>)]) -> Result<Vec<String>, String> {
    write_film_with(film, path, fmt, half, extra, &[])
}

/// As `write_film`, with text attributes for an EXR's header (`write_exr_with`). The 8 bit formats have no place for
/// them and are written as `write_film` writes them.
pub fn write_film_with(film: &Film, path: &Path, fmt: Format, half: bool, extra: &[(String, Vec<Vec4>)], attributes: &[(String, String)]) -> Result<Vec<String>, String> {
    let mut layers: Vec<(String, Vec<Vec4>)> = film.aovs.iter().enumerate().map(|(i, (n, _))| (n.clone(), film.pixels(i))).collect();
    layers.extend(extra.iter().cloned());
    write_layers_with(film.width, film.height, layers, path, fmt, half, attributes)
}

/// Writes layers of pixels as `write_film_with` writes a film's: `RGBA` is the beauty (the main channels of an EXR, the
/// file itself in an 8 bit format), `Z` is depth (one channel), and any other name is a layer of its own.
pub fn write_layers_with(width: u32, height: u32, mut layers: Vec<(String, Vec<Vec4>)>, path: &Path, fmt: Format, half: bool, attributes: &[(String, String)]) -> Result<Vec<String>, String> {
    // The output transform, when on, takes the beauty and its denoised copy to display values.
    let cm = crate::color::current();
    let mut transformed = Vec::new();
    for (name, px) in &mut layers {
        if (name == "RGBA" || name == "denoised") && cm.apply_output(px) {
            transformed.push(name.clone());
        }
    }
    if fmt == Format::Exr {
        write_exr_with(path, width, height, &layers, half, attributes)?;
        return Ok(vec![path.display().to_string()]);
    }
    let mut written = Vec::new();
    for (name, px) in &layers {
        let p = if name == "RGBA" {
            path.to_path_buf()
        } else {
            let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("image");
            path.with_file_name(format!("{stem}_{name}.{}", fmt.extension()))
        };
        let px: Vec<Vec4> = if name == "Z" {
            // Depth as grey, nearest white, for a quick look.
            let far = px.iter().map(|p| p.x).filter(|z| z.is_finite()).fold(0.0f32, f32::max).max(1e-6);
            px.iter().map(|p| if p.x.is_finite() { Vec4::new(1.0 - p.x / far, 1.0 - p.x / far, 1.0 - p.x / far, 1.0) } else { Vec4::ZERO }).collect()
        } else {
            px.clone()
        };
        if transformed.contains(name) {
            write_ldr_bytes(&p, width, height, display_rgba8(&px, 1.0), fmt, &px)?;
        } else {
            write_ldr(&p, width, height, &px, fmt)?;
        }
        written.push(p.display().to_string());
    }
    Ok(written)
}
