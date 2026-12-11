//! whatIs finds scripts and procedures on MAYA_SCRIPT_PATH, and answers a script file's own name
//! with its path as the reference's scripts expect.

use aztek_host::Core;
use serde_json::{json, Value};

fn ok(c: &mut Core, src: &str) -> Value {
    c.mel_checked(src).unwrap_or_else(|e| panic!("{src}: {e}"))
}

#[test]
fn scripts_and_procedures_are_found_on_the_script_path() {
    let dir = std::env::temp_dir().join(format!("aztek_whatis_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("Activate_WhatIs_Test.mel");
    std::fs::write(&file, "global proc whatIsTestProc() { return; }\n").unwrap();
    let old = std::env::var_os("MAYA_SCRIPT_PATH");
    unsafe { std::env::set_var("MAYA_SCRIPT_PATH", &dir) };

    let mut c = Core::new();
    let script = ok(&mut c, "whatIs Activate_WhatIs_Test.mel;");
    let script = script.as_str().unwrap();
    assert!(script.starts_with("Script found in: "), "{script}");
    assert!(script.ends_with("Activate_WhatIs_Test.mel"), "{script}");

    ok(&mut c, "source Activate_WhatIs_Test.mel;");
    let proc = ok(&mut c, "whatIs whatIsTestProc;");
    let proc = proc.as_str().unwrap();
    assert!(proc.starts_with("Procedure found in: "), "{proc}");
    assert!(proc.ends_with("Activate_WhatIs_Test.mel"), "{proc}");

    assert_eq!(ok(&mut c, "whatIs noSuchScript.mel;"), json!("Unknown"));
    assert_eq!(ok(&mut c, "whatIs polyCube;"), json!("Command"));
    // A path built from whatIs with `substitute "Script found in:" ...` keeps a leading space;
    // dirname drops it so the file command can open the result.
    assert_eq!(ok(&mut c, "dirname \" /home/user/tool.mel\";"), json!("/home/user"));

    match old {
        Some(v) => unsafe { std::env::set_var("MAYA_SCRIPT_PATH", v) },
        None => unsafe { std::env::remove_var("MAYA_SCRIPT_PATH") },
    }
    std::fs::remove_dir_all(&dir).ok();
}
