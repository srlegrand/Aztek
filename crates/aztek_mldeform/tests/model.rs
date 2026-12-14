//! The learned deformer's arithmetic by itself: training, the model's file and the file of poses, and what each says
//! when it is handed something that is not what it should be.

use aztek_mldeform::{memory_needed, read_samples, train, train_going, Model, SamplesWriter, TrainSettings};
use std::path::PathBuf;

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("aztek-mldeform-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Poses of two joints, each bending one way, and a mesh of four points that follows them along two shapes.
fn poses(count: usize) -> (Vec<Vec<f64>>, Vec<Vec<f64>>) {
    let (mut inputs, mut deltas) = (Vec::new(), Vec::new());
    for i in 0..count {
        let t = i as f64 / (count - 1) as f64;
        let (a, b) = (t * 1.2, (1.0 - t) * 0.7);
        inputs.push(vec![a.cos(), a.sin(), 0.0, -a.sin(), a.cos(), 0.0, b.cos(), 0.0, b.sin(), 0.0, 1.0, 0.0]);
        let (u, v) = (a.sin() * 0.5, b * b);
        deltas.push(vec![u, 0.0, 0.0, 0.0, v, 0.0, u * 0.5, v * 0.25, 0.0, 0.1, 0.1, 0.1]);
    }
    (inputs, deltas)
}

#[test]
fn a_model_learns_its_poses_and_is_the_same_every_time() {
    let (inputs, deltas) = poses(24);
    let settings = TrainSettings { epochs: 400, ..Default::default() };
    let (model, error) = train(&inputs, &deltas, 2, &settings).unwrap();
    assert!(error < 0.05, "off by {error}");
    assert_eq!((model.joints, model.points), (2, 4));
    assert!(model.shapes.len() <= 2, "two things vary, so two shapes at most: {}", model.shapes.len());
    let got = model.deltas(&inputs[7]);
    assert!((got[0].x - deltas[7][0]).abs() < 0.1);
    // The same poses, settings and seed give the same model to the last bit, with progress said or not.
    let mut said = Vec::new();
    let (again, error_again) = train_going(&inputs, &deltas, 2, &settings, &mut |t| said.push(t)).unwrap();
    assert_eq!(model, again);
    assert_eq!(error, error_again);
    assert!(said[0].contains("24 poses"), "{:?}", said.first());
    assert_eq!(said.last().map(String::as_str), Some("pass 400 of 400"));
    assert_eq!(said.len(), 401);
}

#[test]
fn what_cannot_be_learned_from_is_said() {
    let (inputs, deltas) = poses(8);
    let s = TrainSettings::default();
    assert!(train(&inputs[..1], &deltas[..1], 2, &s).unwrap_err().contains("two poses"));
    assert!(train(&[], &[], 2, &s).unwrap_err().contains("two poses"));
    assert!(train(&inputs, &deltas[..7], 2, &s).unwrap_err().contains("two poses"));
    let mut ragged = deltas.clone();
    ragged[3].pop();
    assert!(train(&inputs, &ragged, 2, &s).unwrap_err().contains("same joints and points"));
    let none: Vec<Vec<f64>> = vec![Vec::new(); 8];
    assert!(train(&inputs, &none, 2, &s).unwrap_err().contains("same joints and points"));
    for bad in [f64::NAN, f64::INFINITY] {
        let mut broken = deltas.clone();
        broken[5][2] = bad;
        assert!(train(&inputs, &broken, 2, &s).unwrap_err().contains("not one"));
        let mut broken = inputs.clone();
        broken[0][0] = bad;
        assert!(train(&broken, &deltas, 2, &s).unwrap_err().contains("not one"));
    }
    // Poses that are all the same have nothing to learn: a model with no shapes, which adds the same to every pose.
    let same: Vec<Vec<f64>> = vec![deltas[0].clone(); 8];
    let (model, error) = train(&inputs, &same, 2, &TrainSettings { epochs: 5, ..Default::default() }).unwrap();
    assert!(model.shapes.is_empty() && error < 1e-9, "{} shapes, off by {error}", model.shapes.len());
    assert!((model.deltas(&inputs[2])[0].x - same[0][0]).abs() < 1e-12);
}

#[test]
fn a_model_comes_back_from_its_file_as_it_was() {
    let d = dir("model");
    let (inputs, deltas) = poses(12);
    let (model, _) = train(&inputs, &deltas, 2, &TrainSettings { epochs: 30, ..Default::default() }).unwrap();
    let file = d.join("deep").join("er").join("model.safetensors");
    model.save(&file).unwrap();
    assert_eq!(Model::load(&file).unwrap(), model);
    // Nothing is left beside it from the writing.
    let beside: Vec<_> = std::fs::read_dir(file.parent().unwrap()).unwrap().flatten().map(|e| e.file_name()).collect();
    assert_eq!(beside.len(), 1, "{beside:?}");
    // Written again over itself, it is the same file.
    model.save(&file).unwrap();
    assert_eq!(Model::load(&file).unwrap(), model);
    // A model with no shapes comes back too.
    let same: Vec<Vec<f64>> = vec![deltas[0].clone(); 12];
    let (flat, _) = train(&inputs, &same, 2, &TrainSettings { epochs: 2, ..Default::default() }).unwrap();
    flat.save(&file).unwrap();
    assert_eq!(Model::load(&file).unwrap(), flat);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_file_that_is_no_model_says_so() {
    let d = dir("no-model");
    let (inputs, deltas) = poses(12);
    let (model, _) = train(&inputs, &deltas, 2, &TrainSettings { epochs: 10, ..Default::default() }).unwrap();
    let file = d.join("model.safetensors");
    model.save(&file).unwrap();
    let whole = std::fs::read(&file).unwrap();
    let other = d.join("other.safetensors");
    assert!(Model::load(&d.join("missing.safetensors")).is_err());
    // Empty, a few bytes, words, a header that claims more than the file has, and the file cut short at many
    // lengths: an error each time, never a panic.
    for bytes in [Vec::new(), vec![1, 2, 3], b"not a model at all, only words".to_vec(), u64::MAX.to_le_bytes().to_vec(), [&u64::MAX.to_le_bytes()[..], b"{}"].concat()] {
        std::fs::write(&other, &bytes).unwrap();
        assert!(Model::load(&other).unwrap_err().contains("not a learned deformer's model"));
    }
    for cut in (0..whole.len()).step_by(5) {
        std::fs::write(&other, &whole[..cut]).unwrap();
        assert!(Model::load(&other).is_err(), "cut at {cut} of {}", whole.len());
    }
    // A safetensors file of another kind of model.
    let header = br#"{"__metadata__":{"format":"pt"},"w":{"dtype":"F32","shape":[1],"data_offsets":[0,4]}}"#;
    std::fs::write(&other, [&(header.len() as u64).to_le_bytes()[..], header, &[0u8; 4]].concat()).unwrap();
    assert!(Model::load(&other).unwrap_err().contains("not marked as one"));
    // One whose layers were made for other joints than it says.
    let mut wrong = model.clone();
    wrong.joints = 3;
    wrong.save(&other).unwrap();
    assert!(Model::load(&other).unwrap_err().contains("do not fit together"));
    // A folder where the file should go.
    assert!(model.save(&d).is_err());
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn the_poses_come_back_from_their_file_as_they_were() {
    let d = dir("poses");
    let (inputs, deltas) = poses(9);
    let file = d.join("a").join("poses.bin");
    let mut w = SamplesWriter::create(&file, 2, 12, 12).unwrap();
    for (x, y) in inputs.iter().zip(&deltas) {
        w.push(x, y).unwrap();
    }
    // A pose of another size is refused and leaves the file as it was.
    assert!(w.push(&inputs[0][..5], &deltas[0]).is_err());
    assert!(w.push(&inputs[0], &[]).is_err());
    assert_eq!(w.finish().unwrap(), 9);
    let back = read_samples(&file).unwrap();
    assert_eq!((back.joints, &back.inputs, &back.deltas), (2, &inputs, &deltas));
    // Cut short, empty, something else, missing: said, never a panic. A file with its start and no pose reads as none.
    let whole = std::fs::read(&file).unwrap();
    let other = d.join("other.bin");
    for cut in 0..whole.len() {
        std::fs::write(&other, &whole[..cut]).unwrap();
        match read_samples(&other) {
            Ok(s) => assert!(cut >= 32 && (cut - 32) % (24 * 8) == 0 && s.inputs.len() == (cut - 32) / (24 * 8), "cut at {cut}"),
            Err(e) => assert!(e.contains("not a file of poses"), "{e}"),
        }
    }
    std::fs::write(&other, b"words, and more words than a start takes up").unwrap();
    assert!(read_samples(&other).unwrap_err().contains("does not start as one"));
    let sizes = [b"AZMLDS1\n".as_slice(), &2u64.to_le_bytes(), &0u64.to_le_bytes(), &0u64.to_le_bytes()].concat();
    std::fs::write(&other, &sizes).unwrap();
    assert!(read_samples(&other).unwrap_err().contains("no size"));
    let sizes = [b"AZMLDS1\n".as_slice(), &2u64.to_le_bytes(), &u64::MAX.to_le_bytes(), &u64::MAX.to_le_bytes()].concat();
    std::fs::write(&other, &sizes).unwrap();
    assert!(read_samples(&other).unwrap_err().contains("no size"));
    assert!(read_samples(&d.join("missing.bin")).is_err());
    assert!(read_samples(&d).is_err());
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn more_poses_and_points_need_more_memory() {
    let small = memory_needed(30, 18, 3 * 100, 16, 48);
    assert!(small >= 64 << 20 && small < 80 << 20, "{small}");
    // A thousand poses of a hundred thousand points are 2.4 GB as they stand, and are held twice.
    let large = memory_needed(1000, 600, 300_000, 16, 48);
    assert!(large > 4_800_000_000 && large < 6_000_000_000, "{large}");
    assert!(memory_needed(500, 600, 300_000, 16, 48) < large * 6 / 10);
    // Numbers no machine has do not wrap round to a small one.
    assert_eq!(memory_needed(usize::MAX, usize::MAX, usize::MAX, usize::MAX, usize::MAX), u64::MAX);
}
