//! `azCopyOut`: a copy or publish of what other outputs wrote, as an output of the Compute context. Aztek's own.
//!
//! The outputs wired into its `after` are what it copies from: what each wrote the last time it ran, in this session
//! or in the job's run it is a task of. A wait-for passes on what the outputs it waited for wrote, and the files it
//! waited for. `files` names more, from the project's folder, with `*` and `?` in the file's name. Everything goes to
//! `destination` (a folder; empty, `publish/<node>` in the project).
//!
//! With `versioned` on (a publish) each run goes into a new folder, `v001`, `v002` and so on, beside a
//! `manifest.json` that says where each file came from, its size and its SHA-256; nothing already published is
//! written to again. The version is put together under a hidden name and only named `vNNN` once every file is in,
//! so a run that fails or is stopped half way leaves no version. With it off (a copy) the files are put beside
//! what is there, replacing files of the same name, each only once all of them have been copied.
//!
//! What an output wrote is noted when it runs (`note`): in the session, for `outputRun` later in the same scene, and in a
//! job's run folder (`written/<output>/<frames>.json`), for a copy that runs as another task, maybe on another
//! machine.

use crate::pipeline::{self, after_of, cache_file, full_path, int, project_dir, short, string, text, Frames, CACHE_OUT, WAIT_OUT};
use aztek_ops::{fail, CmdResult, CommandError};
use aztek_scene::attr_defs::bool_attr;
use aztek_scene::graph::Graph;
use aztek_scene::plug::{flags, AttrDef, NodeId};
use aztek_scene::session::Session;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// The folder of a job's run that holds what each task wrote.
pub const WRITTEN_DIR: &str = "written";
/// The file in a version's folder that says what was published.
pub const MANIFEST: &str = "manifest.json";

/// The node's own attributes; `after` is added by the caller, as for every output.
pub(crate) fn attrs() -> Vec<AttrDef> {
    vec![
        AttrDef { flags: flags::INPUT | flags::STORABLE | flags::FILE | flags::FILE_AWAITED, ..text("files", "fls", "", "More files to copy besides what the outputs wired into after wrote, separated by ; when several. A path that is not absolute is taken from the project's folder; * and ? in a file's name match any letters and any one letter.") },
        AttrDef { flags: flags::INPUT | flags::STORABLE | flags::FILE | flags::FOLDER, ..text("destination", "dst", "", "The folder copied to. A full path is used as written; a relative path is taken from the project's folder; empty is publish/<node> there.") },
        short(bool_attr("versioned", true, "A publish: each run goes into a new folder in destination, v001, v002 and so on, with a manifest.json, and nothing published before is written to again. Off: the files are put in destination itself, replacing any of the same name."), "ver"),
        short(bool_attr("keepFolders", false, "Keep each file's folders under the project's folder in what is copied; off, every file goes into the one folder by its name. A file from outside the project goes by its name either way."), "kf"),
    ]
}

/// Notes what an output wrote: in the session, and in the run's folder when this is a task of a job's run. `fresh`
/// is true the first time the output runs in a call: what it wrote before is forgotten then, and the other shares
/// of the same call are added to it.
pub(crate) fn note(s: &mut Session, id: NodeId, frames: Option<Frames>, files: &[Value], fresh: bool) {
    let output = s.graph.path(id);
    let written: Vec<String> = files.iter().filter_map(Value::as_str).map(str::to_string).collect();
    let held = s.extras.outputs_written.entry(output.clone()).or_default();
    if fresh {
        held.clear();
    }
    held.extend(written.iter().cloned());
    let Some(run) = pipeline::run_folder(s) else { return };
    let dir = run.join(WRITTEN_DIR).join(file_name(&output));
    let (a, b, by) = frames.unwrap_or((0.0, 0.0, 1.0));
    let path = dir.join(format!("{}_{}_{}.json", pipeline::number_text(a), pipeline::number_text(b), pipeline::number_text(by)));
    let record = json!({"output": output, "frames": [a, b, by], "files": written});
    // Written whole under another name first, so a copy never reads half of it.
    let part = path.with_extension(format!("json.part-{}", std::process::id()));
    let wrote = std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(&part, format!("{record}\n"))).and_then(|()| std::fs::rename(&part, &path));
    if let Err(e) = wrote {
        let _ = std::fs::remove_file(&part);
        log::warn!("{output}: what it wrote could not be noted in {}: {e}", path.display());
    }
}

/// An output's name as a folder name: what a path holds that a folder name cannot is swapped for _.
fn file_name(output: &str) -> String {
    output.chars().map(|c| if c.is_alphanumeric() || "-_.".contains(c) { c } else { '_' }).collect::<String>().trim_matches('.').to_string()
}

/// What an output wrote: in the run's folder when this is a task of a job's run, else in this session's scene. None when it
/// has not run in either.
fn written_by(s: &Session, id: NodeId) -> Option<Vec<String>> {
    let output = s.graph.path(id);
    if let Some(run) = pipeline::run_folder(s) {
        let dir = run.join(WRITTEN_DIR).join(file_name(&output));
        if let Ok(entries) = std::fs::read_dir(&dir) {
            let records: Vec<PathBuf> = entries.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect();
            let mut read: Vec<(f64, Vec<String>)> = Vec::new();
            for r in records {
                let Some(v) = std::fs::read_to_string(&r).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else {
                    log::warn!("{}: not a record of what {output} wrote", r.display());
                    continue;
                };
                let files = v["files"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect();
                read.push((v["frames"][0].as_f64().unwrap_or(0.0), files));
            }
            // In the order of the frames, whatever order the tasks ended in.
            read.sort_by(|a, b| a.0.total_cmp(&b.0));
            return Some(read.into_iter().flat_map(|(_, f)| f).collect());
        }
    }
    s.extras.outputs_written.get(&output).cloned()
}

/// Whether `name` matches `pattern`, where * is any letters and ? any one.
fn matches(pattern: &[char], name: &[char]) -> bool {
    match (pattern.first(), name.first()) {
        (None, None) => true,
        (Some('*'), _) => matches(&pattern[1..], name) || (!name.is_empty() && matches(pattern, &name[1..])),
        (Some('?'), Some(_)) => matches(&pattern[1..], &name[1..]),
        (Some(p), Some(n)) if p == n => matches(&pattern[1..], &name[1..]),
        _ => false,
    }
}

/// The files `files` names, each there: a name with * or ? is every file of its folder it matches, sorted.
fn named_files(s: &mut Session, id: NodeId, name: &str) -> CmdResult<Vec<PathBuf>> {
    let written = string(&s.graph, id, "files");
    let names: Vec<String> = written.split([';', '\n']).map(str::trim).filter(|f| !f.is_empty()).map(str::to_string).collect();
    if names.is_empty() {
        return Ok(Vec::new());
    }
    let project = project_dir(s, "");
    let mut out = Vec::new();
    for n in names {
        let path = if full_path(&n) { PathBuf::from(&n) } else { project.join(&n) };
        let leaf = path.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
        if !leaf.contains(['*', '?']) {
            if !path.is_file() {
                fail!("{name}: there is no {}", slashed(&path));
            }
            out.push(path);
            continue;
        }
        let folder = path.parent().map(Path::to_path_buf).unwrap_or_default();
        let pattern: Vec<char> = leaf.chars().collect();
        let mut found: Vec<PathBuf> = std::fs::read_dir(&folder)
            .map(|r| r.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_file() && p.file_name().is_some_and(|f| matches(&pattern, &f.to_string_lossy().chars().collect::<Vec<_>>()))).collect())
            .unwrap_or_default();
        if found.is_empty() {
            fail!("{name}: nothing matches {}", slashed(&path));
        }
        found.sort();
        out.extend(found);
    }
    Ok(out)
}

/// Every output a copy waits for, straight or through others, nearest first: what runs before it when it is run with
/// what it copies.
pub(crate) fn upstream(g: &Graph, id: NodeId) -> Vec<NodeId> {
    let mut out: Vec<NodeId> = Vec::new();
    let mut at = 0;
    let mut todo = after_of(g, id);
    while at < todo.len() {
        let n = todo[at];
        at += 1;
        if n == id || out.contains(&n) {
            continue;
        }
        out.push(n);
        todo.extend(after_of(g, n));
    }
    out
}

/// What the outputs wired into a copy's after wrote, through any wait-for on the way, each once.
fn sources(s: &mut Session, id: NodeId, name: &str) -> CmdResult<Vec<PathBuf>> {
    let mut seen = vec![id];
    let mut out: Vec<PathBuf> = Vec::new();
    let mut todo: Vec<NodeId> = after_of(&s.graph, id);
    todo.reverse();
    while let Some(dep) = todo.pop() {
        if seen.contains(&dep) {
            continue;
        }
        seen.push(dep);
        let ty = s.graph.node(dep).map(|n| n.ty().name.clone()).unwrap_or_default();
        let dep_name = s.graph.path(dep);
        if ty == WAIT_OUT {
            // What it waited for: its files, then what its own outputs wrote.
            out.extend(pipeline::wait_files(s, dep).into_iter().filter(|f| f.is_file()));
            let mut more = after_of(&s.graph, dep);
            more.reverse();
            todo.extend(more);
            continue;
        }
        match written_by(s, dep) {
            Some(files) => out.extend(files.into_iter().map(PathBuf::from)),
            None if ty == CACHE_OUT && cache_file(s, dep).is_file() => out.push(cache_file(s, dep)),
            None => fail!("{name}: {dep_name} has not run here yet, so what it wrote is not known: run them together (outputRun {dep_name} {name}), in a job, or name its files in {name}.files"),
        }
    }
    let mut unique = Vec::new();
    for f in out {
        if !unique.contains(&f) {
            unique.push(f);
        }
    }
    Ok(unique)
}

fn slashed(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

/// The folder a copy writes into: `destination`, or publish/<node> in the project.
pub(crate) fn destination(s: &mut Session, id: NodeId) -> PathBuf {
    let written = string(&s.graph, id, "destination").trim().to_string();
    if written.is_empty() {
        let leaf = s.graph.node(id).map(|n| n.name().to_string()).unwrap_or_default();
        project_dir(s, "publish").join(file_name(&leaf))
    } else if full_path(&written) {
        PathBuf::from(written)
    } else {
        project_dir(s, "").join(written)
    }
}

/// The versions already in a destination: the numbers of its `vNNN` folders.
fn versions(dest: &Path) -> Vec<u32> {
    let mut found: Vec<u32> = std::fs::read_dir(dest)
        .map(|r| r.filter_map(|e| e.ok()).filter(|e| e.path().is_dir()).filter_map(|e| e.file_name().to_str().and_then(|n| n.strip_prefix('v')).filter(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit())).and_then(|d| d.parse().ok())).collect())
        .unwrap_or_default();
    found.sort_unstable();
    found
}

/// The version a run started now would write, as a folder name.
pub(crate) fn next_version(dest: &Path) -> String {
    format!("v{:03}", versions(dest).last().map_or(1, |v| v + 1))
}

/// Where each file goes under the folder copied to: by its name, or with keepFolders by its path under the project.
/// Two files that would land on the same name are an error that names both.
fn placed(files: &[PathBuf], project: &Path, keep: bool, name: &str) -> CmdResult<Vec<(PathBuf, PathBuf)>> {
    let mut out: Vec<(PathBuf, PathBuf)> = Vec::new();
    for f in files {
        let rel = match (keep, f.strip_prefix(project)) {
            (true, Ok(r)) if !r.as_os_str().is_empty() => r.to_path_buf(),
            _ => PathBuf::from(f.file_name().unwrap_or_default()),
        };
        if let Some((other, _)) = out.iter().find(|(_, r)| *r == rel) {
            fail!("{name}: {} and {} would both be copied to {}", slashed(other), slashed(f), slashed(&rel));
        }
        out.push((f.clone(), rel));
    }
    Ok(out)
}

fn sha256_of(path: &Path) -> std::io::Result<String> {
    use sha2::Digest;
    use std::io::Read;
    let mut f = std::fs::File::open(path)?;
    let mut h = sha2::Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Runs a copy: what its outputs wrote and the files it names go to its destination. Returns the files written.
pub(crate) fn run(s: &mut Session, id: NodeId) -> CmdResult<Vec<Value>> {
    let name = s.graph.path(id);
    let mut files = sources(s, id, &name)?;
    for f in named_files(s, id, &name)? {
        if !files.contains(&f) {
            files.push(f);
        }
    }
    if files.is_empty() {
        fail!("{name}: there is nothing to copy: wire outputs into its after, or name files in its files");
    }
    for f in &files {
        if !f.is_file() {
            fail!("{name}: {} is not there to copy", slashed(f));
        }
    }
    let project = project_dir(s, "");
    let project = std::fs::canonicalize(&project).unwrap_or(project);
    let files: Vec<PathBuf> = files.into_iter().map(|f| std::fs::canonicalize(&f).unwrap_or(f)).collect();
    let keep = int(&s.graph, id, "keepFolders") != 0;
    let to = placed(&files, &project, keep, &name)?;
    let dest = destination(s, id);
    std::fs::create_dir_all(&dest).map_err(|e| CommandError::new(format!("{name}: {}: {e}", slashed(&dest))))?;
    let dest = std::fs::canonicalize(&dest).unwrap_or(dest);
    if int(&s.graph, id, "versioned") != 0 {
        publish(s, &name, &dest, &to)
    } else {
        copy_beside(&name, &dest, &to)
    }
}

/// How long a hidden folder or file of an earlier run has to have been still before it is taken as left behind.
const LEFT_BEHIND: std::time::Duration = std::time::Duration::from_secs(600);

/// The newest time anything in a folder was written, the folder's own included.
fn last_written(dir: &Path) -> Option<std::time::SystemTime> {
    let mut newest = std::fs::metadata(dir).and_then(|m| m.modified()).ok()?;
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        let t = if p.is_dir() { last_written(&p) } else { e.metadata().and_then(|m| m.modified()).ok() };
        if let Some(t) = t {
            newest = newest.max(t);
        }
    }
    Some(newest)
}

/// Removes what earlier runs left half made in `dest` under names that start with `prefix`: a run that was ended half
/// way (a task stopped, the program killed) cannot remove its own hidden folder or file. One is taken as left behind
/// when the process that made it is not running on this machine and nothing in it has been written for ten minutes,
/// so a copy going on from another machine into the same folder is left alone.
pub(crate) fn clear_left_behind(dest: &Path, prefix: &str) {
    for e in std::fs::read_dir(dest).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let Some(pid) = name.strip_prefix(prefix) else { continue };
        let running = pid.parse::<u32>().is_ok_and(|p| p == std::process::id() || (Path::new("/proc").is_dir() && Path::new("/proc").join(p.to_string()).exists()));
        let still = last_written(&e.path()).and_then(|t| t.elapsed().ok()).is_some_and(|d| d >= LEFT_BEHIND);
        if !running && still {
            let removed = if e.path().is_dir() { std::fs::remove_dir_all(e.path()) } else { std::fs::remove_file(e.path()) };
            match removed {
                Ok(()) => aztek_scene::sys_misc::print(format!("// {}: removed what a run ended half way left //", slashed(&e.path()))),
                Err(err) => log::warn!("{}: {err}", slashed(&e.path())),
            }
        }
    }
}

/// A publish: every file into a new version's folder, named only once all are in.
fn publish(s: &Session, name: &str, dest: &Path, to: &[(PathBuf, PathBuf)]) -> CmdResult<Vec<Value>> {
    clear_left_behind(dest, &format!(".{}.part-", file_name(name)));
    let part = dest.join(format!(".{}.part-{}", file_name(name), std::process::id()));
    let _ = std::fs::remove_dir_all(&part);
    let worded = |e: String| CommandError::new(format!("{name}: {e}"));
    let filled = (|| -> Result<Vec<Value>, String> {
        let mut listed = Vec::new();
        for (from, rel) in to {
            let target = part.join(rel);
            if let Some(d) = target.parent() {
                std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", slashed(d)))?;
            }
            let bytes = std::fs::copy(from, &target).map_err(|e| format!("{} to {}: {e}", slashed(from), slashed(&target)))?;
            let sha = sha256_of(&target).map_err(|e| format!("{}: {e}", slashed(&target)))?;
            listed.push(json!({"source": slashed(from), "file": slashed(rel), "bytes": bytes, "sha256": sha}));
        }
        Ok(listed)
    })();
    let listed = match filled {
        Ok(l) => l,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&part);
            return Err(worded(e));
        }
    };
    // The next free number; another run that took it first moves this one on.
    for _ in 0..1000 {
        let version = next_version(dest);
        let manifest = json!({
            "output": name,
            "version": version,
            "published": pipeline::time_now().1,
            "scene": s.scene_path.clone().unwrap_or_default().replace('\\', "/"),
            "files": listed,
        });
        let written = std::fs::write(part.join(MANIFEST), format!("{}\n", serde_json::to_string_pretty(&manifest).unwrap_or_default()));
        if let Err(e) = written {
            let _ = std::fs::remove_dir_all(&part);
            return Err(worded(format!("{}: {e}", slashed(&part.join(MANIFEST)))));
        }
        let final_dir = dest.join(&version);
        if final_dir.exists() {
            continue;
        }
        match std::fs::rename(&part, &final_dir) {
            Ok(()) => return Ok(to.iter().map(|(_, rel)| json!(slashed(&final_dir.join(rel)))).collect()),
            Err(_) if final_dir.exists() => continue,
            Err(e) => {
                let _ = std::fs::remove_dir_all(&part);
                return Err(worded(format!("{}: {e}", slashed(&final_dir))));
            }
        }
    }
    let _ = std::fs::remove_dir_all(&part);
    Err(worded(format!("no free version number in {}", slashed(dest))))
}

/// A plain copy: each file copied beside its place under another name, then all put in place.
fn copy_beside(name: &str, dest: &Path, to: &[(PathBuf, PathBuf)]) -> CmdResult<Vec<Value>> {
    let mut parts: Vec<(PathBuf, PathBuf)> = Vec::new();
    let undo = |parts: &[(PathBuf, PathBuf)]| {
        for (p, _) in parts {
            let _ = std::fs::remove_file(p);
        }
    };
    for (from, rel) in to {
        let target = dest.join(rel);
        if std::fs::canonicalize(&target).is_ok_and(|t| t == *from) {
            undo(&parts);
            fail!("{name}: {} is already where it would be copied to", slashed(from));
        }
        if target.is_dir() {
            undo(&parts);
            fail!("{name}: {} is a folder: {} cannot be copied over it", slashed(&target), slashed(from));
        }
        if let Some(d) = target.parent() {
            if let Err(e) = std::fs::create_dir_all(d) {
                undo(&parts);
                fail!("{name}: {}: {e}", slashed(d));
            }
        }
        let leaf = target.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
        if let Some(d) = target.parent() {
            clear_left_behind(d, &format!(".{leaf}.part-"));
        }
        let part = target.with_file_name(format!(".{leaf}.part-{}", std::process::id()));
        if let Err(e) = std::fs::copy(from, &part) {
            let _ = std::fs::remove_file(&part);
            undo(&parts);
            fail!("{name}: {} to {}: {e}", slashed(from), slashed(&target));
        }
        parts.push((part, target));
    }
    let mut out = Vec::new();
    for (i, (part, target)) in parts.iter().enumerate() {
        if let Err(e) = std::fs::rename(part, target) {
            undo(&parts[i..]);
            fail!("{name}: {}: {e}", slashed(target));
        }
        out.push(json!(slashed(target)));
    }
    Ok(out)
}

/// The line under the node in the Context View: what it copies from, and where to, as written.
pub(crate) fn summary(g: &Graph, id: NodeId) -> String {
    let outputs = after_of(g, id).len();
    let files = string(g, id, "files").split([';', '\n']).filter(|f| !f.trim().is_empty()).count();
    let plural = |n: usize, word: &str| format!("{n} {word}{}", if n == 1 { "" } else { "s" });
    let what = match (outputs, files) {
        (0, 0) => return "copies nothing yet".into(),
        (o, 0) => plural(o, "output"),
        (0, f) => plural(f, "file"),
        (o, f) => format!("{}, {}", plural(o, "output"), plural(f, "file")),
    };
    let mut dest = string(g, id, "destination").trim().replace('\\', "/");
    if dest.is_empty() {
        dest = format!("publish/{}", file_name(g.node(id).map(|n| n.name()).unwrap_or("")));
    }
    if int(g, id, "versioned") != 0 {
        format!("publishes {what} to {dest}")
    } else {
        format!("copies {what} to {dest}")
    }
}
