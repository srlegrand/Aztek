//! Compositing: layered float images and the operations the Compositing context's nodes do on them.
//!
//! An [`Image`] is a width, a height and named channels of linear floats, one value per pixel each, row by row from
//! the top. The main picture is `R`, `G`, `B` and `A`; anything else is a channel of its own (`Z`) or a channel of a
//! layer (`diffuse.R`), as an EXR names them, so one image holds a render's beauty and its AOVs together. [`read`] and
//! [`write`] know EXR (every channel), PNG, JPEG, TIFF and Radiance HDR; an 8 or 16 bit file is taken as sRGB and made
//! linear on reading, and made sRGB again on writing.
//!
//! The operations ([`merge`], [`grade`], [`transform`], [`blur`], [`keyer`], [`shuffle`]) each make a new image and
//! never fail on a picture's content: sizes are checked where images meet, and numbers are taken as they come. What
//! can fail (a file, a size past [`MAX_SIDE`]) says why in plain words. Nothing here knows about the scene.

use rayon::prelude::*;
use std::path::Path;

/// The widest or tallest image read, made or written: past it, a file is refused rather than tried.
pub const MAX_SIDE: usize = 32768;

/// The main picture's channels, in order.
pub const RGBA: [&str; 4] = ["R", "G", "B", "A"];

/// A layered float image.
#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    pub width: usize,
    pub height: usize,
    /// Channel name and its values, `width * height` of them, rows from the top.
    pub channels: Vec<(String, Vec<f32>)>,
}

impl Image {
    /// An image of RGBA, every channel 0.
    pub fn new(width: usize, height: usize) -> Image {
        let n = width * height;
        Image { width, height, channels: RGBA.iter().map(|c| (c.to_string(), vec![0.0; n])).collect() }
    }

    /// An image of RGBA filled with one colour.
    pub fn filled(width: usize, height: usize, rgba: [f32; 4]) -> Image {
        let n = width * height;
        Image { width, height, channels: RGBA.iter().zip(rgba).map(|(c, v)| (c.to_string(), vec![v; n])).collect() }
    }

    pub fn len(&self) -> usize {
        self.width * self.height
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The bytes its channels hold.
    pub fn bytes(&self) -> u64 {
        (self.len() * self.channels.len() * 4) as u64
    }

    pub fn channel(&self, name: &str) -> Option<&[f32]> {
        self.channels.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_slice())
    }

    pub fn channel_mut(&mut self, name: &str) -> Option<&mut Vec<f32>> {
        self.channels.iter_mut().find(|(n, _)| n == name).map(|(_, v)| v)
    }

    /// Sets a channel, adding it when there is none of that name.
    pub fn set_channel(&mut self, name: &str, values: Vec<f32>) {
        debug_assert_eq!(values.len(), self.len());
        match self.channel_mut(name) {
            Some(v) => *v = values,
            None => self.channels.push((name.to_string(), values)),
        }
    }

    /// The main picture's channels, each made when missing: colour as 0, alpha as 1 where there is colour.
    pub fn ensure_rgba(&mut self) {
        let n = self.len();
        let has_colour = ["R", "G", "B"].iter().any(|c| self.channel(c).is_some());
        for c in RGBA {
            if self.channel(c).is_none() {
                let v = if c == "A" && has_colour { 1.0 } else { 0.0 };
                self.channels.push((c.to_string(), vec![v; n]));
            }
        }
    }

    /// One pixel's RGBA, 0 for a channel that is not there.
    pub fn rgba_at(&self, i: usize) -> [f32; 4] {
        let mut out = [0.0; 4];
        for (k, c) in RGBA.iter().enumerate() {
            if let Some(v) = self.channel(c) {
                out[k] = v[i];
            }
        }
        out
    }

    /// The layers it holds: `rgba` for the main picture, then each layer's name (`diffuse` for `diffuse.R`), then each
    /// channel of its own (`Z`), in the order first met.
    pub fn layers(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        if self.channels.iter().any(|(n, _)| RGBA.contains(&n.as_str())) {
            out.push("rgba".into());
        }
        for (n, _) in &self.channels {
            if RGBA.contains(&n.as_str()) {
                continue;
            }
            let layer = n.rsplit_once('.').map(|(l, _)| l).unwrap_or(n).to_string();
            if !out.contains(&layer) {
                out.push(layer);
            }
        }
        out
    }

    /// A layer's channels, in the order R G B A (or X Y Z, or as found): `rgba` is the main picture.
    pub fn layer_channels(&self, layer: &str) -> Vec<String> {
        if layer == "rgba" {
            return RGBA.iter().filter(|c| self.channel(c).is_some()).map(|c| c.to_string()).collect();
        }
        if self.channel(layer).is_some() && !layer.contains('.') {
            return vec![layer.to_string()];
        }
        let prefix = format!("{layer}.");
        let mut found: Vec<String> = self.channels.iter().filter(|(n, _)| n.starts_with(&prefix) && !n[prefix.len()..].contains('.')).map(|(n, _)| n.clone()).collect();
        let rank = |n: &str| {
            let last = n.rsplit('.').next().unwrap_or(n).to_ascii_uppercase();
            ["R", "G", "B", "A"].iter().position(|c| *c == last).or_else(|| ["X", "Y", "Z", "W"].iter().position(|c| *c == last)).unwrap_or(9)
        };
        found.sort_by_key(|n| rank(n));
        found
    }
}

/// Checks a size before an image of it is made.
pub fn check_size(width: usize, height: usize) -> Result<(), String> {
    if width == 0 || height == 0 {
        return Err(format!("an image of {width} by {height} pixels has nothing in it"));
    }
    if width > MAX_SIDE || height > MAX_SIDE {
        return Err(format!("an image of {width} by {height} pixels is larger than {MAX_SIDE} on a side"));
    }
    Ok(())
}

/// A file name with its frame put in: a run of `#` is the frame padded to that many digits, `%04d` the same, `<f>` the
/// frame as it is. A name with none of them is used for every frame.
pub fn frame_path(pattern: &str, frame: i64) -> String {
    let mut out = String::new();
    let chars: Vec<char> = pattern.chars().collect();
    let mut i = 0;
    let pad = |n: usize| if frame < 0 { format!("-{:0n$}", -frame, n = n) } else { format!("{:0n$}", frame, n = n) };
    while i < chars.len() {
        if chars[i] == '#' {
            let start = i;
            while i < chars.len() && chars[i] == '#' {
                i += 1;
            }
            out.push_str(&pad(i - start));
            continue;
        }
        if chars[i] == '%' {
            let mut j = i + 1;
            while j < chars.len() && chars[j].is_ascii_digit() {
                j += 1;
            }
            if j < chars.len() && chars[j] == 'd' {
                let digits: String = chars[i + 1..j].iter().collect();
                let n = digits.trim_start_matches('0').parse::<usize>().unwrap_or(1).min(16);
                out.push_str(&pad(n));
                i = j + 1;
                continue;
            }
        }
        if chars[i..].starts_with(&['<', 'f', '>']) {
            out.push_str(&frame.to_string());
            i += 3;
            continue;
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

fn srgb_to_linear(v: f32) -> f32 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb(v: f32) -> f32 {
    let v = v.clamp(0.0, 1.0);
    if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

fn extension(path: &Path) -> String {
    path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase()
}

/// Reads an image file: every channel of an EXR, the RGBA of anything else.
pub fn read(path: &Path) -> Result<Image, String> {
    let shown = path.display();
    let meta = std::fs::metadata(path).map_err(|_| format!("{shown} is not there"))?;
    if meta.is_dir() {
        return Err(format!("{shown} is a folder, not an image"));
    }
    if extension(path) == "exr" {
        return read_exr(path).map_err(|e| format!("{shown} could not be read as EXR: {e}"));
    }
    let reader = image::ImageReader::open(path).map_err(|e| format!("{shown} could not be opened: {e}"))?.with_guessed_format().map_err(|e| format!("{shown}: {e}"))?;
    let (w, h) = reader.into_dimensions().map_err(|e| format!("{shown} is not an image Aztek reads: {e}"))?;
    check_size(w as usize, h as usize).map_err(|e| format!("{shown}: {e}"))?;
    let decoded = image::ImageReader::open(path)
        .map_err(|e| format!("{shown} could not be opened: {e}"))?
        .with_guessed_format()
        .map_err(|e| format!("{shown}: {e}"))?
        .decode()
        .map_err(|e| format!("{shown} could not be read: {e}"))?;
    let float = matches!(decoded.color(), image::ColorType::Rgb32F | image::ColorType::Rgba32F);
    let has_alpha = decoded.color().has_alpha();
    let px = decoded.to_rgba32f();
    let (w, h) = (px.width() as usize, px.height() as usize);
    let raw = px.into_raw();
    let n = w * h;
    let mut channels: Vec<(String, Vec<f32>)> = RGBA.iter().map(|c| (c.to_string(), Vec::with_capacity(n))).collect();
    for p in raw.chunks_exact(4) {
        for k in 0..4 {
            let v = if k < 3 && !float { srgb_to_linear(p[k]) } else { p[k] };
            channels[k].1.push(v);
        }
    }
    if !has_alpha {
        channels[3].1.iter_mut().for_each(|a| *a = 1.0);
    }
    Ok(Image { width: w, height: h, channels })
}

fn read_exr(path: &Path) -> Result<Image, String> {
    use exr::prelude::*;
    let image = read_all_flat_layers_from_file(path).map_err(|e| e.to_string())?;
    let first = image.layer_data.first().ok_or("it has no layers")?;
    let (w, h) = (first.size.width(), first.size.height());
    check_size(w, h)?;
    let named_parts = image.layer_data.len() > 1;
    let mut channels: Vec<(String, Vec<f32>)> = Vec::new();
    for layer in image.layer_data.iter() {
        if layer.size.width() != w || layer.size.height() != h {
            continue;
        }
        let part = layer.attributes.layer_name.as_ref().map(|t| t.to_string()).unwrap_or_default();
        for c in &layer.channel_data.list {
            let own = c.name.to_string();
            let name = if named_parts && !part.is_empty() && !own.contains('.') { format!("{part}.{own}") } else { own };
            if channels.iter().any(|(n, _)| *n == name) {
                continue;
            }
            channels.push((name, c.sample_data.values_as_f32().collect()));
        }
    }
    // Every channel of an EXR is linear already; RGBA first, the rest as written.
    channels.sort_by_key(|(n, _)| RGBA.iter().position(|c| c == n).unwrap_or(4));
    Ok(crate::Image { width: w, height: h, channels })
}

/// How [`write`] writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WriteOptions {
    /// EXR only: every channel (the AOV layers too); off, the main picture alone.
    pub all_channels: bool,
    /// EXR only: half floats; off, full floats.
    pub half: bool,
}

impl Default for WriteOptions {
    fn default() -> Self {
        WriteOptions { all_channels: true, half: true }
    }
}

/// The file types [`write`] writes, by extension.
pub const WRITTEN: &[&str] = &["exr", "png", "jpg", "jpeg", "tif", "tiff"];

/// Writes an image, making its folder. EXR keeps floats; the others are sRGB, 8 bits a channel (16 for TIFF), and a
/// JPEG has no alpha. The file is written beside its name and moved into place, so a failure half way leaves any file
/// that was there before as it was.
pub fn write(img: &Image, path: &Path, opts: WriteOptions) -> Result<(), String> {
    let shown = path.display();
    check_size(img.width, img.height).map_err(|e| format!("{shown}: {e}"))?;
    let ext = extension(path);
    if !WRITTEN.contains(&ext.as_str()) {
        return Err(format!("{shown}: Aztek writes {} images, not .{ext}", WRITTEN.join(", ")));
    }
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| format!("{} could not be made: {e}", dir.display()))?;
    }
    let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("image");
    let partial = path.with_file_name(format!(".{file_name}.partial.{ext}"));
    let written = match ext.as_str() {
        "exr" => write_exr(img, &partial, opts),
        _ => write_8(img, &partial, &ext),
    };
    if let Err(e) = written {
        let _ = std::fs::remove_file(&partial);
        return Err(format!("{shown} could not be written: {e}"));
    }
    std::fs::rename(&partial, path).map_err(|e| {
        let _ = std::fs::remove_file(&partial);
        format!("{shown} could not be written: {e}")
    })
}

fn write_exr(img: &Image, path: &Path, opts: WriteOptions) -> Result<(), String> {
    use exr::prelude::*;
    let mut list: Vec<AnyChannel<FlatSamples>> = Vec::new();
    for (name, data) in &img.channels {
        if !opts.all_channels && !RGBA.contains(&name.as_str()) {
            continue;
        }
        let samples = if opts.half { FlatSamples::F16(data.iter().map(|&x| f16::from_f32(x)).collect()) } else { FlatSamples::F32(data.clone()) };
        list.push(AnyChannel::new(name.as_str(), samples));
    }
    if list.is_empty() {
        return Err("it has no channels to write".into());
    }
    let channels = AnyChannels::sort(list.into());
    let layer = Layer::new((img.width, img.height), LayerAttributes::default(), Encoding::FAST_LOSSLESS, channels);
    exr::image::Image::from_layer(layer).write().to_file(path).map_err(|e| e.to_string())
}

fn write_8(img: &Image, path: &Path, ext: &str) -> Result<(), String> {
    let n = img.len();
    let alpha = ext != "jpg" && ext != "jpeg";
    let per = if alpha { 4 } else { 3 };
    let pick = |k: usize, i: usize| -> f32 {
        let v = img.channel(RGBA[k]).map(|c| c[i]).unwrap_or(if k == 3 { 1.0 } else { 0.0 });
        if k == 3 {
            v.clamp(0.0, 1.0)
        } else {
            linear_to_srgb(if v.is_finite() { v } else { 0.0 })
        }
    };
    let (w, h) = (img.width as u32, img.height as u32);
    if ext == "tif" || ext == "tiff" {
        let mut words: Vec<u16> = Vec::with_capacity(n * per);
        for i in 0..n {
            for k in 0..per {
                words.push((pick(k, i) * 65535.0 + 0.5) as u16);
            }
        }
        let buf = image::ImageBuffer::<image::Rgba<u16>, _>::from_raw(w, h, words).ok_or("the pixels do not fill the image")?;
        return buf.save_with_format(path, image::ImageFormat::Tiff).map_err(|e| e.to_string());
    }
    let mut bytes: Vec<u8> = Vec::with_capacity(n * per);
    for i in 0..n {
        for k in 0..per {
            bytes.push((pick(k, i) * 255.0 + 0.5) as u8);
        }
    }
    let format = if alpha { image::ImageFormat::Png } else { image::ImageFormat::Jpeg };
    let colour = if alpha { image::ExtendedColorType::Rgba8 } else { image::ExtendedColorType::Rgb8 };
    image::save_buffer_with_format(path, &bytes, w, h, colour, format).map_err(|e| e.to_string())
}

/// How [`merge`] puts its foreground (A) on its background (B).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MergeOp {
    Over,
    Under,
    Plus,
    Minus,
    Multiply,
    Screen,
    Difference,
    Max,
    Min,
    In,
    Out,
    Atop,
}

/// The operations' names as the Merge node's `operation` lists them, in its order.
pub const MERGE_OPS: &[&str] = &["over", "under", "plus", "minus", "multiply", "screen", "difference", "max", "min", "in", "out", "atop"];

impl MergeOp {
    pub fn from_index(i: usize) -> MergeOp {
        use MergeOp::*;
        [Over, Under, Plus, Minus, Multiply, Screen, Difference, Max, Min, In, Out, Atop].get(i).copied().unwrap_or(Over)
    }

    pub fn name(self) -> &'static str {
        MERGE_OPS[self as usize]
    }

    /// One channel of the result from A's and B's, and their alphas.
    fn apply(self, a: f32, b: f32, aa: f32, ba: f32) -> f32 {
        match self {
            MergeOp::Over => a + b * (1.0 - aa),
            MergeOp::Under => b + a * (1.0 - ba),
            MergeOp::Plus => a + b,
            MergeOp::Minus => b - a,
            MergeOp::Multiply => a * b,
            MergeOp::Screen => a + b - a * b,
            MergeOp::Difference => (a - b).abs(),
            MergeOp::Max => a.max(b),
            MergeOp::Min => a.min(b),
            MergeOp::In => a * ba,
            MergeOp::Out => a * (1.0 - ba),
            MergeOp::Atop => a * ba + b * (1.0 - aa),
        }
    }
}

/// A over B (or another operation) on the main picture, faded in by `mix` (0 is B as it was). The result is B's size;
/// where A is smaller it is clear past its edge, and where it is larger it is cut. B's other channels go through.
pub fn merge(b: &Image, a: &Image, op: MergeOp, mix: f32) -> Image {
    let mut out = b.clone();
    out.ensure_rgba();
    let (w, h) = (out.width, out.height);
    let mix = if mix.is_finite() { mix.clamp(0.0, 1.0) } else { 1.0 };
    let bs: Vec<Vec<f32>> = RGBA.iter().map(|c| out.channel(c).map(|v| v.to_vec()).unwrap_or_default()).collect();
    let a_at = |x: usize, y: usize, k: usize| -> f32 {
        if x >= a.width || y >= a.height {
            return 0.0;
        }
        a.channel(RGBA[k]).map(|c| c[y * a.width + x]).unwrap_or(if k == 3 && a.channel("R").is_some() { 1.0 } else { 0.0 })
    };
    let mut results: Vec<Vec<f32>> = vec![vec![0.0; w * h]; 4];
    let rows: Vec<Vec<[f32; 4]>> = (0..h)
        .into_par_iter()
        .map(|y| {
            (0..w)
                .map(|x| {
                    let i = y * w + x;
                    let (aa, ba) = (a_at(x, y, 3), bs[3][i]);
                    let mut px = [0.0; 4];
                    for k in 0..4 {
                        let r = op.apply(a_at(x, y, k), bs[k][i], aa, ba);
                        px[k] = bs[k][i] + (r - bs[k][i]) * mix;
                    }
                    px
                })
                .collect()
        })
        .collect();
    for (y, row) in rows.into_iter().enumerate() {
        for (x, px) in row.into_iter().enumerate() {
            for k in 0..4 {
                results[k][y * w + x] = px[k];
            }
        }
    }
    for (k, c) in RGBA.iter().enumerate() {
        out.set_channel(c, std::mem::take(&mut results[k]));
    }
    out
}

/// A grade's numbers, each per colour channel (R, G, B). Alpha is left alone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grade {
    /// The input level taken as black.
    pub blackpoint: [f32; 3],
    /// The input level taken as white.
    pub whitepoint: [f32; 3],
    /// What black becomes.
    pub lift: [f32; 3],
    /// What white becomes.
    pub gain: [f32; 3],
    pub multiply: [f32; 3],
    pub offset: [f32; 3],
    /// Above 1 brightens the middle, below darkens it.
    pub gamma: [f32; 3],
    /// Values below 0 after the grade are made 0.
    pub clamp_black: bool,
    pub mix: f32,
}

impl Default for Grade {
    fn default() -> Self {
        Grade { blackpoint: [0.0; 3], whitepoint: [1.0; 3], lift: [0.0; 3], gain: [1.0; 3], multiply: [1.0; 3], offset: [0.0; 3], gamma: [1.0; 3], clamp_black: true, mix: 1.0 }
    }
}

impl Grade {
    /// One value of channel `k` graded.
    pub fn apply(&self, k: usize, v: f32) -> f32 {
        let span = self.whitepoint[k] - self.blackpoint[k];
        let span = if span.abs() < 1e-6 { 1e-6f32.copysign(span) } else { span };
        let a = self.multiply[k] * (self.gain[k] - self.lift[k]) / span;
        let b = self.offset[k] + self.lift[k] * self.multiply[k] - a * self.blackpoint[k];
        let mut out = a * v + b;
        let g = self.gamma[k];
        if g > 0.0 && (g - 1.0).abs() > 1e-6 && out > 0.0 {
            out = out.powf(1.0 / g);
        }
        if self.clamp_black && out < 0.0 {
            out = 0.0;
        }
        out
    }
}

/// The main picture's colour graded; every other channel goes through.
pub fn grade(img: &Image, g: &Grade) -> Image {
    let mut out = img.clone();
    let mix = if g.mix.is_finite() { g.mix.clamp(0.0, 1.0) } else { 1.0 };
    for (k, c) in ["R", "G", "B"].iter().enumerate() {
        if let Some(v) = out.channel_mut(c) {
            v.par_iter_mut().for_each(|x| {
                let graded = g.apply(k, *x);
                *x += (graded - *x) * mix;
            });
        }
    }
    out
}

/// A move, turn and scale of the picture about a centre, every channel, with bilinear filtering. The result keeps the
/// input's size; what is moved in from past the edges is clear.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    /// Pixels, x to the right and y up.
    pub translate: [f32; 2],
    /// Degrees, anticlockwise.
    pub rotate: f32,
    pub scale: [f32; 2],
    /// The pivot from the image's bottom left corner, in pixels; None is the image's middle.
    pub center: Option<[f32; 2]>,
}

impl Default for Transform {
    fn default() -> Self {
        Transform { translate: [0.0; 2], rotate: 0.0, scale: [1.0; 2], center: None }
    }
}

pub fn transform(img: &Image, t: &Transform) -> Image {
    let (w, h) = (img.width, img.height);
    let c = t.center.unwrap_or([w as f32 / 2.0, h as f32 / 2.0]);
    let (sx, sy) = (t.scale[0], t.scale[1]);
    let (sin, cos) = t.rotate.to_radians().sin_cos();
    // Each output pixel's centre taken back through the inverse to where it comes from. y runs up here.
    let tiny = |v: f32| v.abs() < 1e-8 || !v.is_finite();
    if tiny(sx) || tiny(sy) || !t.translate.iter().all(|v| v.is_finite()) || !t.rotate.is_finite() {
        let mut clear = img.clone();
        clear.channels.iter_mut().for_each(|(_, v)| v.iter_mut().for_each(|x| *x = 0.0));
        return clear;
    }
    let source = |x: usize, y: usize| -> (f32, f32) {
        let px = x as f32 + 0.5 - c[0] - t.translate[0];
        let py = (h - 1 - y) as f32 + 0.5 - c[1] - t.translate[1];
        let rx = cos * px + sin * py;
        let ry = -sin * px + cos * py;
        (rx / sx + c[0] - 0.5, ry / sy + c[1] - 0.5)
    };
    let mut out = img.clone();
    for (ci, (_, data)) in out.channels.iter_mut().enumerate() {
        let src = &img.channels[ci].1;
        let at = |x: i64, y_up: i64| -> f32 {
            if x < 0 || y_up < 0 || x >= w as i64 || y_up >= h as i64 {
                return 0.0;
            }
            src[(h - 1 - y_up as usize) * w + x as usize]
        };
        data.par_chunks_mut(w.max(1)).enumerate().for_each(|(y, row)| {
            for (x, v) in row.iter_mut().enumerate() {
                let (fx, fy) = source(x, y);
                let (x0, y0) = (fx.floor(), fy.floor());
                let (tx, ty) = (fx - x0, fy - y0);
                let (x0, y0) = (x0 as i64, y0 as i64);
                let top = at(x0, y0) * (1.0 - tx) + at(x0 + 1, y0) * tx;
                let bottom = at(x0, y0 + 1) * (1.0 - tx) + at(x0 + 1, y0 + 1) * tx;
                *v = top * (1.0 - ty) + bottom * ty;
            }
        });
    }
    out
}

/// A Gaussian blur of every channel, `size` pixels across each way (about three times its spread); 0 leaves the
/// picture as it was. Past the edges the edge pixels go on.
pub fn blur(img: &Image, size: [f32; 2]) -> Image {
    let mut out = img.clone();
    let (w, h) = (img.width, img.height);
    let kernel = |size: f32, limit: usize| -> Vec<f32> {
        if !size.is_finite() || size <= 0.0 {
            return vec![1.0];
        }
        let sigma = (size / 3.0).max(0.01);
        let r = ((sigma * 3.0).ceil() as usize).min(limit.max(1));
        let mut k: Vec<f32> = (0..=2 * r).map(|i| {
            let d = i as f32 - r as f32;
            (-d * d / (2.0 * sigma * sigma)).exp()
        }).collect();
        let sum: f32 = k.iter().sum();
        k.iter_mut().for_each(|v| *v /= sum);
        k
    };
    let kx = kernel(size[0], w);
    let ky = kernel(size[1], h);
    for (_, data) in out.channels.iter_mut() {
        if kx.len() > 1 {
            let src = data.clone();
            let r = (kx.len() / 2) as i64;
            data.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
                let line = &src[y * w..(y + 1) * w];
                for (x, v) in row.iter_mut().enumerate() {
                    let mut s = 0.0;
                    for (j, k) in kx.iter().enumerate() {
                        let xi = (x as i64 + j as i64 - r).clamp(0, w as i64 - 1) as usize;
                        s += line[xi] * k;
                    }
                    *v = s;
                }
            });
        }
        if ky.len() > 1 {
            let src = data.clone();
            let r = (ky.len() / 2) as i64;
            data.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
                for (x, v) in row.iter_mut().enumerate() {
                    let mut s = 0.0;
                    for (j, k) in ky.iter().enumerate() {
                        let yi = (y as i64 + j as i64 - r).clamp(0, h as i64 - 1) as usize;
                        s += src[yi * w + x] * k;
                    }
                    *v = s;
                }
            });
        }
    }
    out
}

/// What a [`keyer`] keys on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyOn {
    /// Bright is kept, dark taken away.
    Luminance,
    /// A green backing taken away.
    GreenScreen,
    /// A blue backing taken away.
    BlueScreen,
}

/// The keyer's choices as its `keyOn` lists them.
pub const KEY_ON: &[&str] = &["luminance", "greenScreen", "blueScreen"];

impl KeyOn {
    pub fn from_index(i: usize) -> KeyOn {
        [KeyOn::Luminance, KeyOn::GreenScreen, KeyOn::BlueScreen].get(i).copied().unwrap_or(KeyOn::Luminance)
    }
}

/// A keyer's numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Key {
    pub on: KeyOn,
    /// Below `low` the key is clear (luminance) or kept (a screen), above `high` the other way, smooth between.
    pub low: f32,
    pub high: f32,
    /// A screen: the backing's colour taken out of the edges that are kept.
    pub despill: bool,
    /// Colour multiplied by the new alpha.
    pub premultiply: bool,
}

impl Default for Key {
    fn default() -> Self {
        Key { on: KeyOn::GreenScreen, low: 0.05, high: 0.3, despill: true, premultiply: true }
    }
}

fn smoothstep(lo: f32, hi: f32, v: f32) -> f32 {
    if hi <= lo {
        return if v >= hi { 1.0 } else { 0.0 };
    }
    let t = ((v - lo) / (hi - lo)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A new alpha from the picture's colour: kept where the key says, clear where it does not.
pub fn keyer(img: &Image, key: &Key) -> Image {
    let mut out = img.clone();
    out.ensure_rgba();
    let n = out.len();
    let (mut r, mut g, mut b) = (out.channel("R").unwrap().to_vec(), out.channel("G").unwrap().to_vec(), out.channel("B").unwrap().to_vec());
    let mut a = vec![0.0; n];
    for i in 0..n {
        let (cr, cg, cb) = (r[i], g[i], b[i]);
        let alpha = match key.on {
            KeyOn::Luminance => smoothstep(key.low, key.high, 0.2126 * cr + 0.7152 * cg + 0.0722 * cb),
            KeyOn::GreenScreen => 1.0 - smoothstep(key.low, key.high, cg - cr.max(cb)),
            KeyOn::BlueScreen => 1.0 - smoothstep(key.low, key.high, cb - cr.max(cg)),
        };
        if key.despill {
            match key.on {
                KeyOn::GreenScreen => g[i] = cg.min(cr.max(cb)),
                KeyOn::BlueScreen => b[i] = cb.min(cr.max(cg)),
                KeyOn::Luminance => {}
            }
        }
        if key.premultiply {
            r[i] *= alpha;
            g[i] *= alpha;
            b[i] *= alpha;
        }
        a[i] = alpha;
    }
    out.set_channel("R", r);
    out.set_channel("G", g);
    out.set_channel("B", b);
    out.set_channel("A", a);
    out
}

/// A layer's channels copied into another layer (`diffuse` into `rgba`, so the rest of the network works on an AOV),
/// channel by channel in order. A layer of one channel fills the colour; one with no alpha gives alpha 1. Every other
/// channel goes through. An unknown layer is an error that lists the ones there are.
pub fn shuffle(img: &Image, from: &str, into: &str) -> Result<Image, String> {
    let src = img.layer_channels(from);
    if src.is_empty() {
        return Err(format!("there is no layer {from}: the image has {}", img.layers().join(", ")));
    }
    let mut out = img.clone();
    let names: Vec<String> = if into == "rgba" { RGBA.iter().map(|c| c.to_string()).collect() } else { ["R", "G", "B", "A"].iter().map(|c| format!("{into}.{c}")).collect() };
    let values: Vec<Vec<f32>> = src.iter().map(|c| img.channel(c).unwrap().to_vec()).collect();
    for (k, name) in names.iter().enumerate() {
        let v = match (values.len(), k) {
            (1, 0..=2) => values[0].clone(),
            (_, 3) if values.len() < 4 => vec![1.0; img.len()],
            (_, k) if k < values.len() => values[k].clone(),
            _ => vec![0.0; img.len()],
        };
        out.set_channel(name, v);
    }
    Ok(out)
}
