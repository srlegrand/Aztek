//! A very small text model written on the spot: the llama family's layout with a few thousand numbers in it, made
//! from a seed. What it writes means nothing. It is for checks that need a model that loads and runs in a moment with
//! nothing downloaded: the tests of the worker, and a look at whether an install can run a model at all.

use crate::{err, Result};
use candle_core::{Device, Tensor};
use std::collections::HashMap;
use std::path::Path;

/// The words the small model knows. None is a word a model stops at, so a run goes on to its last token.
pub const WORDS: &[&str] = &[
    "<unk>", "a", "wall", "of", "red", "bricks", "the", "sky", "is", "blue", "one", "two", "three", "cube", "sphere", "node", "wire", "model", "run", "word", "stone", "wood", "glass", "old", "new", "small", "large", "and", "or", "in", "on", "under",
];

const HIDDEN: usize = 16;
const INNER: usize = 32;

fn numbers(state: &mut u64, count: usize, scale: f32) -> Vec<f32> {
    (0..count)
        .map(|_| {
            // splitmix64, as the picture noise uses: the same seed gives the same model on every machine.
            *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = *state;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            let unit = ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64;
            (unit as f32 * 2.0 - 1.0) * scale
        })
        .collect()
}

/// Writes the small model into `dir` (made if it is not there): `config.json`, `tokenizer.json`, `model.safetensors`.
pub fn write_text_model(dir: &Path, seed: u64) -> Result<()> {
    let name = dir.display().to_string();
    std::fs::create_dir_all(dir).or_else(err(&name))?;
    let vocab = WORDS.len();
    let config = serde_json::json!({
        "model_type": "llama", "architectures": ["LlamaForCausalLM"],
        "hidden_size": HIDDEN, "intermediate_size": INNER, "vocab_size": vocab, "num_hidden_layers": 1,
        "num_attention_heads": 2, "num_key_value_heads": 2, "rms_norm_eps": 1e-5, "rope_theta": 10000.0,
        "bos_token_id": 0, "eos_token_id": 0, "max_position_embeddings": 8192 + 64, "tie_word_embeddings": false,
    });
    std::fs::write(dir.join("config.json"), serde_json::to_vec_pretty(&config).or_else(err(&name))?).or_else(err(&name))?;
    let words: serde_json::Map<String, serde_json::Value> = WORDS.iter().enumerate().map(|(i, w)| (w.to_string(), serde_json::json!(i))).collect();
    let tokenizer = serde_json::json!({
        "version": "1.0", "truncation": null, "padding": null, "added_tokens": [], "normalizer": null,
        "pre_tokenizer": {"type": "Whitespace"}, "post_processor": null, "decoder": null,
        "model": {"type": "WordLevel", "vocab": words, "unk_token": "<unk>"},
    });
    std::fs::write(dir.join("tokenizer.json"), serde_json::to_vec_pretty(&tokenizer).or_else(err(&name))?).or_else(err(&name))?;
    let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x2545_F491_4F6C_DD1D;
    let mut tensors: HashMap<String, Tensor> = HashMap::new();
    let mut put = |tensors: &mut HashMap<String, Tensor>, key: &str, shape: &[usize], scale: f32, plus: f32| -> Result<()> {
        let values: Vec<f32> = numbers(&mut state, shape.iter().product(), scale).into_iter().map(|v| v + plus).collect();
        tensors.insert(key.to_string(), Tensor::from_vec(values, shape, &Device::Cpu).or_else(err(key))?);
        Ok(())
    };
    put(&mut tensors, "model.embed_tokens.weight", &[vocab, HIDDEN], 1.0, 0.0)?;
    put(&mut tensors, "lm_head.weight", &[vocab, HIDDEN], 1.0, 0.0)?;
    put(&mut tensors, "model.norm.weight", &[HIDDEN], 0.1, 1.0)?;
    let layer = "model.layers.0";
    for part in ["q_proj", "k_proj", "v_proj", "o_proj"] {
        put(&mut tensors, &format!("{layer}.self_attn.{part}.weight"), &[HIDDEN, HIDDEN], 0.5, 0.0)?;
    }
    put(&mut tensors, &format!("{layer}.mlp.gate_proj.weight"), &[INNER, HIDDEN], 0.5, 0.0)?;
    put(&mut tensors, &format!("{layer}.mlp.up_proj.weight"), &[INNER, HIDDEN], 0.5, 0.0)?;
    put(&mut tensors, &format!("{layer}.mlp.down_proj.weight"), &[HIDDEN, INNER], 0.5, 0.0)?;
    put(&mut tensors, &format!("{layer}.input_layernorm.weight"), &[HIDDEN], 0.1, 1.0)?;
    put(&mut tensors, &format!("{layer}.post_attention_layernorm.weight"), &[HIDDEN], 0.1, 1.0)?;
    candle_core::safetensors::save(&tensors, dir.join("model.safetensors")).or_else(err(&name))
}
