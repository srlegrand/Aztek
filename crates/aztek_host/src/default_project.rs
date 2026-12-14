//! The default project: `projects/default` in the user folder, as the reference keeps one. It is the project until
//! another is opened, so there is always a project and nothing a node writes by a bare name lands in the folder the
//! program is installed in or was started from.
//!
//! The folder is made, with the reference's primary folders and a `workspace.mel` naming them, whenever it is not
//! there: at every start, and again when something is about to be written under it and it was deleted meanwhile.

use std::path::{Path, PathBuf};

use aztek_scene::Session;

/// The primary file rules and the folder each names, as the reference's default project has them.
pub const RULES: [(&str, &str); 14] = [
    ("scene", "scenes"),
    ("templates", "assets"),
    ("images", "images"),
    ("sourceImages", "sourceimages"),
    ("renderData", "renderData"),
    ("clips", "clips"),
    ("sound", "sound"),
    ("scripts", "scripts"),
    ("diskCache", "data"),
    ("movie", "movies"),
    ("translatorData", "data"),
    ("timeEditor", "Time Editor"),
    ("autoSave", "autosave"),
    ("sceneAssembly", "sceneAssembly"),
];

/// Where the default project is: `default` in the folder `internalVar -userWorkspaceDir` answers.
pub fn dir() -> PathBuf {
    crate::user_folder::projects_dir().join("default")
}

/// Makes what is missing of a default project at `root`: the folder, the primary folders and `workspace.mel`. What
/// is there is left as it is, a `workspace.mel` the user changed included.
pub fn make(root: &Path) -> Result<(), String> {
    let said = |p: &Path, e: std::io::Error| format!("the default project could not be made: {}: {e}", p.display());
    std::fs::create_dir_all(root).map_err(|e| said(root, e))?;
    for (_, folder) in RULES {
        let sub = root.join(folder);
        if !sub.is_dir() {
            std::fs::create_dir_all(&sub).map_err(|e| said(&sub, e))?;
        }
    }
    let file = root.join("workspace.mel");
    if !file.exists() {
        let mut text = String::from("//Aztek project definition file\n");
        for (rule, folder) in RULES {
            text.push_str(&format!("workspace -fr \"{rule}\" \"{folder}\";\n"));
        }
        // Written beside and renamed, so a start that is ended half way leaves no half file.
        let part = root.join("workspace.mel.part");
        std::fs::write(&part, text).and_then(|_| std::fs::rename(&part, &file)).map_err(|e| said(&file, e))?;
    }
    Ok(())
}

/// At start: makes the default project when it is not there and names it to the session, where it is the project
/// until another is opened. An error is what could not be made; the project is named all the same, so the next
/// thing written under it says plainly where it could not write.
pub fn start(s: &mut Session) -> Result<(), String> {
    let root = dir();
    let made = make(&root);
    s.extras.workspace.set_default_root(&root.to_string_lossy());
    made
}

/// Before something is written under the project: when the default project is the one in force and it, or part of
/// it, was deleted since the start, it is made again.
pub fn ensure(s: &mut Session) -> Result<(), String> {
    if !s.extras.workspace.is_default() {
        return Ok(());
    }
    let root = PathBuf::from(s.extras.workspace.root());
    let whole = root.join("workspace.mel").is_file() && RULES.iter().all(|(_, folder)| root.join(folder).is_dir());
    if whole {
        return Ok(());
    }
    make(&root)?;
    // The rules are read again: with the file gone, a script may have asked for them and found none.
    let again = root.to_string_lossy().into_owned();
    s.extras.workspace.set_default_root(&again);
    Ok(())
}
