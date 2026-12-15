//! Python reached again from the host while code pyo3 does not see has let go of the GIL. PySide does that around a
//! nested event loop: a script that waits in `processEvents`, or a menu's `exec`, can be under a Qt event that runs a
//! command which runs Python (a script output's Run on a node's menu in the Context View). On 15/12/2026 that ended
//! Aztek: pyo3 still counted the outer script's hold and ran Python with no thread state.
#![cfg(feature = "python")]

use aztek_host::Core;
use serde_json::json;

/// Runs `mel` as a nested event loop would: inside a Python run, with the GIL let go of through the C API alone.
fn with_python_let_go(c: &mut Core, mel: &str) -> Result<serde_json::Value, String> {
    pyo3::Python::attach(|_py| {
        // SAFETY: this thread holds the GIL here; it is given back before the closure ends, as PySide does.
        let saved = unsafe { pyo3::ffi::PyEval_SaveThread() };
        let r = c.mel_checked(mel);
        unsafe { pyo3::ffi::PyEval_RestoreThread(saved) };
        r
    })
}

#[test]
fn python_runs_when_a_nested_event_loop_let_go_of_it() {
    let mut c = Core::new();
    // Python started as the application starts it.
    assert_eq!(c.mel_checked("python(\"1 + 1\")").unwrap(), json!(2));
    assert_eq!(with_python_let_go(&mut c, "python(\"'ok' * 2\")").unwrap(), json!("okok"));
    // A script output, as Run on its node runs it, and a Python error, which stays an error.
    c.mel_checked("createNode -n notes azScriptOut; setAttr notes.language 1; setAttr -type \"string\" notes.script \"azFiles.append('a.txt')\";").unwrap();
    assert_eq!(with_python_let_go(&mut c, "outputRun notes").unwrap(), json!(["a.txt"]));
    let e = with_python_let_go(&mut c, "python(\"raise ValueError('kept')\")").unwrap_err();
    assert!(e.contains("kept"), "{e}");
    // Python is held as before once the loop is over.
    assert_eq!(c.mel_checked("python(\"2 + 2\")").unwrap(), json!(4));
}
