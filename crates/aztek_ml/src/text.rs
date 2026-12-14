//! Text from a text model: a folder with `config.json`, `tokenizer.json` and `model.safetensors`, of a family this
//! build runs (`inspect::TEXT_ARCHITECTURES`).

use crate::{err, Result};
use candle_core::{DType, Device, Tensor};
use candle_nn::VarBuilder;
use candle_transformers::generation::LogitsProcessor;
use candle_transformers::models::{llama, qwen2};
use std::path::Path;
use tokenizers::Tokenizer;

pub struct TextSettings {
    pub max_tokens: usize,
    /// 0 always takes the likeliest token: the same answer every time.
    pub temperature: f64,
    pub top_p: f64,
    pub seed: u64,
    pub repeat_penalty: f32,
    /// What the model is told it is, for models that chat.
    pub system: String,
}

impl Default for TextSettings {
    fn default() -> Self {
        TextSettings { max_tokens: 128, temperature: 0.0, top_p: 0.9, seed: 1, repeat_penalty: 1.1, system: String::new() }
    }
}

enum Net {
    Llama(llama::Llama, llama::Cache),
    Qwen2(qwen2::ModelForCausalLM),
}

impl Net {
    /// The scores of the token after `tokens[from..]`, which sit at `from` in what the model has seen.
    fn next(&mut self, tokens: &[u32], from: usize, device: &Device) -> candle_core::Result<Tensor> {
        let input = Tensor::new(&tokens[from..], device)?.unsqueeze(0)?;
        match self {
            Net::Llama(m, cache) => m.forward(&input, from, cache)?.squeeze(0),
            Net::Qwen2(m) => m.forward(&input, from)?.squeeze(0)?.squeeze(0),
        }
    }
}

/// A text model read into memory, ready to be asked more than once: the worker keeps one between runs, so that a
/// second run does not read it again.
pub struct TextModel {
    name: String,
    tokenizer: Tokenizer,
    net: Net,
    /// The llama family's settings: its memory of what it has read is made anew for each run from them.
    llama: Option<llama::Config>,
    /// How many pieces of text the model can hold at once, the prompt and what it writes together.
    room: usize,
    device: Device,
}

impl TextModel {
    /// Reads the model in `dir`.
    pub fn load(dir: &Path) -> Result<TextModel> {
        let name = dir.display().to_string();
        let config = std::fs::read(dir.join("config.json")).or_else(err(&format!("{name}: config.json")))?;
        let kind: serde_json::Value = serde_json::from_slice(&config).or_else(err(&format!("{name}: config.json")))?;
        let family = kind["model_type"].as_str().unwrap_or("").to_string();
        let tokenizer = Tokenizer::from_file(dir.join("tokenizer.json")).or_else(err(&format!("{name}: tokenizer.json")))?;
        let device = Device::Cpu;
        let weights = dir.join("model.safetensors");
        // The file is read in place: nothing else writes a model while it runs.
        let vb = unsafe { VarBuilder::from_mmaped_safetensors(&[&weights], DType::F32, &device) }.or_else(err(&name))?;
        let room;
        let mut kept = None;
        let net = match family.as_str() {
            "llama" => {
                let cfg: llama::LlamaConfig = serde_json::from_slice(&config).or_else(err(&format!("{name}: config.json")))?;
                let cfg = cfg.into_config(false);
                room = cfg.max_position_embeddings;
                let cache = llama::Cache::new(true, DType::F32, &cfg, &device).or_else(err(&name))?;
                let net = Net::Llama(llama::Llama::load(vb, &cfg).or_else(err(&name))?, cache);
                kept = Some(cfg);
                net
            }
            "qwen2" => {
                let cfg: qwen2::Config = serde_json::from_slice(&config).or_else(err(&format!("{name}: config.json")))?;
                room = cfg.max_position_embeddings;
                Net::Qwen2(qwen2::ModelForCausalLM::new(&cfg, vb).or_else(err(&name))?)
            }
            other => return Err(format!("{name}: this build runs {} text models, not {other}", crate::inspect::TEXT_ARCHITECTURES.join(" and "))),
        };
        Ok(TextModel { name, tokenizer, net, llama: kept, room, device })
    }

    /// Forgets what the last run read, so that a run starts as on a model just loaded.
    fn fresh(&mut self) -> Result<()> {
        match (&mut self.net, &self.llama) {
            (Net::Llama(_, cache), Some(cfg)) => *cache = llama::Cache::new(true, DType::F32, cfg, &self.device).or_else(err(&self.name))?,
            (Net::Qwen2(m), _) => m.clear_kv_cache(),
            _ => {}
        }
        Ok(())
    }

    /// Writes text that follows `prompt`. `each` hears each piece as it comes and returns false to stop.
    pub fn generate(&mut self, prompt: &str, settings: &TextSettings, each: &mut dyn FnMut(&str) -> bool) -> Result<String> {
        self.fresh()?;
        let TextModel { name, tokenizer, net, room, device, .. } = self;
        let (name, room, device) = (name.as_str(), *room, &*device);
        // A model that chats is asked as a chat: its tokenizer has the turn markers.
        let chat = tokenizer.token_to_id("<|im_start|>").is_some();
        let llama_chat = !chat && tokenizer.token_to_id("<|user|>").is_some();
        let text = if chat {
            let system = if settings.system.is_empty() { String::new() } else { format!("<|im_start|>system\n{}<|im_end|>\n", settings.system) };
            format!("{system}<|im_start|>user\n{prompt}<|im_end|>\n<|im_start|>assistant\n")
        } else if llama_chat {
            let system = if settings.system.is_empty() { String::new() } else { format!("<|system|>\n{}</s>\n", settings.system) };
            format!("{system}<|user|>\n{prompt}</s>\n<|assistant|>\n")
        } else {
            prompt.to_string()
        };
        let mut tokens: Vec<u32> = tokenizer.encode(text, true).or_else(err(name))?.get_ids().to_vec();
        if tokens.is_empty() {
            return Err(format!("{name}: the prompt is empty"));
        }
        if tokens.len() >= room {
            return Err(format!("{name}: the prompt is {} pieces of text long and the model holds {room} at most, the answer included", tokens.len()));
        }
        // The answer stops where the model's room ends.
        let most = settings.max_tokens.min(room - tokens.len());
        let stops: Vec<u32> = ["<|im_end|>", "<|endoftext|>", "</s>", "<|eot_id|>"].iter().filter_map(|t| tokenizer.token_to_id(t)).collect();
        let mut sampler = LogitsProcessor::new(settings.seed, (settings.temperature > 0.0).then_some(settings.temperature), (settings.temperature > 0.0 && settings.top_p < 1.0).then_some(settings.top_p));
        let start = tokens.len();
        let mut written = String::new();
        let mut from = 0;
        for _ in 0..most {
            let logits = net.next(&tokens, from, device).or_else(err(name))?;
            let logits = if settings.repeat_penalty > 1.0 {
                let recent = &tokens[tokens.len().saturating_sub(64)..];
                candle_transformers::utils::apply_repeat_penalty(&logits, settings.repeat_penalty, recent).or_else(err(name))?
            } else {
                logits
            };
            from = tokens.len();
            let next = sampler.sample(&logits).or_else(err(name))?;
            if stops.contains(&next) {
                break;
            }
            tokens.push(next);
            // The whole answer is decoded each time: a piece can be half a character until the next token comes.
            let so_far = tokenizer.decode(&tokens[start..], true).or_else(err(name))?;
            if so_far.len() > written.len() && so_far.is_char_boundary(written.len()) && !so_far.ends_with('\u{fffd}') {
                let piece = so_far[written.len()..].to_string();
                written = so_far;
                if !each(&piece) {
                    break;
                }
            }
        }
        let done = tokenizer.decode(&tokens[start..], true).or_else(err(name))?;
        Ok(done.trim().to_string())
    }
}

/// Writes text that follows `prompt` with the model in `dir`, read for this one run. `each` hears each piece as it
/// comes and returns false to stop.
pub fn generate(dir: &Path, prompt: &str, settings: &TextSettings, each: &mut dyn FnMut(&str) -> bool) -> Result<String> {
    TextModel::load(dir)?.generate(prompt, settings, each)
}
