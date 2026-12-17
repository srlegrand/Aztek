//! The Compositing context's nodes: images read, worked on and written (`azCompRead` ... `azCompWrite`), `compRun`,
//! `compInfo`, files, and the context's network.

mod support;

use aztek_comp::Image;
use aztek_host::context_graph::{connect_options, network};
use aztek_host::Core;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// The time slider and the project are one per process.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

fn project(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("aztek-comp-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::canonicalize(&dir).unwrap()
}

fn slash(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().map(|x| x.as_str().unwrap_or("").to_string()).collect()).unwrap_or_default()
}

fn floats(v: &Value) -> Vec<f64> {
    v.as_array().map(|a| a.iter().map(|x| x.as_f64().unwrap_or(f64::NAN)).collect()).unwrap_or_default()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 2e-3
}

/// A project with two images in it: `plate.exr` (blue, opaque, 8 by 4, with a `diffuse` layer of red) and
/// `card.exr` (half-clear red, 4 by 4), and the network read plate, read card, grade the card, merge it over the plate,
/// write `out.####.exr`.
fn scene(c: &mut Core, name: &str) -> PathBuf {
    let dir = project(name);
    let mut plate = Image::filled(8, 4, [0.0, 0.0, 1.0, 1.0]);
    plate.set_channel("diffuse.R", vec![0.7; 32]);
    plate.set_channel("diffuse.G", vec![0.0; 32]);
    plate.set_channel("diffuse.B", vec![0.0; 32]);
    aztek_comp::write(&plate, &dir.join("plate.exr"), aztek_comp::WriteOptions { all_channels: true, half: false }).unwrap();
    aztek_comp::write(&Image::filled(4, 4, [0.5, 0.0, 0.0, 0.5]), &dir.join("card.exr"), aztek_comp::WriteOptions { all_channels: true, half: false }).unwrap();
    c.mel_checked(&format!(
        "workspace -openWorkspace {d}; playbackOptions -min 1 -max 3; \
         createNode -n plate azCompRead; setAttr -type \"string\" plate.file \"plate.exr\"; \
         createNode -n card azCompRead; setAttr -type \"string\" card.file \"card.exr\"; \
         createNode -n warm azCompGrade; connectAttr -f card.message warm.input[0]; setAttr warm.gain 2 2 2; \
         createNode -n over azCompMerge; connectAttr -f plate.message over.background[0]; connectAttr -f warm.message over.foreground[0]; \
         createNode -n out azCompWrite; connectAttr -f over.message out.input[0]; setAttr -type \"string\" out.file \"comp/out.####.exr\";",
        d = support::mel_path(&dir)
    ))
    .unwrap();
    dir
}

#[test]
fn a_network_reads_grades_merges_and_writes_each_frame() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = scene(&mut c, "write");
    c.mel_checked("currentTime 2;").unwrap();
    let written = strings(&c.mel_checked("compRun out").unwrap());
    let images = dir.join("images/comp");
    assert_eq!(written, ["out.0001.exr", "out.0002.exr", "out.0003.exr"].iter().map(|f| slash(&images.join(f))).collect::<Vec<_>>());
    // The time is put back where it was.
    assert_eq!(c.mel("currentTime -q;").as_f64(), Some(2.0));
    let img = aztek_comp::read(&images.join("out.0002.exr")).unwrap();
    assert_eq!((img.width, img.height), (8, 4));
    // The card, graded to a full red at half alpha, over blue: inside it, red over half the blue.
    let inside = img.rgba_at(3 * 8);
    assert!(close(inside[0] as f64, 1.0) && close(inside[2] as f64, 0.5) && close(inside[3] as f64, 1.0), "{inside:?}");
    // Past the card, the plate alone; its AOV layer goes through.
    assert!(close(img.rgba_at(7)[2] as f64, 1.0));
    assert!(img.channel("diffuse.R").is_some());
    assert_eq!(floats(&c.mel_checked("compInfo out;").unwrap()), vec![8.0, 4.0]);
    assert_eq!(strings(&c.mel_checked("compInfo -layers plate;").unwrap()), vec!["rgba", "diffuse"]);
    let px = floats(&c.mel_checked("compInfo -pixel \"0 0\" over;").unwrap());
    assert!(close(px[0], 1.0) && close(px[2], 0.5), "{px:?}");
    // One frame, and the line under the Write says what it wrote.
    let one = strings(&c.mel_checked("compRun -frame 5 out;").unwrap());
    assert_eq!(one, vec![slash(&images.join("out.0005.exr"))]);
    let net = network(&c, &json!({"context": "compositing"}).to_string());
    let node = |name: &str| net["nodes"].as_array().unwrap().iter().find(|n| n["label"] == name).cloned().unwrap();
    assert_eq!(node("out")["info"], "wrote out.0005.exr");
    // Run again: the same file, the same pixels.
    let before = std::fs::read(images.join("out.0005.exr")).unwrap();
    c.mel_checked("compRun -frame 5 out;").unwrap();
    assert_eq!(std::fs::read(images.join("out.0005.exr")).unwrap(), before);
}

#[test]
fn keyed_values_are_taken_at_each_frame() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = scene(&mut c, "keyed");
    c.mel_checked("setKeyframe -t 1 -v 0 over.mix; setKeyframe -t 3 -v 1 over.mix; setAttr out.useTimeSlider 0; setAttr out.startFrame 1; setAttr out.endFrame 3; setAttr -type \"string\" out.file \"keyed.#.png\";").unwrap();
    c.mel_checked("compRun out;").unwrap();
    let red = |f: u32| aztek_comp::read(&dir.join(format!("images/keyed.{f}.png"))).unwrap().rgba_at(0)[0] as f64;
    assert!(red(1) < 0.01, "frame 1: {}", red(1));
    assert!(red(3) > 0.95, "frame 3: {}", red(3));
    assert!(red(2) > 0.1 && red(2) < red(3), "frame 2: {}", red(2));
}

#[test]
fn a_shuffle_brings_an_aov_into_the_picture_and_moves_and_blurs_work_from_the_scene() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    scene(&mut c, "shuffle");
    c.mel_checked(
        "createNode -n aov azCompShuffle; connectAttr -f plate.message aov.input[0]; setAttr -type \"string\" aov.inLayer diffuse; \
         createNode -n soft azCompBlur; connectAttr -f aov.message soft.input[0]; setAttr soft.sizeX 3; setAttr soft.sizeY 3; \
         createNode -n moved azCompTransform; connectAttr -f soft.message moved.input[0]; setAttr moved.translateX 100; \
         createNode -n key azCompKeyer; connectAttr -f aov.message key.input[0]; setAttr key.keyOn 0; setAttr key.low 0.5; setAttr key.high 0.6;",
    )
    .unwrap();
    let px = floats(&c.mel_checked("compInfo -pixel \"3 1\" aov;").unwrap());
    assert!(close(px[0], 0.7) && close(px[2], 0.0) && close(px[3], 1.0), "{px:?}");
    let soft = floats(&c.mel_checked("compInfo -pixel \"3 1\" soft;").unwrap());
    assert!(close(soft[0], 0.7), "{soft:?}");
    let gone = floats(&c.mel_checked("compInfo -pixel \"3 1\" moved;").unwrap());
    assert!(gone.iter().all(|v| close(*v, 0.0)), "{gone:?}");
    // Red at 0.7 has a brightness under the key's low: taken away.
    let keyed = floats(&c.mel_checked("compInfo -pixel \"3 1\" key;").unwrap());
    assert!(close(keyed[3], 0.0), "{keyed:?}");
    let err = c.mel_checked("setAttr -type \"string\" aov.inLayer specular; compInfo aov;").unwrap_err().to_string();
    assert!(err.contains("aov") && err.contains("specular") && err.contains("diffuse"), "{err}");
}

#[test]
fn what_cannot_be_made_says_which_node_and_why_and_aztek_goes_on() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = scene(&mut c, "wrong");
    // A first good frame, then the card's file goes missing: the run stops at the frame, names the node, keeps what it
    // wrote, and the Write's line says so.
    c.mel_checked("compRun -frame 1 out;").unwrap();
    let good = dir.join("images/comp/out.0001.exr");
    let kept = std::fs::read(&good).unwrap();
    std::fs::remove_file(dir.join("card.exr")).unwrap();
    let err = c.mel_checked("compRun -frame 1 out;").unwrap_err().to_string();
    assert!(err.contains("card") && err.contains("not there"), "{err}");
    assert_eq!(std::fs::read(&good).unwrap(), kept);
    let net = network(&c, &json!({"context": "compositing"}).to_string());
    let info = net["nodes"].as_array().unwrap().iter().find(|n| n["label"] == "out").unwrap()["info"].as_str().unwrap().to_string();
    assert!(info.starts_with("frame 1 failed: card"), "{info}");
    // A file that is not an image.
    std::fs::write(dir.join("card.exr"), b"no picture here").unwrap();
    assert!(c.mel_checked("compRun -frame 1 out;").unwrap_err().to_string().contains("card"));
    // Nothing wired in, a node that is not a Write, no file named.
    c.mel_checked("createNode -n lonely azCompWrite; createNode -n blank azCompRead; createNode -n g2 azCompGrade; connectAttr -f blank.message g2.input[0];").unwrap();
    assert!(c.mel_checked("compRun lonely;").unwrap_err().to_string().contains("nothing is wired into its input"));
    assert!(c.mel_checked("compRun warm;").unwrap_err().to_string().contains("not a Write node"));
    assert!(c.mel_checked("compInfo g2;").unwrap_err().to_string().contains("blank: no file is named yet"));
    assert!(c.mel_checked("compRun;").unwrap_err().to_string().contains("name the Write nodes"));
    // A loop of wires.
    c.mel_checked("createNode -n a azCompGrade; createNode -n b azCompBlur; connectAttr -f a.message b.input[0]; connectAttr -f b.message a.input[0];").unwrap();
    let err = c.mel_checked("compInfo b;").unwrap_err().to_string();
    assert!(err.contains("comes back round"), "{err}");
    // A file type Aztek does not write; a folder where a file should be.
    c.mel_checked("setAttr -type \"string\" out.file \"out.gif\";").unwrap();
    std::fs::write(dir.join("card.exr"), b"").unwrap();
    aztek_comp::write(&Image::filled(4, 4, [0.5, 0.0, 0.0, 0.5]), &dir.join("card.exr"), aztek_comp::WriteOptions::default()).unwrap();
    assert!(c.mel_checked("compRun -frame 1 out;").unwrap_err().to_string().contains("not .gif"));
    std::fs::create_dir_all(dir.join("images/taken.png")).unwrap();
    c.mel_checked("setAttr -type \"string\" out.file \"taken.png\";").unwrap();
    assert!(c.mel_checked("compRun -frame 1 out;").is_err());
    // Too little memory free for the frame: refused with both numbers, nothing written.
    c.mel_checked("setAttr -type \"string\" out.file \"small.png\";").unwrap();
    aztek_scene::mesh_budget::pretend_free_memory(Some(64));
    let err = c.mel_checked("compRun -frame 1 out;").unwrap_err().to_string();
    aztek_scene::mesh_budget::pretend_free_memory(None);
    assert!(err.contains("more memory than is free") && err.contains("MB free"), "{err}");
    assert!(!dir.join("images/small.png").exists());
    // And after all of it, a good run still works.
    c.mel_checked("compRun -frame 1 out;").unwrap();
    assert!(dir.join("images/small.png").is_file());
}

#[test]
fn a_network_is_saved_and_read_back() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = scene(&mut c, "files");
    c.mel_checked("setAttr over.operation 2; setAttr warm.gamma 1 2 3;").unwrap();
    let before = floats(&c.mel_checked("compInfo -pixel \"1 1\" out;").unwrap());
    for (ext, ty) in [("ma", "mayaAscii"), ("aza", "aztekAscii"), ("azb", "aztekBinary")] {
        let file = dir.join(format!("network.{ext}"));
        c.mel_checked(&format!("file -rename {}; file -f -save -type \"{ty}\";", support::mel_path(&file))).unwrap();
        let mut d = Core::new();
        d.mel_checked(&format!("workspace -openWorkspace {}; file -f -o {};", support::mel_path(&dir), support::mel_path(&file))).unwrap();
        assert_eq!(d.mel("getAttr over.operation;").as_f64(), Some(2.0), "{ext}");
        assert_eq!(strings(&d.mel("listConnections over.foreground;")), vec!["warm"], "{ext}");
        let after = floats(&d.mel_checked("compInfo -pixel \"1 1\" out;").unwrap());
        assert_eq!(before, after, "{ext}");
    }
    // The reference's own scene file names no plug-in for them: they are plain nodes.
    let text = std::fs::read_to_string(dir.join("network.ma")).unwrap();
    assert!(text.contains("createNode azCompMerge -n \"over\""), "{text}");
}

#[test]
fn the_compositing_context_shows_the_network_and_wires_it() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    scene(&mut c, "context");
    let net = network(&c, &json!({"context": "compositing"}).to_string());
    let nodes = net["nodes"].as_array().unwrap();
    let labels: Vec<&str> = nodes.iter().map(|n| n["label"].as_str().unwrap()).collect();
    for want in ["plate", "card", "warm", "over", "out"] {
        assert!(labels.contains(&want), "{labels:?}");
    }
    let id = |name: &str| nodes.iter().find(|n| n["label"] == name).unwrap()["id"].clone();
    let wires = net["wires"].as_array().unwrap();
    for (a, b) in [("plate", "over"), ("card", "warm"), ("warm", "over"), ("over", "out")] {
        assert!(wires.contains(&json!([id(a), id(b)])), "{a} -> {b}: {wires:?}");
    }
    let node = |name: &str| nodes.iter().find(|n| n["label"] == name).unwrap().clone();
    assert_eq!(node("plate")["info"], "plate.exr");
    assert_eq!(node("warm")["info"], "gain 2");
    assert_eq!(node("over")["info"], "over");
    assert_eq!(node("out")["info"], "writes out.####.exr");
    assert_eq!(node("out")["actions"][0][0], "Run");
    assert!(node("out")["button"].is_array());
    // The Write's node is at the bottom, the reads at the top.
    assert!(node("out")["y"].as_f64() > node("plate")["y"].as_f64());
    // Tab offers every node; a new one takes the selected node's image.
    let tools: Vec<String> = net["tools"].as_array().unwrap().iter().map(|t| t[1].as_str().unwrap().to_string()).collect();
    for want in ["Read", "Merge", "Grade", "Transform", "Blur", "Keyer", "Shuffle", "Write"] {
        assert!(tools.contains(&want.to_string()), "{tools:?}");
    }
    let blur = net["tools"].as_array().unwrap().iter().find(|t| t[1] == "Blur").unwrap()[2].as_str().unwrap().to_string();
    c.mel_checked(&format!("select -r over; {blur}")).unwrap();
    let made = strings(&c.mel("ls -sl;"));
    assert_eq!(strings(&c.mel(&format!("listConnections {}.input;", made[0]))), vec!["over"]);
    // A wire onto a Merge asks which input; onto a Grade it feeds it; never into a loop, never out of a Write.
    let opts = |from: &str, to: &str| connect_options(&c, &json!({"context": "compositing", "from": from, "to": to}).to_string());
    let merge = opts("card", "over");
    assert_eq!(merge.as_array().unwrap().len(), 2, "{merge}");
    assert!(merge[0][1].as_str().unwrap().ends_with("over.background[0]"));
    assert_eq!(opts("plate", "warm")[0][1], "connectAttr -f plate.message warm.input[0]");
    assert_eq!(opts("out", "warm"), json!([]));
    assert_eq!(opts("over", "warm"), json!([]));
    // Every context counts it; a compositing node is at home here.
    let counts = net["contexts"].as_array().unwrap();
    assert!(counts.iter().any(|x| x[0] == "compositing" && x[2].as_u64() >= Some(5)), "{counts:?}");
    assert_eq!(aztek_host::context_graph::home(&c.s.graph, c.s.graph.find("warm").unwrap().unwrap()), "compositing");
}
