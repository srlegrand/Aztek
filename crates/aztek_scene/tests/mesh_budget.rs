//! A mesh edit that would need more memory than is free is refused before it is made, and a history node whose input
//! grew past it passes its input through. Found in a stability pass over the Geometry context (15/12/2026): pressing
//! every edit in a node's menu over and over smoothed, bevelled, extruded and divided one mesh until the system ended
//! Aztek for want of memory.

use aztek_scene::mesh_budget::pretend_free_memory;
use aztek_scene::Session;
use serde_json::{json, Value};

const MB: u64 = 1024 * 1024;

fn run(s: &mut Session, name: &str, call: Value) -> Value {
    s.run(name, call).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn faces(s: &mut Session, mesh: &str) -> i64 {
    run(s, "polyEvaluate", json!({"args": [mesh], "face": true})).as_i64().unwrap()
}

fn count(s: &mut Session, ty: &str) -> usize {
    run(s, "ls", json!({"type": ty})).as_array().map_or(0, Vec::len)
}

#[test]
fn a_smooth_too_large_for_the_memory_free_is_refused_and_changes_nothing() {
    pretend_free_memory(Some(64 * MB));
    let mut s = Session::new();
    run(&mut s, "polySphere", json!({"name": "ball", "subdivisionsAxis": 20, "subdivisionsHeight": 20}));
    let before = faces(&mut s, "ball");
    let e = s.run("polySmooth", json!({"args": ["ball"], "divisions": 4})).unwrap_err().to_string();
    assert!(e.contains("polySmooth") && e.contains("of memory") && e.contains("64 MB is free"), "{e}");
    assert_eq!(faces(&mut s, "ball"), before);
    assert_eq!(count(&mut s, "polySmoothFace"), 0, "a refused edit leaves no node");
    // One level fits, and undo takes it back.
    run(&mut s, "polySmooth", json!({"args": ["ball"], "divisions": 1}));
    assert_eq!(faces(&mut s, "ball"), before * 4 - 40);
    s.undo();
    assert_eq!(faces(&mut s, "ball"), before);
    // An edit that adds nothing still makes a whole new mesh, with the copies the scene keeps of it.
    run(&mut s, "polySphere", json!({"name": "dense", "subdivisionsAxis": 200, "subdivisionsHeight": 200}));
    let e = s.run("polyQuad", json!({"args": ["dense"]})).unwrap_err().to_string();
    assert!(e.contains("polyQuad") && e.contains("64 MB is free"), "{e}");
    pretend_free_memory(Some(1024 * MB));
    run(&mut s, "polyQuad", json!({"args": ["dense"]}));
    pretend_free_memory(None);
}

#[test]
fn divisions_past_what_a_mesh_can_hold_are_refused_whatever_is_free() {
    pretend_free_memory(Some(1 << 50));
    let mut s = Session::new();
    run(&mut s, "polyCube", json!({"name": "box"}));
    let e = s.run("polySubdivideFacet", json!({"args": ["box"], "divisions": 30})).unwrap_err().to_string();
    assert!(e.contains("more than a mesh can hold"), "{e}");
    assert_eq!(faces(&mut s, "box"), 6);
    // A few faces of a large mesh may be divided when the whole of it could not.
    pretend_free_memory(Some(32 * MB));
    run(&mut s, "polySphere", json!({"name": "big", "subdivisionsAxis": 100, "subdivisionsHeight": 100}));
    assert!(s.run("polySubdivideFacet", json!({"args": ["big"], "divisions": 2})).is_err());
    run(&mut s, "polySubdivideFacet", json!({"args": ["big.f[0:9]"], "divisions": 2}));
    assert!(faces(&mut s, "big") > 10_000, "the ten faces were divided");
    pretend_free_memory(None);
}

#[test]
fn a_history_node_asked_for_too_much_passes_its_input_through() {
    pretend_free_memory(Some(64 * MB));
    let mut s = Session::new();
    run(&mut s, "polySphere", json!({"name": "ball", "subdivisionsAxis": 20, "subdivisionsHeight": 20}));
    run(&mut s, "polySmooth", json!({"args": ["ball"], "divisions": 1}));
    assert_eq!(faces(&mut s, "ball"), 400 * 4 - 40);
    // Four levels on the node itself would need about 230 MB with the scene's copies: the node passes the sphere on.
    run(&mut s, "setAttr", json!({"args": ["polySmoothFace1.divisions", 4]}));
    assert_eq!(faces(&mut s, "ball"), 400);
    run(&mut s, "setAttr", json!({"args": ["polySmoothFace1.divisions", 2]}));
    assert_eq!(faces(&mut s, "ball"), (400 * 4 - 40) * 4);
    // With the room back, four levels are made.
    pretend_free_memory(Some(4096 * MB));
    run(&mut s, "setAttr", json!({"args": ["polySmoothFace1.divisions", 4]}));
    assert_eq!(faces(&mut s, "ball"), (400 * 4 - 40) * 64);
    pretend_free_memory(None);
}

/// What the stability pass did: every edit of the menu pressed again and again on one mesh. Each is made while it
/// fits; the ones that would not fit are refused; the mesh never grows past what was said to be free.
#[test]
fn edits_pressed_again_and_again_stay_inside_the_memory_free() {
    let free = 256 * MB;
    pretend_free_memory(Some(free));
    let mut s = Session::new();
    run(&mut s, "polyCube", json!({"name": "hero", "subdivisionsX": 4, "subdivisionsY": 4, "subdivisionsZ": 4}));
    let mut refused = 0;
    for _ in 0..4 {
        for (cmd, call) in [
            ("polySmooth", json!({"args": ["hero"]})),
            ("polyBevel3", json!({"args": ["hero"]})),
            ("polyExtrudeFacet", json!({"args": ["hero.f[*]"], "localTranslateZ": 0.25})),
            ("polySubdivideFacet", json!({"args": ["hero"]})),
            ("polyMirrorFace", json!({"args": ["hero"]})),
        ] {
            if s.run(cmd, call).is_err() {
                refused += 1;
            }
        }
    }
    assert!(refused > 0, "nothing was refused");
    let corners = faces(&mut s, "hero") as u64 * 4;
    assert!(corners * aztek_scene::mesh_budget::BYTES_PER_CORNER * aztek_scene::mesh_budget::COPIES <= free, "{corners} corners");
    pretend_free_memory(None);
}

/// Under a container's memory limit (either layout of control groups) what is free is the limit less what its programs
/// hold of their own, not less the files the system caches for them: on a machine whose cache is large, the edits are
/// not refused for memory the system would give back. Skipped where no limit is set.
#[test]
fn a_containers_limit_is_read_without_its_cache() {
    let own = std::fs::read_to_string("/proc/self/cgroup").unwrap_or_default();
    let limit = own.lines().find_map(|l| {
        let mut parts = l.splitn(3, ':');
        let (_, controllers, path) = (parts.next()?, parts.next()?, parts.next()?);
        let (root, file, used) = if controllers.is_empty() {
            ("/sys/fs/cgroup", "memory.max", "memory.current")
        } else if controllers.split(',').any(|c| c == "memory") {
            ("/sys/fs/cgroup/memory", "memory.limit_in_bytes", "memory.usage_in_bytes")
        } else {
            return None;
        };
        let dir = std::path::Path::new(root).join(path.trim_start_matches('/'));
        let read = |f: &str| std::fs::read_to_string(dir.join(f)).ok()?.trim().parse::<u64>().ok();
        Some((read(file)?, read(used)?)).filter(|&(b, _)| b < 1 << 50)
    });
    let Some((limit, used)) = limit else {
        eprintln!("skipped: no memory limit on this process's control group");
        return;
    };
    let free = aztek_scene::mesh_budget::container_free().expect("a limit is set, so what is free under it is read");
    assert!(free <= limit, "{free} free under a limit of {limit}");
    // What the group uses counts the files cached for it as well; what is free does not take them off.
    assert!(free + (64 << 20) >= limit.saturating_sub(used), "{free} free under a limit of {limit} with {used} used");
}
