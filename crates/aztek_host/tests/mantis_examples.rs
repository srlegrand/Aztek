//! Every scene in `examples/mantis/` opens without a warning and shows something in the context its folder is named
//! for. The Real-Time ones also play.

use aztek_host::context_graph::network;
use aztek_host::Core;
use std::path::PathBuf;
use std::sync::Mutex;

static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

/// Each folder, the context it shows, and the fewest scenes it holds.
const FOLDERS: &[(&str, &str)] = &[
    ("scene", "scene"),
    ("object", "object"),
    ("cache_and_render", "output"),
    ("simulation", "simulation"),
    ("rig_and_animation", "rig"),
    ("lighting", "lighting"),
    ("compute", "compute"),
    ("machine_learning", "ml"),
    ("real_time", "realtime"),
];

fn scenes(folder: &str) -> Vec<PathBuf> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/mantis").join(folder);
    let mut all: Vec<PathBuf> = std::fs::read_dir(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())).flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "ma")).collect();
    all.sort();
    all
}

#[test]
fn every_mantis_example_opens_into_its_context() {
    let _g = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut problems = Vec::new();
    for (folder, context) in FOLDERS {
        let all = scenes(folder);
        assert!(all.len() >= 2, "{folder}: {} scenes; a context shows what it can do with more than one", all.len());
        for p in all {
            let name = format!("{folder}/{}", p.file_name().unwrap().to_string_lossy());
            let mut c = Core::new();
            let before = c.log.len();
            if let Err(e) = c.mel_checked(&format!("file -f -o \"{}\";", p.to_string_lossy().replace('\\', "/"))) {
                problems.push(format!("{name}: {e}"));
                continue;
            }
            let said: Vec<String> = c.log[before..].iter().filter(|l| matches!(l.kind as i32, 2 | 4)).map(|l| l.text.clone()).collect();
            if !said.is_empty() {
                problems.push(format!("{name}: {said:?}"));
            }
            // The object context is of one object: the one named hero.
            let root = if *context == "object" { "hero" } else { "" };
            let net = network(&c, &serde_json::json!({"context": context, "root": root}).to_string());
            let nodes = net["nodes"].as_array().map_or(0, Vec::len);
            if nodes < 1 {
                problems.push(format!("{name}: {nodes} nodes in the {context} context"));
            }
            if *context == "realtime" {
                if let Err(e) = c.mel_checked("rtPlay; rtInput -key d -down; rtInput -key space -down; rtStep -dt 0.02 -count 60; rtStop; rtInput -clear;") {
                    problems.push(format!("{name}: {e}"));
                }
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
