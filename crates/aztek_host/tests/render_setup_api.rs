//! The render setup model for scripts (Mantis, Lighting 6.1d3b1): maya.app.renderSetup.model and the modules beside
//! it, run in the embedded Python. The checks are in render_setup_api.py.
#![cfg(feature = "python")]

use std::ffi::{CStr, CString};

use aztek_host::*;
use serde_json::Value;

fn py(src: &str) {
    let c = CString::new(src).unwrap();
    aztek_python(c.as_ptr());
}

fn log() -> Vec<(i64, String)> {
    let p = aztek_take_log();
    let s = unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned();
    aztek_free(p);
    let v: Value = serde_json::from_str(&s).unwrap();
    v.as_array().unwrap().iter().map(|l| (l["kind"].as_i64().unwrap(), l["text"].as_str().unwrap().to_string())).collect()
}

#[test]
fn scripts_make_edit_and_switch_a_render_setup() {
    aztek_init();
    log();
    py(include_str!("render_setup_api.py"));
    let l = log();
    let errors: Vec<&String> = l.iter().filter(|(k, _)| *k == 2).map(|(_, t)| t).collect();
    assert!(errors.is_empty(), "{errors:#?}");
    assert!(l.iter().any(|(_, t)| t == "render setup api ok"), "{l:?}");
}
