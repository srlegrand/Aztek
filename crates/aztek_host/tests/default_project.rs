//! There is always a project. With none opened it is the default one, `projects/default` in the user folder, which
//! is made whenever it is not there; and what a node writes by a bare name goes under the project, never into the
//! folder the program was started from.
//!
//! No model is fetched or run: where a picture would go is asked with `mlRun -outputPath`.

use aztek_host::{default_project, Core};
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
    let dir = std::env::temp_dir().join(format!("aztek-default-project-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::env::remove_var("MAYA_PROJECT");
    std::env::set_var("MAYA_PROJECTS_DIR", dir.join("projects"));
    Home { dir, _held: held }
}

fn slashed(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

fn text(c: &mut Core, mel: &str) -> String {
    c.mel_checked(mel).unwrap().as_str().unwrap_or("").to_string()
}

/// A session started as the application starts one, with a node that would paint a picture.
fn started() -> Core {
    let mut c = Core::new();
    default_project::start(&mut c.s).unwrap();
    c.mel_checked("createNode -n bricks azInfer;").unwrap();
    c
}

#[test]
fn a_fresh_start_has_the_default_project() {
    let h = home("fresh");
    let root = h.dir.join("projects").join("default");
    assert_eq!(default_project::dir(), root);
    let mut c = started();
    assert_eq!(text(&mut c, "workspace -q -rd"), format!("{}/", slashed(&root)));
    // The reference's primary folders and the rules that name them.
    for folder in ["scenes", "images", "sourceimages", "assets", "renderData", "clips", "sound", "scripts", "data", "movies", "Time Editor", "autosave", "sceneAssembly"] {
        assert!(root.join(folder).is_dir(), "{folder} was not made");
    }
    assert!(root.join("workspace.mel").is_file());
    assert_eq!(text(&mut c, "workspace -q -fre \"images\""), "images");
    assert_eq!(text(&mut c, "workspace -q -fre \"sourceImages\""), "sourceimages");
    assert_eq!(text(&mut c, "workspace -q -fre \"scene\""), "scenes");
    // A new scene keeps the project.
    c.mel_checked("file -f -new;").unwrap();
    assert_eq!(text(&mut c, "workspace -q -rd"), format!("{}/", slashed(&root)));
}

#[test]
fn a_start_leaves_what_is_there() {
    let h = home("kept");
    let root = h.dir.join("projects").join("default");
    std::fs::create_dir_all(root.join("images")).unwrap();
    std::fs::write(root.join("images").join("mine.png"), b"kept").unwrap();
    std::fs::write(root.join("workspace.mel"), "workspace -fr \"images\" \"pictures\";\n").unwrap();
    let mut c = started();
    // Started twice, as two programs at once would.
    default_project::start(&mut c.s).unwrap();
    assert_eq!(std::fs::read(root.join("images").join("mine.png")).unwrap(), b"kept");
    assert_eq!(std::fs::read_to_string(root.join("workspace.mel")).unwrap(), "workspace -fr \"images\" \"pictures\";\n");
    // The user's own rule is the one in force, and a picture follows it.
    assert_eq!(text(&mut c, "workspace -q -fre \"images\""), "pictures");
    c.mel_checked("setAttr -type \"string\" bricks.outputFile \"bricks.png\";").unwrap();
    assert_eq!(text(&mut c, "mlRun -outputPath bricks"), slashed(&root.join("pictures").join("bricks.png")));
}

#[test]
fn a_bare_name_goes_under_the_projects_images() {
    let h = home("bare");
    let images = h.dir.join("projects").join("default").join("images");
    let mut c = started();
    let started_in = std::env::current_dir().unwrap();
    for (written, wanted) in [
        ("bricks.png", images.join("bricks.png")),
        ("  bricks.png  ", images.join("bricks.png")),
        ("walls/old/bricks.png", images.join("walls").join("old").join("bricks.png")),
        ("walls\\\\bricks.png", images.join("walls").join("bricks.png")),
        ("", images.join("ml").join("bricks.png")),
    ] {
        c.mel_checked(&format!("setAttr -type \"string\" bricks.outputFile \"{written}\";")).unwrap();
        let path = text(&mut c, "mlRun -outputPath bricks");
        assert_eq!(path, slashed(&wanted), "outputFile {written:?}");
        assert!(!Path::new(&path).starts_with(&started_in), "{path} is under the folder the program was started from");
    }
    // A full path is used as written, a drive's too on a system that has none.
    let full = slashed(&h.dir.join("elsewhere").join("bricks.png"));
    c.mel_checked(&format!("setAttr -type \"string\" bricks.outputFile \"{full}\";")).unwrap();
    assert_eq!(text(&mut c, "mlRun -outputPath bricks"), full);
    c.mel_checked("setAttr -type \"string\" bricks.outputFile \"D:/pictures/bricks.png\";").unwrap();
    assert_eq!(text(&mut c, "mlRun -outputPath bricks"), "D:/pictures/bricks.png");
    // Asking where a picture goes runs nothing and changes nothing on the node.
    assert_eq!(text(&mut c, "getAttr bricks.status"), "");
    assert_eq!(text(&mut c, "getAttr bricks.outputFile"), "D:/pictures/bricks.png");
}

#[test]
fn an_opened_project_takes_over() {
    let h = home("opened");
    let mine = h.dir.join("shots");
    std::fs::create_dir_all(&mine).unwrap();
    let mut c = started();
    c.mel_checked(&format!("workspace -openWorkspace \"{}\"; setAttr -type \"string\" bricks.outputFile \"bricks.png\";", slashed(&mine))).unwrap();
    // The project has no workspace.mel, so no rule: the folder is images all the same.
    assert_eq!(text(&mut c, "mlRun -outputPath bricks"), slashed(&mine.join("images").join("bricks.png")));
    c.mel_checked("workspace -fileRule \"images\" \"renders/stills\";").unwrap();
    assert_eq!(text(&mut c, "mlRun -outputPath bricks"), slashed(&mine.join("renders").join("stills").join("bricks.png")));
    // A rule may name a folder outside the project.
    let far = slashed(&h.dir.join("far"));
    c.mel_checked(&format!("workspace -fileRule \"images\" \"{far}\";")).unwrap();
    assert_eq!(text(&mut c, "mlRun -outputPath bricks"), format!("{far}/bricks.png"));
    // Nothing of the default project was made again or touched by a project that is not it.
    std::fs::remove_dir_all(h.dir.join("projects")).unwrap();
    text(&mut c, "mlRun -outputPath bricks");
    assert!(!h.dir.join("projects").exists());
}

#[test]
fn the_environments_project_comes_before_the_default_one() {
    let h = home("environment");
    let named = h.dir.join("named");
    std::fs::create_dir_all(&named).unwrap();
    std::env::set_var("MAYA_PROJECT", &named);
    let mut c = started();
    assert_eq!(text(&mut c, "workspace -q -rd"), format!("{}/", slashed(&named)));
    c.mel_checked("setAttr -type \"string\" bricks.outputFile \"bricks.png\";").unwrap();
    assert_eq!(text(&mut c, "mlRun -outputPath bricks"), slashed(&named.join("images").join("bricks.png")));
}

#[test]
fn a_default_project_deleted_meanwhile_is_made_again() {
    let h = home("deleted");
    let root = h.dir.join("projects").join("default");
    let mut c = started();
    c.mel_checked("setAttr -type \"string\" bricks.outputFile \"bricks.png\";").unwrap();
    // All of it gone.
    std::fs::remove_dir_all(h.dir.join("projects")).unwrap();
    assert_eq!(text(&mut c, "mlRun -outputPath bricks"), slashed(&root.join("images").join("bricks.png")));
    assert!(root.join("images").is_dir() && root.join("scenes").is_dir() && root.join("workspace.mel").is_file());
    assert_eq!(text(&mut c, "workspace -q -fre \"images\""), "images");
    // Part of it gone: only what is missing is made, and what is there stays.
    std::fs::write(root.join("images").join("mine.png"), b"kept").unwrap();
    std::fs::remove_dir_all(root.join("scenes")).unwrap();
    std::fs::remove_file(root.join("workspace.mel")).unwrap();
    text(&mut c, "mlRun -outputPath bricks");
    assert!(root.join("scenes").is_dir() && root.join("workspace.mel").is_file());
    assert_eq!(std::fs::read(root.join("images").join("mine.png")).unwrap(), b"kept");
}

#[test]
fn a_default_project_that_cannot_be_made_is_a_warning_and_no_more() {
    let h = home("blocked");
    // A file stands where the projects folder would be.
    std::fs::write(h.dir.join("projects"), b"in the way").unwrap();
    let mut c = Core::new();
    let said = default_project::start(&mut c.s).unwrap_err();
    assert!(said.contains("the default project could not be made"), "{said}");
    assert!(said.contains("projects"), "{said}");
    // The session goes on, and the project is named all the same: what is written next says where it could not.
    c.mel_checked("createNode -n bricks azInfer; setAttr -type \"string\" bricks.outputFile \"bricks.png\"; polyCube;").unwrap();
    let root = h.dir.join("projects").join("default");
    assert_eq!(text(&mut c, "workspace -q -rd"), format!("{}/", slashed(&root)));
    assert_eq!(text(&mut c, "mlRun -outputPath bricks"), slashed(&root.join("images").join("bricks.png")));
    assert_eq!(std::fs::read(h.dir.join("projects")).unwrap(), b"in the way");
}

#[test]
fn a_session_with_no_default_project_named_is_as_before() {
    let _h = home("unnamed");
    // A session the host did not start as the application (a test, an embedding) has the working folder.
    let mut c = Core::new();
    let here = slashed(&std::env::current_dir().unwrap());
    assert_eq!(text(&mut c, "workspace -q -rd"), format!("{}/", here.trim_end_matches('/')));
    assert!(!default_project::dir().exists());
}

#[test]
fn a_cache_given_a_bare_name_goes_under_the_projects_cache() {
    let h = home("cache");
    let root = h.dir.join("projects").join("default");
    let mut c = started();
    c.mel_checked(
        "polyCube -n box; setKeyframe -t 1 -v 0 box.tx; setKeyframe -t 4 -v 5 box.tx; playbackOptions -min 1 -max 4; \
         createNode -n geo azCacheOut; setAttr -type \"string\" geo.file \"box.abc\"; connectAttr -na box.message geo.objects;",
    )
    .unwrap();
    let files = c.mel_checked("outputRun geo").unwrap();
    let files: Vec<String> = files.as_array().unwrap().iter().map(|f| f.as_str().unwrap().replace('\\', "/")).collect();
    assert_eq!(files, vec![slashed(&root.join("cache").join("box.abc"))]);
    assert!(Path::new(&files[0]).is_file());
    assert!(!std::env::current_dir().unwrap().join("box.abc").exists(), "the cache was written where the program was started");
    // A full path is used as written.
    let full = slashed(&h.dir.join("out").join("box.abc"));
    std::fs::create_dir_all(h.dir.join("out")).unwrap();
    c.mel_checked(&format!("setAttr -type \"string\" geo.file \"{full}\";")).unwrap();
    let files = c.mel_checked("outputRun geo").unwrap();
    assert_eq!(files[0].as_str().unwrap().replace('\\', "/"), full);
}

/// Through the program itself, when there is one to try (`AZTEK_BIN`): started in an empty folder with no project
/// named, `--batch` has the default project, and a render by `-render` given no folder writes into its images and
/// finds a texture written by a name under it. Nothing is written where the program was started.
#[test]
fn the_program_started_anywhere_writes_under_the_default_project() {
    let Some(bin) = std::env::var_os("AZTEK_BIN") else {
        eprintln!("skipped: AZTEK_BIN names no program");
        return;
    };
    let h = home("program");
    let root = h.dir.join("projects").join("default");
    let here = h.dir.join("started_here");
    std::fs::create_dir_all(&here).unwrap();
    let program = |args: &[&str]| {
        let out = std::process::Command::new(&bin)
            .args(args)
            .current_dir(&here)
            .env("AZTEK_APP_DIR", h.dir.join("user"))
            .env("AZTEK_PREFS", h.dir.join("prefs"))
            .env_remove("MAYA_PROJECT")
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .output()
            .unwrap();
        assert!(out.status.success(), "{args:?}: {}", String::from_utf8_lossy(&out.stderr));
        format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr))
    };
    let scene = slashed(&h.dir.join("wall.ma"));
    let said = program(&[
        "--batch",
        "--command",
        &format!(
            "print(\"project \" + `workspace -q -rd` + \"\\n\"); createNode -n bricks azInfer; setAttr -type \"string\" bricks.outputFile \"bricks.png\"; \
             print(\"picture \" + `mlRun -outputPath bricks` + \"\\n\"); polyPlane -n wall; file -rename \"{scene}\"; file -f -s -type \"mayaAscii\";"
        ),
    ]);
    assert!(said.contains(&format!("project {}/\n", slashed(&root))), "{said}");
    assert!(said.contains(&format!("picture {}\n", slashed(&root.join("images").join("bricks.png")))), "{said}");
    assert!(root.join("workspace.mel").is_file() && root.join("images").is_dir());
    // The project is deleted between two starts: the next start makes it again.
    std::fs::remove_dir_all(&root).unwrap();
    program(&["-render", "-s", "1", "-e", "1", "-x", "32", "-y", "24", "-of", "png", &scene]);
    assert!(root.join("workspace.mel").is_file());
    assert!(root.join("images").join("wall.png").is_file(), "the render is in the default project's images: {:?}", std::fs::read_dir(root.join("images")).map(|d| d.flatten().map(|e| e.file_name()).collect::<Vec<_>>()));
    assert_eq!(std::fs::read_dir(&here).unwrap().count(), 0, "something was written where the program was started");
}

#[test]
fn a_build_given_a_bare_folder_goes_under_the_project() {
    let h = home("build");
    let root = h.dir.join("projects").join("default");
    let mut c = started();
    c.mel_checked("polyCube -n box;").unwrap();
    let made = c.mel_checked("rtBuild -noRuntime -name \"game\" -output \"builds\"").unwrap();
    assert!(root.join("builds").join("game").join("scene.ma").is_file(), "{made:?}");
    assert!(!std::env::current_dir().unwrap().join("builds").exists(), "the build was written where the program was started");
    // A full path is used as written.
    let full = slashed(&h.dir.join("elsewhere"));
    c.mel_checked(&format!("rtBuild -noRuntime -name \"game\" -output \"{full}\"")).unwrap();
    assert!(h.dir.join("elsewhere").join("game").join("scene.ma").is_file());
}
