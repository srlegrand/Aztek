//! How a path attribute is browsed for. A file a node writes is one to save: any name is taken and the dialog
//! starts in the folder the file would go to. A file a node reads stays one to open. The attribute's definition
//! says which, and `fileBrowse` says where to start.

use aztek_host::{default_project, file_browse, query, Core};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

/// The tests move the user folder through the environment, which the whole program shares: one at a time.
static ONE: Mutex<()> = Mutex::new(());

struct Home {
    dir: PathBuf,
    _held: MutexGuard<'static, ()>,
}

impl Drop for Home {
    fn drop(&mut self) {
        std::env::remove_var("MAYA_PROJECTS_DIR");
        std::env::remove_var("MAYA_PROJECT");
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// An empty folder that holds the projects for the length of a test.
fn home(name: &str) -> Home {
    let held = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let dir = std::env::temp_dir().join(format!("aztek-file-browse-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::env::remove_var("MAYA_PROJECT");
    std::env::set_var("MAYA_PROJECTS_DIR", dir.join("projects"));
    Home { dir, _held: held }
}

fn slashed(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

/// A session started as the application starts one, with one of each node that names a file.
fn started() -> Core {
    let mut c = Core::new();
    default_project::start(&mut c.s).unwrap();
    for (name, ty) in [("bricks", "azInfer"), ("model", "azModel"), ("cache", "azCacheOut"), ("wait", "azWaitOut"), ("script", "azScriptOut"), ("tex", "file")] {
        c.mel_checked(&format!("createNode -n {name} {ty};")).unwrap();
    }
    c
}

/// What the Attribute Editor is told of one attribute.
fn row(c: &Core, node: &str, attr: &str) -> Value {
    let ae = query::attribute_editor(c, node);
    for tab in ae["tabs"].as_array().unwrap() {
        if let Some(a) = tab["attrs"].as_array().unwrap().iter().find(|a| a["attr"] == attr) {
            return a.clone();
        }
    }
    panic!("no {attr} in the Attribute Editor of {node}")
}

#[test]
fn the_definition_says_whether_a_file_is_written_or_read() {
    let _h = home("modes");
    let c = started();
    // Written by the node: a file to save.
    assert_eq!(row(&c, "bricks", "outputFile")["fileMode"], "save");
    assert_eq!(row(&c, "cache", "file")["fileMode"], "save");
    // Waited for: read, but it need not be there yet.
    assert_eq!(row(&c, "wait", "files")["fileMode"], "any");
    // Read: a file to open, as before.
    assert_eq!(row(&c, "model", "file")["fileMode"], "open");
    assert_eq!(row(&c, "script", "file")["fileMode"], "open");
    assert_eq!(row(&c, "tex", "fileTextureName")["fileMode"], "open");
    // Every one of them is still a file to the editors and to attributeQuery.
    for (node, attr) in [("bricks", "outputFile"), ("cache", "file"), ("wait", "files"), ("model", "file"), ("script", "file")] {
        assert_eq!(row(&c, node, attr)["file"], true, "{node}.{attr}");
    }
    // Not a path: no mode.
    assert_eq!(row(&c, "bricks", "prompt")["fileMode"], "");
    assert_eq!(file_browse::mode(0), "");
}

#[test]
fn a_picture_not_yet_written_is_browsed_for_where_it_would_go() {
    let h = home("picture");
    let images = h.dir.join("projects/default/images");
    let mut c = started();
    // Nothing written: images/ml/<node>.png, and ml is not there yet, so the dialog starts in images.
    let b = file_browse::browse(&mut c, "bricks.outputFile");
    assert_eq!(b["mode"], "save");
    assert_eq!(b["folder"], slashed(&images));
    assert_eq!(b["name"], "bricks.png");
    assert_eq!(b["suffix"], "png");
    assert!(b["filter"].as_str().unwrap().contains("*.png") && b["filter"].as_str().unwrap().contains("*.jpg"), "{b}");
    // Once ml is there the dialog starts in it.
    std::fs::create_dir_all(images.join("ml")).unwrap();
    assert_eq!(file_browse::browse(&mut c, "bricks.outputFile")["folder"], slashed(&images.join("ml")));
    // A bare name, the file not there: the project's images folder and the name, to accept as it is.
    c.mel_checked("setAttr -type \"string\" bricks.outputFile \"bricks.png\";").unwrap();
    let b = file_browse::browse(&mut c, "bricks.outputFile");
    assert!(!images.join("bricks.png").exists());
    assert_eq!((b["folder"].as_str().unwrap(), b["name"].as_str().unwrap()), (slashed(&images).as_str(), "bricks.png"));
    // A full path in a folder that is not there: the nearest folder above it that is.
    let far = h.dir.join("not/there/yet/wall.jpg");
    c.mel_checked(&format!("setAttr -type \"string\" bricks.outputFile \"{}\";", slashed(&far))).unwrap();
    let b = file_browse::browse(&mut c, "bricks.outputFile");
    assert_eq!((b["folder"].as_str().unwrap(), b["name"].as_str().unwrap()), (slashed(&h.dir).as_str(), "wall.jpg"));
    // A folder written where a file is wanted: start in it, with no name.
    c.mel_checked(&format!("setAttr -type \"string\" bricks.outputFile \"{}/\";", slashed(&images))).unwrap();
    let b = file_browse::browse(&mut c, "bricks.outputFile");
    assert_eq!((b["folder"].as_str().unwrap(), b["name"].as_str().unwrap()), (slashed(&images).as_str(), ""));
}

#[test]
fn the_project_rule_and_an_opened_project_say_where_a_picture_starts() {
    let h = home("rule");
    let mut c = started();
    let project = h.dir.join("show");
    std::fs::create_dir_all(project.join("renders")).unwrap();
    c.mel_checked(&format!("workspace -openWorkspace \"{}\"; workspace -fileRule \"images\" \"renders\";", slashed(&project))).unwrap();
    c.mel_checked("setAttr -type \"string\" bricks.outputFile \"wall.png\";").unwrap();
    let b = file_browse::browse(&mut c, "bricks.outputFile");
    assert_eq!((b["folder"].as_str().unwrap(), b["name"].as_str().unwrap()), (slashed(&project.join("renders")).as_str(), "wall.png"));
    // The path the dialog gives is set as it is, and is then where the picture goes.
    let chosen = slashed(&project.join("renders/other.png"));
    c.mel_checked(&format!("setAttr -type \"string\" bricks.outputFile \"{chosen}\";")).unwrap();
    assert_eq!(c.mel_checked("mlRun -outputPath bricks").unwrap(), chosen.as_str());
}

#[test]
fn a_cache_is_browsed_for_in_the_cache_folder_in_its_format() {
    let h = home("cache");
    let cache = h.dir.join("projects/default/cache");
    let mut c = started();
    let b = file_browse::browse(&mut c, "cache.file");
    assert_eq!(b["mode"], "save");
    assert_eq!((b["folder"].as_str().unwrap(), b["name"].as_str().unwrap(), b["suffix"].as_str().unwrap()), (slashed(&cache).as_str(), "cache.abc", "abc"));
    assert!(b["filter"].as_str().unwrap().starts_with("Alembic (*.abc)"), "{b}");
    c.mel_checked("setAttr cache.format 1; setAttr -type \"string\" cache.file \"shots/run.usd\";").unwrap();
    let b = file_browse::browse(&mut c, "cache.file");
    // shots is not there: the cache folder, which is.
    assert_eq!((b["folder"].as_str().unwrap(), b["name"].as_str().unwrap(), b["suffix"].as_str().unwrap()), (slashed(&cache).as_str(), "run.usd", "usd"));
    assert!(b["filter"].as_str().unwrap().starts_with("USD ("), "{b}");
}

#[test]
fn files_read_start_in_the_project_and_keep_the_open_dialog() {
    let h = home("read");
    let project = h.dir.join("projects/default");
    let mut c = started();
    // A wait-for: any name, from the project's folder; the first of several says where.
    let b = file_browse::browse(&mut c, "wait.files");
    assert_eq!((b["mode"].as_str().unwrap(), b["folder"].as_str().unwrap(), b["name"].as_str().unwrap()), ("any", slashed(&project).as_str(), ""));
    c.mel_checked("setAttr -type \"string\" wait.files \" data/first.txt ; /nowhere/second.txt\";").unwrap();
    let b = file_browse::browse(&mut c, "wait.files");
    assert_eq!((b["folder"].as_str().unwrap(), b["name"].as_str().unwrap()), (slashed(&project.join("data")).as_str(), "first.txt"));
    // A script and a model are opened.
    let b = file_browse::browse(&mut c, "script.file");
    assert_eq!((b["mode"].as_str().unwrap(), b["folder"].as_str().unwrap()), ("open", slashed(&project).as_str()));
    assert!(b["filter"].as_str().unwrap().contains("*.mel *.py"), "{b}");
    let b = file_browse::browse(&mut c, "model.file");
    assert_eq!(b["mode"], "open");
    assert!(b["filter"].as_str().unwrap().contains("*.safetensors"), "{b}");
    // The reference's own nodes: Aztek names no folder, so the editor starts where the written path points, as before.
    let b = file_browse::browse(&mut c, "tex.fileTextureName");
    assert_eq!((b["mode"].as_str().unwrap(), b["folder"].as_str().unwrap(), b["filter"].as_str().unwrap()), ("open", "", ""));
}

#[test]
fn asked_the_wrong_way_it_answers_nothing_and_changes_nothing() {
    let h = home("wrong");
    let project = h.dir.join("projects/default");
    let mut c = started();
    for plug in ["", ".", "bricks", "bricks.", ".outputFile", "nobody.outputFile", "bricks.nothing", "bricks.prompt", "bricks.steps", "bricks.outputFile.more", "bricks.outputFile[3]"] {
        let b = file_browse::browse(&mut c, plug);
        assert!(b.is_null() || b["mode"] == "save", "{plug}: {b}");
    }
    assert!(file_browse::browse(&mut c, "bricks.prompt").is_null());
    // Only spaces, a very long name and a name of odd characters: an answer, and no folder that is not there.
    let long = "x/".repeat(200_000);
    for written in ["   ", long.as_str(), "..", "../../../../../../../../..", "a\\b\\c.png", "?*<>|.png", "\u{e9}t\u{e9}/mur.png"] {
        let quoted = written.replace('\\', "\\\\");
        c.mel_checked(&format!("setAttr -type \"string\" bricks.outputFile \"{quoted}\";")).unwrap();
        let b = file_browse::browse(&mut c, "bricks.outputFile");
        let folder = b["folder"].as_str().unwrap();
        assert!(folder.is_empty() || Path::new(folder).is_dir(), "{}: {b}", &written[..written.len().min(20)]);
    }
    // Asking changes nothing in the scene: the value is as written and there is nothing more to undo.
    c.mel_checked("setAttr -type \"string\" bricks.outputFile \"kept.png\";").unwrap();
    file_browse::browse(&mut c, "bricks.outputFile");
    file_browse::browse(&mut c, "cache.file");
    assert_eq!(c.mel_checked("getAttr bricks.outputFile").unwrap(), "kept.png");
    c.mel_checked("undo;").unwrap();
    assert_eq!(c.mel_checked("getAttr bricks.outputFile").unwrap(), "\u{e9}t\u{e9}/mur.png", "one undo takes back the setAttr, so the questions left nothing to undo");
    c.mel_checked("redo;").unwrap();
    // The node deleted between the click and the question.
    c.mel_checked("delete bricks;").unwrap();
    assert!(file_browse::browse(&mut c, "bricks.outputFile").is_null());
    // The default project deleted meanwhile: it is made again, so the dialog has a folder to start in.
    std::fs::remove_dir_all(&project).unwrap();
    let b = file_browse::browse(&mut c, "cache.file");
    assert_eq!(b["folder"], slashed(&project.join("cache")));
    // No project folder can be made (a file stands where the projects go): still an answer.
    std::fs::remove_dir_all(h.dir.join("projects")).unwrap();
    std::fs::write(h.dir.join("projects"), "in the way").unwrap();
    let b = file_browse::browse(&mut c, "cache.file");
    assert_eq!(b["mode"], "save");
    let folder = b["folder"].as_str().unwrap();
    assert!(folder.is_empty() || Path::new(folder).is_dir(), "{b}");
    std::fs::remove_file(h.dir.join("projects")).unwrap();
}
