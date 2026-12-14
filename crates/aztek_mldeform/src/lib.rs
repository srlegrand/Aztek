//! The learned deformer's arithmetic, with no scene in it: the model, how it is trained, and the two files that go
//! between Aztek and the worker program that does the training (the poses to learn from, and the trained model).
//!
//! The scene's `azMLDeformer` node uses the model every time a pose changes (`aztek_scene::deform_ml`); the worker
//! program trains one (`aztek_ml::worker`). Both read this crate, so neither needs the other.
//!
//! Everything here is plain arithmetic: no library, nothing to install, the same answer on every machine.

use glam::{DMat4, DVec3};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::path::Path;

/// A trained model: a network from pose features to shape amounts, and the shapes.
#[derive(Debug, Clone, PartialEq)]
pub struct Model {
    pub joints: usize,
    pub points: usize,
    /// Layers in order: (rows, columns, weights by row, biases). The last has one row per shape.
    pub layers: Vec<(usize, usize, Vec<f64>, Vec<f64>)>,
    /// What one unit of the network's output is worth, in the scene's units.
    pub scale: f64,
    /// What the slow mesh adds on average: 3 numbers a point.
    pub mean: Vec<f64>,
    /// The shapes: each 3 numbers a point, of unit length.
    pub shapes: Vec<Vec<f64>>,
}

/// The features of a pose: two columns of each joint's rotation, six numbers a joint. Unlike angles they have no jump
/// where a rotation wraps round.
pub fn features(matrices: &[DMat4]) -> Vec<f64> {
    let mut out = Vec::with_capacity(matrices.len() * 6);
    for m in matrices {
        let (x, y) = (m.x_axis.truncate().normalize_or_zero(), m.y_axis.truncate().normalize_or_zero());
        out.extend([x.x, x.y, x.z, y.x, y.y, y.z]);
    }
    out
}

impl Model {
    /// The network's answer for a pose: how much of each shape.
    pub fn amounts(&self, input: &[f64]) -> Vec<f64> {
        let mut x = input.to_vec();
        let last = self.layers.len().saturating_sub(1);
        for (k, (rows, cols, w, b)) in self.layers.iter().enumerate() {
            let mut y = b.clone();
            for r in 0..*rows {
                let row = &w[r * cols..(r + 1) * cols];
                y[r] += row.iter().zip(&x).map(|(a, b)| a * b).sum::<f64>();
                if k < last {
                    y[r] = y[r].tanh();
                }
            }
            x = y;
        }
        x
    }

    /// What to add to each point for a pose.
    pub fn deltas(&self, input: &[f64]) -> Vec<DVec3> {
        let amounts = self.amounts(input);
        let mut d = self.mean.clone();
        for (shape, a) in self.shapes.iter().zip(&amounts) {
            let a = a * self.scale;
            for (x, s) in d.iter_mut().zip(shape) {
                *x += s * a;
            }
        }
        d.chunks_exact(3).map(|c| DVec3::new(c[0], c[1], c[2])).collect()
    }

    /// As one list of numbers, the way the node keeps it.
    pub fn to_floats(&self) -> Vec<f64> {
        let mut v = vec![1.0, self.joints as f64, self.points as f64, self.layers.len() as f64, self.shapes.len() as f64, self.scale];
        for (rows, cols, w, b) in &self.layers {
            v.extend([*rows as f64, *cols as f64]);
            v.extend(w);
            v.extend(b);
        }
        v.extend(&self.mean);
        for s in &self.shapes {
            v.extend(s);
        }
        v
    }

    pub fn from_floats(v: &[f64]) -> Option<Model> {
        if v.len() < 6 || v[0] != 1.0 {
            return None;
        }
        let (joints, points, layer_count, shape_count, scale) = (v[1] as usize, v[2] as usize, v[3] as usize, v[4] as usize, v[5]);
        let mut at: usize = 6;
        let mut take = |n: usize| -> Option<Vec<f64>> {
            let s = v.get(at..at.checked_add(n)?)?.to_vec();
            at += n;
            Some(s)
        };
        let mut layers = Vec::new();
        for _ in 0..layer_count.min(64) {
            let head = take(2)?;
            let (rows, cols) = (head[0] as usize, head[1] as usize);
            layers.push((rows, cols, take(rows.checked_mul(cols)?)?, take(rows)?));
        }
        let mean = take(points.checked_mul(3)?)?;
        let mut shapes = Vec::new();
        for _ in 0..shape_count.min(4096) {
            shapes.push(take(points * 3)?);
        }
        Some(Model { joints, points, layers, scale, mean, shapes })
    }

    /// The tensors a model file holds: name, shape, values.
    pub fn tensors(&self) -> Vec<(String, Vec<usize>, Vec<f64>)> {
        let mut t = Vec::new();
        for (k, (rows, cols, w, b)) in self.layers.iter().enumerate() {
            t.push((format!("layers.{k}.weight"), vec![*rows, *cols], w.clone()));
            t.push((format!("layers.{k}.bias"), vec![*rows], b.clone()));
        }
        t.push(("mean".into(), vec![self.points, 3], self.mean.clone()));
        t.push(("shapes".into(), vec![self.shapes.len(), self.points, 3], self.shapes.concat()));
        t
    }

    /// Writes the model as a safetensors file, marked as a deformer so any reader of model files knows what it is.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let tensors = self.tensors();
        let mut header = serde_json::Map::new();
        header.insert(
            "__metadata__".into(),
            json!({"aztek.kind": "deformer", "aztek.architecture": "pose-mlp", "aztek.joints": self.joints.to_string(), "aztek.points": self.points.to_string(), "aztek.scale": self.scale.to_string()}),
        );
        let mut offset = 0usize;
        for (name, shape, values) in &tensors {
            let bytes = values.len() * 8;
            header.insert(name.clone(), json!({"dtype": "F64", "shape": shape, "data_offsets": [offset, offset + bytes]}));
            offset += bytes;
        }
        let mut text = serde_json::to_vec(&Value::Object(header))?;
        // The header ends on an 8 byte boundary, as the format asks.
        while text.len() % 8 != 0 {
            text.push(b' ');
        }
        let mut out = Vec::with_capacity(8 + text.len() + offset);
        out.extend((text.len() as u64).to_le_bytes());
        out.extend(text);
        for (_, _, values) in &tensors {
            for v in values {
                out.extend(v.to_le_bytes());
            }
        }
        if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir)?;
        }
        // Whole or not at all: written beside its place and moved there, so that a training ended half way through
        // the writing leaves no half model behind.
        let mut name = path.file_name().map(|n| n.to_os_string()).unwrap_or_default();
        name.push(format!(".{}.part", std::process::id()));
        let part = path.with_file_name(name);
        let written = std::fs::write(&part, out).and_then(|_| std::fs::rename(&part, path));
        if written.is_err() {
            let _ = std::fs::remove_file(&part);
        }
        written
    }

    /// Reads a model back from the file `save` wrote. Says what is wrong with a file that is not one.
    pub fn load(path: &Path) -> Result<Model, String> {
        let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let bad = |what: &str| format!("{}: not a learned deformer's model ({what})", path.display());
        let length = bytes.get(..8).map(|b| u64::from_le_bytes(b.try_into().expect("8 bytes")) as usize).ok_or_else(|| bad("too short"))?;
        let text = bytes.get(8..8usize.checked_add(length).ok_or_else(|| bad("its header's length"))?).ok_or_else(|| bad("its header is cut short"))?;
        let header: Value = serde_json::from_slice(text).map_err(|e| bad(&format!("its header: {e}")))?;
        let meta = &header["__metadata__"];
        if meta["aztek.kind"] != "deformer" {
            return Err(bad("it is not marked as one"));
        }
        let data = &bytes[8 + length..];
        let tensor = |name: &str| -> Result<(Vec<usize>, Vec<f64>), String> {
            let t = &header[name];
            let shape: Vec<usize> = t["shape"].as_array().ok_or_else(|| bad(&format!("no {name}")))?.iter().map(|d| d.as_u64().unwrap_or(0) as usize).collect();
            let (from, to) = (t["data_offsets"][0].as_u64().unwrap_or(0) as usize, t["data_offsets"][1].as_u64().unwrap_or(0) as usize);
            let count = shape.iter().try_fold(1usize, |a, &d| a.checked_mul(d)).ok_or_else(|| bad(&format!("the size of {name}")))?;
            let part = data.get(from..to).filter(|p| t["dtype"] == "F64" && count.checked_mul(8) == Some(p.len())).ok_or_else(|| bad(&format!("{name} is cut short")))?;
            Ok((shape, part.chunks_exact(8).map(|c| f64::from_le_bytes(c.try_into().expect("8 bytes"))).collect()))
        };
        let number = |key: &str| meta[key].as_str().and_then(|v| v.parse::<f64>().ok()).ok_or_else(|| bad(&format!("no {key}")));
        let (joints, points, scale) = (number("aztek.joints")? as usize, number("aztek.points")? as usize, number("aztek.scale")?);
        let mut layers = Vec::new();
        while header.get(format!("layers.{}.weight", layers.len())).is_some() && layers.len() < 64 {
            let k = layers.len();
            let (shape, w) = tensor(&format!("layers.{k}.weight"))?;
            let (_, b) = tensor(&format!("layers.{k}.bias"))?;
            if shape.len() != 2 || b.len() != shape[0] {
                return Err(bad(&format!("the shape of layer {k}")));
            }
            layers.push((shape[0], shape[1], w, b));
        }
        let (_, mean) = tensor("mean")?;
        let (shape, all) = tensor("shapes")?;
        if mean.len() != points * 3 || shape.len() != 3 || shape[1] != points || shape[2] != 3 {
            return Err(bad("its shapes are not for its points"));
        }
        let shapes = if points == 0 { Vec::new() } else { all.chunks_exact(points * 3).map(<[f64]>::to_vec).collect() };
        let model = Model { joints, points, layers, scale, mean, shapes };
        // What a network is made of has to fit together, or using it would read past an end.
        let mut width = joints * 6;
        for (rows, cols, w, b) in &model.layers {
            if *cols != width || w.len() != rows * cols || b.len() != *rows {
                return Err(bad("its layers do not fit together"));
            }
            width = *rows;
        }
        if model.layers.is_empty() || width != model.shapes.len() {
            return Err(bad("its last layer and its shapes do not fit together"));
        }
        Ok(model)
    }
}

/// The eigenvalues and eigenvectors of a symmetric matrix (n by n, by row), largest first, by Jacobi's rotations.
pub fn symmetric_eigen(a: &[f64], n: usize) -> (Vec<f64>, Vec<Vec<f64>>) {
    let mut a = a.to_vec();
    let mut v = vec![0.0; n * n];
    for i in 0..n {
        v[i * n + i] = 1.0;
    }
    for _ in 0..60 {
        let off: f64 = (0..n).flat_map(|i| (0..n).filter(move |&j| j != i).map(move |j| (i, j))).map(|(i, j)| a[i * n + j] * a[i * n + j]).sum();
        let diag: f64 = (0..n).map(|i| a[i * n + i] * a[i * n + i]).sum();
        if off <= 1e-22 * diag.max(1e-300) {
            break;
        }
        for p in 0..n {
            for q in p + 1..n {
                let apq = a[p * n + q];
                if apq.abs() < 1e-300 {
                    continue;
                }
                let theta = (a[q * n + q] - a[p * n + p]) / (2.0 * apq);
                let t = theta.signum() / (theta.abs() + (theta * theta + 1.0).sqrt());
                let t = if theta == 0.0 { 1.0 } else { t };
                let c = 1.0 / (t * t + 1.0).sqrt();
                let s = t * c;
                for k in 0..n {
                    let (akp, akq) = (a[k * n + p], a[k * n + q]);
                    a[k * n + p] = c * akp - s * akq;
                    a[k * n + q] = s * akp + c * akq;
                }
                for k in 0..n {
                    let (apk, aqk) = (a[p * n + k], a[q * n + k]);
                    a[p * n + k] = c * apk - s * aqk;
                    a[q * n + k] = s * apk + c * aqk;
                }
                for k in 0..n {
                    let (vkp, vkq) = (v[k * n + p], v[k * n + q]);
                    v[k * n + p] = c * vkp - s * vkq;
                    v[k * n + q] = s * vkp + c * vkq;
                }
            }
        }
    }
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&i, &j| a[j * n + j].total_cmp(&a[i * n + i]));
    let values = order.iter().map(|&i| a[i * n + i]).collect();
    let vectors = order.iter().map(|&i| (0..n).map(|k| v[k * n + i]).collect()).collect();
    (values, vectors)
}

pub struct TrainSettings {
    pub shapes: usize,
    pub hidden: usize,
    pub epochs: usize,
    pub seed: u64,
}

impl Default for TrainSettings {
    fn default() -> Self {
        TrainSettings { shapes: 16, hidden: 48, epochs: 600, seed: 1 }
    }
}

/// Trains a model from samples: each a pose's features and what the slow mesh adds there (3 numbers a point).
/// Returns the model and how far off it is on the samples it learned from, as the root of the mean squared distance.
pub fn train(inputs: &[Vec<f64>], deltas: &[Vec<f64>], joints: usize, settings: &TrainSettings) -> Result<(Model, f64), String> {
    train_going(inputs, deltas, joints, settings, &mut |_| {})
}

/// `train`, saying how far it is through `going` in words fit to show: once before the shapes are worked out, then at
/// every pass over the poses.
pub fn train_going(inputs: &[Vec<f64>], deltas: &[Vec<f64>], joints: usize, settings: &TrainSettings, going: &mut dyn FnMut(String)) -> Result<(Model, f64), String> {
    let samples = inputs.len();
    if samples < 2 || deltas.len() != samples {
        return Err("it takes two poses or more to learn from".into());
    }
    let (width, size) = (inputs[0].len(), deltas[0].len());
    if size == 0 || size % 3 != 0 || deltas.iter().any(|d| d.len() != size) || inputs.iter().any(|x| x.len() != width) {
        return Err("the poses do not all have the same joints and points".into());
    }
    if inputs.iter().chain(deltas).any(|v| v.iter().any(|x| !x.is_finite())) {
        return Err("a pose has a number that is not one (a point or a joint is at infinity or nowhere)".into());
    }
    going(format!("working out the shapes of {samples} poses"));
    // The shapes: what the samples have in common, largest first.
    let mut mean = vec![0.0; size];
    for d in deltas {
        for (m, x) in mean.iter_mut().zip(d) {
            *m += x / samples as f64;
        }
    }
    let centred: Vec<Vec<f64>> = deltas.iter().map(|d| d.iter().zip(&mean).map(|(x, m)| x - m).collect()).collect();
    let mut gram = vec![0.0; samples * samples];
    for i in 0..samples {
        for j in i..samples {
            let dot: f64 = centred[i].iter().zip(&centred[j]).map(|(a, b)| a * b).sum();
            gram[i * samples + j] = dot;
            gram[j * samples + i] = dot;
        }
    }
    let (values, vectors) = symmetric_eigen(&gram, samples);
    let total: f64 = values.iter().map(|v| v.max(0.0)).sum();
    // Under this, what is left is what the arithmetic lost on the way and no shape: poses that are all the same
    // then give no shape at all, not one made of rounding.
    let floor = deltas.iter().flatten().map(|x| x * x).sum::<f64>() * 1e-24;
    let mut shapes = Vec::new();
    let mut amounts: Vec<Vec<f64>> = vec![Vec::new(); samples];
    for (value, vector) in values.iter().zip(&vectors).take(settings.shapes.max(1)) {
        if *value <= total * 1e-10 || *value <= floor || *value <= 0.0 {
            break;
        }
        let length = value.sqrt();
        let mut shape = vec![0.0; size];
        for (s, c) in vector.iter().zip(&centred) {
            for (x, y) in shape.iter_mut().zip(c) {
                *x += y * s / length;
            }
        }
        shapes.push(shape);
        for (s, a) in vector.iter().zip(amounts.iter_mut()) {
            a.push(s * length);
        }
    }
    // The network's outputs are in units of the largest shape's spread, so the big shapes weigh most in the error.
    let scale = amounts.iter().map(|a| a.first().copied().unwrap_or(0.0).abs()).fold(0.0, f64::max).max(1e-12);
    let outputs = shapes.len();
    let targets: Vec<Vec<f64>> = amounts.iter().map(|a| a.iter().map(|x| x / scale).collect()).collect();

    let mut state = settings.seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let mut random = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
    };
    let hidden = settings.hidden.max(1);
    let sizes = [(hidden, width), (hidden, hidden), (outputs, hidden)];
    let mut layers: Vec<(usize, usize, Vec<f64>, Vec<f64>)> = sizes.iter().map(|&(rows, cols)| (rows, cols, (0..rows * cols).map(|_| random() * (1.0 / cols.max(1) as f64).sqrt()).collect(), vec![0.0; rows])).collect();
    let count: usize = layers.iter().map(|l| l.2.len() + l.3.len()).sum();
    let (mut m1, mut m2) = (vec![0.0; count], vec![0.0; count]);
    let last = layers.len() - 1;
    for epoch in 0..settings.epochs.max(1) {
        going(format!("pass {} of {}", epoch + 1, settings.epochs.max(1)));
        let mut grads: Vec<(Vec<f64>, Vec<f64>)> = layers.iter().map(|l| (vec![0.0; l.2.len()], vec![0.0; l.3.len()])).collect();
        for (x, target) in inputs.iter().zip(&targets) {
            // Forward, keeping each layer's output.
            let mut acts: Vec<Vec<f64>> = vec![x.clone()];
            for (k, (rows, cols, w, b)) in layers.iter().enumerate() {
                let input = &acts[k];
                let mut y = b.clone();
                for r in 0..*rows {
                    y[r] += w[r * cols..(r + 1) * cols].iter().zip(input).map(|(a, b)| a * b).sum::<f64>();
                    if k < last {
                        y[r] = y[r].tanh();
                    }
                }
                acts.push(y);
            }
            // Back: the error at the output, then down through each layer.
            let mut err: Vec<f64> = acts[last + 1].iter().zip(target).map(|(y, t)| 2.0 * (y - t) / (samples * outputs.max(1)) as f64).collect();
            for k in (0..=last).rev() {
                let (rows, cols, w, _) = &layers[k];
                if k < last {
                    for (e, y) in err.iter_mut().zip(&acts[k + 1]) {
                        *e *= 1.0 - y * y;
                    }
                }
                let input = &acts[k];
                let mut below = vec![0.0; *cols];
                for r in 0..*rows {
                    let e = err[r];
                    grads[k].1[r] += e;
                    let row = &mut grads[k].0[r * cols..(r + 1) * cols];
                    for c in 0..*cols {
                        row[c] += e * input[c];
                        below[c] += e * w[r * cols + c];
                    }
                }
                err = below;
            }
        }
        // Adam, with the step shrinking towards the end.
        let step = 0.01 * (1.0 - 0.9 * epoch as f64 / settings.epochs.max(1) as f64);
        let (b1, b2) = (0.9f64, 0.999f64);
        let t = (epoch + 1) as i32;
        let mut i = 0;
        for (layer, grad) in layers.iter_mut().zip(&grads) {
            for (p, g) in layer.2.iter_mut().zip(&grad.0).chain(layer.3.iter_mut().zip(&grad.1)) {
                m1[i] = b1 * m1[i] + (1.0 - b1) * g;
                m2[i] = b2 * m2[i] + (1.0 - b2) * g * g;
                *p -= step * (m1[i] / (1.0 - b1.powi(t))) / ((m2[i] / (1.0 - b2.powi(t))).sqrt() + 1e-8);
                i += 1;
            }
        }
    }
    let model = Model { joints, points: size / 3, layers, scale, mean, shapes };
    let mut sum = 0.0;
    for (x, d) in inputs.iter().zip(deltas) {
        let got = model.deltas(x);
        sum += got.iter().zip(d.chunks_exact(3)).map(|(g, w)| (*g - DVec3::new(w[0], w[1], w[2])).length_squared()).sum::<f64>();
    }
    let error = (sum / (samples * size / 3) as f64).sqrt();
    Ok((model, error))
}


/// The file of poses to learn from, as Aztek writes it for the worker: a pose after another as they are read from
/// the scene, so that neither side ever holds them twice. It starts with eight bytes that name it, then three whole
/// numbers of 8 bytes (the joints, the numbers a pose's features take, the numbers a pose's points take), then for
/// each pose its features and what the slow mesh adds, as 8 byte floats. All little-endian.
const SAMPLES_MARK: &[u8; 8] = b"AZMLDS1\n";

/// Writes a file of poses, one at a time.
pub struct SamplesWriter {
    out: std::io::BufWriter<std::fs::File>,
    width: usize,
    size: usize,
    count: usize,
}

impl SamplesWriter {
    /// Starts the file. `width` is how many numbers a pose's features take, `size` how many its points take.
    pub fn create(path: &Path, joints: usize, width: usize, size: usize) -> std::io::Result<SamplesWriter> {
        if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir)?;
        }
        let mut out = std::io::BufWriter::new(std::fs::File::create(path)?);
        out.write_all(SAMPLES_MARK)?;
        for n in [joints, width, size] {
            out.write_all(&(n as u64).to_le_bytes())?;
        }
        Ok(SamplesWriter { out, width, size, count: 0 })
    }

    /// Adds a pose: its features and what the slow mesh adds there.
    pub fn push(&mut self, features: &[f64], deltas: &[f64]) -> std::io::Result<()> {
        if features.len() != self.width || deltas.len() != self.size {
            return Err(std::io::Error::other("a pose with other joints or points than the first"));
        }
        for x in features.iter().chain(deltas) {
            self.out.write_all(&x.to_le_bytes())?;
        }
        self.count += 1;
        Ok(())
    }

    /// Ends the file. Returns how many poses it holds.
    pub fn finish(mut self) -> std::io::Result<usize> {
        self.out.flush()?;
        Ok(self.count)
    }
}

/// The poses a file holds: the joints, each pose's features, and what the slow mesh adds at each.
#[derive(Debug, Clone, PartialEq)]
pub struct Samples {
    pub joints: usize,
    pub inputs: Vec<Vec<f64>>,
    pub deltas: Vec<Vec<f64>>,
}

/// Reads a file of poses. Says what is wrong with a file that is not one, is empty or was cut short.
pub fn read_samples(path: &Path) -> Result<Samples, String> {
    let file = std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let length = file.metadata().map_err(|e| format!("{}: {e}", path.display()))?.len();
    let mut file = std::io::BufReader::new(file);
    let bad = |what: &str| format!("{}: not a file of poses to learn from ({what})", path.display());
    let mut head = [0u8; 32];
    file.read_exact(&mut head).map_err(|_| bad("too short"))?;
    if &head[..8] != SAMPLES_MARK {
        return Err(bad("it does not start as one"));
    }
    let whole = |i: usize| u64::from_le_bytes(head[8 + i * 8..16 + i * 8].try_into().expect("8 bytes"));
    let (joints, width, size) = (whole(0), whole(1), whole(2));
    let record = width.checked_add(size).and_then(|n| n.checked_mul(8)).filter(|&n| n > 0).ok_or_else(|| bad("its poses have no size"))?;
    let body = length - 32;
    if body % record != 0 {
        return Err(bad("it was cut short"));
    }
    let count = (body / record) as usize;
    let (width, size) = (width as usize, size as usize);
    let (mut inputs, mut deltas) = (Vec::with_capacity(count), Vec::with_capacity(count));
    let mut buf = vec![0u8; record as usize];
    for _ in 0..count {
        file.read_exact(&mut buf).map_err(|e| bad(&format!("it could not be read to its end: {e}")))?;
        let mut numbers = buf.chunks_exact(8).map(|c| f64::from_le_bytes(c.try_into().expect("8 bytes")));
        inputs.push(numbers.by_ref().take(width).collect::<Vec<f64>>());
        deltas.push(numbers.collect::<Vec<f64>>());
        debug_assert_eq!(deltas.last().map(Vec::len), Some(size));
    }
    Ok(Samples { joints: joints as usize, inputs, deltas })
}

/// The memory a training holds at its most, in bytes, worked out before it starts from what it is given: the poses
/// as they are read, the same again with the average taken off, every pose set against every other, the shapes kept
/// and the model, and room to work in. It leans to the high side: a training refused can be made smaller, one the
/// system ends cannot be taken back.
pub fn memory_needed(poses: usize, width: usize, size: usize, shapes: usize, hidden: usize) -> u64 {
    // Worked out in floating point: numbers no machine has then stay large instead of wrapping round to small ones.
    let (poses, width, size, hidden) = (poses as f64, width as f64, size as f64, hidden as f64);
    let shapes = (shapes as f64).min(poses);
    let network = hidden * (width + hidden + shapes) * 4.0;
    let numbers = poses * (2.0 * size + width) + 3.0 * poses * poses + (2.0 * shapes + 3.0) * size + network;
    (numbers * 8.0 + (64u64 << 20) as f64) as u64
}
