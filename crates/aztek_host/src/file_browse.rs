//! How the editors browse for the file a path attribute names. A file a node reads is one to open; a file a node
//! writes need not be there yet, so it is browsed for as a file to save: any name is taken, and the dialog starts in
//! the folder the file would go to. The attribute's definition says which it is (`flags::FILE_WRITTEN`,
//! `flags::FILE_AWAITED`); this says where to start and what to offer.

use crate::pipeline::{cache_file, full_path, int, project_dir, project_rule_dir, string, CACHE_OUT, COPY_OUT, PLAYBLAST_OUT, SCRIPT_OUT, USD_OUT, WAIT_OUT};
use crate::Core;
use aztek_scene::plug::{flags, PlugType};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// How an attribute with these flags is browsed for: `folder` for a folder, `save` for a file its node writes, `any`
/// for a file its node reads that need not be there yet, `open` for any other file, and nothing for an attribute that
/// holds no path.
pub fn mode(f: u32) -> &'static str {
    if f & flags::FILE == 0 {
        ""
    } else if f & flags::FOLDER != 0 {
        "folder"
    } else if f & flags::FILE_WRITTEN != 0 {
        "save"
    } else if f & flags::FILE_AWAITED != 0 {
        "any"
    } else {
        "open"
    }
}

/// The folder a dialog can start in: the path's own when it is there, or the nearest folder above it that is.
fn standing(p: &Path) -> Option<PathBuf> {
    p.ancestors().find(|a| !a.as_os_str().is_empty() && a.is_dir()).map(Path::to_path_buf)
}

/// The project's folder for a kind of file is made when a file of that kind is browsed for, as a run makes it, so
/// the dialog starts there and not a folder above. A folder that cannot be made is left: the dialog starts above it.
fn made(folder: &Path) {
    if !folder.is_dir() {
        if let Err(e) = std::fs::create_dir_all(folder) {
            log::warn!("{}: {e}", folder.display());
        }
    }
}

/// What the browse button beside `node.attr` opens: `mode` (see [`mode`]), the `folder` to start in, the `name` to
/// offer, the `filter` of the dialog and the `suffix` a name typed with none is given. Null when the plug is not
/// there or holds no path. The folder is empty where Aztek has no rule for it (the reference's own nodes): the
/// editor then starts where the written path points, as before.
pub fn browse(core: &mut Core, plug: &str) -> Value {
    let s = &mut core.s;
    let Ok(p) = s.graph.plug(plug) else { return Value::Null };
    let Some(n) = s.graph.node(p.node) else { return Value::Null };
    let ty = n.type_arc().clone();
    let Some(a) = usize::try_from(p.attr).ok().and_then(|i| ty.attrs.get(i)) else { return Value::Null };
    if a.ty != PlugType::String || a.flags & flags::FILE == 0 {
        return Value::Null;
    }
    let mode = mode(a.flags);
    let (attr, id) = (a.name.clone(), p.node);
    let written = string(&s.graph, id, &attr).trim().replace('\\', "/");
    // A wait-for names several files: the first says where to look.
    let first = written.split([';', '\n']).map(str::trim).find(|f| !f.is_empty()).unwrap_or("").to_string();
    let all = "All Files (*)";
    let (file, filter, suffix): (Option<PathBuf>, String, &str) = match (ty.name.as_str(), attr.as_str()) {
        (crate::ml::INFER, "outputFile") => {
            made(&project_rule_dir(s, "images", "images"));
            (Some(crate::ml::picture_file(s, id)), format!("Pictures (*.png *.jpg *.jpeg);;{all}"), "png")
        }
        (CACHE_OUT, "file") => {
            made(&project_dir(s, "cache"));
            let file = Some(cache_file(s, id));
            if int(&s.graph, id, "format") == 1 {
                (file, format!("USD (*.usd *.usda *.usdc);;{all}"), "usd")
            } else {
                (file, format!("Alembic (*.abc);;{all}"), "abc")
            }
        }
        (USD_OUT, "file") => {
            let file = crate::usd_out::usd_file(s, id);
            if let Some(dir) = file.parent() {
                made(dir);
            }
            (Some(file), format!("USD (*.usd *.usda *.usdc *.usdz);;{all}"), "usd")
        }
        (PLAYBLAST_OUT, "file") => {
            // An image sequence is named without its frame and ending; a movie has its ending.
            let base = crate::playblast_out::base(s, id);
            if let Some(dir) = base.parent() {
                made(dir);
            }
            if int(&s.graph, id, "format") == 1 {
                (Some(base), format!("Movies (*.mov *.mp4 *.avi);;{all}"), "mov")
            } else {
                (Some(base), all.to_string(), "")
            }
        }
        (COPY_OUT, "destination") => {
            // The folder copied to is made when it is browsed for, as a run makes it, so the dialog starts in it.
            let dest = crate::copy_out::destination(s, id);
            made(&dest);
            (Some(dest), String::new(), "")
        }
        (t, _) if t.starts_with("az") => {
            // Aztek's own nodes take a path that is not a full one from the project's folder.
            let project = project_dir(s, "");
            let file = if first.is_empty() {
                project
            } else if full_path(&first) {
                PathBuf::from(&first)
            } else {
                project.join(&first)
            };
            let filter = match (t, attr.as_str()) {
                (crate::ml::MODEL, "file") => format!("Models (*.safetensors *.gguf);;{all}"),
                (SCRIPT_OUT, "file") => format!("Scripts (*.mel *.py);;{all}"),
                (WAIT_OUT, _) => all.to_string(),
                _ => all.to_string(),
            };
            (Some(file), filter, "")
        }
        _ => (None, String::new(), ""),
    };
    let (mut folder, mut name) = (String::new(), String::new());
    if let Some(file) = file {
        // A path that is a folder (the project with nothing written, a path ending in a slash) is where to start.
        let is_folder = mode == "folder" || file.is_dir() || written.ends_with('/');
        let above = if is_folder { Some(file.as_path()) } else { file.parent() };
        folder = above.and_then(standing).map(|d| d.to_string_lossy().replace('\\', "/")).unwrap_or_default();
        // No slash at the end, the root's own apart.
        if folder.len() > 1 && folder.ends_with('/') && !folder.ends_with(":/") {
            folder.pop();
        }
        if !is_folder {
            name = file.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
        }
    }
    json!({"mode": mode, "folder": folder, "name": name, "filter": filter, "suffix": suffix})
}
