//! The learned deformer: Aztek's own, the reference has none like it in this form.
//!
//! A slow deformation (a muscle simulation, a stack of correctives, a cloth pass) is learned once and then stands in
//! for it at interactive speed. `mlDeformerTrain` reads a fast mesh (skinned) and a slow mesh (the same points with
//! the expensive deformation) over a range of frames. What the slow one adds, point by point, is cut down to a few
//! shapes (principal components), and a small network learns how much of each shape a pose calls for, from the joints'
//! rotations. The `azMLDeformer` node it leaves on the fast mesh holds the trained model and adds the predicted shapes
//! back every time the pose changes.
//!
//! Everything here is plain arithmetic: no library, nothing to install, the same answer on every machine.

use std::any::Any;
use std::sync::Arc;

use aztek_ops::{fail, ArgType, CmdResult, CommandDef, CommandError, Commands, FlagDef};
use glam::{DMat4, DVec3};
use serde_json::{json, Value};

use crate::deform::{self, data_attr, floats_of, insert_at, set_floats, weight_at, Place, BASE_COUNT, ENVELOPE, IN, OUT};
use crate::graph::Graph;
use crate::node::{EvalContext, NodeBehavior, NodeData, NodeType};
use crate::plug::{flags, AttrDef, NodeId, PlugRef, PlugType, PlugValue};
use crate::session::Session;
use crate::transform::Transform;

pub const TYPE: &str = "azMLDeformer";
const POSE: usize = BASE_COUNT;
const MODEL: usize = BASE_COUNT + 1;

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
    pub fn save(&self, path: &std::path::Path) -> std::io::Result<()> {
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
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, out)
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
    let samples = inputs.len();
    if samples < 2 || deltas.len() != samples {
        return Err("it takes two poses or more to learn from".into());
    }
    let (width, size) = (inputs[0].len(), deltas[0].len());
    if size == 0 || size % 3 != 0 || deltas.iter().any(|d| d.len() != size) || inputs.iter().any(|x| x.len() != width) {
        return Err("the poses do not all have the same joints and points".into());
    }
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
    let mut shapes = Vec::new();
    let mut amounts: Vec<Vec<f64>> = vec![Vec::new(); samples];
    for (value, vector) in values.iter().zip(&vectors).take(settings.shapes.max(1)) {
        if *value <= total * 1e-10 || *value <= 0.0 {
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

#[derive(Default)]
struct MlDeformer {
    /// The model, read from the node's data once and kept while the data is the same.
    model: Option<(Arc<dyn crate::plug::Data>, Option<Model>)>,
}

impl NodeBehavior for MlDeformer {
    fn compute(&mut self, _ctx: &EvalContext, d: &mut NodeData) {
        let Some(input) = d.mesh(IN).cloned() else {
            d.set_output(OUT, PlugValue::Mesh(None));
            return;
        };
        let held = match d.value(MODEL) {
            PlugValue::Data(Some(x)) => Some(x.clone()),
            _ => None,
        };
        let fresh = match (&self.model, &held) {
            (Some((was, _)), Some(now)) => !Arc::ptr_eq(was, now),
            (None, Some(_)) => true,
            _ => false,
        };
        if fresh {
            let parsed = floats_of(d, MODEL).and_then(|f| Model::from_floats(&f.0));
            self.model = held.map(|h| (h, parsed));
        }
        let model = self.model.as_ref().and_then(|(_, m)| m.as_ref());
        let Some(model) = model.filter(|m| m.points == input.point_capacity() as usize) else {
            // No model, or one for another mesh: the mesh goes through as it came.
            d.set_output(OUT, PlugValue::Mesh(Some(input)));
            return;
        };
        let matrices: Vec<DMat4> = (0..model.joints as i32)
            .map(|i| match d.element_or(POSE, i) {
                PlugValue::Matrix(m) => *m,
                _ => DMat4::IDENTITY,
            })
            .collect();
        let deltas = model.deltas(&features(&matrices));
        let env = d.float(ENVELOPE);
        let weights_owned = deform::weights_of(d, &input);
        let weights = weights_owned.as_deref();
        let mut m = (*input).clone();
        for p in 0..m.point_capacity() {
            let w = weight_at(weights, p, env);
            if w == 0.0 || !m.point_valid(p) {
                continue;
            }
            let at = m.position(p);
            m.set_position(p, at + deltas[p as usize] * w);
        }
        d.set_output(OUT, PlugValue::Mesh(Some(Arc::new(m))));
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

pub(crate) fn register_types(gf: Arc<NodeType>) {
    crate::node::types::register_type(NodeType {
        name: TYPE.into(),
        base: Some(gf),
        icon: "brain".into(),
        doc: "A learned deformer: adds what a slow deformation would, predicted from the joints' rotations by a model trained with mlDeformerTrain.".into(),
        own_attrs: vec![
            AttrDef {
                name: "pose".into(),
                short_name: "po".into(),
                ty: PlugType::Matrix,
                default_value: PlugValue::Matrix(DMat4::IDENTITY),
                flags: flags::INPUT | flags::HIDDEN | flags::ARRAY,
                doc: "Each joint's local matrix, in the order the model was trained with.".into(),
                ..Default::default()
            },
            data_attr("model", "mdl", "The trained model: the network and the shapes."),
        ],
        create: Some(Arc::new(|| Box::<MlDeformer>::default())),
        ..Default::default()
    })
    .expect(TYPE);
}

fn is_joint(g: &Graph, id: NodeId) -> bool {
    g.node(id).is_some_and(|n| n.ty().is_a("joint"))
}

fn points_of(g: &mut Graph, shape: NodeId) -> Option<Vec<DVec3>> {
    g.evaluate();
    g.value(&PlugRef::new(shape, crate::mesh_nodes::MeshNode::OUT_MESH as i32)).ok().and_then(|v| v.as_mesh().cloned()).map(|m| m.positions().to_vec())
}

fn mesh_shape(g: &Graph, name: &str, command: &str) -> CmdResult<NodeId> {
    let Some(id) = g.find(name).map_err(|e| CommandError::new(e.to_string()))? else { fail!("No object matches name: {name}") };
    let shape = if crate::dag::is_transform(g, id) { crate::dag::shape_of_type(g, id, "mesh") } else { Some(id) };
    match shape {
        Some(s) if g.node(s).is_some_and(|n| n.ty().is_a("mesh")) => Ok(s),
        _ => fail!("{command}: {name} is not a mesh"),
    }
}

fn train_cmd(s: &mut Session, a: &aztek_ops::Args) -> CmdResult {
    let mut names: Vec<String> = a.positional.iter().filter_map(Value::as_str).map(str::to_string).collect();
    if names.is_empty() {
        names = s.graph.selection().iter().map(|&n| s.graph.path(n)).collect();
    }
    if names.len() < 3 {
        fail!("mlDeformerTrain: name the fast mesh, the slow mesh, then the skeleton's root joints");
    }
    let fast = mesh_shape(&s.graph, &names[0], "mlDeformerTrain")?;
    let slow = mesh_shape(&s.graph, &names[1], "mlDeformerTrain")?;
    if fast == slow {
        fail!("mlDeformerTrain: the fast mesh and the slow mesh are the same");
    }
    let mut joints: Vec<NodeId> = Vec::new();
    for n in &names[2..] {
        let Some(id) = s.graph.find(n).map_err(|e| CommandError::new(e.to_string()))? else { fail!("No object matches name: {n}") };
        if !is_joint(&s.graph, id) {
            fail!("mlDeformerTrain: {n} is not a joint");
        }
        for j in crate::mocap::Skeleton::under(&s.graph, id).joints {
            if !joints.contains(&j) {
                joints.push(j);
            }
        }
    }
    let frame_now = crate::anim::frame(&s.graph);
    let (first, last) = match crate::anim::time_range(a)? {
        Some(r) => r,
        None => {
            let ask = |s: &mut Session, flag: &str| s.run("playbackOptions", json!({"query": true, "queried": [flag]})).ok().and_then(|v| v.as_f64().or_else(|| v.as_array().and_then(|x| x.first()).and_then(Value::as_f64)));
            let a0 = ask(s, "minTime").unwrap_or(frame_now);
            (a0, ask(s, "maxTime").unwrap_or(a0))
        }
    };
    let by = a.get("by").and_then(Value::as_f64).unwrap_or(1.0).max(0.001);
    let settings = TrainSettings {
        shapes: a.get("shapes").and_then(Value::as_i64).unwrap_or(16).clamp(1, 256) as usize,
        hidden: a.get("hidden").and_then(Value::as_i64).unwrap_or(48).clamp(1, 1024) as usize,
        epochs: a.get("epochs").and_then(Value::as_i64).unwrap_or(600).clamp(1, 100_000) as usize,
        seed: a.get("seed").and_then(Value::as_i64).unwrap_or(1) as u64,
    };
    // The poses to learn from: every frame of the range.
    let (mut inputs, mut deltas) = (Vec::new(), Vec::new());
    let mut frame = first;
    while frame <= last + 1e-9 {
        crate::anim::set_frame(&mut s.graph, frame);
        s.graph.evaluate();
        let matrices: Vec<DMat4> = joints
            .iter()
            .map(|&j| match s.graph.value(&PlugRef::new(j, Transform::MATRIX as i32)) {
                Ok(PlugValue::Matrix(m)) => m,
                _ => DMat4::IDENTITY,
            })
            .collect();
        let (Some(pf), Some(ps)) = (points_of(&mut s.graph, fast), points_of(&mut s.graph, slow)) else { fail!("mlDeformerTrain: a mesh has no points") };
        if pf.len() != ps.len() {
            crate::anim::set_frame(&mut s.graph, frame_now);
            fail!("mlDeformerTrain: {} has {} points and {} has {}: they have to be the same mesh, deformed two ways", names[0], pf.len(), names[1], ps.len());
        }
        inputs.push(features(&matrices));
        deltas.push(ps.iter().zip(&pf).flat_map(|(a, b)| [a.x - b.x, a.y - b.y, a.z - b.z]).collect::<Vec<f64>>());
        frame += by;
    }
    crate::anim::set_frame(&mut s.graph, frame_now);
    let (model, error) = train(&inputs, &deltas, joints.len(), &settings).map_err(|e| CommandError::new(format!("mlDeformerTrain: {e}")))?;
    if let Some(file) = a.get("file").and_then(Value::as_str).filter(|f| !f.is_empty()) {
        model.save(std::path::Path::new(file)).map_err(|e| CommandError::new(format!("mlDeformerTrain: {file}: {e}")))?;
    }
    // The deformer goes on the fast mesh, after what it has, reading each joint's own matrix.
    let name = a.string("name", "mlDeformer1");
    let g = &mut s.graph;
    g.open_chunk("ML Deformer");
    let r = (|| -> CmdResult<NodeId> {
        let n = insert_at(g, fast, TYPE, &name, Place::from_args(a))?;
        set_floats(g, n, MODEL, model.to_floats())?;
        for (i, &j) in joints.iter().enumerate() {
            g.connect(&PlugRef::new(j, Transform::MATRIX as i32), &PlugRef::element(n, POSE as i32, i as i32), true).map_err(|e| CommandError::new(e.to_string()))?;
        }
        Ok(n)
    })();
    g.close_chunk();
    let n = r?;
    Ok(json!([g.path(n), error, inputs.len(), model.shapes.len()]))
}

pub(crate) fn register(c: &mut Commands<Session>) {
    let f = |l: &str, sh: &str, t: ArgType, d: &str| FlagDef::new(l, sh, t, Value::Null, d);
    c.register(
        deform::common_flags(CommandDef::<Session>::new(
            "mlDeformerTrain",
            "Learns a slow deformation so it can run fast: mlDeformerTrain fastMesh slowMesh rootJoint. Both meshes have the same points; the slow one carries the expensive deformation. Every frame of the range is a pose to learn from. Leaves an azMLDeformer on the fast mesh. Returns its name, how far off it is on the poses it learned (root mean square, scene units), the poses and the shapes used. Aztek's own.",
            train_cmd,
        ))
        .positional("the fast mesh, the slow mesh, root joints")
        .flag(f("time", "t", ArgType::Any, "The frames to learn from: \"first:last\". The time slider's range without it."))
        .flag(f("by", "b", ArgType::Float, "Frames between poses (1)."))
        .flag(f("shapes", "sh", ArgType::Int, "The most shapes kept (16)."))
        .flag(f("hidden", "hd", ArgType::Int, "The network's width (48)."))
        .flag(f("epochs", "ep", ArgType::Int, "Passes over the poses (600)."))
        .flag(f("seed", "sd", ArgType::Int, "Where the network's first weights come from (1)."))
        .flag(f("name", "n", ArgType::String, "The deformer's name."))
        .flag(f("file", "f", ArgType::String, "Also write the model here, as a safetensors file.")),
    );
}
