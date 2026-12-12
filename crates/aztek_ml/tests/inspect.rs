//! Reading what a model file is from its header, on files written here.

use aztek_ml::{catalog, fetch, inspect};
use std::path::PathBuf;

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("aztek-ml-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn safetensors(tensors: &[(&str, &[usize])], metadata: &[(&str, &str)]) -> Vec<u8> {
    let mut header = serde_json::Map::new();
    if !metadata.is_empty() {
        header.insert("__metadata__".into(), serde_json::json!(metadata.iter().cloned().collect::<std::collections::BTreeMap<_, _>>()));
    }
    let mut offset = 0;
    for (name, shape) in tensors {
        let bytes = shape.iter().product::<usize>() * 4;
        header.insert(name.to_string(), serde_json::json!({"dtype": "F32", "shape": shape, "data_offsets": [offset, offset + bytes]}));
        offset += bytes;
    }
    let text = serde_json::to_vec(&header).unwrap();
    let mut out = (text.len() as u64).to_le_bytes().to_vec();
    out.extend(text);
    out.extend(vec![0u8; offset]);
    out
}

#[test]
fn a_safetensors_file_says_what_it_holds() {
    let d = dir("st");
    let file = d.join("m.safetensors");
    std::fs::write(&file, safetensors(&[("model.embed_tokens.weight", &[10, 4]), ("model.layers.0.self_attn.q_proj.weight", &[4, 4])], &[("format", "pt")])).unwrap();
    let info = inspect::inspect(&file).unwrap();
    assert_eq!((info.format.as_str(), info.kind.as_str(), info.architecture.as_str()), ("safetensors", "text", "llama"));
    assert_eq!((info.tensors, info.parameters), (2, 56));
    assert_eq!(info.metadata["format"], "pt");
    assert!(!info.runnable, "a lone file has no tokenizer beside it");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_folder_is_read_through_its_config() {
    let d = dir("folder");
    std::fs::write(d.join("model.safetensors"), safetensors(&[("model.embed_tokens.weight", &[10, 4]), ("model.layers.0.self_attn.q_proj.weight", &[4, 4])], &[])).unwrap();
    std::fs::write(d.join("config.json"), r#"{"model_type": "qwen2", "vocab_size": 10}"#).unwrap();
    let info = inspect::inspect(&d).unwrap();
    assert_eq!(info.architecture, "qwen2");
    assert!(!info.runnable, "no tokenizer yet");
    std::fs::write(d.join("tokenizer.json"), "{}").unwrap();
    assert!(inspect::inspect(&d).unwrap().runnable);
    std::fs::write(d.join("config.json"), r#"{"model_type": "mamba", "vocab_size": 10}"#).unwrap();
    assert!(!inspect::inspect(&d).unwrap().runnable, "a family this build does not run");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_deformer_and_an_unknown_model_are_told_apart() {
    let d = dir("kinds");
    std::fs::write(d.join("d.safetensors"), safetensors(&[("layers.0.weight", &[4, 6])], &[("aztek.kind", "deformer"), ("aztek.architecture", "pose-mlp")])).unwrap();
    let info = inspect::inspect(&d.join("d.safetensors")).unwrap();
    assert_eq!((info.kind.as_str(), info.architecture.as_str(), info.runnable), ("deformer", "pose-mlp", true));
    std::fs::write(d.join("u.safetensors"), safetensors(&[("something.weight", &[3, 3])], &[])).unwrap();
    assert_eq!(inspect::inspect(&d.join("u.safetensors")).unwrap().kind, "unknown");
    std::fs::write(d.join("sd.safetensors"), safetensors(&[("model.diffusion_model.input_blocks.0.0.weight", &[4, 4, 3, 3])], &[])).unwrap();
    assert_eq!(inspect::inspect(&d.join("sd.safetensors")).unwrap().architecture, "stable-diffusion");
    std::fs::write(d.join("junk.safetensors"), b"not a model").unwrap();
    assert!(inspect::inspect(&d.join("junk.safetensors")).is_err());
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_gguf_file_says_what_it_holds() {
    let d = dir("gguf");
    let mut f: Vec<u8> = b"GGUF".to_vec();
    f.extend(3u32.to_le_bytes());
    f.extend(1u64.to_le_bytes()); // tensors
    f.extend(3u64.to_le_bytes()); // metadata pairs
    let string = |f: &mut Vec<u8>, s: &str| {
        f.extend((s.len() as u64).to_le_bytes());
        f.extend(s.as_bytes());
    };
    string(&mut f, "general.architecture");
    f.extend(8u32.to_le_bytes());
    string(&mut f, "llama");
    string(&mut f, "llama.block_count");
    f.extend(4u32.to_le_bytes());
    f.extend(22u32.to_le_bytes());
    string(&mut f, "tokenizer.ggml.tokens");
    f.extend(9u32.to_le_bytes());
    f.extend(8u32.to_le_bytes());
    f.extend(2u64.to_le_bytes());
    string(&mut f, "a");
    string(&mut f, "b");
    string(&mut f, "blk.0.attn_q.weight");
    f.extend(2u32.to_le_bytes());
    f.extend(8u64.to_le_bytes());
    f.extend(4u64.to_le_bytes());
    f.extend(0u32.to_le_bytes());
    f.extend(0u64.to_le_bytes());
    std::fs::write(d.join("m.gguf"), f).unwrap();
    let info = inspect::inspect(&d.join("m.gguf")).unwrap();
    assert_eq!((info.format.as_str(), info.kind.as_str(), info.architecture.as_str()), ("gguf", "text", "llama"));
    assert_eq!((info.tensors, info.parameters), (1, 32));
    assert_eq!(info.metadata["llama.block_count"], "22");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn the_catalog_is_whole_and_names_are_safe() {
    for e in catalog::CATALOG {
        assert!(matches!(e.licence, "MIT" | "Apache-2.0"), "{}: {}", e.id, e.licence);
        assert!(e.repo.split('/').count() == 2 && !e.files.is_empty() && e.megabytes > 0, "{}", e.id);
        assert!(catalog::find(e.id).is_some() && catalog::find(e.repo).is_some());
    }
    let models = dir("safe");
    for bad in ["../x", "a/b/c", "a", "a/..", "a/b?x=1", "a b/c"] {
        assert!(fetch::fetch_file(&models, bad, "config.json", &mut |_, _| {}).is_err(), "{bad}");
    }
    assert!(fetch::fetch_file(&models, "a/b", "../config.json", &mut |_, _| {}).is_err());
    assert_eq!(inspect::short_count(134_515_008), "135M");
    assert_eq!(inspect::short_size(271_165_969), "271 MB");
    let _ = std::fs::remove_dir_all(models);
}
