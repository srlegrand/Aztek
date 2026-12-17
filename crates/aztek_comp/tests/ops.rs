use aztek_comp::*;
use std::path::PathBuf;

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("aztek_comp_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-3
}

#[test]
fn frame_numbers_go_into_names() {
    assert_eq!(frame_path("plate.####.exr", 7), "plate.0007.exr");
    assert_eq!(frame_path("plate.%03d.png", 12), "plate.012.png");
    assert_eq!(frame_path("plate.<f>.png", 12), "plate.12.png");
    assert_eq!(frame_path("still.png", 12), "still.png");
    assert_eq!(frame_path("neg.##.png", -3), "neg.-03.png");
    assert_eq!(frame_path("100%.png", 1), "100%.png");
}

#[test]
fn over_puts_a_on_b_and_mix_fades_it() {
    let b = Image::filled(4, 2, [0.0, 0.0, 1.0, 1.0]);
    let mut a = Image::filled(4, 2, [0.5, 0.0, 0.0, 0.5]);
    a.set_channel("Z", vec![9.0; 8]);
    let out = merge(&b, &a, MergeOp::Over, 1.0);
    let p = out.rgba_at(3);
    assert!(close(p[0], 0.5) && close(p[2], 0.5) && close(p[3], 1.0), "{p:?}");
    // A's other channels are not B's: they do not come through.
    assert!(out.channel("Z").is_none());
    let half = merge(&b, &a, MergeOp::Over, 0.5);
    assert!(close(half.rgba_at(0)[0], 0.25));
    let none = merge(&b, &a, MergeOp::Over, 0.0);
    assert_eq!(none.rgba_at(0), b.rgba_at(0));
}

#[test]
fn every_merge_operation_does_what_it_says() {
    let b = Image::filled(1, 1, [0.4, 0.4, 0.4, 1.0]);
    let a = Image::filled(1, 1, [0.2, 0.2, 0.2, 0.5]);
    let want = [
        ("over", 0.2 + 0.4 * 0.5),
        ("under", 0.4),
        ("plus", 0.6),
        ("minus", 0.2),
        ("multiply", 0.08),
        ("screen", 0.2 + 0.4 - 0.08),
        ("difference", 0.2),
        ("max", 0.4),
        ("min", 0.2),
        ("in", 0.2),
        ("out", 0.0),
        ("atop", 0.2 + 0.4 * 0.5),
    ];
    for (i, (name, v)) in want.iter().enumerate() {
        let op = MergeOp::from_index(i);
        assert_eq!(op.name(), *name);
        let r = merge(&b, &a, op, 1.0).rgba_at(0)[0];
        assert!(close(r, *v as f32), "{name}: {r} not {v}");
    }
}

#[test]
fn a_smaller_or_larger_than_b_is_clear_past_its_edge_or_cut() {
    let b = Image::filled(4, 4, [1.0, 1.0, 1.0, 1.0]);
    let a = Image::filled(2, 2, [0.0, 0.0, 0.0, 1.0]);
    let out = merge(&b, &a, MergeOp::Over, 1.0);
    assert_eq!((out.width, out.height), (4, 4));
    assert!(close(out.rgba_at(0)[0], 0.0));
    assert!(close(out.rgba_at(15)[0], 1.0));
    let big = Image::filled(8, 8, [0.0, 0.0, 0.0, 1.0]);
    assert_eq!(merge(&b, &big, MergeOp::Over, 1.0).width, 4);
}

#[test]
fn grade_maps_black_and_white_points_and_leaves_alpha() {
    let mut img = Image::filled(2, 1, [0.2, 0.5, 1.0, 0.3]);
    img.set_channel("R", vec![0.2, 0.6]);
    let g = Grade { blackpoint: [0.2; 3], whitepoint: [0.6; 3], ..Grade::default() };
    let out = grade(&img, &g);
    assert!(close(out.channel("R").unwrap()[0], 0.0));
    assert!(close(out.channel("R").unwrap()[1], 1.0));
    assert!(close(out.channel("A").unwrap()[0], 0.3));
    let gain = grade(&img, &Grade { gain: [2.0, 1.0, 1.0], ..Grade::default() });
    assert!(close(gain.channel("R").unwrap()[1], 1.2));
    let gamma = grade(&Image::filled(1, 1, [0.25, 0.25, 0.25, 1.0]), &Grade { gamma: [2.0; 3], ..Grade::default() });
    assert!(close(gamma.rgba_at(0)[0], 0.5));
    // A whitepoint on the blackpoint does not divide by zero.
    let flat = grade(&img, &Grade { blackpoint: [0.5; 3], whitepoint: [0.5; 3], ..Grade::default() });
    assert!(flat.channel("G").unwrap().iter().all(|v| v.is_finite()));
}

#[test]
fn transform_moves_turns_and_scales() {
    let mut img = Image::new(5, 5);
    // One white pixel at x 1 from the left, y 1 from the bottom (row 3 from the top).
    img.channel_mut("R").unwrap()[3 * 5 + 1] = 1.0;
    let moved = transform(&img, &Transform { translate: [2.0, 1.0], ..Transform::default() });
    assert!(close(moved.channel("R").unwrap()[2 * 5 + 3], 1.0));
    let turned = transform(&img, &Transform { rotate: 180.0, ..Transform::default() });
    assert!(close(turned.channel("R").unwrap()[5 + 3], 1.0), "{:?}", turned.channel("R"));
    let gone = transform(&img, &Transform { translate: [100.0, 0.0], ..Transform::default() });
    assert!(gone.channel("R").unwrap().iter().all(|v| *v == 0.0));
    let zero = transform(&img, &Transform { scale: [0.0, 1.0], ..Transform::default() });
    assert!(zero.channel("R").unwrap().iter().all(|v| *v == 0.0));
    let nan = transform(&img, &Transform { rotate: f32::NAN, ..Transform::default() });
    assert!(nan.channel("R").unwrap().iter().all(|v| v.is_finite()));
}

#[test]
fn blur_spreads_and_keeps_the_total() {
    let mut img = Image::new(21, 21);
    img.channel_mut("G").unwrap()[10 * 21 + 10] = 1.0;
    let out = blur(&img, [6.0, 6.0]);
    let g = out.channel("G").unwrap();
    let total: f32 = g.iter().sum();
    assert!(close(total, 1.0), "{total}");
    assert!(g[10 * 21 + 10] < 0.2 && g[10 * 21 + 11] > 0.0);
    assert_eq!(blur(&img, [0.0, 0.0]), img);
    // Larger than the picture: it is kept to the picture's size and does not take forever.
    let huge = blur(&img, [1.0e9, 1.0e9]);
    assert!(huge.channel("G").unwrap().iter().all(|v| v.is_finite()));
}

#[test]
fn keyer_takes_a_green_backing_away() {
    let mut img = Image::filled(2, 1, [0.1, 0.9, 0.1, 1.0]);
    img.set_channel("R", vec![0.1, 0.8]);
    img.set_channel("G", vec![0.9, 0.3]);
    img.set_channel("B", vec![0.1, 0.2]);
    let out = keyer(&img, &Key::default());
    let a = out.channel("A").unwrap();
    assert!(close(a[0], 0.0) && close(a[1], 1.0), "{a:?}");
    assert!(close(out.channel("R").unwrap()[0], 0.0));
    let lum = keyer(&Image::filled(1, 1, [1.0, 1.0, 1.0, 1.0]), &Key { on: KeyOn::Luminance, premultiply: false, ..Key::default() });
    assert!(close(lum.rgba_at(0)[3], 1.0));
}

#[test]
fn shuffle_brings_an_aov_into_the_main_picture() {
    let mut img = Image::filled(1, 1, [1.0, 1.0, 1.0, 1.0]);
    img.set_channel("diffuse.B", vec![0.3]);
    img.set_channel("diffuse.R", vec![0.1]);
    img.set_channel("diffuse.G", vec![0.2]);
    img.set_channel("Z", vec![5.0]);
    assert_eq!(img.layers(), vec!["rgba", "diffuse", "Z"]);
    assert_eq!(img.layer_channels("diffuse"), vec!["diffuse.R", "diffuse.G", "diffuse.B"]);
    let out = shuffle(&img, "diffuse", "rgba").unwrap();
    assert_eq!(out.rgba_at(0), [0.1, 0.2, 0.3, 1.0]);
    let depth = shuffle(&img, "Z", "rgba").unwrap();
    assert_eq!(depth.rgba_at(0), [5.0, 5.0, 5.0, 1.0]);
    let kept = shuffle(&img, "rgba", "beauty").unwrap();
    assert_eq!(kept.channel("beauty.R"), Some(&[1.0][..]));
    let err = shuffle(&img, "specular", "rgba").unwrap_err();
    assert!(err.contains("specular") && err.contains("diffuse"), "{err}");
}

#[test]
fn files_round_trip_with_their_layers() {
    let d = dir("files");
    let mut img = Image::filled(3, 2, [0.25, 0.5, 0.75, 1.0]);
    img.set_channel("diffuse.R", vec![0.1; 6]);
    let exr = d.join("sub/out.0001.exr");
    write(&img, &exr, WriteOptions { all_channels: true, half: false }).unwrap();
    let back = read(&exr).unwrap();
    assert_eq!((back.width, back.height), (3, 2));
    assert!(back.channel("diffuse.R").is_some());
    assert!(close(back.rgba_at(0)[1], 0.5));
    let main = d.join("main.exr");
    write(&img, &main, WriteOptions { all_channels: false, half: true }).unwrap();
    assert!(read(&main).unwrap().channel("diffuse.R").is_none());
    let png = d.join("out.png");
    write(&img, &png, WriteOptions::default()).unwrap();
    let back = read(&png).unwrap();
    assert!((back.rgba_at(0)[1] - 0.5).abs() < 0.01, "{:?}", back.rgba_at(0));
    for ext in ["jpg", "tif"] {
        let p = d.join(format!("out.{ext}"));
        write(&img, &p, WriteOptions::default()).unwrap();
        let back = read(&p).unwrap();
        assert!((back.rgba_at(0)[2] - 0.75).abs() < 0.03, "{ext}: {:?}", back.rgba_at(0));
    }
    // No partial file is left beside a finished one.
    assert!(std::fs::read_dir(&d).unwrap().all(|e| !e.unwrap().file_name().to_string_lossy().contains("partial")));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn bad_files_and_sizes_are_errors_not_crashes() {
    let d = dir("bad");
    assert!(read(&d.join("missing.exr")).unwrap_err().contains("not there"));
    assert!(read(&d).unwrap_err().contains("folder"));
    let junk = d.join("junk.exr");
    std::fs::write(&junk, b"not an exr at all").unwrap();
    assert!(read(&junk).is_err());
    let junk_png = d.join("junk.png");
    std::fs::write(&junk_png, b"").unwrap();
    assert!(read(&junk_png).is_err());
    let img = Image::new(2, 2);
    assert!(write(&img, &d.join("out.gif"), WriteOptions::default()).unwrap_err().contains("not .gif"));
    assert!(write(&Image::new(0, 0), &d.join("empty.png"), WriteOptions::default()).is_err());
    assert!(check_size(MAX_SIDE + 1, 1).is_err());
    // A file where its folder should be.
    std::fs::write(d.join("taken"), b"x").unwrap();
    assert!(write(&img, &d.join("taken/out.png"), WriteOptions::default()).is_err());
    // A write that fails leaves the file that was there as it was.
    let kept = d.join("kept.exr");
    write(&img, &kept, WriteOptions::default()).unwrap();
    let before = std::fs::read(&kept).unwrap();
    let mut no_channels = Image::new(2, 2);
    no_channels.channels.retain(|(n, _)| n == "Z");
    assert!(write(&no_channels, &kept, WriteOptions::default()).is_err());
    assert_eq!(std::fs::read(&kept).unwrap(), before);
    let _ = std::fs::remove_dir_all(&d);
}
