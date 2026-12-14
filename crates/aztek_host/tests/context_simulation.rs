//! Dragging from one node to another in the Context View's Simulation network: fields, emitters, colliders, solvers
//! and rigid constraints, each run as the command the Dynamics menus run.

use aztek_host::context_graph::{connect_options, network, offers as port_offers};
use aztek_host::Core;
use serde_json::{json, Value};

/// What a drag from one node to another offers: label and MEL.
fn offers(c: &Core, from: &str, to: &str) -> Vec<(String, String)> {
    let v = connect_options(c, &json!({"context": "simulation", "from": from, "to": to}).to_string());
    v.as_array().unwrap().iter().map(|o| (o[0].as_str().unwrap().to_string(), o[1].as_str().unwrap().to_string())).collect()
}

fn labels(c: &Core, from: &str, to: &str) -> Vec<String> {
    offers(c, from, to).into_iter().map(|(l, _)| l).collect()
}

/// Runs the offer of that label, as the view does: the MEL and a semicolon.
fn take(c: &mut Core, from: &str, to: &str, label: &str) {
    let all = offers(c, from, to);
    let Some((_, mel)) = all.iter().find(|(l, _)| l == label) else { panic!("no `{label}` from {from} to {to}: {:?}", all.iter().map(|(l, _)| l).collect::<Vec<_>>()) };
    c.mel_checked(&format!("{mel};")).unwrap_or_else(|e| panic!("{mel}: {e}"));
}

fn simulation(c: &Core) -> Value {
    network(c, &json!({"context": "simulation", "root": ""}).to_string())
}

fn wired(v: &Value, a: &str, b: &str) -> bool {
    v["wires"].as_array().unwrap().iter().any(|w| w[0] == a && w[1] == b)
}

fn number(c: &mut Core, mel: &str) -> f64 {
    c.mel_checked(mel).unwrap().as_f64().unwrap_or_else(|| panic!("{mel} gave no number"))
}

/// One coordinate (0 x, 1 y, 2 z) of the first particle.
fn first_particle(c: &mut Core, shape: &str, axis: usize) -> f64 {
    c.mel_checked(&format!("getParticleAttr -at position -array true {shape};")).unwrap().as_array().unwrap()[axis].as_f64().unwrap()
}

fn play(c: &mut Core, to: i32) {
    for f in 1..=to {
        c.mel_checked(&format!("currentTime {f};")).unwrap();
    }
}

#[test]
fn a_field_is_wired_to_cloth_from_either_end_and_unwired() {
    let mut c = Core::new();
    c.mel_checked("polyPlane -n sheet -sx 6 -sy 6; createCloth sheet; select -cl; uniform -n wind -dx 1 -dy 0 -dz 0 -m 5;").unwrap();
    assert!(!wired(&simulation(&c), "wind", "cloth1"), "{}", simulation(&c)["wires"]);
    // Onto the object the cloth moves, or onto the cloth's own node: the same offer.
    assert!(labels(&c, "wind", "sheet").contains(&"wind acts on sheet".to_string()), "{:?}", labels(&c, "wind", "sheet"));
    assert_eq!(labels(&c, "wind", "cloth1"), vec!["wind acts on cloth1".to_string()]);
    assert!(labels(&c, "sheet", "wind").contains(&"wind acts on sheet".to_string()));
    take(&mut c, "wind", "sheet", "wind acts on sheet");
    assert!(wired(&simulation(&c), "wind", "cloth1"), "{}", simulation(&c)["wires"]);
    // Wired, the same drag takes it off.
    assert!(!labels(&c, "wind", "sheet").contains(&"wind acts on sheet".to_string()));
    take(&mut c, "cloth1", "wind", "Stop wind acting on cloth1");
    assert!(!wired(&simulation(&c), "wind", "cloth1"), "{}", simulation(&c)["wires"]);
}

#[test]
fn a_field_wired_by_a_drag_moves_the_particles() {
    let mut c = Core::new();
    c.mel_checked("playbackOptions -min 1 -max 40; particle -n dust -p 0 0 0 -p 1 0 0; setAttr solverShape1.gravity 0; select -cl; uniform -n wind -dx 1 -dy 0 -dz 0 -m 50; currentTime 1;").unwrap();
    play(&mut c, 12);
    let still = first_particle(&mut c, "dustShape", 0);
    c.mel_checked("currentTime 1;").unwrap();
    take(&mut c, "wind", "dust", "wind acts on dust");
    play(&mut c, 12);
    let blown = first_particle(&mut c, "dustShape", 0);
    assert!(still.abs() < 1e-6 && blown > 0.01, "x before {still}, after {blown}");
}

#[test]
fn a_field_dropped_on_a_plain_mesh_makes_it_a_body_first() {
    for (label, made) in [("Make flag cloth, wind acting on it", "cloth1"), ("Make flag a rigid body, wind acting on it", "rigidBody1")] {
        let mut c = Core::new();
        c.mel_checked("polyPlane -n flag -sx 4 -sy 4; select -cl; air -n wind;").unwrap();
        take(&mut c, "wind", "flag", label);
        let v = simulation(&c);
        assert!(wired(&v, "wind", made), "{label}: {}", v["wires"]);
    }
}

#[test]
fn an_emitter_is_wired_to_particles_and_unwired() {
    let mut c = Core::new();
    c.mel_checked("emitter -n spout -type omni -r 100; nParticle -n drops; select -cl;").unwrap();
    assert!(!wired(&simulation(&c), "spout", "drops"));
    assert!(labels(&c, "spout", "drops").contains(&"spout emits into drops".to_string()), "{:?}", labels(&c, "spout", "drops"));
    take(&mut c, "drops", "spout", "spout emits into drops");
    assert!(wired(&simulation(&c), "spout", "drops"), "{}", simulation(&c)["wires"]);
    take(&mut c, "spout", "drops", "Stop spout emitting into drops");
    assert!(!wired(&simulation(&c), "spout", "drops"));
}

#[test]
fn a_mesh_dropped_on_particles_is_what_they_hit_or_leave_from() {
    let mut c = Core::new();
    c.mel_checked("polyPlane -n floor -w 20 -h 20; polySphere -n ball; nParticle -n drops; select -cl;").unwrap();
    let got = labels(&c, "floor", "drops");
    assert!(got.contains(&"drops collides with floor".to_string()) && got.contains(&"Emit drops from the surface of floor".to_string()), "{got:?}");
    take(&mut c, "floor", "drops", "drops collides with floor");
    let v = simulation(&c);
    assert!(wired(&v, "floor", "collider1"), "{}", v["wires"]);
    assert_eq!(c.mel_checked("listConnections -s 1 -d 0 collider1.solver;").unwrap(), c.mel_checked("listConnections -s 1 -d 0 dropsShape.solver;").unwrap());
    // In the particles' solver, it is hit already: the offer is gone, and the surface can still emit.
    assert_eq!(labels(&c, "floor", "drops").iter().filter(|l| l.contains("collides")).count(), 0);
    take(&mut c, "drops", "ball", "Emit drops from the surface of ball");
    let v = simulation(&c);
    assert!(wired(&v, "ball", "emitter1") && wired(&v, "emitter1", "drops"), "{}", v["wires"]);
    assert_eq!(number(&mut c, "getAttr emitterShape1.emitterType;"), 2.0, "a surface emitter");
    // Now the ball emits: the drag offers to stop it, not a second emitter.
    let again = labels(&c, "ball", "drops");
    assert!(again.contains(&"Stop ball emitting into drops".to_string()) && !again.iter().any(|l| l.starts_with("Emit ")), "{again:?}");
}

#[test]
fn a_collider_dropped_by_a_drag_holds_the_particles_up() {
    let fall = |collide: bool| {
        let mut c = Core::new();
        c.mel_checked("playbackOptions -min 1 -max 60; polyPlane -n floor -w 2000 -h 2000; particle -n drops -p 0 50 0; select -cl; currentTime 1;").unwrap();
        if collide {
            take(&mut c, "floor", "drops", "drops collides with floor");
        }
        play(&mut c, 40);
        first_particle(&mut c, "dropsShape", 1)
    };
    let (free, held) = (fall(false), fall(true));
    assert!(free < -100.0 && held > -5.0, "y with no collider {free}, with the floor {held}");
}

#[test]
fn a_mesh_dropped_on_a_solver_joins_it_as_what_is_picked() {
    for (label, node) in [("Make box cloth in solver2", "cloth1"), ("Make box a collider in solver2", "collider1"), ("Make box an active rigid body in solver2", "rigidBody1"), ("Make box a passive rigid body in solver2", "rigidBody1")] {
        let mut c = Core::new();
        c.mel_checked("createSolver; createSolver; polyCube -n box; select -cl;").unwrap();
        let joins = |c: &Core| labels(c, "box", "solver2").into_iter().filter(|l| l.ends_with("in solver2")).count();
        assert_eq!(joins(&c), 4, "{:?}", labels(&c, "box", "solver2"));
        assert_eq!(labels(&c, "solver2", "box")[..4], labels(&c, "box", "solver2")[..4]);
        take(&mut c, "box", "solver2", label);
        assert_eq!(c.mel_checked(&format!("listConnections -s 1 -d 0 -shapes 1 {node}.solver;")).unwrap(), json!(["solverShape2"]), "{label}");
        if label.contains("rigid") {
            assert_eq!(c.mel_checked("rigidBody -q -active rigidBody1;").unwrap(), json!(label.contains("active")), "{label}");
        }
        // Once it is something to the dynamics there is nothing more to make it.
        assert_eq!(joins(&c), 0, "{label}: {:?}", labels(&c, "box", "solver2"));
    }
}

#[test]
fn two_rigid_bodies_are_pinned_and_the_constraint_shows_what_it_holds() {
    let drop_of = |pin: bool| {
        let mut c = Core::new();
        c.mel_checked("playbackOptions -min 1 -max 60; polyCube -n anchor -w 100 -h 20 -d 100; move 0 300 0 anchor; polyCube -n weight -w 40 -h 40 -d 40; move 0 260 0 weight; rigidBody -passive anchor; rigidBody -active weight; select -cl; currentTime 1;").unwrap();
        let got = labels(&c, "weight", "anchor");
        for want in ["Pin weight to anchor", "Hinge weight to anchor", "Spring weight to anchor"] {
            assert!(got.contains(&want.to_string()), "{got:?}");
        }
        if pin {
            take(&mut c, "weight", "anchor", "Pin weight to anchor");
            let v = simulation(&c);
            assert!(wired(&v, "weight", "dynamicConstraint1") && wired(&v, "anchor", "dynamicConstraint1"), "{}", v["wires"]);
        }
        play(&mut c, 30);
        number(&mut c, "getAttr weight.ty;")
    };
    let (free, pinned) = (drop_of(false), drop_of(true));
    assert!(free < -100.0 && pinned > 100.0, "weight's height after 30 frames: free {free}, pinned {pinned}");
}

#[test]
fn a_nail_on_cloth_points_shows_the_cloth_it_holds() {
    let mut c = Core::new();
    c.mel_checked("polyPlane -n hammock -sx 4 -sy 4; createCloth hammock; dynamicConstraint -type nail \"hammock.vtx[0]\" \"hammock.vtx[4]\";").unwrap();
    let v = simulation(&c);
    assert!(wired(&v, "hammock", "dynamicConstraint1"), "{}", v["wires"]);
}

#[test]
fn the_rig_constraints_are_still_offered_between_two_objects() {
    let mut c = Core::new();
    c.mel_checked("polyCube -n a; polyCube -n b; rigidBody -active a; rigidBody -active b; select -cl;").unwrap();
    let got = labels(&c, "a", "b");
    assert_eq!(&got[..3], &["Pin a to b".to_string(), "Hinge a to b".to_string(), "Spring a to b".to_string()], "{got:?}");
    assert!(got.contains(&"Parent Constrain".to_string()), "{got:?}");
    // Nothing of the dynamics between two plain objects, and nothing at all from a node to itself.
    c.mel_checked("polyCube -n c; polyCube -n d;").unwrap();
    assert_eq!(labels(&c, "c", "d")[0], "Parent Constrain");
    assert!(labels(&c, "a", "a").is_empty());
}

/// Every offer between every pair of nodes of a scene with one of everything runs.
#[test]
fn every_offer_between_every_pair_runs() {
    let scene = "playbackOptions -min 1 -max 24; polyPlane -n sheet -sx 4 -sy 4; createCloth sheet; polyCube -n box; rigidBody -active box; polyCube -n slab; rigidBody -passive slab; polyPlane -n floor; collider floor; polySphere -n plain; particle -n dust -p 0 1 0; select -cl; emitter -n spout; select -cl; gravity -n pull; select -cl; createSolver; select -cl; currentTime 1;";
    let mut c = Core::new();
    c.mel_checked(scene).unwrap();
    let ids: Vec<String> = simulation(&c)["nodes"].as_array().unwrap().iter().map(|n| n["name"].as_str().unwrap().to_string()).chain(["plain".to_string()]).collect();
    for want in ["cloth1", "sheet", "box", "rigidBody1", "slab", "rigidBody2", "floor", "collider1", "dust", "spout", "pull", "solver1", "solver2"] {
        assert!(ids.iter().any(|i| i == want), "{want} in {ids:?}");
    }
    let mut failed = Vec::new();
    let mut ran = 0;
    for from in &ids {
        for to in &ids {
            let mut c = Core::new();
            c.mel_checked(scene).unwrap();
            for (label, mel) in offers(&c, from, to) {
                let mut c = Core::new();
                c.mel_checked(scene).unwrap();
                ran += 1;
                if let Err(e) = c.mel_checked(&format!("{mel}; currentTime 2; currentTime 3;")) {
                    failed.push(format!("{from} > {to}: {label}: `{mel}`: {e}"));
                }
            }
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
    assert!(ran > 60, "{ran} offers");
}

#[test]
fn a_passive_rigid_body_shows_the_object_it_reads() {
    let mut c = Core::new();
    c.mel_checked("polyCube -n slab; rigidBody -passive slab; polyCube -n box; rigidBody -active box;").unwrap();
    let v = simulation(&c);
    assert!(wired(&v, "slab", "rigidBody1") && wired(&v, "rigidBody2", "box") && !wired(&v, "box", "rigidBody2"), "{}", v["wires"]);
}

#[test]
fn a_selected_plain_mesh_stands_at_the_edge_so_it_can_be_dragged() {
    let mut c = Core::new();
    c.mel_checked("polyPlane -n floor; polyCube -n other; camera -n cam; particle -n dust -p 0 1 0; select -cl;").unwrap();
    let shown = |c: &Core| -> Vec<String> { simulation(c)["nodes"].as_array().unwrap().iter().map(|n| n["id"].as_str().unwrap().to_string()).collect() };
    assert!(!shown(&c).contains(&"floor".to_string()), "{:?}", shown(&c));
    // Selected, by its object, its shape or its components; what is not a mesh stays out.
    for pick in ["floor", "floorShape", "floor.vtx[0]"] {
        c.mel_checked(&format!("select -r {pick} cam;")).unwrap();
        let v = simulation(&c);
        let got = shown(&c);
        assert!(got.contains(&"floor".to_string()) && !got.contains(&"other".to_string()) && !got.contains(&"cam".to_string()), "{pick}: {got:?}");
        let node = v["nodes"].as_array().unwrap().iter().find(|n| n["id"] == "floor").unwrap();
        assert_eq!(node["edge"], true, "{pick}");
        assert_eq!(node["selected"], true, "{pick}");
    }
    // Wired by the drag, it stays when the selection goes.
    take(&mut c, "floor", "dust", "dust collides with floor");
    c.mel_checked("select -cl;").unwrap();
    assert!(shown(&c).contains(&"floor".to_string()), "{:?}", shown(&c));
}

/// What a drag from a node's port to nothing offers: group, label and MEL.
fn dropped(c: &Core, from: &str, side: &str) -> Vec<(String, String, String)> {
    let v = port_offers(c, &json!({"context": "simulation", "root": "", "from": from, "side": side}).to_string());
    v.as_array().unwrap().iter().map(|o| (o[0].as_str().unwrap().to_string(), o[1].as_str().unwrap().to_string(), o[2].as_str().unwrap().to_string())).collect()
}

fn in_group(c: &Core, from: &str, group: &str) -> Vec<String> {
    dropped(c, from, "out").into_iter().filter(|(g, ..)| g == group).map(|(_, l, _)| l).collect()
}

fn take_dropped(c: &mut Core, from: &str, group: &str, label: &str) {
    let all = dropped(c, from, "in");
    let Some((.., mel)) = all.iter().find(|(g, l, _)| g == group && l == label) else { panic!("no `{group} > {label}` from {from}: {:?}", all.iter().map(|(g, l, _)| format!("{g} > {l}")).collect::<Vec<_>>()) };
    c.mel_checked(&format!("{mel};")).unwrap_or_else(|e| panic!("{mel}: {e}"));
}

#[test]
fn a_body_dropped_on_nothing_offers_fields_and_the_meshes_to_hit() {
    let mut c = Core::new();
    c.mel_checked("polyPlane -n floor; polySphere -n ball; polyPlane -n sheet -sx 4 -sy 4; createCloth sheet; select -cl; air -n breeze; select -cl;").unwrap();
    // From the cloth's node or the object it moves, from either dot.
    assert_eq!(dropped(&c, "cloth1", "out"), dropped(&c, "cloth1", "in"));
    for from in ["cloth1", "sheet"] {
        assert_eq!(in_group(&c, from, "New Field"), ["Gravity", "Air", "Drag", "Newton", "Radial", "Turbulence", "Uniform", "Vortex", "Volume Axis"], "{from}");
        assert_eq!(in_group(&c, from, "Colliders"), ["Collide with ball", "Collide with floor"], "{from}");
        assert!(in_group(&c, from, "Emitters").is_empty() && in_group(&c, from, "Emit from a Surface").is_empty(), "{from}");
    }
    assert_eq!(in_group(&c, "sheet", "Fields in the Scene"), ["breeze acts on sheet"]);
    // A new field is made acting on the cloth; the one in the scene is wired; the floor joins the cloth's solver.
    take_dropped(&mut c, "sheet", "New Field", "Turbulence");
    take_dropped(&mut c, "cloth1", "Fields in the Scene", "breeze acts on cloth1");
    take_dropped(&mut c, "sheet", "Colliders", "Collide with floor");
    let v = simulation(&c);
    assert!(wired(&v, "turbulenceField1", "cloth1") && wired(&v, "breeze", "cloth1") && wired(&v, "floor", "collider1") && wired(&v, "solver1", "collider1"), "{}", v["wires"]);
    // What is done is not offered again.
    assert!(in_group(&c, "sheet", "Fields in the Scene").is_empty(), "{:?}", in_group(&c, "sheet", "Fields in the Scene"));
    assert_eq!(in_group(&c, "sheet", "Colliders"), ["Collide with ball"]);
}

#[test]
fn particles_dropped_on_nothing_offer_emitters_and_surfaces() {
    let mut c = Core::new();
    c.mel_checked("polySphere -n ball; select -cl; emitter -n spout; nParticle -n drops; select -r ball;").unwrap();
    assert_eq!(in_group(&c, "drops", "Emitters"), ["New Emitter", "spout emits into drops"]);
    assert_eq!(in_group(&c, "drops", "Emit from a Surface"), ["Emit from the surface of ball"]);
    // A new emitter is a point, whatever is selected.
    take_dropped(&mut c, "drops", "Emitters", "New Emitter");
    assert_eq!(number(&mut c, "getAttr emitterShape1.emitterType;"), 1.0, "an omni emitter");
    take_dropped(&mut c, "drops", "Emitters", "spout emits into drops");
    take_dropped(&mut c, "drops", "Emit from a Surface", "Emit from the surface of ball");
    let v = simulation(&c);
    assert!(wired(&v, "emitter1", "drops") && wired(&v, "spout", "drops") && wired(&v, "ball", "emitter2") && wired(&v, "emitter2", "drops"), "{}", v["wires"]);
    assert_eq!(in_group(&c, "drops", "Emitters"), ["New Emitter"]);
    assert!(in_group(&c, "drops", "Emit from a Surface").is_empty());
    // And they come out: after a second there are particles.
    c.mel_checked("playbackOptions -min 1 -max 48; currentTime 1;").unwrap();
    play(&mut c, 24);
    assert!(number(&mut c, "nParticle -q -count drops;") > 10.0);
}

#[test]
fn a_field_an_emitter_and_a_solver_dropped_on_nothing_offer_what_they_can_reach() {
    let mut c = Core::new();
    c.mel_checked("polyPlane -n sheet -sx 4 -sy 4; createCloth sheet; polyCube -n box; rigidBody -active box; particle -n dust -p 0 1 0; select -cl; gravity -n pull; select -cl; emitter -n spout; select -cl;").unwrap();
    assert_eq!(in_group(&c, "pull", "Bodies"), ["pull acts on sheet", "pull acts on dust", "pull acts on box"]);
    take_dropped(&mut c, "pull", "Bodies", "pull acts on box");
    assert!(wired(&simulation(&c), "pull", "rigidBody1"));
    assert_eq!(in_group(&c, "pull", "Bodies"), ["pull acts on sheet", "pull acts on dust"]);
    assert_eq!(in_group(&c, "spout", "Particles"), ["New Particles", "spout emits into dust"]);
    take_dropped(&mut c, "spout", "Particles", "New Particles");
    assert!(wired(&simulation(&c), "spout", "nParticle1"), "{}", simulation(&c)["wires"]);
    c.mel_checked("createSolver;").unwrap();
    take_dropped(&mut c, "solver2", "Particles", "New Particles");
    assert_eq!(c.mel_checked("listConnections -s 1 -d 0 -shapes 1 nParticleShape2.solver;").unwrap(), json!(["solverShape2"]));
}

#[test]
fn a_plain_mesh_dropped_on_nothing_offers_what_it_can_become() {
    let mut c = Core::new();
    c.mel_checked("polySphere -n ball; select -cl;").unwrap();
    assert_eq!(in_group(&c, "ball", "Make it"), ["Cloth", "Collider", "Active Rigid Body", "Passive Rigid Body"]);
    take_dropped(&mut c, "ball", "Particles", "Emit Particles from its Surface");
    let v = simulation(&c);
    assert!(wired(&v, "ball", "emitter1") && wired(&v, "emitter1", "nParticle1"), "{}", v["wires"]);
    // A collider has nothing to add; a rigid body can be nailed, and then does not fall.
    c.mel_checked("polyCube -n wall; collider wall; polyCube -n box; move 0 100 0 box; rigidBody -active box; select -cl; playbackOptions -min 1 -max 48; currentTime 1;").unwrap();
    assert!(dropped(&c, "wall", "out").is_empty() && dropped(&c, "collider1", "out").is_empty());
    take_dropped(&mut c, "box", "Constraints", "Nail where it is");
    play(&mut c, 24);
    let y = number(&mut c, "getAttr box.ty;");
    assert!(y > 95.0, "the nailed box is at {y}");
}

/// Every entry a port offers runs, from every node of a scene with one of everything.
#[test]
fn every_entry_of_every_port_runs() {
    let scene = "playbackOptions -min 1 -max 24; polyPlane -n sheet -sx 4 -sy 4; createCloth sheet; polyCube -n box; rigidBody -active box; polyCube -n slab; rigidBody -passive slab; polyPlane -n floor; collider floor; polySphere -n plain; particle -n dust -p 0 1 0; select -cl; emitter -n spout; select -cl; gravity -n pull; select -cl; createSolver; select -cl; currentTime 1;";
    let mut c = Core::new();
    c.mel_checked(scene).unwrap();
    let ids: Vec<String> = simulation(&c)["nodes"].as_array().unwrap().iter().map(|n| n["name"].as_str().unwrap().to_string()).chain(["plain".to_string()]).collect();
    let mut failed = Vec::new();
    let mut ran = 0;
    for from in &ids {
        for (group, label, mel) in dropped(&c, from, "out") {
            let mut c = Core::new();
            c.mel_checked(scene).unwrap();
            ran += 1;
            if let Err(e) = c.mel_checked(&format!("{mel}; currentTime 2; currentTime 3;")) {
                failed.push(format!("{from}: {group} > {label}: `{mel}`: {e}"));
            }
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
    assert!(ran > 60, "{ran} entries");
}
