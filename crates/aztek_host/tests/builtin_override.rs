//! A script on the script path with a built-in script's name replaces it, as a studio's own copy does. Its own test
//! program, since it sets the script path for the whole process.

use aztek_host::Core;

#[test]
fn a_script_on_the_path_wins_over_the_builtin_one() {
    let dir = std::env::temp_dir().join(format!("aztek-override-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("performDuplicate.mel"), "global proc string performDuplicate(int $a) { return \"studio\"; }\n").unwrap();
    std::env::set_var("AZTEK_SCRIPT_PATH", &dir);
    let mut c = Core::new();
    let called = c.mel_checked("performDuplicate 0").unwrap();
    let mut c = Core::new();
    c.mel_checked("source performDuplicate;").unwrap();
    let sourced = c.mel_checked("performDuplicate 0").unwrap();
    std::env::remove_var("AZTEK_SCRIPT_PATH");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(format!("{called:?}").contains("studio"), "{called:?}");
    assert!(format!("{sourced:?}").contains("studio"), "{sourced:?}");
}
