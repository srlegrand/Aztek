//! The learned deformer: Aztek's own, the reference has none like it in this form.
//!
//! A slow deformation (a muscle simulation, a stack of correctives, a cloth pass) is learned once and then stands in
//! for it at interactive speed. `mlDeformerTrain` reads a fast mesh (skinned) and a slow mesh (the same points with
//! the expensive deformation) over a range of frames. What the slow one adds, point by point, is cut down to a few
//! shapes (principal components), and a small network learns how much of each shape a pose calls for, from the joints'
//! rotations. The `azMLDeformer` node it leaves on the fast mesh holds the trained model and adds the predicted shapes
//! back every time the pose changes.
//!
//! Here are the node and what `mlDeformerTrain` does in the scene: reading the poses off it and placing the deformer.
//! The arithmetic (the model, the training, their files) is `aztek_mldeform`, plain arithmetic with no library and
//! the same answer on every machine. The command itself is the host's (`aztek_host::ml_train`): the training is done
//! by a worker process, never in Aztek's own.

use std::any::Any;
use std::sync::Arc;

use aztek_ops::{fail, ArgType, CmdResult, CommandDef, CommandError, FlagDef};
use glam::{DMat4, DVec3};

pub use aztek_mldeform::{features, symmetric_eigen, train, Model, TrainSettings};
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
const STATUS: usize = BASE_COUNT + 2;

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
        // A model taken away again (an undo of its landing) is another model too: none.
        let fresh = match (&self.model, &held) {
            (Some((was, _)), Some(now)) => !Arc::ptr_eq(was, now),
            (None, None) => false,
            _ => true,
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
            AttrDef {
                name: "status".into(),
                short_name: "sts".into(),
                ty: PlugType::String,
                default_value: PlugValue::String(String::new()),
                flags: flags::INPUT | flags::STORABLE,
                doc: "How its training went: training, trained with how far off it is, cancelled, or failed and why.".into(),
                ..Default::default()
            },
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

/// What `mlDeformerTrain` asks for, read off the scene before any training: the meshes and joints named, the
/// settings, and how many poses were written to the file of poses.
pub struct Asked {
    pub fast_name: String,
    pub slow_name: String,
    pub fast: NodeId,
    pub joints: Vec<NodeId>,
    pub settings: TrainSettings,
    pub poses: usize,
    /// The numbers a pose's features take, and the numbers its points take.
    pub width: usize,
    pub size: usize,
}

/// The most poses one training reads: a range and a step that give more are a slip of the hand, and would be read
/// for hours before anything said so.
pub const MOST_POSES: usize = 100_000;

/// Reads what `mlDeformerTrain` is asked and writes the poses to learn from to `samples`, a pose after another as
/// the frames are stepped through, so that Aztek never holds them all. The current frame is put back whatever
/// happens. Nothing else in the scene changes.
pub fn read_poses(s: &mut Session, a: &aztek_ops::Args, samples: &std::path::Path) -> CmdResult<Asked> {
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
    if !first.is_finite() || !last.is_finite() {
        fail!("mlDeformerTrain: the frames to learn from are not numbers");
    }
    let count = if last + 1e-9 < first { 0.0 } else { ((last - first) / by).floor() + 1.0 };
    if count < 2.0 {
        fail!("mlDeformerTrain: it takes two poses or more to learn from, and frames {first} to {last} by {by} give {count}");
    }
    if count > MOST_POSES as f64 {
        fail!("mlDeformerTrain: frames {first} to {last} by {by} are {count} poses, and {MOST_POSES} is the most one training reads");
    }
    let settings = TrainSettings {
        shapes: a.get("shapes").and_then(Value::as_i64).unwrap_or(16).clamp(1, 256) as usize,
        hidden: a.get("hidden").and_then(Value::as_i64).unwrap_or(48).clamp(1, 1024) as usize,
        epochs: a.get("epochs").and_then(Value::as_i64).unwrap_or(600).clamp(1, 100_000) as usize,
        seed: a.get("seed").and_then(Value::as_i64).unwrap_or(1) as u64,
    };
    // The poses to learn from: every frame of the range.
    let read = (|| -> CmdResult<(usize, usize, usize)> {
        let mut out: Option<aztek_mldeform::SamplesWriter> = None;
        let (mut width, mut size) = (0, 0);
        let wrong = |e: std::io::Error| CommandError::new(format!("mlDeformerTrain: the poses could not be written down ({}): {e}", samples.display()));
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
                fail!("mlDeformerTrain: {} has {} points and {} has {}: they have to be the same mesh, deformed two ways", names[0], pf.len(), names[1], ps.len());
            }
            if pf.is_empty() {
                fail!("mlDeformerTrain: {} has no points", names[0]);
            }
            let input = features(&matrices);
            let delta: Vec<f64> = ps.iter().zip(&pf).flat_map(|(a, b)| [a.x - b.x, a.y - b.y, a.z - b.z]).collect();
            if out.is_none() {
                (width, size) = (input.len(), delta.len());
                out = Some(aztek_mldeform::SamplesWriter::create(samples, joints.len(), width, size).map_err(wrong)?);
            }
            if delta.len() != size {
                fail!("mlDeformerTrain: {} has {} points at frame {frame} and had {} before: its points have to stay the same over the frames", names[0], delta.len() / 3, size / 3);
            }
            out.as_mut().expect("made above").push(&input, &delta).map_err(wrong)?;
            frame += by;
        }
        let Some(out) = out else { fail!("mlDeformerTrain: no frame to learn from") };
        Ok((out.finish().map_err(wrong)?, width, size))
    })();
    crate::anim::set_frame(&mut s.graph, frame_now);
    let (poses, width, size) = read?;
    Ok(Asked { fast_name: names[0].clone(), slow_name: names[1].clone(), fast, joints, settings, poses, width, size })
}

/// Whether a model is one for what was asked: the same joints and points. A worker gives a file back, and a file
/// can be anything.
pub fn fits(asked: &Asked, model: &Model) -> bool {
    model.joints == asked.joints.len() && model.points * 3 == asked.size
}

/// Puts the deformer on the fast mesh, after what it has, reading each joint's own matrix: with its model when the
/// training is done already, without when it goes on still (the mesh then goes through as it came). One undo step.
pub fn place(s: &mut Session, a: &aztek_ops::Args, asked: &Asked, model: Option<&Model>, status: &str) -> CmdResult<NodeId> {
    let name = a.string("name", "mlDeformer1");
    let g = &mut s.graph;
    g.open_chunk("ML Deformer");
    let r = (|| -> CmdResult<NodeId> {
        let n = insert_at(g, asked.fast, TYPE, &name, Place::from_args(a))?;
        if let Some(model) = model {
            set_floats(g, n, MODEL, model.to_floats())?;
        }
        g.set_value(PlugRef::new(n, STATUS as i32), PlugValue::String(status.to_string()))?;
        for (i, &j) in asked.joints.iter().enumerate() {
            g.connect(&PlugRef::new(j, Transform::MATRIX as i32), &PlugRef::element(n, POSE as i32, i as i32), true).map_err(|e| CommandError::new(e.to_string()))?;
        }
        Ok(n)
    })();
    g.close_chunk();
    r
}

/// Gives a deformer placed without a model the model its training ended with. One undo step.
pub fn set_model(g: &mut Graph, node: NodeId, model: &Model, status: &str) -> CmdResult<()> {
    if g.node(node).is_none_or(|n| n.ty().name != TYPE) {
        fail!("mlDeformerTrain: {} is not a learned deformer", g.path(node));
    }
    g.open_chunk("ML Deformer Model");
    let r = (|| -> CmdResult<()> {
        set_floats(g, node, MODEL, model.to_floats())?;
        g.set_value(PlugRef::new(node, STATUS as i32), PlugValue::String(status.to_string()))?;
        Ok(())
    })();
    g.close_chunk();
    r
}

/// Says on a deformer how its training went.
pub fn set_status(g: &mut Graph, node: NodeId, status: &str) -> CmdResult<()> {
    if g.node(node).is_none_or(|n| n.ty().name != TYPE) {
        fail!("mlDeformerTrain: {} is not a learned deformer", g.path(node));
    }
    g.set_value(PlugRef::new(node, STATUS as i32), PlugValue::String(status.to_string()))?;
    Ok(())
}

/// Whether a deformer holds a model.
pub fn has_model(g: &Graph, node: NodeId) -> bool {
    g.node(node).is_some_and(|n| n.ty().name == TYPE && matches!(n.value(MODEL), PlugValue::Data(Some(_))))
}

/// The flags `mlDeformerTrain` reads off the scene with, for whoever registers the command: the host does, since the
/// training itself is done by a worker process the host starts (`aztek_host::ml_train`).
pub fn flags(def: CommandDef<Session>) -> CommandDef<Session> {
    let f = |l: &str, sh: &str, t: ArgType, d: &str| FlagDef::new(l, sh, t, Value::Null, d);
    deform::common_flags(def)
        .positional("the fast mesh, the slow mesh, root joints")
        .flag(f("time", "t", ArgType::Any, "The frames to learn from: \"first:last\". The time slider's range without it."))
        .flag(f("by", "b", ArgType::Float, "Frames between poses (1)."))
        .flag(f("shapes", "sh", ArgType::Int, "The most shapes kept (16)."))
        .flag(f("hidden", "hd", ArgType::Int, "The network's width (48)."))
        .flag(f("epochs", "ep", ArgType::Int, "Passes over the poses (600)."))
        .flag(f("seed", "sd", ArgType::Int, "Where the network's first weights come from (1)."))
        .flag(f("name", "n", ArgType::String, "The deformer's name."))
        .flag(f("file", "f", ArgType::String, "Also write the model here, as a safetensors file. A name or a relative path goes under the project's data folder."))
}
