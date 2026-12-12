//! The models Aztek offers to download. None is packaged with it: each is fetched from its publisher when asked for.
//! Every one is under a permissive licence and downloads with no account. Licences checked on 12/12/2026 against each
//! publisher's page.

#[derive(Debug, Clone, Copy)]
pub struct Entry {
    /// The name it is asked for by.
    pub id: &'static str,
    pub label: &'static str,
    /// `text` or `image`.
    pub kind: &'static str,
    pub licence: &'static str,
    /// Publisher and name on huggingface.co.
    pub repo: &'static str,
    /// The files fetched, as paths in the repository.
    pub files: &'static [&'static str],
    pub megabytes: u32,
    pub note: &'static str,
}

const TEXT_FILES: &[&str] = &["config.json", "tokenizer.json", "model.safetensors"];

pub const CATALOG: &[Entry] = &[
    Entry { id: "smollm2-135m", label: "SmolLM2 135M Instruct", kind: "text", licence: "Apache-2.0", repo: "HuggingFaceTB/SmolLM2-135M-Instruct", files: TEXT_FILES, megabytes: 271, note: "A very small chat model: quick on any machine, good for trying things." },
    Entry { id: "smollm2-360m", label: "SmolLM2 360M Instruct", kind: "text", licence: "Apache-2.0", repo: "HuggingFaceTB/SmolLM2-360M-Instruct", files: TEXT_FILES, megabytes: 726, note: "A small chat model." },
    Entry { id: "qwen2.5-0.5b", label: "Qwen2.5 0.5B Instruct", kind: "text", licence: "Apache-2.0", repo: "Qwen/Qwen2.5-0.5B-Instruct", files: TEXT_FILES, megabytes: 995, note: "A small chat model in many languages." },
    Entry { id: "tinyllama-1.1b", label: "TinyLlama 1.1B Chat", kind: "text", licence: "Apache-2.0", repo: "TinyLlama/TinyLlama-1.1B-Chat-v1.0", files: TEXT_FILES, megabytes: 2203, note: "A compact chat model." },
];

pub fn find(id: &str) -> Option<&'static Entry> {
    CATALOG.iter().find(|e| e.id.eq_ignore_ascii_case(id) || e.repo.eq_ignore_ascii_case(id))
}
