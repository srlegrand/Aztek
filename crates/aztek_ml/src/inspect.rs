//! What a model file is, read from its header alone: nothing is loaded. One reader for every model, whatever it is
//! for: safetensors and GGUF files, and folders laid out the way model hubs lay them out.

use crate::Result;
use serde_json::Value;
use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default)]
pub struct ModelInfo {
    /// `safetensors`, `gguf` or `folder`.
    pub format: String,
    /// What it is for: `text`, `image`, `deformer`, or `unknown` when nothing here can tell.
    pub kind: String,
    /// The family of network, as its config or its tensors' names say: `llama`, `qwen2`, `stable-diffusion`, ...
    pub architecture: String,
    pub tensors: usize,
    pub parameters: u64,
    pub bytes: u64,
    /// What the file says about itself.
    pub metadata: BTreeMap<String, String>,
    /// Whether this build can run it.
    pub runnable: bool,
}

/// The families of text model this build runs.
pub const TEXT_ARCHITECTURES: &[&str] = &["llama", "qwen2"];

struct Header {
    tensors: usize,
    parameters: u64,
    names: Vec<String>,
    metadata: BTreeMap<String, String>,
}

fn safetensors_header(path: &Path) -> Result<Header> {
    let mut f = std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut len = [0u8; 8];
    f.read_exact(&mut len).map_err(|e| format!("{}: {e}", path.display()))?;
    let len = u64::from_le_bytes(len);
    if len == 0 || len > 512 * 1024 * 1024 {
        return Err(format!("{}: not a safetensors file", path.display()));
    }
    let mut text = vec![0u8; len as usize];
    f.read_exact(&mut text).map_err(|e| format!("{}: {e}", path.display()))?;
    let json: Value = serde_json::from_slice(&text).map_err(|e| format!("{}: not a safetensors file ({e})", path.display()))?;
    let Some(map) = json.as_object() else { return Err(format!("{}: not a safetensors file", path.display())) };
    let mut h = Header { tensors: 0, parameters: 0, names: Vec::new(), metadata: BTreeMap::new() };
    for (name, v) in map {
        if name == "__metadata__" {
            for (k, x) in v.as_object().into_iter().flatten() {
                h.metadata.insert(k.clone(), x.as_str().map(str::to_string).unwrap_or_else(|| x.to_string()));
            }
            continue;
        }
        h.tensors += 1;
        h.parameters += v["shape"].as_array().map(|s| s.iter().filter_map(Value::as_u64).product::<u64>()).unwrap_or(0);
        h.names.push(name.clone());
    }
    Ok(h)
}

/// A GGUF file's counts and its string and number metadata. Arrays (the vocabulary) are skipped.
fn gguf_header(path: &Path) -> Result<Header> {
    let bad = || format!("{}: not a GGUF file", path.display());
    let mut f = std::io::BufReader::new(std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?);
    let mut take = |n: usize| -> Result<Vec<u8>> {
        let mut b = vec![0u8; n];
        f.read_exact(&mut b).map_err(|_| bad())?;
        Ok(b)
    };
    if take(4)? != b"GGUF" {
        return Err(bad());
    }
    let u32_of = |b: Vec<u8>| u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    let u64_of = |b: Vec<u8>| u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]);
    let _version = u32_of(take(4)?);
    let tensors = u64_of(take(8)?) as usize;
    let pairs = u64_of(take(8)?);
    let mut h = Header { tensors, parameters: 0, names: Vec::new(), metadata: BTreeMap::new() };
    fn scalar_size(ty: u32) -> Option<usize> {
        Some(match ty {
            0 | 1 | 7 => 1,
            2 | 3 => 2,
            4 | 5 | 6 => 4,
            10 | 11 | 12 => 8,
            _ => return None,
        })
    }
    for _ in 0..pairs.min(100_000) {
        let klen = u64_of(take(8)?) as usize;
        if klen > 1 << 16 {
            return Err(bad());
        }
        let key = String::from_utf8_lossy(&take(klen)?).into_owned();
        let ty = u32_of(take(4)?);
        match ty {
            8 => {
                let n = u64_of(take(8)?) as usize;
                if n > 1 << 24 {
                    return Err(bad());
                }
                let s = String::from_utf8_lossy(&take(n)?).into_owned();
                if s.len() < 400 {
                    h.metadata.insert(key, s);
                }
            }
            9 => {
                let item = u32_of(take(4)?);
                let n = u64_of(take(8)?);
                for _ in 0..n {
                    if item == 8 {
                        let l = u64_of(take(8)?) as usize;
                        take(l.min(1 << 24))?;
                    } else {
                        take(scalar_size(item).ok_or_else(bad)?)?;
                    }
                }
            }
            _ => {
                let b = take(scalar_size(ty).ok_or_else(bad)?)?;
                let text = match ty {
                    4 => u32_of(b).to_string(),
                    5 => (u32_of(b) as i32).to_string(),
                    6 => f32::from_le_bytes([b[0], b[1], b[2], b[3]]).to_string(),
                    7 => (b[0] != 0).to_string(),
                    10 => u64_of(b).to_string(),
                    _ => continue,
                };
                h.metadata.insert(key, text);
            }
        }
    }
    // Each tensor: name, dimensions, type, offset.
    for _ in 0..tensors.min(1_000_000) {
        let n = u64_of(take(8)?) as usize;
        if n > 1 << 16 {
            return Err(bad());
        }
        h.names.push(String::from_utf8_lossy(&take(n)?).into_owned());
        let dims = u32_of(take(4)?);
        let mut count = 1u64;
        for _ in 0..dims.min(8) {
            count = count.saturating_mul(u64_of(take(8)?));
        }
        h.parameters += count;
        take(4 + 8)?;
    }
    Ok(h)
}

/// The family a set of tensor names belongs to, when they say.
fn architecture_of(names: &[String]) -> (&'static str, &'static str) {
    let has = |part: &str| names.iter().any(|n| n.contains(part));
    if has("model.diffusion_model.") {
        ("stable-diffusion", "image")
    } else if has("down_blocks.") && has("conv_in.") && has("time_embedding.") {
        ("unet", "image")
    } else if has("decoder.up_blocks.") || has("first_stage_model.") {
        ("vae", "image")
    } else if has("text_model.encoder.layers.") {
        ("clip-text", "image")
    } else if has("model.layers.") && has("self_attn.q_proj") && has("embed_tokens") {
        ("llama", "text")
    } else if has("blk.0.attn_q.weight") {
        ("llama", "text")
    } else if has("h.0.attn.c_attn.weight") {
        ("gpt2", "text")
    } else {
        ("", "unknown")
    }
}

/// The weights of a folder that holds one model: `model.safetensors`, else the only safetensors or GGUF file in it.
pub fn weights_in(dir: &Path) -> Option<PathBuf> {
    let direct = dir.join("model.safetensors");
    if direct.is_file() {
        return Some(direct);
    }
    let mut found: Vec<PathBuf> = std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "safetensors" || x == "gguf")).collect();
    found.sort();
    (found.len() == 1).then(|| found.remove(0))
}

fn folder_size(dir: &Path) -> u64 {
    let mut total = 0;
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        total += if p.is_dir() { folder_size(&p) } else { e.metadata().map(|m| m.len()).unwrap_or(0) };
    }
    total
}

/// How many numbers a safetensors file holds, read from its header.
pub fn parameters_of(path: &Path) -> Option<u64> {
    safetensors_header(path).ok().map(|h| h.parameters)
}

/// Reads what a model is: a safetensors or GGUF file, or a folder holding a model.
pub fn inspect(path: &Path) -> Result<ModelInfo> {
    if path.is_dir() {
        // A pipeline of several models: the text-to-image layout, with its index beside the parts.
        if path.join("model_index.json").is_file() || (path.join("unet").is_dir() && path.join("vae").is_dir()) {
            let mut info = ModelInfo { format: "folder".into(), kind: "image".into(), architecture: "stable-diffusion".into(), bytes: folder_size(path), ..Default::default() };
            for part in ["unet", "vae", "text_encoder"] {
                if let Some(w) = crate::image_gen::part_weights(path, part) {
                    let h = safetensors_header(&w)?;
                    info.tensors += h.tensors;
                    info.parameters += h.parameters;
                }
            }
            info.runnable = crate::image_gen::can_run(path);
            if let Ok(text) = std::fs::read_to_string(path.join("model_index.json")) {
                if let Ok(v) = serde_json::from_str::<Value>(&text) {
                    if let Some(c) = v["_class_name"].as_str() {
                        info.metadata.insert("pipeline".into(), c.to_string());
                    }
                }
            }
            return Ok(info);
        }
        let Some(weights) = weights_in(path) else { return Err(format!("{}: no model here: a model.safetensors, or one safetensors or GGUF file", path.display())) };
        let mut info = inspect(&weights)?;
        info.bytes = folder_size(path);
        // The config beside the weights names the family outright.
        if let Ok(text) = std::fs::read_to_string(path.join("config.json")) {
            if let Ok(v) = serde_json::from_str::<Value>(&text) {
                if let Some(t) = v["model_type"].as_str() {
                    info.architecture = t.to_string();
                    if v["vocab_size"].is_number() && info.kind == "unknown" {
                        info.kind = "text".into();
                    }
                }
            }
        }
        info.runnable = info.kind == "deformer" || (info.kind == "text" && info.format == "safetensors" && TEXT_ARCHITECTURES.contains(&info.architecture.as_str()) && path.join("tokenizer.json").is_file() && path.join("config.json").is_file());
        return Ok(info);
    }
    let bytes = std::fs::metadata(path).map_err(|e| format!("{}: {e}", path.display()))?.len();
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    let (format, h) = match ext.as_str() {
        "gguf" => ("gguf", gguf_header(path)?),
        "safetensors" => ("safetensors", safetensors_header(path)?),
        _ => match safetensors_header(path) {
            Ok(h) => ("safetensors", h),
            Err(_) => ("gguf", gguf_header(path).map_err(|_| format!("{}: neither a safetensors nor a GGUF file", path.display()))?),
        },
    };
    let (mut architecture, mut kind) = architecture_of(&h.names);
    let declared = h.metadata.get("general.architecture").or_else(|| h.metadata.get("aztek.architecture")).cloned();
    let mut info = ModelInfo { format: format.into(), tensors: h.tensors, parameters: h.parameters, bytes, ..Default::default() };
    if h.metadata.get("aztek.kind").is_some_and(|k| k == "deformer") {
        (architecture, kind) = ("pose-mlp", "deformer");
    }
    info.architecture = declared.unwrap_or_else(|| architecture.to_string());
    if kind == "unknown" && format == "gguf" && h.metadata.contains_key("tokenizer.ggml.model") {
        kind = "text";
    }
    info.kind = kind.into();
    info.metadata = h.metadata;
    info.runnable = info.kind == "deformer";
    Ok(info)
}

/// A count for people: 135M, 1.2B.
pub fn short_count(n: u64) -> String {
    match n {
        0..=999 => n.to_string(),
        1_000..=999_999 => format!("{:.0}K", n as f64 / 1e3),
        1_000_000..=999_999_999 => format!("{:.0}M", n as f64 / 1e6),
        _ => format!("{:.1}B", n as f64 / 1e9),
    }
}

/// A size for people: 269 MB, 4.3 GB.
pub fn short_size(bytes: u64) -> String {
    if bytes >= 1_000_000_000 {
        format!("{:.1} GB", bytes as f64 / 1e9)
    } else if bytes >= 1_000_000 {
        format!("{:.0} MB", bytes as f64 / 1e6)
    } else {
        format!("{:.0} KB", (bytes as f64 / 1e3).max(1.0))
    }
}
