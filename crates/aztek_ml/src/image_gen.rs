//! Pictures from text with a Stable Diffusion 1.x model: a folder laid out as model hubs lay them out, with `unet`,
//! `vae`, `text_encoder` and `tokenizer` inside.

use crate::{err, Result};
use candle_core::{DType, Device, IndexOp, Module, Tensor};
use candle_transformers::models::stable_diffusion::{self, StableDiffusionConfig};
use std::path::{Path, PathBuf};
use tokenizers::Tokenizer;

pub struct ImageSettings {
    pub width: usize,
    pub height: usize,
    pub steps: usize,
    /// How hard the prompt is followed: 1 not at all, 7.5 the usual.
    pub guidance: f64,
    pub seed: u64,
    pub negative: String,
}

impl Default for ImageSettings {
    fn default() -> Self {
        ImageSettings { width: 512, height: 512, steps: 20, guidance: 7.5, seed: 1, negative: String::new() }
    }
}

/// A part's weights: the full-precision safetensors file in its folder.
pub fn part_weights(dir: &Path, part: &str) -> Option<PathBuf> {
    let names: &[&str] = if part == "text_encoder" { &["model.safetensors"] } else { &["diffusion_pytorch_model.safetensors"] };
    names.iter().map(|n| dir.join(part).join(n)).find(|p| p.is_file())
}

/// The files a Stable Diffusion 1.x repository is fetched as.
pub const FILES: &[&str] = &["model_index.json", "unet/config.json", "unet/diffusion_pytorch_model.safetensors", "vae/config.json", "vae/diffusion_pytorch_model.safetensors", "text_encoder/config.json", "text_encoder/model.safetensors", "tokenizer/vocab.json", "tokenizer/merges.txt"];

fn config_number(dir: &Path, part: &str, key: &str) -> Option<u64> {
    let text = std::fs::read_to_string(dir.join(part).join("config.json")).ok()?;
    serde_json::from_str::<serde_json::Value>(&text).ok()?[key].as_u64()
}

/// Whether a folder is a Stable Diffusion 1.x model this build runs: every part there, and the text encoder's width the
/// 1.x one.
pub fn can_run(dir: &Path) -> bool {
    ["unet", "vae", "text_encoder"].iter().all(|p| part_weights(dir, p).is_some())
        && dir.join("tokenizer/vocab.json").is_file()
        && dir.join("tokenizer/merges.txt").is_file()
        && config_number(dir, "unet", "cross_attention_dim").is_none_or(|d| d == 768)
        && config_number(dir, "unet", "block_out_channels").is_none()
}

/// The prompt's tokenizer, built from the vocabulary and merges the model comes with.
fn tokenizer(dir: &Path) -> Result<Tokenizer> {
    use tokenizers::models::bpe::BPE;
    use tokenizers::normalizers::{Lowercase, Sequence, NFC};
    use tokenizers::pre_tokenizers::whitespace::Whitespace;
    let name = dir.display().to_string();
    let vocab = dir.join("tokenizer/vocab.json").to_string_lossy().into_owned();
    let merges = dir.join("tokenizer/merges.txt").to_string_lossy().into_owned();
    let bpe = BPE::from_file(&vocab, &merges).end_of_word_suffix("</w>".into()).unk_token("<|endoftext|>".into()).build().or_else(err(&name))?;
    let mut t = Tokenizer::new(bpe);
    t.with_normalizer(Some(Sequence::new(vec![NFC.into(), Lowercase.into()])));
    t.with_pre_tokenizer(Some(Whitespace {}));
    Ok(t)
}

fn embed(tokenizer: &Tokenizer, clip: &stable_diffusion::clip::ClipTextTransformer, config: &StableDiffusionConfig, text: &str, device: &Device) -> Result<Tensor> {
    let start = tokenizer.token_to_id("<|startoftext|>").ok_or("the tokenizer has no start token")?;
    let end = tokenizer.token_to_id("<|endoftext|>").ok_or("the tokenizer has no end token")?;
    let room = config.clip.max_position_embeddings;
    let mut ids = vec![start];
    ids.extend(tokenizer.encode(text, false).or_else(err("prompt"))?.get_ids().iter().copied().take(room - 2));
    ids.push(end);
    ids.resize(room, end);
    let tokens = Tensor::new(ids.as_slice(), device).and_then(|t| t.unsqueeze(0)).or_else(err("prompt"))?;
    clip.forward(&tokens).or_else(err("prompt"))
}

/// A size the network takes: a multiple of 8, no smaller than it can make sense of and no larger than 2048.
pub fn rounded(v: usize) -> usize {
    (v.clamp(64, 2048) / 8) * 8
}

/// A picture model's largest part read into memory, ready for more than one picture: the worker keeps one between
/// runs. It is the network that removes the noise, most of the model and of the time a model takes to load, and it
/// is the same for every size of picture. The two small parts (the prompt's reader and the one that turns the result
/// into pixels) are read for each picture and let go again. They now come on top of the largest part where before
/// each had the memory to itself: a picture holds up to 0.5 GB more at its most than it did, one of 448 pixels a
/// side or more that follows its prompt about what it did (`estimate::image` counts it).
pub struct ImageModel {
    dir: PathBuf,
    unet: stable_diffusion::unet_2d::UNet2DConditionModel,
}

fn not_a_model(dir: &Path) -> String {
    format!("{}: not a Stable Diffusion 1.x model this build runs: it needs unet, vae, text_encoder and tokenizer folders", dir.display())
}

impl ImageModel {
    /// Reads the model in `dir`.
    pub fn load(dir: &Path) -> Result<ImageModel> {
        if !can_run(dir) {
            return Err(not_a_model(dir));
        }
        let config = StableDiffusionConfig::v1_5(None, None, None);
        let unet = config.build_unet(part_weights(dir, "unet").unwrap(), &Device::Cpu, 4, false, DType::F32).or_else(err(&dir.display().to_string()))?;
        Ok(ImageModel { dir: dir.to_path_buf(), unet })
    }

    /// Makes one picture. `each` hears the step just done and the number of steps, and returns false to stop.
    /// Returns the picture as RGB bytes, row by row, with its width and height.
    pub fn generate(&self, prompt: &str, settings: &ImageSettings, each: &mut dyn FnMut(usize, usize) -> bool) -> Result<(Vec<u8>, usize, usize)> {
        picture(&self.dir, Some(&self.unet), prompt, settings, each)
    }
}

/// Makes one picture with the model in `dir`, read for this one run and let go part by part as the run goes.
/// `each` hears the step just done and the number of steps, and returns false to stop. Returns the picture as RGB
/// bytes, row by row, with its width and height.
pub fn generate(dir: &Path, prompt: &str, settings: &ImageSettings, each: &mut dyn FnMut(usize, usize) -> bool) -> Result<(Vec<u8>, usize, usize)> {
    picture(dir, None, prompt, settings, each)
}

/// One picture, with the largest part handed in (`kept`) or read here and let go before the last part is read.
fn picture(dir: &Path, kept: Option<&stable_diffusion::unet_2d::UNet2DConditionModel>, prompt: &str, settings: &ImageSettings, each: &mut dyn FnMut(usize, usize) -> bool) -> Result<(Vec<u8>, usize, usize)> {
    let name = dir.display().to_string();
    if !can_run(dir) {
        return Err(not_a_model(dir));
    }
    let (width, height) = (rounded(settings.width), rounded(settings.height));
    let steps = settings.steps.clamp(1, 200);
    let device = Device::Cpu;
    let config = StableDiffusionConfig::v1_5(None, Some(height), Some(width));
    let tokenizer = tokenizer(dir)?;
    let guided = settings.guidance > 1.0;
    let text = {
        let clip = stable_diffusion::build_clip_transformer(&config.clip, part_weights(dir, "text_encoder").unwrap(), &device, DType::F32).or_else(err(&name))?;
        let cond = embed(&tokenizer, &clip, &config, prompt, &device)?;
        if guided {
            let uncond = embed(&tokenizer, &clip, &config, &settings.negative, &device)?;
            Tensor::cat(&[uncond, cond], 0).or_else(err(&name))?
        } else {
            cond
        }
    };
    // The prompt's reader is gone: what it held goes back before the steps take their own.
    crate::give_back();
    let own = match kept {
        Some(_) => None,
        None => Some(config.build_unet(part_weights(dir, "unet").unwrap(), &device, 4, false, DType::F32).or_else(err(&name))?),
    };
    let unet = kept.or(own.as_ref()).expect("one or the other is there");
    let mut scheduler = config.build_scheduler(steps).or_else(err(&name))?;
    let noise = Tensor::from_vec(normal_noise(settings.seed, 4 * (height / 8) * (width / 8)), (1, 4, height / 8, width / 8), &device).or_else(err(&name))?;
    let mut latents = (noise * scheduler.init_noise_sigma()).or_else(err(&name))?;
    let timesteps = scheduler.timesteps().to_vec();
    for (i, &t) in timesteps.iter().enumerate() {
        let input = if guided { Tensor::cat(&[&latents, &latents], 0).or_else(err(&name))? } else { latents.clone() };
        let input = scheduler.scale_model_input(input, t).or_else(err(&name))?;
        let noise = unet.forward(&input, t as f64, &text).or_else(err(&name))?;
        let noise = if guided {
            let parts = noise.chunk(2, 0).or_else(err(&name))?;
            (&parts[0] + ((&parts[1] - &parts[0]).or_else(err(&name))? * settings.guidance).or_else(err(&name))?).or_else(err(&name))?
        } else {
            noise
        };
        latents = scheduler.step(&noise, t, &latents).or_else(err(&name))?;
        if !each(i + 1, timesteps.len()) {
            return Err("stopped".into());
        }
    }
    drop(own);
    drop(text);
    crate::give_back();
    let vae = config.build_vae(part_weights(dir, "vae").unwrap(), &device, DType::F32).or_else(err(&name))?;
    let picture = vae.decode(&(latents / 0.18215).or_else(err(&name))?).or_else(err(&name))?;
    let picture = ((picture / 2.0).or_else(err(&name))? + 0.5).or_else(err(&name))?.clamp(0f32, 1f32).or_else(err(&name))?;
    let picture = (picture.i(0).or_else(err(&name))? * 255.0).or_else(err(&name))?.to_dtype(DType::U8).or_else(err(&name))?;
    let (_, h, w) = picture.dims3().or_else(err(&name))?;
    let bytes = picture.permute((1, 2, 0)).and_then(|p| p.flatten_all()).and_then(|p| p.to_vec1::<u8>()).or_else(err(&name))?;
    drop((picture, vae));
    crate::give_back();
    Ok((bytes, w, h))
}

/// Normal noise from a seed: the same seed gives the same picture on every machine.
fn normal_noise(seed: u64, count: usize) -> Vec<f32> {
    let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03;
    let mut next = move || {
        // splitmix64
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    };
    let mut out = Vec::with_capacity(count + 1);
    while out.len() < count {
        // Box and Muller: two uniform numbers make two normal ones.
        let (u, v) = (next().max(1e-300), next());
        let r = (-2.0 * u.ln()).sqrt();
        let a = std::f64::consts::TAU * v;
        out.push((r * a.cos()) as f32);
        out.push((r * a.sin()) as f32);
    }
    out.truncate(count);
    out
}

/// Writes RGB bytes as a PNG or JPEG file, by the name's ending.
pub fn save(path: &Path, rgb: &[u8], width: usize, height: usize) -> Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let img = image::RgbImage::from_raw(width as u32, height as u32, rgb.to_vec()).ok_or("the picture's size and bytes disagree")?;
    img.save(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// Writes a picture so that the file named is either the whole picture or not there: it is written under another
/// name beside it and given its name once it is whole. A run ended half way leaves no half picture.
pub fn save_whole(path: &Path, rgb: &[u8], width: usize, height: usize) -> Result<()> {
    let leaf = path.file_name().map(|n| n.to_string_lossy().into_owned()).filter(|n| !n.is_empty()).ok_or_else(|| format!("{}: not a file name", path.display()))?;
    // The ending stays last: it says which format is written.
    let part = path.with_file_name(format!(".part-{}-{leaf}", std::process::id()));
    let done = save(&part, rgb, width, height).and_then(|_| std::fs::rename(&part, path).map_err(|e| format!("{}: {e}", path.display())));
    if done.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    done
}

/// Whether a picture can be written at `path`, found out before the minutes a picture takes and not after: its
/// folder is made if it is not there, and a small file is written in it and taken away again.
pub fn can_write(path: &Path) -> Result<()> {
    let leaf = path.file_name().map(|n| n.to_string_lossy().into_owned()).filter(|n| !n.is_empty()).ok_or_else(|| format!("{}: not a file name", path.display()))?;
    let known = path.extension().and_then(|e| e.to_str()).is_some_and(|e| ["png", "jpg", "jpeg"].contains(&e.to_ascii_lowercase().as_str()));
    if !known {
        return Err(format!("{}: a picture is written as .png or .jpg", path.display()));
    }
    if path.is_dir() {
        return Err(format!("{}: is a folder, not a file", path.display()));
    }
    let dir = path.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."));
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: the folder cannot be made: {e}", dir.display()))?;
    let probe = dir.join(format!(".part-{}-{leaf}", std::process::id()));
    std::fs::write(&probe, b"").map_err(|e| format!("{}: nothing can be written in this folder: {e}", dir.display()))?;
    let _ = std::fs::remove_file(&probe);
    Ok(())
}
