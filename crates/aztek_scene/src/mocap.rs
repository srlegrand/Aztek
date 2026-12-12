//! Motion capture clean-up on a skeleton: Aztek's own commands, the reference has none of these.
//!
//! `mocapTPose` puts a skeleton in its zero pose: every rotation zeroed and the root over the origin.
//!
//! `mocapCollide` is a physical pass over captured motion. The skeleton becomes a ragdoll of capsules, one per bone,
//! that the capture drives; where capsules would pass through each other (a forearm through a thigh, a hand through
//! the hips) or through the floor, they are held apart and the joints above give way, bone lengths kept. It is a
//! fixer for humans in motion, not a physics system, and is built never to make a take worse:
//!   - the capture is the target every frame; a correction only ever pushes out of contact;
//!   - bones keep their length and their twist: a joint turns by the smallest arc that puts its bone where it must go;
//!   - corrections ease in and out over a few frames around a contact, so nothing pops;
//!   - a frame that cannot be resolved keeps the capture as it was, and is counted in the result.

use aztek_ops::{fail, ArgType, CmdResult, CommandDef, CommandError, Commands, FlagDef};
use glam::{DMat3, DMat4, DQuat, DVec3};
use serde_json::{json, Value};

use crate::graph::Graph;
use crate::plug::{NodeId, PlugRef, PlugValue};
use crate::session::Session;
use crate::transform::{DagNode, Transform};

fn is_joint(g: &Graph, id: NodeId) -> bool {
    g.node(id).is_some_and(|n| n.ty().is_a("joint"))
}

/// A skeleton as the passes see it: joints parents first, each with its parent's place in the list.
pub struct Skeleton {
    pub joints: Vec<NodeId>,
    pub parent: Vec<Option<usize>>,
}

impl Skeleton {
    /// The joints at and under `root`, through joints only.
    pub fn under(g: &Graph, root: NodeId) -> Skeleton {
        let mut joints = vec![root];
        let mut parent = vec![None];
        let mut k = 0;
        while k < joints.len() {
            for &c in g.children(joints[k]) {
                if is_joint(g, c) {
                    joints.push(c);
                    parent.push(Some(k));
                }
            }
            k += 1;
        }
        Skeleton { joints, parent }
    }

    fn children(&self, i: usize) -> Vec<usize> {
        (0..self.joints.len()).filter(|&c| self.parent[c] == Some(i)).collect()
    }

    fn descendants(&self, i: usize) -> usize {
        let mut n = 0;
        for c in self.children(i) {
            n += 1 + self.descendants(c);
        }
        n
    }

    /// Joints between two joints, going through the hierarchy.
    fn tree_distance(&self, a: usize, b: usize) -> usize {
        let chain = |mut i: usize| {
            let mut v = vec![i];
            while let Some(p) = self.parent[i] {
                v.push(p);
                i = p;
            }
            v
        };
        let (ca, cb) = (chain(a), chain(b));
        for (da, ja) in ca.iter().enumerate() {
            if let Some(db) = cb.iter().position(|jb| jb == ja) {
                return da + db;
            }
        }
        usize::MAX
    }
}

fn world(g: &mut Graph, id: NodeId) -> DMat4 {
    match g.value(&PlugRef::new(id, DagNode::WORLD_MATRIX as i32)) {
        Ok(PlugValue::Matrix(m)) => m,
        _ => DMat4::IDENTITY,
    }
}

fn roots_arg(s: &Session, a: &aztek_ops::Args, command: &str) -> CmdResult<Vec<NodeId>> {
    let mut names: Vec<String> = a.positional.iter().filter_map(Value::as_str).map(str::to_string).collect();
    if names.is_empty() {
        names = s.graph.selection().iter().map(|&n| s.graph.path(n)).collect();
    }
    let mut out = Vec::new();
    for n in names {
        let Some(id) = s.graph.find(&n).map_err(|e| CommandError::new(e.to_string()))? else { fail!("No object matches name: {n}") };
        if !is_joint(&s.graph, id) {
            fail!("{command}: {n} is not a joint");
        }
        if !out.contains(&id) {
            out.push(id);
        }
    }
    if out.is_empty() {
        fail!("{command}: name a skeleton's root joint, or select it");
    }
    Ok(out)
}

fn t_pose(s: &mut Session, a: &aztek_ops::Args) -> CmdResult {
    let roots = roots_arg(s, a, "mocapTPose")?;
    let hip = a.get("hipHeight").and_then(Value::as_f64);
    let key = a.bool("key");
    let mut posed = Vec::new();
    for root in roots {
        let sk = Skeleton::under(&s.graph, root);
        for &j in &sk.joints {
            s.graph.set_value(PlugRef::new(j, Transform::ROTATE as i32), PlugValue::Vec3(DVec3::ZERO)).map_err(|e| CommandError::new(e.to_string()))?;
        }
        // The root over the origin, at the height given or the one it has.
        let path = s.graph.full_path(root);
        let at = world(&mut s.graph, root).w_axis.truncate();
        s.run("xform", json!({"args": [path], "worldSpace": true, "translation": [0.0, hip.unwrap_or(at.y), 0.0]}))?;
        if key {
            let names: Vec<String> = sk.joints.iter().map(|&j| s.graph.full_path(j)).collect();
            s.run("setKeyframe", json!({"args": names, "attribute": ["rotate"]}))?;
            s.run("setKeyframe", json!({"args": [s.graph.full_path(root)], "attribute": ["translate"]}))?;
        }
        posed.push(json!(s.graph.path(root)));
    }
    Ok(json!(posed))
}

/// The closest points of two segments, as how far along each (0 to 1).
pub fn closest_on_segments(p1: DVec3, q1: DVec3, p2: DVec3, q2: DVec3) -> (f64, f64) {
    let (d1, d2, r) = (q1 - p1, q2 - p2, p1 - p2);
    let (a, e, f) = (d1.length_squared(), d2.length_squared(), d2.dot(r));
    const TINY: f64 = 1e-12;
    if a <= TINY && e <= TINY {
        return (0.0, 0.0);
    }
    if a <= TINY {
        return (0.0, (f / e).clamp(0.0, 1.0));
    }
    let c = d1.dot(r);
    if e <= TINY {
        return ((-c / a).clamp(0.0, 1.0), 0.0);
    }
    let b = d1.dot(d2);
    let denom = a * e - b * b;
    let mut s = if denom > TINY { ((b * f - c * e) / denom).clamp(0.0, 1.0) } else { 0.0 };
    let mut t = (b * s + f) / e;
    if t < 0.0 {
        t = 0.0;
        s = (-c / a).clamp(0.0, 1.0);
    } else if t > 1.0 {
        t = 1.0;
        s = ((b - c) / a).clamp(0.0, 1.0);
    }
    (s, t)
}

/// A bone of the ragdoll: the capsule from a joint to one of its children.
#[derive(Clone, Copy, Debug)]
pub struct Bone {
    pub a: usize,
    pub b: usize,
    pub length: f64,
    pub radius: f64,
}

/// What one frame's solve is given, apart from the pose.
pub struct Ragdoll {
    pub bones: Vec<Bone>,
    /// Pairs of bones that may touch, with how close their axes may come.
    pub pairs: Vec<(usize, usize, f64)>,
    /// How easily each joint gives way: 0 for the root, less for joints with more of the body hanging off them.
    pub give: Vec<f64>,
    pub floor: Option<f64>,
    pub iterations: usize,
}

impl Ragdoll {
    /// From a skeleton and its joints' places in a rest pose (`zero`). `radius` is each capsule's, or 0 for a share of its
    /// bone's length.
    pub fn build(sk: &Skeleton, zero: &[DVec3], radius: f64, floor: Option<f64>, iterations: usize) -> Ragdoll {
        let n = sk.joints.len();
        let mut lo = DVec3::splat(f64::MAX);
        let mut hi = DVec3::splat(f64::MIN);
        for p in zero {
            lo = lo.min(*p);
            hi = hi.max(*p);
        }
        let size = (hi - lo).max_element().max(1e-6);
        let mut bones = Vec::new();
        for i in 1..n {
            let Some(p) = sk.parent[i] else { continue };
            let length = (zero[i] - zero[p]).length();
            if length < size * 1e-4 {
                continue;
            }
            let r = if radius > 0.0 { radius } else { (length * 0.14).clamp(size * 0.012, size * 0.06) };
            bones.push(Bone { a: p, b: i, length, radius: r });
        }
        let mut pairs = Vec::new();
        for x in 0..bones.len() {
            for y in x + 1..bones.len() {
                let (bx, by) = (bones[x], bones[y]);
                // Neighbours in the hierarchy always sit close: a forearm and its upper arm, a thigh and the hips.
                let near = [(bx.a, by.a), (bx.a, by.b), (bx.b, by.a), (bx.b, by.b)].iter().map(|&(i, j)| sk.tree_distance(i, j)).min().unwrap_or(0);
                if near < 2 {
                    continue;
                }
                // Never closer than they sit in the zero pose: capsules that overlap at rest are no collision.
                let (s, t) = closest_on_segments(zero[bx.a], zero[bx.b], zero[by.a], zero[by.b]);
                let rest = ((zero[bx.a] + (zero[bx.b] - zero[bx.a]) * s) - (zero[by.a] + (zero[by.b] - zero[by.a]) * t)).length();
                let allowed = (bx.radius + by.radius).min(rest * 0.9);
                if allowed > size * 1e-4 {
                    pairs.push((x, y, allowed));
                }
            }
        }
        let give = (0..n).map(|i| if sk.parent[i].is_none() { 0.0 } else { 1.0 / (1.0 + 3.0 * sk.descendants(i) as f64) }).collect();
        Ragdoll { bones, pairs, give, floor, iterations }
    }

    /// How far the deepest contact still goes in, as a length.
    pub fn deepest(&self, x: &[DVec3]) -> f64 {
        let mut worst: f64 = 0.0;
        for &(i, j, allowed) in &self.pairs {
            let (a, b) = (self.bones[i], self.bones[j]);
            let (s, t) = closest_on_segments(x[a.a], x[a.b], x[b.a], x[b.b]);
            let d = ((x[a.a] + (x[a.b] - x[a.a]) * s) - (x[b.a] + (x[b.b] - x[b.a]) * t)).length();
            worst = worst.max(allowed - d);
        }
        if let Some(y) = self.floor {
            for b in &self.bones {
                worst = worst.max(y + b.radius - x[b.b].y);
            }
        }
        worst
    }

    /// One frame: the joints' places with every contact pushed out and every bone its length, starting from and
    /// staying as near as it can to the captured `pose`.
    pub fn solve(&self, pose: &[DVec3]) -> Vec<DVec3> {
        let mut x = pose.to_vec();
        if self.deepest(&x) <= 0.0 {
            return x;
        }
        for _ in 0..self.iterations {
            // The capture pulls a little, so a joint that need not move comes back.
            for i in 0..x.len() {
                let back = (pose[i] - x[i]) * 0.05 * self.give[i].min(1.0).sqrt();
                x[i] += back;
            }
            for &(i, j, allowed) in &self.pairs {
                let (a, b) = (self.bones[i], self.bones[j]);
                let (s, t) = closest_on_segments(x[a.a], x[a.b], x[b.a], x[b.b]);
                let delta = (x[a.a] + (x[a.b] - x[a.a]) * s) - (x[b.a] + (x[b.b] - x[b.a]) * t);
                let d = delta.length();
                if d >= allowed {
                    continue;
                }
                // Axes that cross have no direction between them: any one across both will do.
                let n = if d > 1e-9 {
                    delta / d
                } else {
                    let c = (x[a.b] - x[a.a]).cross(x[b.b] - x[b.a]);
                    if c.length_squared() > 1e-12 { c.normalize() } else { DVec3::Y }
                };
                let w = [(a.a, 1.0 - s), (a.b, s), (b.a, -(1.0 - t)), (b.b, -t)];
                let sum: f64 = w.iter().map(|&(k, c)| self.give[k] * c * c).sum();
                if sum < 1e-12 {
                    continue;
                }
                let push = (allowed - d) / sum;
                for (k, c) in w {
                    x[k] += n * (push * self.give[k] * c);
                }
            }
            if let Some(y) = self.floor {
                for b in &self.bones {
                    if self.give[b.b] > 0.0 && x[b.b].y < y + b.radius {
                        x[b.b].y = y + b.radius;
                    }
                }
            }
            self.lengths(&mut x, 2);
        }
        self.lengths(&mut x, 8);
        x
    }

    /// Puts every bone back to its length, the joint that gives more moving more.
    pub fn lengths(&self, x: &mut [DVec3], passes: usize) {
        for _ in 0..passes {
            for b in &self.bones {
                let d = x[b.b] - x[b.a];
                let len = d.length();
                let (wa, wb) = (self.give[b.a], self.give[b.b]);
                if len < 1e-9 || wa + wb < 1e-12 {
                    continue;
                }
                let fix = d * ((len - b.length) / len / (wa + wb));
                x[b.a] += fix * wa;
                x[b.b] -= fix * wb;
            }
        }
    }
}

/// Spreads each joint's correction over the frames around it, so contacts ease in and out. A frame that is itself
/// corrected keeps its own correction whole.
pub fn ease(deltas: &mut [Vec<DVec3>], frames: usize) {
    if frames == 0 || deltas.len() < 2 {
        return;
    }
    let original = deltas.to_vec();
    let joints = original[0].len();
    let sigma = frames as f64 / 2.0;
    let weight = |k: i64| (-((k * k) as f64) / (2.0 * sigma * sigma)).exp();
    let reach = frames as i64;
    for f in 0..original.len() {
        for j in 0..joints {
            if original[f][j].length_squared() > 0.0 {
                continue;
            }
            let (mut sum, mut total) = (DVec3::ZERO, 0.0);
            for k in -reach..=reach {
                let at = f as i64 + k;
                if at < 0 || at as usize >= original.len() {
                    continue;
                }
                sum += original[at as usize][j] * weight(k);
                total += weight(k);
            }
            deltas[f][j] = sum / total.max(1e-12);
        }
    }
}

fn collide(s: &mut Session, a: &aztek_ops::Args) -> CmdResult {
    let roots = roots_arg(s, a, "mocapCollide")?;
    let frame_now = crate::anim::frame(&s.graph);
    let (first, last) = match crate::anim::time_range(a)? {
        Some(r) => r,
        None => {
            let ask = |s: &mut Session, flag: &str| s.run("playbackOptions", json!({"query": true, "queried": [flag]})).ok().and_then(|v| v.as_f64().or_else(|| v.as_array().and_then(|x| x.first()).and_then(Value::as_f64)));
            let a0 = ask(s, "minTime").unwrap_or(frame_now);
            (a0, ask(s, "maxTime").unwrap_or(a0))
        }
    };
    let radius = a.get("radius").and_then(Value::as_f64).unwrap_or(0.0).max(0.0);
    let floor = a.get("floor").and_then(Value::as_f64);
    let iterations = a.get("iterations").and_then(Value::as_i64).unwrap_or(24).clamp(1, 400) as usize;
    let ease_frames = a.get("ease").and_then(Value::as_i64).unwrap_or(3).clamp(0, 30) as usize;
    let count = (last - first).round().max(0.0) as usize + 1;
    let (mut changed, mut unresolved) = (0usize, 0usize);
    for root in roots {
        let sk = Skeleton::under(&s.graph, root);
        let n = sk.joints.len();
        if n < 2 {
            continue;
        }
        // The captured motion: every joint's place and turn, every frame.
        let mut pose: Vec<Vec<DVec3>> = Vec::with_capacity(count);
        let mut turn: Vec<Vec<DMat4>> = Vec::with_capacity(count);
        for f in 0..count {
            crate::anim::set_frame(&mut s.graph, first + f as f64);
            let m: Vec<DMat4> = sk.joints.iter().map(|&j| world(&mut s.graph, j)).collect();
            pose.push(m.iter().map(|w| w.w_axis.truncate()).collect());
            turn.push(m);
        }
        // What counts as touching at rest is measured in the most open frame the take has.
        let rest = rest_pose(&sk, &pose);
        let doll = Ragdoll::build(&sk, &rest, radius, floor, iterations);
        let tolerance = doll.bones.iter().map(|b| b.radius).fold(f64::MAX, f64::min).min(1e9) * 0.25;
        let mut deltas: Vec<Vec<DVec3>> = Vec::with_capacity(count);
        for p in &pose {
            let x = doll.solve(p);
            if doll.deepest(&x) > tolerance {
                // Not resolved: this frame stays as captured.
                unresolved += 1;
                deltas.push(vec![DVec3::ZERO; n]);
            } else {
                deltas.push((0..n).map(|i| if (x[i] - p[i]).length() > tolerance * 0.02 { x[i] - p[i] } else { DVec3::ZERO }).collect());
            }
        }
        ease(&mut deltas, ease_frames);
        let paths: Vec<String> = sk.joints.iter().map(|&j| s.graph.full_path(j)).collect();
        let moved: Vec<bool> = deltas.iter().map(|d| d.iter().any(|v| v.length_squared() > 0.0)).collect();
        for f in 0..count {
            // The frame either side of a corrected one is keyed as captured, so the correction ends there.
            let beside = (f > 0 && moved[f - 1]) || (f + 1 < count && moved[f + 1]);
            if !moved[f] && !beside {
                continue;
            }
            let mut x: Vec<DVec3> = (0..n).map(|i| pose[f][i] + deltas[f][i]).collect();
            if moved[f] {
                doll.lengths(&mut x, 8);
                changed += 1;
            }
            let frame = first + f as f64;
            crate::anim::set_frame(&mut s.graph, frame);
            // Parents first: each joint turns by the smallest arc that puts its bone where the solve has it.
            for i in 0..n {
                let kids = sk.children(i);
                let Some(&lead) = kids.iter().max_by_key(|&&c| sk.descendants(c)) else {
                    // A tip keeps the turn it had in the world.
                    set_world_turn(s, &paths[i], sk.joints[i], DMat3::from_mat4(turn[f][i]))?;
                    continue;
                };
                let was = (pose[f][lead] - pose[f][i]).normalize_or_zero();
                let want = (x[lead] - x[i]).normalize_or_zero();
                let arc = if was.length_squared() > 0.0 && want.length_squared() > 0.0 { DQuat::from_rotation_arc(was, want) } else { DQuat::IDENTITY };
                set_world_turn(s, &paths[i], sk.joints[i], DMat3::from_quat(arc) * DMat3::from_mat4(turn[f][i]))?;
            }
            s.run("setKeyframe", json!({"args": paths, "attribute": ["rotate"], "time": [frame]}))?;
        }
    }
    crate::anim::set_frame(&mut s.graph, frame_now);
    Ok(json!([changed, unresolved]))
}

/// The pose rest distances are measured in: the frame of the take where the body is most open (the joints' distances
/// from the root add up to the most). A take that opens with a T-pose gives that.
fn rest_pose(sk: &Skeleton, pose: &[Vec<DVec3>]) -> Vec<DVec3> {
    let spread = |p: &[DVec3]| -> f64 { (1..sk.joints.len()).map(|i| (p[i] - p[0]).length()).sum() };
    pose.iter().max_by(|a, b| spread(a).total_cmp(&spread(b))).cloned().unwrap_or_default()
}

/// Turns a joint to a world rotation, where it stands.
fn set_world_turn(s: &mut Session, path: &str, id: NodeId, turn: DMat3) -> CmdResult<()> {
    let now = world(&mut s.graph, id);
    // The scale it has stays: only the axes' directions come from the turn.
    let scale = DVec3::new(now.x_axis.truncate().length(), now.y_axis.truncate().length(), now.z_axis.truncate().length());
    let unit = |v: DVec3| v.normalize_or_zero();
    let cols = [unit(turn.x_axis) * scale.x, unit(turn.y_axis) * scale.y, unit(turn.z_axis) * scale.z];
    let m = DMat4::from_cols(cols[0].extend(0.0), cols[1].extend(0.0), cols[2].extend(0.0), now.w_axis);
    s.run("xform", json!({"args": [path], "worldSpace": true, "matrix": m.to_cols_array().to_vec()}))?;
    Ok(())
}

pub fn register(c: &mut Commands<Session>) {
    let f = |l: &str, sh: &str, t: ArgType, d: &str| FlagDef::new(l, sh, t, Value::Null, d);
    c.register(
        CommandDef::<Session>::new(
            "mocapTPose",
            "Puts skeletons in their zero pose: every joint's rotation zeroed and the root over the origin, at the height it has or -hipHeight. Name root joints or select them. Returns the roots. Aztek's own.",
            t_pose,
        )
        .positional("root joints")
        .flag(f("hipHeight", "hh", ArgType::Float, "The root's height."))
        .flag(f("key", "k", ArgType::Bool, "Key the pose at the current frame.")),
    );
    c.register(
        CommandDef::<Session>::new(
            "mocapCollide",
            "A ragdoll pass over captured motion: bones become capsules that the capture drives, held out of each other and off the floor, with bone lengths kept and corrections eased in and out. Name root joints or select them. Returns the frames corrected and the frames it could not resolve and left as captured. Aztek's own.",
            collide,
        )
        .positional("root joints")
        .flag(f("time", "t", ArgType::Any, "The frames: \"first:last\". The time slider's range without it."))
        .flag(f("radius", "r", ArgType::Float, "Every capsule's radius. Without it, a share of each bone's length."))
        .flag(f("floor", "fl", ArgType::Float, "The floor's height; no floor without it."))
        .flag(f("iterations", "i", ArgType::Int, "Solver passes a frame (24)."))
        .flag(f("ease", "e", ArgType::Int, "Frames a correction eases in and out over (3).")),
    );
}
