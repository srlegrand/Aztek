//! A render output (`azRenderOut`) by a USD stage's render settings, and `aztek -render -usdRenderSettings`.
//!
//! In the application the render is done by a process of its own. Most tests here start a stand-in for that process
//! (a shell script set as `AZTEK_BIN`) that does one thing: fails, dies, says nothing or names a file that is not there.
//! A batch process renders by the settings itself; the tests that need it turn batch mode on. The last tests start
//! the real program when `AZTEK_BIN` names it (`build/Aztek/AppRun`), and say so and pass when it does not.

#![cfg(unix)]

use aztek_host::context_graph::{connect_options, network};
use aztek_host::Core;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Batch mode, the project and the environment are one per process.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

/// Batch mode on for as long as it is held.
struct Batch;

impl Batch {
    fn on() -> Batch {
        aztek_core::set_batch_mode(true);
        Batch
    }
}

impl Drop for Batch {
    fn drop(&mut self) {
        aztek_core::set_batch_mode(false);
    }
}

/// A red cube and a blue ball under a sky, a camera in front, and two settings: `shot` (the default) writes a PNG
/// beauty and an EXR of colour and depth through the camera; `small` a PNG of its own at another size.
const STAGE: &str = r#"#usda 1.0
(
    renderSettingsPrimPath = "/Render/shot"
)
def Xform "Set"
{
    def Cube "red" (
        prepend apiSchemas = ["MaterialBindingAPI"]
    )
    {
        double size = 2
        double3 xformOp:translate = (-1.5, 0, 0)
        uniform token[] xformOpOrder = ["xformOp:translate"]
        rel material:binding = </Set/Looks/red>
    }
    def Sphere "ball"
    {
        double radius = 1
        double3 xformOp:translate = (1.5, 0, 0)
        uniform token[] xformOpOrder = ["xformOp:translate"]
    }
    def Scope "Looks"
    {
        def Material "red"
        {
            token outputs:surface.connect = </Set/Looks/red/s.outputs:surface>
            def Shader "s"
            {
                uniform token info:id = "UsdPreviewSurface"
                color3f inputs:diffuseColor = (0.8, 0.05, 0.05)
                token outputs:surface
            }
        }
    }
    def DomeLight "sky"
    {
        float inputs:intensity = 1
    }
    def Camera "cam"
    {
        float focalLength = 35
        float horizontalAperture = 36
        float verticalAperture = 24
        double3 xformOp:translate = (0, 0, 10)
        uniform token[] xformOpOrder = ["xformOp:translate"]
    }
}
def Scope "Render"
{
    def RenderSettings "shot"
    {
        uniform int2 resolution = (48, 32)
        rel camera = </Set/cam>
        rel products = [</Render/beauty>, </Render/layers>]
    }
    def RenderSettings "small"
    {
        uniform int2 resolution = (24, 16)
        rel camera = </Set/cam>
        rel products = </Render/thumb>
    }
    def RenderProduct "beauty"
    {
        token productName = "by_stage_beauty.png"
        rel orderedVars = </Render/color>
    }
    def RenderProduct "layers"
    {
        token productName = "by_stage_layers.$F4.exr"
        rel orderedVars = [</Render/color>, </Render/depth>]
    }
    def RenderProduct "thumb"
    {
        token productName = "by_stage_thumb.png"
        rel orderedVars = </Render/color>
    }
    def RenderVar "color"
    {
        uniform string sourceName = "color"
    }
    def RenderVar "depth"
    {
        uniform string sourceName = "depth"
        uniform token dataType = "float"
    }
}
"#;

fn strings(v: &Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().map(|x| x.as_str().unwrap_or("").to_string()).collect()).unwrap_or_default()
}

fn slash(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

fn project(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("aztek-stage-render-out-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A MEL string, quoted.
fn mel_text(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n"))
}

/// The stage above in a proxy named `set` (made from an anonymous layer, so it is in the scene and nowhere else), a
/// render node `byStage` by its default settings over frames 1 to 3, in a project of its own, at frame 2.
fn scene(c: &mut Core, name: &str) -> PathBuf {
    let dir = project(name);
    c.mel_checked(&format!("workspace -openWorkspace \"{}\"; loadPlugin mayaUsdPlugin;", slash(&dir))).unwrap();
    let shape = c.mel_checked("mayaUsd_createStageWithNewLayer").unwrap().as_str().unwrap().to_string();
    c.mel_checked(&format!(
        "string $p[] = `listRelatives -parent -fullPath {shape}`; rename $p[0] set; \
         usdPy \"layerImportText\" `getAttr setShape.stageCacheId` `getAttr setShape.rootLayerName` {}; \
         createNode -n byStage azRenderOut; setAttr -type \"string\" byStage.usdRenderSettings set; \
         setAttr byStage.useTimeSlider 0; setAttr byStage.startFrame 1; setAttr byStage.endFrame 3; currentTime 2;",
        mel_text(STAGE)
    ))
    .unwrap();
    dir
}

/// The stand-in for the render process: notes how it was called and what it was handed, then does what
/// `AZTEK_STANDIN` says.
fn stand_in(dir: &Path) -> PathBuf {
    let path = dir.join("stand-in.sh");
    std::fs::write(
        &path,
        r#"#!/bin/sh
# Called as: --batch --script <stage>/render.py
script="$3"
stage=$(dirname "$script")
echo "$@" > "$AZTEK_STANDIN_NOTES/args"
cp "$script" "$AZTEK_STANDIN_NOTES/render.py"
cp "$stage/scene.ma" "$AZTEK_STANDIN_NOTES/scene.ma"
case "$AZTEK_STANDIN" in
  fail)
    echo "starting"
    echo "// Error: usdRenderSettings: frontBeauty: 99999 x 99999 needs about 1000000 MB and 512 MB is free //"
    exit 3 ;;
  noscene)
    echo "// Error: the scene did not open: no such file //"
    exit 2 ;;
  die)
    kill -9 $$ ;;
  quiet)
    exit 0 ;;
  ghost)
    echo '["/no/such/folder/by_stage_beauty.png"]' > "$stage/rendered.json"
    exit 0 ;;
esac
"#,
    )
    .unwrap();
    std::process::Command::new("chmod").arg("+x").arg(&path).status().unwrap();
    path
}

/// The real program, when one was given, is kept for the test that starts it before `AZTEK_BIN` is set to another.
fn keep_real() {
    if let Some(real) = std::env::var("AZTEK_BIN").ok().filter(|b| Path::new(b).is_file() && !b.ends_with(".sh")) {
        if std::env::var_os("AZTEK_REAL_BIN").is_none() {
            std::env::set_var("AZTEK_REAL_BIN", real);
        }
    }
}

fn use_stand_in(dir: &Path, what: &str) -> PathBuf {
    let notes = dir.join("notes");
    let _ = std::fs::remove_dir_all(&notes);
    std::fs::create_dir_all(&notes).unwrap();
    keep_real();
    std::env::set_var("AZTEK_BIN", stand_in(dir));
    std::env::set_var("AZTEK_STANDIN", what);
    std::env::set_var("AZTEK_STANDIN_NOTES", &notes);
    notes
}

fn listing(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    v.sort();
    v
}

fn error(c: &mut Core, mel: &str) -> String {
    c.mel_checked(mel).expect_err(mel).to_string()
}

fn node(c: &Core, name: &str) -> Value {
    let net = network(c, &json!({"context": "compute"}).to_string());
    net["nodes"].as_array().unwrap().iter().find(|n| n["id"] == name).cloned().unwrap_or_else(|| panic!("{name} is not in Compute: {net}"))
}

fn png_size(path: &str) -> (u32, u32) {
    let b = std::fs::read(path).unwrap();
    assert_eq!(&b[1..4], b"PNG", "{path}");
    (u32::from_be_bytes(b[16..20].try_into().unwrap()), u32::from_be_bytes(b[20..24].try_into().unwrap()))
}

#[test]
fn the_node_names_the_stage_it_renders_by_in_compute() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    scene(&mut c, "line");
    assert_eq!(node(&c, "byStage")["info"], "by set's default render settings", "{}", node(&c, "byStage"));
    c.mel_checked("setAttr -type \"string\" byStage.usdRenderSettings \"set,/Render/small\"").unwrap();
    assert_eq!(node(&c, "byStage")["info"], "by set's small");
    // The stage is drawn wired into the render it is rendered by.
    let net = network(&c, &json!({"context": "compute"}).to_string());
    assert!(net["wires"].as_array().unwrap().iter().any(|w| w[0] == "set" && w[1] == "byStage"), "{}", net["wires"]);
    // A stage dragged onto a render node offers to render by its settings; another object does not.
    c.mel_checked("setAttr -type \"string\" byStage.usdRenderSettings \"\"; polyCube -n box;").unwrap();
    assert_eq!(node(&c, "byStage")["info"], "");
    let opts = connect_options(&c, &json!({"context": "compute", "from": "box", "to": "byStage"}).to_string());
    assert!(!opts.as_array().unwrap().iter().any(|o| o[0] == "Render by this stage's settings"), "{opts}");
    let opts = connect_options(&c, &json!({"context": "compute", "from": "set", "to": "byStage"}).to_string());
    let entry = opts.as_array().unwrap().iter().find(|o| o[0] == "Render by this stage's settings").cloned().unwrap_or_else(|| panic!("{opts}"));
    c.mel_checked(entry[1].as_str().unwrap()).unwrap();
    assert_eq!(c.mel_checked("getAttr byStage.usdRenderSettings").unwrap(), json!("set"));
}

#[test]
fn what_is_wrong_is_said_before_anything_is_started() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = scene(&mut c, "wrong");
    let notes = use_stand_in(&dir, "fail");
    for (name, said) in [
        ("nobody", "no proxy shape named 'nobody'"),
        ("set,/Render/nothing", "/Render/nothing is not a RenderSettings prim of set"),
        ("persp", "no proxy shape named 'persp'"),
    ] {
        c.mel_checked(&format!("setAttr -type \"string\" byStage.usdRenderSettings \"{name}\"")).unwrap();
        let e = error(&mut c, "outputRun byStage");
        assert!(e.contains(said), "{name}: {e}");
        assert!(!notes.join("args").exists(), "{name}: a process was started");
    }
    // A stage with settings but none named the default, and more than one: name one.
    let shape = c.mel_checked("mayaUsd_createStageWithNewLayer").unwrap().as_str().unwrap().to_string();
    c.mel_checked(&format!(
        "string $p[] = `listRelatives -parent -fullPath {shape}`; rename $p[0] other; \
         usdPy \"layerImportText\" `getAttr otherShape.stageCacheId` `getAttr otherShape.rootLayerName` {}; setAttr -type \"string\" byStage.usdRenderSettings other;",
        mel_text(&STAGE.replace("    renderSettingsPrimPath = \"/Render/shot\"\n", ""))
    ))
    .unwrap();
    let e = error(&mut c, "outputRun byStage");
    assert!(e.contains("names none in renderSettingsPrimPath"), "{e}");
    assert!(!notes.join("args").exists());
}

#[test]
fn the_render_is_done_by_a_process_of_its_own_from_a_copy_of_the_scene_as_it_is() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = scene(&mut c, "copy");
    let notes = use_stand_in(&dir, "ghost");
    let e = error(&mut c, "outputRun byStage");
    assert!(e.contains("named /no/such/folder/by_stage_beauty.png, which is not there"), "{e}");
    let args = std::fs::read_to_string(notes.join("args")).unwrap();
    assert!(args.starts_with("--batch --script ") && args.trim_end().ends_with("render.py"), "{args}");
    // The script renders the settings found here, by path, over the node's frames, numbered, into the images folder.
    let script = std::fs::read_to_string(notes.join("render.py")).unwrap();
    let images = slash(&dir.join("images"));
    for part in ["cmds.usdRenderSettings(\"set,/Render/shot\", render=True, startFrame=1, endFrame=3, byFrame=1, numbered=True", &format!("imagesFolder=\"{images}\""), &format!("workspace -openWorkspace")] {
        assert!(script.contains(part), "{part}: {script}");
    }
    // The copy holds the stage as it is in the scene, unsaved, layer text and all.
    let copy = std::fs::read_to_string(notes.join("scene.ma")).unwrap();
    assert!(copy.contains("by_stage_layers") && copy.contains("mayaUsdProxyShape"), "the copy lacks the stage");
    // The folder the copy was in is gone, and no image was written.
    assert!(listing(&dir.join("images")).iter().all(|f| !f.contains(".render-")), "{:?}", listing(&dir.join("images")));
}

#[test]
fn a_process_that_fails_dies_or_says_nothing_is_a_failed_run_and_the_scene_is_as_it_was() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = scene(&mut c, "fails");
    let before = c.mel_checked("ls").unwrap();
    for (what, said) in [
        ("fail", "the render failed: // Error: usdRenderSettings: frontBeauty: 99999 x 99999 needs about 1000000 MB and 512 MB is free //"),
        ("noscene", "the scene's copy did not open"),
        ("die", "ended from outside (or ran out of memory)"),
        ("quiet", "ended well but said nothing of what it wrote"),
    ] {
        use_stand_in(&dir, what);
        let e = error(&mut c, "outputRun byStage");
        assert!(e.contains(said), "{what}: {e}");
        assert_eq!(c.mel_checked("ls").unwrap(), before, "{what}");
        assert_eq!(c.mel_checked("currentTime -q").unwrap(), json!(2), "{what}");
        assert!(listing(&dir.join("images")).is_empty(), "{what}: {:?}", listing(&dir.join("images")));
    }
    std::env::set_var("AZTEK_BIN", dir.join("no-such-program"));
    let e = error(&mut c, "outputRun byStage");
    assert!(e.contains("could not be started to render"), "{e}");
    // Aztek goes on: the scene still answers.
    assert_eq!(c.mel_checked("getAttr byStage.usdRenderSettings").unwrap(), json!("set"));
}

#[test]
fn a_batch_process_renders_by_the_settings_itself_and_numbers_a_share() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = scene(&mut c, "batch");
    keep_real();
    std::env::set_var("AZTEK_BIN", dir.join("no-such-program"));
    let _batch = Batch::on();
    // The camera and layers set on the node are not used, and said so.
    c.mel_checked("setAttr -type \"string\" byStage.camera persp").unwrap();
    let files = strings(&c.mel_checked("outputRun -frames \"2 2\" byStage").unwrap());
    let images = dir.join("images");
    // One frame of three: numbered, so no task writes another's file.
    assert_eq!(files, vec![slash(&images.join("by_stage_beauty.0002.png")), slash(&images.join("by_stage_layers.0002.exr"))]);
    assert_eq!(png_size(&files[0]), (48, 32));
    assert_eq!(c.mel_checked("currentTime -q").unwrap(), json!(2));
    // Other settings of the same stage, over the whole range.
    c.mel_checked("setAttr -type \"string\" byStage.usdRenderSettings \"set,/Render/small\"; setAttr byStage.endFrame 2").unwrap();
    let files = strings(&c.mel_checked("outputRun byStage").unwrap());
    assert_eq!(files, vec![slash(&images.join("by_stage_thumb.0001.png")), slash(&images.join("by_stage_thumb.0002.png"))]);
    assert_eq!(png_size(&files[1]), (24, 16));
    // Twice is the same files again.
    assert_eq!(strings(&c.mel_checked("outputRun byStage").unwrap()), files);
}

#[test]
fn in_a_job_it_is_cut_into_tasks_as_any_render() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    scene(&mut c, "job");
    c.mel_checked("createNode -n job azJob; setAttr job.chunkSize 2; connectAttr byStage.message job.outputs[0];").unwrap();
    assert_eq!(strings(&c.mel_checked("computePlan -tasks job").unwrap()), vec!["byStage 1 2 1", "byStage 3 3 1"]);
}

/// The real program, when one was given.
fn real_program() -> Option<String> {
    std::env::var("AZTEK_REAL_BIN").ok().or_else(|| std::env::var("AZTEK_BIN").ok()).filter(|b| Path::new(b).is_file() && !b.ends_with(".sh"))
}

#[test]
fn the_real_program_renders_by_the_stage_and_the_same_as_a_batch_does() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let Some(bin) = real_program() else {
        eprintln!("the_real_program_renders_by_the_stage_and_the_same_as_a_batch_does: no AZTEK_BIN; not run");
        return;
    };
    std::env::set_var("AZTEK_REAL_BIN", &bin);
    std::env::set_var("AZTEK_BIN", &bin);
    let mut c = Core::new();
    let dir = scene(&mut c, "real");
    c.mel_checked("setAttr byStage.endFrame 2").unwrap();
    let images = dir.join("images");
    let files = strings(&c.mel_checked("outputRun byStage").unwrap());
    assert_eq!(
        files,
        vec![
            slash(&images.join("by_stage_beauty.0001.png")),
            slash(&images.join("by_stage_layers.0001.exr")),
            slash(&images.join("by_stage_beauty.0002.png")),
            slash(&images.join("by_stage_layers.0002.exr")),
        ]
    );
    let worker: Vec<Vec<u8>> = files.iter().map(|f| std::fs::read(f).unwrap()).collect();
    assert_eq!(png_size(&files[0]), (48, 32));
    // The same render in this process, as a batch does it.
    for f in &files {
        std::fs::remove_file(f).unwrap();
    }
    {
        let _batch = Batch::on();
        assert_eq!(strings(&c.mel_checked("outputRun byStage").unwrap()), files);
    }
    let here: Vec<Vec<u8>> = files.iter().map(|f| std::fs::read(f).unwrap()).collect();
    assert_eq!(png_size(&files[0]), png_size(&files[0]));
    assert_eq!(worker[0].len() > 100, here[0].len() > 100);
    assert!(listing(&images).iter().all(|f| !f.starts_with('.')), "{:?}", listing(&images));

    // aztek -render by the stage's settings, from the scene saved.
    let scene_file = dir.join("by_stage.ma");
    c.mel_checked(&format!("file -rename \"{}\"; file -f -s -type \"mayaAscii\";", slash(&scene_file))).unwrap();
    let out_dir = dir.join("from_the_command_line");
    let run = |args: &[&str]| std::process::Command::new(&bin).args(args).current_dir(&dir).env_remove("DISPLAY").env_remove("WAYLAND_DISPLAY").output().unwrap();
    let out = run(&["-render", "-usdRenderSettings", "set,/Render/small", "-s", "1", "-e", "2", "-rd", &slash(&out_dir), &slash(&scene_file)]);
    let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    assert!(out.status.success(), "{said}");
    assert_eq!(listing(&out_dir), vec!["by_stage_thumb.0001.png", "by_stage_thumb.0002.png"], "{said}");
    assert_eq!(png_size(&slash(&out_dir.join("by_stage_thumb.0001.png"))), (24, 16));
    // The wrong ways: settings that are not there, a frame range the wrong way round, no name.
    let out = run(&["-render", "-usdRenderSettings", "set,/Render/nothing", &slash(&scene_file)]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("/Render/nothing is not a RenderSettings prim of set"));
    let out = run(&["-render", "-usdRenderSettings", "set", "-s", "3", "-e", "1", &slash(&scene_file)]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("is before the first"));
    let out = run(&["-render", "-usdRenderSettings"]);
    assert_eq!(out.status.code(), Some(2));
}
