//! Fetching a model's files from huggingface.co into a folder. A download that stops part way picks up where it left
//! off the next time.

use crate::{catalog, image_gen, inspect, Result};
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;

/// Where a repository's files go under the models folder.
pub fn folder_of(models: &Path, repo: &str) -> PathBuf {
    models.join(repo.replace(['/', '\\', ':'], "--"))
}

fn url_of(repo: &str, file: &str) -> String {
    let host = std::env::var("AZTEK_MODEL_HOST").ok().filter(|h| !h.is_empty()).unwrap_or_else(|| "https://huggingface.co".into());
    format!("{}/{repo}/resolve/main/{file}", host.trim_end_matches('/'))
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new().timeout_connect(std::time::Duration::from_secs(30)).timeout_read(std::time::Duration::from_secs(120)).build()
}

/// A repository and file are names, never paths out of the folder or anything a URL would read as more.
fn safe(repo: &str, file: &str) -> Result<()> {
    let ok = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_./".contains(c)) && !s.split('/').any(|p| p.is_empty() || p == "." || p == "..");
    if !ok(repo) || repo.split('/').count() != 2 {
        return Err(format!("{repo}: a model is named publisher/name"));
    }
    if !ok(file) {
        return Err(format!("{file}: not a file name"));
    }
    Ok(())
}

/// Fetches one file. `progress` hears the bytes so far and the total (0 when the server did not say): first what a
/// stopped download had left here, then after each piece read.
pub fn fetch_file(models: &Path, repo: &str, file: &str, progress: &mut dyn FnMut(u64, u64)) -> Result<PathBuf> {
    safe(repo, file)?;
    let dest = folder_of(models, repo).join(file);
    if dest.is_file() {
        return Ok(dest);
    }
    if let Some(dir) = dest.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let part = dest.with_file_name(format!("{}.part", dest.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()));
    let have = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
    let url = url_of(repo, file);
    let mut req = agent().get(&url);
    if have > 0 {
        req = req.set("Range", &format!("bytes={have}-"));
    }
    let resp = match req.call() {
        Ok(r) => r,
        Err(ureq::Error::Status(404, _)) => return Err(format!("{repo} has no {file}")),
        Err(ureq::Error::Status(401 | 403, _)) => return Err(format!("{repo}: its publisher asks for an account to download it")),
        Err(ureq::Error::Status(416, _)) if have > 0 => {
            // The part was already whole.
            std::fs::rename(&part, &dest).map_err(|e| format!("{}: {e}", dest.display()))?;
            return Ok(dest);
        }
        // The error names the address itself.
        Err(e) => return Err(e.to_string()),
    };
    let resumed = resp.status() == 206;
    let length: u64 = resp.header("Content-Length").and_then(|l| l.parse().ok()).unwrap_or(0);
    let total = if length == 0 { 0 } else if resumed { have + length } else { length };
    let mut out = std::fs::OpenOptions::new().create(true).write(true).append(resumed).truncate(!resumed).open(&part).map_err(|e| format!("{}: {e}", part.display()))?;
    let mut done = if resumed { have } else { 0 };
    // Said once before anything is read: what was already here from a download that stopped.
    progress(done, total);
    let mut reader = resp.into_reader();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = reader.read(&mut buf).map_err(|e| format!("{url}: {e}"))?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n]).map_err(|e| format!("{}: {e}", part.display()))?;
        done += n as u64;
        progress(done, total);
    }
    out.flush().map_err(|e| format!("{}: {e}", part.display()))?;
    drop(out);
    if total > 0 && done < total {
        return Err(format!("{url}: stopped at {done} of {total} bytes; ask again to carry on"));
    }
    std::fs::rename(&part, &dest).map_err(|e| format!("{}: {e}", dest.display()))?;
    Ok(dest)
}

/// How large a file is, asked of the server without fetching it. 0 when the server does not say or cannot be asked.
pub fn size_of(repo: &str, file: &str) -> u64 {
    if safe(repo, file).is_err() {
        return 0;
    }
    agent().head(&url_of(repo, file)).call().ok().and_then(|r| r.header("Content-Length").and_then(|l| l.parse().ok())).unwrap_or(0)
}

/// Fetches a set of files of one repository. Returns the folder they are in.
pub fn fetch(models: &Path, repo: &str, files: &[&str], progress: &mut dyn FnMut(&str, u64, u64)) -> Result<PathBuf> {
    for file in files {
        fetch_file(models, repo, file, &mut |done, total| progress(file, done, total))?;
    }
    Ok(folder_of(models, repo))
}

/// Whether every file of a set is already there.
pub fn have(models: &Path, repo: &str, files: &[&str]) -> bool {
    let dir = folder_of(models, repo);
    files.iter().all(|f| dir.join(f).is_file())
}

/// The files of a repository as its publisher lists them, for a model asked for by name and not from the catalog.
pub fn list(repo: &str) -> Result<Vec<(String, u64)>> {
    safe(repo, "x")?;
    let host = std::env::var("AZTEK_MODEL_HOST").ok().filter(|h| !h.is_empty()).unwrap_or_else(|| "https://huggingface.co".into());
    let url = format!("{}/api/models/{repo}?blobs=true", host.trim_end_matches('/'));
    let text = agent().get(&url).call().map_err(|e| format!("{repo}: {e}"))?.into_string().map_err(|e| format!("{repo}: {e}"))?;
    let v: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("{repo}: {e}"))?;
    Ok(v["siblings"].as_array().into_iter().flatten().filter_map(|s| Some((s["rfilename"].as_str()?.to_string(), s["size"].as_u64().unwrap_or(0)))).collect())
}

/// What a name asks for: the repository and the files fetched. A catalog name gives its own files; a publisher/name is
/// looked at on the hub and fetched as what it turns out to be.
pub fn plan(name: &str) -> Result<(String, Vec<String>)> {
    if let Some(e) = catalog::find(name) {
        return Ok((e.repo.to_string(), e.files.iter().map(|f| f.to_string()).collect()));
    }
    if name.split('/').count() != 2 {
        return Err(format!("{name}: not in modelCatalog, and not a publisher/name"));
    }
    let listed = list(name)?;
    let has = |f: &str| listed.iter().any(|(n, _)| n == f);
    if image_gen::FILES.iter().all(|f| has(f)) {
        return Ok((name.to_string(), image_gen::FILES.iter().map(|f| f.to_string()).collect()));
    }
    if has("model.safetensors") && has("config.json") && has("tokenizer.json") {
        return Ok((name.to_string(), vec!["config.json".into(), "tokenizer.json".into(), "model.safetensors".into()]));
    }
    // Anything else: its one model file, with the small files that describe it.
    let weights: Vec<&String> = listed.iter().map(|(n, _)| n).filter(|n| !n.contains('/') && (n.ends_with(".safetensors") || n.ends_with(".gguf"))).collect();
    match weights.as_slice() {
        [one] => {
            let mut files = vec![(*one).clone()];
            files.extend(["config.json", "tokenizer.json"].iter().filter(|f| has(f)).map(|f| f.to_string()));
            Ok((name.to_string(), files))
        }
        [] => Err(format!("{name}: has no safetensors or GGUF file")),
        many => Err(format!("{name}: has {} model files ({}); download the one wanted and point an azModel's file at it", many.len(), many.iter().take(4).map(|s| s.as_str()).collect::<Vec<_>>().join(", "))),
    }
}

/// How far a download is, over all the files of its model.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Amount {
    /// Bytes here so far, counting files that were already on disk.
    pub done: u64,
    /// Bytes of the whole model, 0 when the server did not say for every file.
    pub total: u64,
    /// Bytes that came over the wire in this download: 0 when everything was already here.
    pub arrived: u64,
}

/// An amount as it is said: `12 MB of 269 MB, 4%`, or the bytes alone when the total is not known.
pub fn said(a: Amount) -> String {
    if a.total > 0 {
        format!("{} of {}, {}%", inspect::short_size(a.done), inspect::short_size(a.total), (a.done.min(a.total) as u128 * 100 / a.total as u128))
    } else {
        format!("{}, the server did not say out of how much", inspect::short_size(a.done))
    }
}

/// Fetches every file of a model named as `plan` takes it into the models folder. `going` hears, about every tenth of
/// a second while bytes arrive, how far the whole is in words fit to show and in numbers; it hears once before
/// anything is asked of the server, and once when the total is known. Returns the model's folder and the last amount.
pub fn fetch_model(models: &Path, name: &str, going: &mut dyn FnMut(String, Amount)) -> Result<(PathBuf, Amount)> {
    going("asking the server".into(), Amount::default());
    let (repo, files) = plan(name)?;
    let folder = folder_of(models, &repo);
    // What each file weighs: read off the disk when it is here, else asked of the server. One the server gives no size
    // for leaves the total unknown.
    let mut amount = Amount::default();
    let mut known = true;
    let mut here = Vec::new();
    for file in &files {
        let on_disk = std::fs::metadata(folder.join(file)).ok().filter(|m| m.is_file()).map(|m| m.len());
        here.push(on_disk.is_some());
        match on_disk {
            Some(size) => {
                amount.total += size;
                amount.done += size;
            }
            None => match size_of(&repo, file) {
                0 => known = false,
                size => amount.total += size,
            },
        }
    }
    if !known {
        amount.total = 0;
    }
    going(if amount.total > 0 { said(amount) } else { "starting".into() }, amount);
    let mut last = Instant::now();
    for (file, here) in files.iter().zip(here) {
        if here {
            continue;
        }
        let (before, came) = (amount.done, amount.arrived);
        // The first call says what a download that stopped had left: here, but not arrived this time.
        let mut start: Option<u64> = None;
        let dest = fetch_file(models, &repo, file, &mut |done, total| {
            let start = *start.get_or_insert(done);
            amount.done = before + done;
            amount.arrived = came + done.saturating_sub(start);
            if last.elapsed().as_millis() > 100 || done == total {
                last = Instant::now();
                let leaf = file.rsplit('/').next().unwrap_or(file);
                let text = if amount.total > 0 { said(amount) } else if total > 0 { format!("{leaf} {}%", done * 100 / total) } else { format!("{leaf} {}", inspect::short_size(done)) };
                going(text, amount);
            }
        })?;
        amount.done = before + std::fs::metadata(&dest).map(|m| m.len()).unwrap_or(0);
    }
    Ok((folder, amount))
}

/// What a download gives back as its result, a line of JSON: the model's folder and the last amount.
pub fn fetched(folder: &Path, amount: Amount) -> String {
    serde_json::json!({"folder": folder.to_string_lossy(), "amount": amount}).to_string()
}

/// Reads a download's result back: the folder and the amount. `None` for anything else.
pub fn read_fetched(result: &str) -> Option<(PathBuf, Amount)> {
    let v: serde_json::Value = serde_json::from_str(result).ok()?;
    Some((PathBuf::from(v["folder"].as_str()?), serde_json::from_value(v["amount"].clone()).ok()?))
}
