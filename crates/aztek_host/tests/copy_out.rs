//! A copy or publish of what other outputs wrote: `azCopyOut`.
#![cfg(feature = "python")]

use aztek_host::context_graph::{connect_options, network};
use aztek_host::Core;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// The interpreters' globals, the time slider and what outputs wrote are one per process.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

fn strings(v: &Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().map(|x| x.as_str().unwrap_or("").to_string()).collect()).unwrap_or_default()
}

fn slash(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

fn project(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("aztek-copy-out-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::canonicalize(&dir).unwrap()
}

/// A MEL string literal.
fn mel(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n"))
}

/// A box moving over frames 1 to 10 in a project of its own; `geo` caches it, `notes` is a script that writes
/// notes/<frame>.txt for its range and says so, and `pub` publishes what both wrote.
fn scene(c: &mut Core, name: &str) -> PathBuf {
    let dir = project(name);
    let script = format!(
        "import os\nos.makedirs('{d}/notes', exist_ok=True)\nf = int(azFirstFrame)\nwhile f <= azLastFrame:\n    p = '{d}/notes/%d.txt' % f\n    open(p, 'w').write('frame %d' % f)\n    azFiles.append(p)\n    f += 1\n",
        d = slash(&dir)
    );
    c.mel_checked(&format!(
        "workspace -openWorkspace \"{d}\"; polyCube -n box; setKeyframe -t 1 -v 0 box.tx; setKeyframe -t 10 -v 9 box.tx; playbackOptions -min 1 -max 10; \
         createNode -n geo azCacheOut; connectAttr -na box.message geo.objects; \
         createNode -n notes azScriptOut; setAttr notes.language 1; setAttr notes.useTimeSlider 0; setAttr notes.startFrame 1; setAttr notes.endFrame 3; setAttr -type \"string\" notes.script {s}; \
         createNode -n pub azCopyOut; connectAttr -na geo.message pub.after; connectAttr -na notes.message pub.after;",
        d = slash(&dir),
        s = mel(&script),
    ))
    .unwrap();
    dir
}

fn manifest(dir: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(dir.join("manifest.json")).unwrap()).unwrap()
}

#[test]
fn a_publish_puts_what_its_outputs_wrote_into_a_new_version_each_run() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = scene(&mut c, "publish");
    // Asked for first, it still runs after what it copies.
    let out = strings(&c.mel_checked("outputRun pub notes geo").unwrap());
    let v1 = dir.join("publish/pub/v001");
    let published: Vec<String> = out.iter().filter(|f| f.contains("/publish/")).cloned().collect();
    assert_eq!(published, vec![slash(&v1.join("geo.abc")), slash(&v1.join("1.txt")), slash(&v1.join("2.txt")), slash(&v1.join("3.txt"))]);
    assert_eq!(std::fs::read_to_string(v1.join("2.txt")).unwrap(), "frame 2");
    assert_eq!(std::fs::read(v1.join("geo.abc")).unwrap(), std::fs::read(dir.join("cache/geo.abc")).unwrap());
    let m = manifest(&v1);
    assert_eq!(m["output"], "pub");
    assert_eq!(m["version"], "v001");
    let files = m["files"].as_array().unwrap();
    assert_eq!(files.len(), 4);
    assert_eq!(files[1]["source"], json!(slash(&dir.join("notes/1.txt"))));
    assert_eq!(files[1]["file"], "1.txt");
    assert_eq!(files[1]["bytes"], 7);
    assert_eq!(files[1]["sha256"], json!(sha("frame 1")));
    // Run again, alone: what the outputs wrote is remembered, and it goes into the next version.
    let again = strings(&c.mel_checked("outputRun pub").unwrap());
    assert_eq!(again[0], slash(&dir.join("publish/pub/v002/geo.abc")));
    assert_eq!(manifest(&dir.join("publish/pub/v002"))["version"], "v002");
    // Nothing published before was written to, and no folder is left half made.
    assert_eq!(std::fs::read_to_string(v1.join("2.txt")).unwrap(), "frame 2");
    let names: Vec<String> = std::fs::read_dir(dir.join("publish/pub")).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    let mut names = names;
    names.sort();
    assert_eq!(names, vec!["v001", "v002"]);
    // What a publish ended half way left (its process gone, nothing written in it for an hour) is removed by the next;
    // one still being written is left alone.
    let old = dir.join("publish/pub/.pub.part-999999999");
    std::fs::create_dir_all(&old).unwrap();
    std::fs::write(old.join("geo.abc"), "half").unwrap();
    let hour_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
    for p in [old.join("geo.abc"), old.clone()] {
        std::fs::File::open(&p).unwrap().set_modified(hour_ago).unwrap();
    }
    let busy = dir.join("publish/pub/.pub.part-999999998");
    std::fs::create_dir_all(&busy).unwrap();
    c.mel_checked("outputRun pub").unwrap();
    assert!(!old.exists() && busy.exists());
    std::fs::remove_dir_all(&busy).unwrap();
    std::fs::remove_dir_all(dir.join("publish/pub/v003")).unwrap();
    // A version made by hand is counted: the next is after the highest.
    std::fs::create_dir_all(dir.join("publish/pub/v007")).unwrap();
    assert!(strings(&c.mel_checked("outputRun pub").unwrap())[0].contains("/publish/pub/v008/"));
    let _ = std::fs::remove_dir_all(dir);
}

fn sha(text: &str) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(text.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn what_it_cannot_copy_is_an_error_that_says_why() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = scene(&mut c, "errors");
    // The script has not run in this session: what it wrote is not known.
    let e = c.mel_checked("outputRun pub").unwrap_err();
    assert!(e.contains("pub: geo has not run here yet, so what it wrote is not known: run them together (outputRun geo pub)"), "{e}");
    assert!(!dir.join("publish/pub").exists(), "a failed run made nothing");
    // A cache written in an earlier session is found where it writes.
    c.mel_checked("outputRun geo; disconnectAttr notes.message pub.after;").unwrap();
    let file = slash(&dir.join("errors.ma"));
    c.mel_checked(&format!("file -rename \"{file}\"; file -type \"mayaAscii\"; file -save; file -new -force; file -open \"{file}\";")).unwrap();
    c.mel_checked("outputRun pub").unwrap();
    assert!(dir.join("publish/pub/v001/geo.abc").is_file());
    // Once the scene is another, what an output of the same name wrote before is not taken for its.
    c.mel_checked(&format!("file -new -force; workspace -openWorkspace \"{}\"; createNode -n notes azScriptOut; createNode -n pub azCopyOut; connectAttr -na notes.message pub.after;", slash(&dir))).unwrap();
    assert!(c.mel_checked("outputRun pub").unwrap_err().contains("pub: notes has not run here yet"));
    c.mel_checked(&format!("file -open -force \"{file}\";")).unwrap();
    // Nothing wired and nothing named.
    c.mel_checked("disconnectAttr geo.message pub.after;").unwrap();
    let e = c.mel_checked("outputRun pub").unwrap_err();
    assert!(e.contains("pub: there is nothing to copy"), "{e}");
    // A file named that is not there, a pattern that matches nothing.
    c.mel_checked("setAttr -type \"string\" pub.files \"plates/a.exr\";").unwrap();
    let e = c.mel_checked("outputRun pub").unwrap_err();
    assert!(e.contains("pub: there is no") && e.contains("plates/a.exr"), "{e}");
    c.mel_checked("setAttr -type \"string\" pub.files \"plates/*.exr\";").unwrap();
    let e = c.mel_checked("outputRun pub").unwrap_err();
    assert!(e.contains("pub: nothing matches") && e.contains("plates/*.exr"), "{e}");
    assert!(!dir.join("publish/pub/v002").exists(), "a failed run made no version");
    // A destination that is a file.
    std::fs::create_dir_all(dir.join("plates")).unwrap();
    std::fs::write(dir.join("plates/a.exr"), "a").unwrap();
    std::fs::write(dir.join("blocked"), "a file").unwrap();
    c.mel_checked("setAttr -type \"string\" pub.destination \"blocked\";").unwrap();
    let e = c.mel_checked("outputRun pub").unwrap_err();
    assert!(e.starts_with("pub: ") && e.contains("blocked"), "{e}");
    assert_eq!(std::fs::read_to_string(dir.join("blocked")).unwrap(), "a file");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn named_files_with_patterns_empty_and_large_files() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = scene(&mut c, "named");
    let plates = dir.join("plates");
    std::fs::create_dir_all(&plates).unwrap();
    for n in ["a.0001.exr", "a.0002.exr", "b.0001.exr", "a.txt"] {
        std::fs::write(plates.join(n), n).unwrap();
    }
    std::fs::write(plates.join("empty.exr"), "").unwrap();
    // 24 MB that are not all the same, read and hashed in pieces.
    let big: Vec<u8> = (0..24u32 << 20).map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8).collect();
    std::fs::write(plates.join("big.bin"), &big).unwrap();
    let outside = project("named-outside");
    std::fs::write(outside.join("c.exr"), "c").unwrap();
    c.mel_checked(&format!(
        "disconnectAttr geo.message pub.after; disconnectAttr notes.message pub.after; setAttr -type \"string\" pub.files \"plates/a.????.exr; plates/empty.exr;plates/big.bin\n{}\";",
        slash(&outside.join("c.exr"))
    ))
    .unwrap();
    let out = strings(&c.mel_checked("outputRun pub").unwrap());
    let names: Vec<&str> = out.iter().map(|f| f.rsplit('/').next().unwrap()).collect();
    assert_eq!(names, vec!["a.0001.exr", "a.0002.exr", "empty.exr", "big.bin", "c.exr"]);
    let v1 = dir.join("publish/pub/v001");
    assert_eq!(std::fs::read(v1.join("big.bin")).unwrap(), big);
    assert_eq!(std::fs::metadata(v1.join("empty.exr")).unwrap().len(), 0);
    let m = manifest(&v1);
    assert_eq!(m["files"][3]["bytes"], json!(24u64 << 20));
    assert_eq!(m["files"][2]["sha256"], sha(""));
    // keepFolders: the folders under the project are kept; one from outside goes by its name.
    c.mel_checked("setAttr pub.keepFolders 1;").unwrap();
    let out = strings(&c.mel_checked("outputRun pub").unwrap());
    assert!(out[0].ends_with("/publish/pub/v002/plates/a.0001.exr"), "{out:?}");
    assert!(out[4].ends_with("/publish/pub/v002/c.exr"), "{out:?}");
    // Two files of one name from two folders, with keepFolders off: an error naming both, and nothing copied.
    std::fs::write(outside.join("a.0001.exr"), "other").unwrap();
    c.mel_checked(&format!("setAttr pub.keepFolders 0; setAttr -type \"string\" pub.files \"plates/a.0001.exr; {}\";", slash(&outside.join("a.0001.exr")))).unwrap();
    let e = c.mel_checked("outputRun pub").unwrap_err();
    assert!(e.contains("would both be copied to a.0001.exr"), "{e}");
    assert!(!dir.join("publish/pub/v003").exists());
    let _ = std::fs::remove_dir_all(dir);
    let _ = std::fs::remove_dir_all(outside);
}

#[test]
fn a_plain_copy_replaces_and_puts_nothing_in_place_unless_all_of_it_is_copied() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = scene(&mut c, "plain");
    let out_dir = project("plain-out");
    c.mel_checked(&format!("setAttr pub.versioned 0; setAttr -type \"string\" pub.destination \"{}\";", slash(&out_dir))).unwrap();
    let out = strings(&c.mel_checked("outputRun geo notes pub").unwrap());
    assert!(out.contains(&slash(&out_dir.join("geo.abc"))) && out.contains(&slash(&out_dir.join("3.txt"))), "{out:?}");
    assert!(!out_dir.join("manifest.json").exists(), "a plain copy writes only what it copies");
    // Run again: the copies are replaced.
    std::fs::write(dir.join("notes/1.txt"), "changed").unwrap();
    c.mel_checked("outputRun pub").unwrap();
    assert_eq!(std::fs::read_to_string(out_dir.join("1.txt")).unwrap(), "changed");
    // One file cannot go in (a folder has its name): none is put in place and none is left half way.
    std::fs::write(dir.join("notes/1.txt"), "changed again").unwrap();
    std::fs::remove_file(out_dir.join("3.txt")).unwrap();
    std::fs::create_dir_all(out_dir.join("3.txt")).unwrap();
    let e = c.mel_checked("outputRun pub").unwrap_err();
    assert!(e.contains("is a folder"), "{e}");
    assert_eq!(std::fs::read_to_string(out_dir.join("1.txt")).unwrap(), "changed");
    let hidden: Vec<String> = std::fs::read_dir(&out_dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).filter(|n| n.starts_with('.')).collect();
    assert!(hidden.is_empty(), "{hidden:?}");
    // A file copied onto itself.
    std::fs::remove_dir_all(out_dir.join("3.txt")).unwrap();
    c.mel_checked(&format!("setAttr -type \"string\" pub.destination \"{}\";", slash(&dir.join("notes")))).unwrap();
    let e = c.mel_checked("outputRun pub").unwrap_err();
    assert!(e.contains("is already where it would be copied to"), "{e}");
    assert_eq!(std::fs::read_to_string(dir.join("notes/1.txt")).unwrap(), "changed again");
    let _ = std::fs::remove_dir_all(dir);
    let _ = std::fs::remove_dir_all(out_dir);
}

#[test]
fn through_a_wait_for_it_copies_what_was_waited_for() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = scene(&mut c, "wait");
    std::fs::create_dir_all(dir.join("plates")).unwrap();
    std::fs::write(dir.join("plates/p.exr"), "p").unwrap();
    c.mel_checked(
        "disconnectAttr geo.message pub.after; disconnectAttr notes.message pub.after; createNode -n gate azWaitOut; connectAttr -na geo.message gate.after; \
         setAttr -type \"string\" gate.files \"plates/p.exr\"; connectAttr -na gate.message pub.after;",
    )
    .unwrap();
    let out = strings(&c.mel_checked("outputRun geo gate pub").unwrap());
    let names: Vec<&str> = out.iter().filter(|f| f.contains("/publish/")).map(|f| f.rsplit('/').next().unwrap()).collect();
    assert_eq!(names, vec!["p.exr", "geo.abc"]);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn in_a_job_a_copy_is_one_task_after_what_it_copies() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = scene(&mut c, "job");
    c.mel_checked("createNode -n job azJob; setAttr job.chunkSize 4; connectAttr -na pub.message job.outputs; connectAttr -na geo.message job.outputs; connectAttr -na notes.message job.outputs;").unwrap();
    assert_eq!(strings(&c.mel_checked("computePlan -tasks job").unwrap()), vec!["geo 1 4 1", "geo 5 8 1", "geo 9 10 1", "notes 1 3 1", "pub 0 0 1"]);
    assert_eq!(strings(&c.mel_checked("computePlan -after job").unwrap()), vec!["", "", "", "", "0 1 2 3"]);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_compute_context_offers_and_shows_a_copy() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = scene(&mut c, "view");
    let net = |c: &Core| network(c, &json!({"context": "compute"}).to_string());
    let node = |c: &Core, id: &str| net(c)["nodes"].as_array().unwrap().iter().find(|n| n["id"] == id).cloned().unwrap();
    assert!(net(&c)["tools"].as_array().unwrap().iter().any(|t| t[0] == "Outputs" && t[1] == "Copy" && t[2] == "createNode azCopyOut"), "{}", net(&c)["tools"]);
    let n = node(&c, "pub");
    assert_eq!(n["type"], "azCopyOut");
    assert_eq!(n["info"], "publishes 2 outputs to publish/pub");
    assert_eq!(n["actions"][0], json!(["Run", "outputRun pub"]));
    // Run copies what was written; right-click offers to run what it copies first, through a wait-for too.
    assert_eq!(n["actions"][1], json!(["Run With What It Copies", "outputRun geo notes pub"]));
    c.mel_checked("createNode -n gate azWaitOut; createNode -n beauty azRenderOut; connectAttr -na beauty.message gate.after; connectAttr -na gate.message pub.after;").unwrap();
    assert_eq!(node(&c, "pub")["actions"][1], json!(["Run With What It Copies", "outputRun geo notes gate beauty pub"]));
    c.mel_checked("delete gate beauty;").unwrap();
    c.mel_checked("setAttr pub.versioned 0; setAttr -type \"string\" pub.destination \"delivery/today\"; setAttr -type \"string\" pub.files \"plates/*.exr\";").unwrap();
    assert_eq!(node(&c, "pub")["info"], "copies 2 outputs, 1 file to delivery/today");
    c.mel_checked("createNode -n fresh azCopyOut;").unwrap();
    assert_eq!(node(&c, "fresh")["info"], "copies nothing yet");
    assert_eq!(node(&c, "fresh")["actions"].as_array().unwrap().len(), 1);
    // A wire dropped from an output onto a copy makes it copy what that output writes.
    let opts = connect_options(&c, &json!({"context": "compute", "from": "geo", "to": "fresh"}).to_string());
    assert_eq!(opts[0], json!(["Start fresh after geo", "connectAttr -na geo.message fresh.after"]));
    // Saved and opened again.
    let file = slash(&dir.join("copy.ma"));
    c.mel_checked(&format!("file -rename \"{file}\"; file -type \"mayaAscii\"; file -save; file -new -force; file -open \"{file}\";")).unwrap();
    assert_eq!(c.mel_checked("nodeType pub").unwrap(), json!("azCopyOut"));
    assert_eq!(c.mel_checked("getAttr pub.versioned").unwrap(), json!(false));
    assert_eq!(c.mel_checked("getAttr pub.destination").unwrap(), json!("delivery/today"));
    assert_eq!(strings(&c.mel_checked("listConnections -s 1 -d 0 pub.after").unwrap()), vec!["geo", "notes"]);
    // The destination is browsed for as a folder, starting in it.
    let how = aztek_host::file_browse::browse(&mut c, "pub.destination");
    assert_eq!(how["mode"], "folder");
    assert_eq!(how["folder"], json!(slash(&dir.join("delivery/today"))));
    let _ = std::fs::remove_dir_all(dir);
}

/// A job run for real, with the built program: a cache in three tasks, a script, and a publish of all of it as the
/// last task, each task a process of its own that opens the run's copy.
#[cfg(unix)]
#[test]
fn a_real_run_publishes_what_the_other_tasks_wrote() {
    let Some(bin) = std::env::var_os("AZTEK_BIN") else { return };
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut c = Core::new();
    let dir = scene(&mut c, "real");
    c.mel_checked(&format!(
        "createNode -n job azJob; setAttr job.chunkSize 4; connectAttr -na pub.message job.outputs; connectAttr -na geo.message job.outputs; connectAttr -na notes.message job.outputs; \
         createNode -n farm azDispatcher; connectAttr farm.message job.dispatcher[0]; setAttr -type \"string\" farm.program \"{}\"; setAttr farm.maxTasks 2;",
        slash(Path::new(&bin))
    ))
    .unwrap();
    let run = c.mel_checked("computeRun job").unwrap().as_str().unwrap().to_string();
    let record: Value = serde_json::from_str(&std::fs::read_to_string(Path::new(&run).join("run.json")).unwrap()).unwrap();
    assert_eq!(record["exitCodes"], json!([0, 0, 0, 0, 0]));
    let v1 = dir.join("publish/pub/v001");
    let m = manifest(&v1);
    let names: Vec<&str> = m["files"].as_array().unwrap().iter().map(|f| f["file"].as_str().unwrap()).collect();
    assert_eq!(names, vec!["geo.1-4.abc", "geo.5-8.abc", "geo.9-10.abc", "1.txt", "2.txt", "3.txt"]);
    assert_eq!(std::fs::read_to_string(v1.join("3.txt")).unwrap(), "frame 3");
    // What each task wrote is kept in the run's folder.
    assert!(Path::new(&run).join("written/geo/1_4_1.json").is_file());
    // A second run publishes again, from its own tasks.
    c.mel_checked("computeRun job").unwrap();
    assert!(dir.join("publish/pub/v002/geo.9-10.abc").is_file());
    let _ = std::fs::remove_dir_all(dir);
}
