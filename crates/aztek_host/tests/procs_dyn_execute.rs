//! The four Dynamics execute procedures: a field, an emitter, a collider and a goal are made with
//! the command they are handed, then joined to the selected bodies.

use aztek_host::Core;
use serde_json::{json, Value};

fn ok(c: &mut Core, src: &str) -> Value {
    c.mel_checked(src).unwrap_or_else(|e| panic!("{src}: {e}"))
}

fn strings(c: &mut Core, src: &str) -> Vec<String> {
    ok(c, src).as_array().map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default()
}

#[test]
fn a_field_is_made_and_joined_to_the_selection() {
    let mut c = Core::new();
    ok(&mut c, "source performDynamics; source dynExecuteFieldCommands;");
    ok(&mut c, "particle;");
    ok(&mut c, "select -r particle1;");
    ok(&mut c, "dynExecuteFieldCommands(1, \"air -m 5 -pos 0 0 0\");");
    assert_eq!(ok(&mut c, "objExists airField1;"), json!(true));
    // The field drives the selected particle object.
    let forces = strings(&mut c, "`listConnections -source true -destination false particleShape1.inputForce`;");
    assert!(forces.iter().any(|f| f.starts_with("airField")), "{forces:?}");

    // Add mode with nothing selected says so and runs no command.
    ok(&mut c, "select -cl;");
    ok(&mut c, "dynExecuteFieldCommands(0, \"gravity -m 2\");");
    assert_eq!(ok(&mut c, "objExists gravityField1;"), json!(false));
    ok(&mut c, "dynExecuteFieldCommands(0, \"radial -m 1\");");
    assert_eq!(ok(&mut c, "objExists radialField1;"), json!(false));
}

#[test]
fn an_emitter_is_made_with_its_particle_object() {
    let mut c = Core::new();
    ok(&mut c, "source performDynamics; source dynExecuteEmitterCommands;");
    ok(&mut c, "dynExecuteEmitterCommands(1, \"emitter -type omni\", 0);");
    assert_eq!(ok(&mut c, "objExists emitter1;"), json!(true));
    assert_eq!(ok(&mut c, "objExists particle1;"), json!(true));
    // The emitter feeds the particle object, which becomes the selection.
    let sources = strings(&mut c, "`listConnections -source true -destination false particleShape1.newParticles`;");
    assert!(sources.iter().any(|s| s == "emitter1"), "{sources:?}");
    assert_eq!(strings(&mut c, "`ls -sl`;"), vec!["emitter1".to_string()]);

    // The nParticle form, off selected geometry: the emitters become the selection.
    ok(&mut c, "polySphere -n ball; select -r ball;");
    ok(&mut c, "dynExecuteEmitterCommands(0, \"emitter -type surface -n em2\", 1);");
    assert_eq!(ok(&mut c, "objExists nParticle1;"), json!(true));
    assert_eq!(strings(&mut c, "`ls -sl`;"), vec!["em2".to_string()]);
}

#[test]
fn a_collider_is_made_and_the_others_collide_with_it() {
    let mut c = Core::new();
    ok(&mut c, "source dynExecuteCollisionCommand;");
    ok(&mut c, "polySphere -n ball; particle -n sparks;");
    // The last selected object is the collider; the others collide with it.
    ok(&mut c, "select -r sparks ball;");
    ok(&mut c, "dynExecuteCollisionCommand(\"collision -r 0.4 -f 0.2 -o 0.0\");");
    assert_eq!(ok(&mut c, "size(`ls -type collider`);"), json!(1));
}
