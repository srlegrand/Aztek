//! Fetching a model's files from huggingface.co into a folder. A download that stops part way picks up where it left
//! off the next time.

use crate::Result;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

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
        Err(e) => return Err(format!("{url}: {e}")),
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
