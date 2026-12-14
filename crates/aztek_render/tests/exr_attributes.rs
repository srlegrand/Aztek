//! Text attributes of the caller's own in an EXR's header: written with the image, read back by name.

use aztek_render::output::{exr_attributes, write_exr, write_exr_with};
use glam::Vec4;

fn file(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("aztek-exr-attributes-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

fn layers() -> Vec<(String, Vec<Vec4>)> {
    vec![("RGBA".to_string(), (0..12).map(|i| Vec4::new(i as f32 / 12.0, 0.5, 0.25, 1.0)).collect())]
}

#[test]
fn attributes_come_back_as_written() {
    let path = file("named.exr");
    let named = vec![("aztek:scene".to_string(), "/shows/démo/compute/job/20261214-120000/plan séquence.ma".to_string()), ("aztek:sceneSha256".to_string(), "0f".repeat(32))];
    write_exr_with(&path, 4, 3, &layers(), false, &named).unwrap();
    assert_eq!(exr_attributes(&path).unwrap(), named);
    // The pixels are the ones written with no attribute.
    let plain = file("plain.exr");
    write_exr(&plain, 4, 3, &layers(), false).unwrap();
    assert_eq!(exr_attributes(&plain).unwrap(), Vec::new());
    let read = |p: &std::path::Path| exr::prelude::read_first_flat_layer_from_file(p).unwrap().layer_data.channel_data.list.iter().map(|c| c.sample_data.values_as_f32().collect::<Vec<f32>>()).collect::<Vec<_>>();
    assert_eq!(read(&path), read(&plain));
    assert_eq!(read(&path).len(), 4);
}

#[test]
fn half_floats_carry_them_too() {
    let path = file("half.exr");
    write_exr_with(&path, 4, 3, &layers(), true, &[("note".to_string(), String::new())]).unwrap();
    assert_eq!(exr_attributes(&path).unwrap(), vec![("note".to_string(), String::new())]);
}

#[test]
fn a_name_the_header_cannot_hold_is_refused() {
    let path = file("refused.exr");
    for bad in ["", "scène", &"n".repeat(32)] {
        assert!(write_exr_with(&path, 4, 3, &layers(), false, &[(bad.to_string(), "x".to_string())]).is_err(), "{bad:?}");
    }
    assert!(exr_attributes(&file("not-there.exr")).is_err());
}
