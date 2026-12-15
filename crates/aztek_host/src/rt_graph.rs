//! The Real-Time context: a graph that runs every frame and drives the scene. Aztek's own; the reference has none.
//!
//! It is for things that move by themselves or answer to someone: games, interactive pieces, procedural graphics.
//! Its nodes (`azRt...`) each give one number, `out`. Inputs come from time, keys and the mouse; operators turn numbers
//! into other numbers, some with memory (a smoothed value, a running total, a count, a latch); and `out` wires into
//! any attribute of the scene with an ordinary connection, so a wave can bob an object and two keys can steer it.
//! `azRtClone` makes copies of an object and moves them as a pattern.
//!
//! `rtPlay` starts it, `rtStep` moves it on by a time step (the window does this every frame; a script or a test does
//! it by hand, so a run is the same every time), `rtInput` tells it what is pressed, `rtStop` ends it and puts the
//! scene back where the graph starts. While it plays nothing goes on the undo queue. `rtBuild` writes a folder that runs the scene
//! on its own: the scene, a launcher, and the program that plays it.

use crate::pipeline::{int, number, string, text, whole, wired, wires_in};
use aztek_ops::{fail, ArgType, CmdResult, CommandDef, CommandError, FlagDef};
use aztek_scene::attr_defs::{bool_attr, enum_attr};
use aztek_scene::graph::Graph;
use aztek_scene::node::{types, NodeType, Plain};
use aztek_scene::plug::{AttrDef, NodeId, PlugRef, PlugValue};
use aztek_scene::session::Session;
use aztek_scene::transform::{DagNode, Transform};
use glam::DVec3;
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

pub const WAVES: &[&str] = &["sine", "triangle", "saw", "square", "noise"];
pub const OPERATIONS: &[&str] = &["add", "subtract", "multiply", "divide", "min", "max", "power", "modulo"];
pub const TESTS: &[&str] = &["less", "greater", "equal", "notEqual"];
pub const LIMITS: &[&str] = &["none", "clamp", "wrap"];
pub const LAYOUTS: &[&str] = &["line", "grid", "circle"];
pub const MOUSE_AXES: &[&str] = &["x", "y"];

/// Every node type of the context, with a line on what it gives.
pub const TYPES: &[(&str, &str)] = &[
    ("azRtTime", "Seconds since play began, times scale."),
    ("azRtKey", "1 while a key is held, else 0."),
    ("azRtAxis", "Two keys as one number: -1 with the negative key held, 1 with the positive, 0 with both or neither."),
    ("azRtMouse", "Where the pointer is across the view: -1 at one edge, 1 at the other."),
    ("azRtWave", "A value that repeats in time: a sine, triangle, saw or square wave, or smooth noise."),
    ("azRtPulse", "A beat: 1 for the first part of each beat at a tempo, else 0."),
    ("azRtRandom", "A random number between min and max, picked again each time its trigger goes on."),
    ("azRtClone", "Copies of an object, laid out in a line, a grid or a circle and moved as a wave. Gives the number of copies."),
    ("azRtMath", "Two numbers into one: add, subtract, multiply, divide, min, max, power, modulo."),
    ("azRtRemap", "A number moved from one range to another."),
    ("azRtSmooth", "A number that follows its input with a lag."),
    ("azRtSpring", "A number that follows its input like a weight on a spring: it overshoots and settles."),
    ("azRtEnvelope", "A value that rises to 1 while its trigger is on and falls back after: a hit turned into a swell."),
    ("azRtIntegrate", "A running total: its rate added up over time, from start. Speed into position."),
    ("azRtCompare", "1 when a test of two numbers holds, else 0."),
    ("azRtSwitch", "One of two numbers, chosen by a condition."),
    ("azRtCounter", "How many times its input has gone from off to on."),
    ("azRtLatch", "1 from the moment set goes on, until reset goes on."),
    ("azRtTimer", "Seconds left of a countdown that starts when its trigger goes on."),
    ("azRtDistance", "How far apart two objects are."),
];

pub fn is_rt(type_name: &str) -> bool {
    TYPES.iter().any(|(t, _)| *t == type_name)
}

pub fn register_types() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let out = || number("out", "o", 0.0, "What the node gives. Wire it into another real-time node, or into any attribute of the scene.");
        let inp = |name: &str, short: &str, d: f64, doc: &str| number(name, short, d, doc);
        let key = |name: &str, short: &str, d: &str, doc: &str| text(name, short, d, &format!("{doc} A key's name: a letter or digit, space, left, right, up, down, shift, control, return."));
        let s = |a: AttrDef, short: &str| AttrDef { short_name: short.into(), ..a };
        let specs: Vec<(&str, &str, Vec<AttrDef>)> = vec![
            ("azRtTime", "clock", vec![inp("scale", "sc", 1.0, "Seconds are multiplied by this.")]),
            ("azRtKey", "keyboard", vec![key("key", "k", "space", "The key.")]),
            ("azRtAxis", "arrows-horizontal", vec![key("negative", "ng", "left", "The key that gives -1."), key("positive", "ps", "right", "The key that gives 1.")]),
            ("azRtMouse", "mouse", vec![s(enum_attr("axis", MOUSE_AXES, 0, "Across (x) or up (y) the view."), "ax")]),
            (
                "azRtWave",
                "wave-sine",
                vec![
                    s(enum_attr("shape", WAVES, 0, "The wave's shape."), "shp"),
                    inp("frequency", "fr", 1.0, "Cycles a second."),
                    inp("amplitude", "amp", 1.0, "How far it swings either side of offset."),
                    inp("offset", "off", 0.0, "The value it swings around."),
                    inp("phase", "ph", 0.0, "Where in its cycle it is at time 0, in cycles. Wire a number in to shift it."),
                ],
            ),
            ("azRtMath", "math", vec![s(enum_attr("operation", OPERATIONS, 0, "What is done with a and b."), "op"), inp("a", "a", 0.0, "The first number."), inp("b", "b", 0.0, "The second number.")]),
            (
                "azRtRemap",
                "arrows-exchange",
                vec![
                    inp("input", "i", 0.0, "The number moved."),
                    inp("inMin", "imn", 0.0, "The low end of the range it comes from."),
                    inp("inMax", "imx", 1.0, "The high end of the range it comes from."),
                    inp("outMin", "omn", 0.0, "The low end of the range it goes to."),
                    inp("outMax", "omx", 1.0, "The high end of the range it goes to."),
                    s(bool_attr("clamp", true, "Keep the result inside the range it goes to."), "cl"),
                ],
            ),
            ("azRtSmooth", "wave-saw-tool", vec![inp("input", "i", 0.0, "The number followed."), inp("time", "tm", 0.25, "Seconds to cover most of the way to a new value.")]),
            (
                "azRtIntegrate",
                "trending-up",
                vec![
                    inp("rate", "r", 0.0, "What is added each second."),
                    inp("start", "st", 0.0, "The total when play begins, and after a reset."),
                    s(enum_attr("limit", LIMITS, 0, "What happens at min and max: nothing, stop there, or come round the other side."), "lim"),
                    inp("min", "mn", -1.0, "The low limit."),
                    inp("max", "mx", 1.0, "The high limit."),
                    inp("reset", "rs", 0.0, "On (above 0.5), the total goes back to start."),
                ],
            ),
            ("azRtCompare", "equal", vec![s(enum_attr("test", TESTS, 0, "The test of a against b."), "ts"), inp("a", "a", 0.0, "The first number."), inp("b", "b", 0.0, "The second number."), inp("tolerance", "tol", 0.001, "How close counts as equal.")]),
            ("azRtSwitch", "switch-horizontal", vec![inp("condition", "c", 0.0, "On (above 0.5) gives a, off gives b."), inp("a", "a", 1.0, "Given when the condition is on."), inp("b", "b", 0.0, "Given when the condition is off.")]),
            ("azRtCounter", "number", vec![inp("input", "i", 0.0, "Each time this goes from off to on, the count goes up by step."), inp("step", "stp", 1.0, "What a count adds."), inp("reset", "rs", 0.0, "On, the count goes back to 0.")]),
            ("azRtLatch", "lock", vec![inp("set", "s", 0.0, "On, the latch goes on and stays."), inp("reset", "rs", 0.0, "On, the latch goes off.")]),
            ("azRtDistance", "ruler-measure", vec![wires_in("from", "fm", "One object: wire its message to from[0]."), wires_in("to", "to", "The other: wire its message to to[0].")]),
            ("azRtPulse", "metronome", vec![inp("bpm", "bpm", 120.0, "Beats a minute."), inp("width", "w", 0.25, "The part of each beat it is on for, 0 to 1."), inp("offset", "off", 0.0, "How far into a beat it starts, in beats.")]),
            ("azRtEnvelope", "chart-area-line", vec![inp("trigger", "tr", 0.0, "On (above 0.5), the value rises; off, it falls."), inp("attack", "atk", 0.05, "Seconds to rise from 0 to 1."), inp("release", "rel", 0.4, "Seconds to fall from 1 to 0.")]),
            ("azRtSpring", "wave-square", vec![inp("input", "i", 0.0, "The number followed."), inp("stiffness", "stf", 80.0, "How hard it is pulled to the input."), inp("damping", "dmp", 8.0, "How fast the swing dies.")]),
            ("azRtRandom", "dice", vec![inp("trigger", "tr", 0.0, "Each time this goes from off to on, a new number is picked."), inp("min", "mn", 0.0, "The lowest number picked."), inp("max", "mx", 1.0, "The highest number picked."), whole("seed", "sd", 1, 0.0, "A different seed gives different numbers, the same seed the same ones.")]),
            ("azRtTimer", "hourglass", vec![inp("trigger", "tr", 0.0, "Going from off to on starts the countdown again."), inp("duration", "dur", 10.0, "Seconds counted down from.")]),
            (
                "azRtClone",
                "copy",
                vec![
                    wires_in("source", "src", "The object copied: wire its message to source[0]."),
                    whole("count", "cnt", 12, 0.0, "How many copies."),
                    s(enum_attr("layout", LAYOUTS, 0, "A line along X, a grid on the ground, or a circle on the ground."), "lay"),
                    inp("spacing", "sp", 1.5, "Between copies in a line or grid; the radius of a circle."),
                    inp("amplitude", "amp", 1.0, "How high the wave lifts the copies."),
                    inp("phase", "ph", 0.0, "Where the wave is, in cycles. Wire time or a wave in to make it travel."),
                    inp("phaseStep", "phs", 0.08, "How much further along the wave each copy is, in cycles."),
                    inp("turn", "trn", 0.0, "Degrees each copy turns about Y for a cycle of the wave."),
                ],
            ),
        ];
        for (name, icon, mut attrs) in specs {
            attrs.push(out());
            let doc = TYPES.iter().find(|(t, _)| *t == name).map(|(_, d)| *d).unwrap_or("");
            let _ = types::register_type(NodeType { name: name.into(), icon: icon.into(), doc: doc.into(), own_attrs: attrs, create: Some(Arc::new(|| Box::new(Plain))), ..Default::default() });
        }
    });
}

/// What is going on while the graph plays.
#[derive(Default)]
struct Rt {
    playing: bool,
    time: f64,
    keys: BTreeSet<String>,
    mouse: (f64, f64),
    /// Each node's memory: a total, a smoothed value, a count, a latch.
    memory: HashMap<NodeId, f64>,
    /// A second number for the nodes that need one: a spring's speed, how many numbers a random node has picked.
    extra: HashMap<NodeId, f64>,
    /// What a node's edge-detecting input was at the last step.
    was_on: HashMap<NodeId, bool>,
    /// What each node gave at the last step, for nodes wired in a loop.
    last: HashMap<NodeId, f64>,
    /// The copies each clone node made, to move and at the end to delete.
    clones: HashMap<NodeId, Vec<NodeId>>,
    /// The groups the copies are under: deleted at the end.
    groups: Vec<NodeId>,
    /// Values the graph wrote over, to put back at the end: the plug and what it held.
    held: Vec<(PlugRef, PlugValue)>,
}

fn rt() -> &'static Mutex<Rt> {
    static R: OnceLock<Mutex<Rt>> = OnceLock::new();
    R.get_or_init(Default::default)
}

pub fn playing() -> bool {
    rt().lock().unwrap().playing
}

/// A key as the graph knows it: lower case, with the names people type for the ones that have no letter.
pub fn key_name(k: &str) -> String {
    let k = k.trim().to_ascii_lowercase();
    match k.as_str() {
        " " | "spacebar" => "space".into(),
        "enter" => "return".into(),
        "ctrl" => "control".into(),
        "esc" => "escape".into(),
        _ => k,
    }
}

fn smooth_noise(x: f64) -> f64 {
    let hash = |i: i64| {
        let mut h = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        h ^= h >> 32;
        h = h.wrapping_mul(0xD6E8_FEB8_6659_FD93);
        h ^= h >> 32;
        (h >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
    };
    let i = x.floor();
    let f = x - i;
    let t = f * f * (3.0 - 2.0 * f);
    hash(i as i64) * (1.0 - t) + hash(i as i64 + 1) * t
}

fn wave(shape: i64, cycles: f64) -> f64 {
    let f = cycles - cycles.floor();
    match shape {
        1 => 1.0 - 4.0 * (f - 0.5).abs(),
        2 => 2.0 * f - 1.0,
        3 => {
            if f < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
        4 => smooth_noise(cycles),
        _ => (cycles * std::f64::consts::TAU).sin(),
    }
}

fn rt_nodes(g: &Graph) -> Vec<NodeId> {
    g.nodes().into_iter().filter(|&id| g.node(id).is_some_and(|n| is_rt(&n.ty().name))).collect()
}

/// The nodes in the order they are worked out: a node after the ones wired into it. Nodes wired in a loop come in the
/// order they were made, and read each other's value from the step before.
fn order(g: &Graph, nodes: &[NodeId]) -> Vec<NodeId> {
    let set: BTreeSet<NodeId> = nodes.iter().copied().collect();
    let mut feeds: HashMap<NodeId, Vec<NodeId>> = HashMap::new();
    for (d, s) in g.connections() {
        if set.contains(&d.node) && set.contains(&s.node) && d.node != s.node {
            feeds.entry(d.node).or_default().push(s.node);
        }
    }
    let mut done: Vec<NodeId> = Vec::new();
    let mut placed: BTreeSet<NodeId> = BTreeSet::new();
    while done.len() < nodes.len() {
        let before = done.len();
        for &n in nodes {
            if !placed.contains(&n) && feeds.get(&n).is_none_or(|f| f.iter().all(|x| placed.contains(x))) {
                placed.insert(n);
                done.push(n);
            }
        }
        if done.len() == before {
            // A loop: the first of what is left goes next.
            if let Some(&n) = nodes.iter().find(|n| !placed.contains(n)) {
                placed.insert(n);
                done.push(n);
            }
        }
    }
    done
}

fn world_position(g: &mut Graph, id: NodeId) -> DVec3 {
    match g.value(&PlugRef::new(id, DagNode::WORLD_MATRIX as i32)) {
        Ok(PlugValue::Matrix(m)) => m.w_axis.truncate(),
        _ => DVec3::ZERO,
    }
}

/// Moves the graph on by `dt` seconds: every node worked out, every `out` written, the clones moved.
fn step(s: &mut Session, r: &mut Rt, dt: f64) -> CmdResult<()> {
    let nodes = rt_nodes(&s.graph);
    let ordered = order(&s.graph, &nodes);
    r.time += dt;
    let mut now: HashMap<NodeId, f64> = HashMap::new();
    for id in ordered {
        let ty = s.graph.node(id).map(|n| n.ty().name.clone()).unwrap_or_default();
        // An input: what is wired in from another node of the graph this step (or the last, in a loop), else whatever
        // the scene gives the attribute.
        let mut input = |s: &mut Session, attr: &str| -> f64 {
            let Some(index) = s.graph.node(id).and_then(|n| n.ty().attr_index(attr)) else { return 0.0 };
            let plug = PlugRef::new(id, index as i32);
            if let Some(src) = s.graph.source(&plug) {
                if let Some(v) = now.get(&src.node).or_else(|| r.last.get(&src.node)) {
                    if s.graph.attr(&src).name == "out" {
                        return *v;
                    }
                }
            }
            match s.graph.value(&plug) {
                Ok(PlugValue::Float(f)) => f,
                Ok(PlugValue::Int(i)) => i as f64,
                Ok(PlugValue::Bool(b)) => b as i64 as f64,
                _ => 0.0,
            }
        };
        let on = |v: f64| v > 0.5;
        let value = match ty.as_str() {
            "azRtTime" => r.time * input(s, "scale"),
            "azRtKey" => r.keys.contains(&key_name(&string(&s.graph, id, "key"))) as i64 as f64,
            "azRtAxis" => {
                let held = |attr: &str| r.keys.contains(&key_name(&string(&s.graph, id, attr))) as i64 as f64;
                held("positive") - held("negative")
            }
            "azRtMouse" => {
                if int(&s.graph, id, "axis") == 1 {
                    r.mouse.1
                } else {
                    r.mouse.0
                }
            }
            "azRtWave" => {
                let shape = int(&s.graph, id, "shape");
                input(s, "offset") + input(s, "amplitude") * wave(shape, input(s, "frequency") * r.time + input(s, "phase"))
            }
            "azRtMath" => {
                let (a, b) = (input(s, "a"), input(s, "b"));
                match int(&s.graph, id, "operation") {
                    1 => a - b,
                    2 => a * b,
                    3 => {
                        if b.abs() < 1e-12 {
                            0.0
                        } else {
                            a / b
                        }
                    }
                    4 => a.min(b),
                    5 => a.max(b),
                    6 => a.powf(b),
                    7 => {
                        if b.abs() < 1e-12 {
                            0.0
                        } else {
                            a.rem_euclid(b)
                        }
                    }
                    _ => a + b,
                }
            }
            "azRtRemap" => {
                let (x, i0, i1, o0, o1) = (input(s, "input"), input(s, "inMin"), input(s, "inMax"), input(s, "outMin"), input(s, "outMax"));
                let t = if (i1 - i0).abs() < 1e-12 { 0.0 } else { (x - i0) / (i1 - i0) };
                let t = if int(&s.graph, id, "clamp") != 0 { t.clamp(0.0, 1.0) } else { t };
                o0 + (o1 - o0) * t
            }
            "azRtSmooth" => {
                let (target, time) = (input(s, "input"), input(s, "time").max(1e-4));
                let was = *r.memory.entry(id).or_insert(target);
                let v = was + (target - was) * (1.0 - (-3.0 * dt / time).exp());
                r.memory.insert(id, v);
                v
            }
            "azRtIntegrate" => {
                let (rate, start, lo, hi) = (input(s, "rate"), input(s, "start"), input(s, "min"), input(s, "max"));
                let mut v = *r.memory.entry(id).or_insert(start);
                if on(input(s, "reset")) {
                    v = start;
                } else {
                    v += rate * dt;
                }
                v = match int(&s.graph, id, "limit") {
                    1 => v.clamp(lo.min(hi), lo.max(hi)),
                    2 if hi > lo => lo + (v - lo).rem_euclid(hi - lo),
                    _ => v,
                };
                r.memory.insert(id, v);
                v
            }
            "azRtCompare" => {
                let (a, b, tol) = (input(s, "a"), input(s, "b"), input(s, "tolerance").abs());
                let held = match int(&s.graph, id, "test") {
                    1 => a > b,
                    2 => (a - b).abs() <= tol,
                    3 => (a - b).abs() > tol,
                    _ => a < b,
                };
                held as i64 as f64
            }
            "azRtSwitch" => {
                if on(input(s, "condition")) {
                    input(s, "a")
                } else {
                    input(s, "b")
                }
            }
            "azRtCounter" => {
                let (is_on, step_by) = (on(input(s, "input")), input(s, "step"));
                let mut v = *r.memory.entry(id).or_insert(0.0);
                if on(input(s, "reset")) {
                    v = 0.0;
                } else if is_on && !r.was_on.get(&id).copied().unwrap_or(false) {
                    v += step_by;
                }
                r.was_on.insert(id, is_on);
                r.memory.insert(id, v);
                v
            }
            "azRtLatch" => {
                let mut v = *r.memory.entry(id).or_insert(0.0);
                if on(input(s, "reset")) {
                    v = 0.0;
                } else if on(input(s, "set")) {
                    v = 1.0;
                }
                r.memory.insert(id, v);
                v
            }
            "azRtPulse" => {
                let beats = r.time * input(s, "bpm") / 60.0 - input(s, "offset");
                ((beats - beats.floor()) < input(s, "width").clamp(0.0, 1.0)) as i64 as f64
            }
            "azRtEnvelope" => {
                let (is_on, attack, release) = (on(input(s, "trigger")), input(s, "attack"), input(s, "release"));
                let was = *r.memory.entry(id).or_insert(0.0);
                let v = if is_on {
                    if attack <= 1e-6 {
                        1.0
                    } else {
                        (was + dt / attack).min(1.0)
                    }
                } else if release <= 1e-6 {
                    0.0
                } else {
                    (was - dt / release).max(0.0)
                };
                r.memory.insert(id, v);
                v
            }
            "azRtSpring" => {
                let (target, stiffness, damping) = (input(s, "input"), input(s, "stiffness").max(0.0), input(s, "damping").max(0.0));
                let mut x = *r.memory.entry(id).or_insert(target);
                let mut v = *r.extra.entry(id).or_insert(0.0);
                // Small steps inside the frame: a stiff spring stays steady at any frame rate.
                let parts = ((dt / 0.004).ceil() as usize).clamp(1, 64);
                let h = dt / parts as f64;
                for _ in 0..parts {
                    v += (stiffness * (target - x) - damping * v) * h;
                    x += v * h;
                }
                r.memory.insert(id, x);
                r.extra.insert(id, v);
                x
            }
            "azRtRandom" => {
                let (is_on, lo, hi) = (on(input(s, "trigger")), input(s, "min"), input(s, "max"));
                let seed = int(&s.graph, id, "seed");
                let picks = *r.extra.entry(id).or_insert(0.0);
                let pick = |n: f64| lo + (hi - lo) * (smooth_noise((seed as f64) * 7919.0 + n * 131.0) * 0.5 + 0.5);
                let mut v = *r.memory.entry(id).or_insert_with(|| pick(0.0));
                if is_on && !r.was_on.get(&id).copied().unwrap_or(false) {
                    r.extra.insert(id, picks + 1.0);
                    v = pick(picks + 1.0);
                }
                r.was_on.insert(id, is_on);
                r.memory.insert(id, v);
                v
            }
            "azRtTimer" => {
                let (is_on, duration) = (on(input(s, "trigger")), input(s, "duration").max(0.0));
                let mut left = *r.memory.entry(id).or_insert(0.0);
                if is_on && !r.was_on.get(&id).copied().unwrap_or(false) {
                    left = duration;
                } else {
                    left = (left - dt).max(0.0);
                }
                r.was_on.insert(id, is_on);
                r.memory.insert(id, left);
                left
            }
            "azRtDistance" => {
                let (a, b) = (wired(&s.graph, id, "from").first().copied(), wired(&s.graph, id, "to").first().copied());
                match (a, b) {
                    (Some(a), Some(b)) => (world_position(&mut s.graph, a) - world_position(&mut s.graph, b)).length(),
                    _ => 0.0,
                }
            }
            "azRtClone" => {
                let count = int(&s.graph, id, "count").clamp(0, 20_000) as usize;
                let layout = int(&s.graph, id, "layout");
                let (spacing, amplitude, phase, phase_step, turn) = (input(s, "spacing"), input(s, "amplitude"), input(s, "phase"), input(s, "phaseStep"), input(s, "turn"));
                let copies = r.clones.get(&id).cloned().unwrap_or_default();
                let side = (count as f64).sqrt().ceil().max(1.0) as usize;
                for (i, &c) in copies.iter().enumerate() {
                    let base = match layout {
                        1 => DVec3::new(((i % side) as f64 - (side as f64 - 1.0) / 2.0) * spacing, 0.0, ((i / side) as f64 - (side as f64 - 1.0) / 2.0) * spacing),
                        2 => {
                            let a = i as f64 / copies.len().max(1) as f64 * std::f64::consts::TAU;
                            DVec3::new(a.cos() * spacing, 0.0, a.sin() * spacing)
                        }
                        _ => DVec3::new((i as f64 - (copies.len() as f64 - 1.0) / 2.0) * spacing, 0.0, 0.0),
                    };
                    let cycles = phase + i as f64 * phase_step;
                    let at = base + DVec3::new(0.0, amplitude * (cycles * std::f64::consts::TAU).sin(), 0.0);
                    let _ = s.graph.set_value(PlugRef::new(c, Transform::TRANSLATE as i32), PlugValue::Vec3(at));
                    if turn != 0.0 {
                        let _ = s.graph.set_value(PlugRef::new(c, Transform::ROTATE as i32), PlugValue::Vec3(DVec3::new(0.0, (turn * cycles).to_radians(), 0.0)));
                    }
                }
                copies.len() as f64
            }
            _ => 0.0,
        };
        let value = if value.is_finite() { value } else { 0.0 };
        now.insert(id, value);
        if let Some(index) = s.graph.node(id).and_then(|n| n.ty().attr_index("out")) {
            let _ = s.graph.set_value(PlugRef::new(id, index as i32), PlugValue::Float(value));
        }
    }
    r.last = now;
    Ok(())
}

/// Makes each clone node's copies, under a group of its own. The selection is left as it was.
fn make_clones(s: &mut Session, r: &mut Rt) -> CmdResult<()> {
    let selected: Vec<String> = s.graph.selection().iter().map(|&n| s.graph.full_path(n)).collect();
    let made = make_clones_inner(s, r);
    let _ = if selected.is_empty() { s.run("select", json!({"clear": true})) } else { s.run("select", json!({"args": selected, "replace": true})) };
    made
}

fn make_clones_inner(s: &mut Session, r: &mut Rt) -> CmdResult<()> {
    for id in rt_nodes(&s.graph) {
        if s.graph.node(id).is_none_or(|n| n.ty().name != "azRtClone") {
            continue;
        }
        let Some(source) = wired(&s.graph, id, "source").first().copied() else { continue };
        let count = int(&s.graph, id, "count").clamp(0, 20_000);
        let source_path = s.graph.full_path(source);
        let group_name = format!("{}_copies", s.graph.node(id).map(|n| n.name().to_string()).unwrap_or_default());
        let group = s.run("group", json!({"empty": true, "name": group_name}))?;
        let group = group.as_str().map(str::to_string).or_else(|| group.as_array().and_then(|a| a.first()).and_then(Value::as_str).map(str::to_string)).unwrap_or(group_name);
        let mut copies = Vec::new();
        for _ in 0..count {
            let made = s.run("instance", json!({"args": [source_path]}))?;
            let Some(name) = made.as_array().and_then(|a| a.first()).and_then(Value::as_str).map(str::to_string).or_else(|| made.as_str().map(str::to_string)) else { continue };
            let placed = s.run("parent", json!({"args": [name, group]}))?;
            let name = placed.as_array().and_then(|a| a.first()).and_then(Value::as_str).map(str::to_string).unwrap_or(name);
            if let Ok(Some(c)) = s.graph.find(&name) {
                copies.push(c);
            }
        }
        r.clones.insert(id, copies);
        if let Ok(Some(gid)) = s.graph.find(&group) {
            r.groups.push(gid);
        }
    }
    Ok(())
}

fn play(s: &mut Session) -> CmdResult<()> {
    let mut r = rt().lock().unwrap();
    if r.playing {
        return Ok(());
    }
    let (keys, mouse) = (std::mem::take(&mut r.keys), r.mouse);
    *r = Rt { playing: true, keys, mouse, ..Default::default() };
    // What the graph drives is put back at the end: each node's out, and every plain value it is wired into.
    for id in rt_nodes(&s.graph) {
        if let Some(index) = s.graph.node(id).and_then(|n| n.ty().attr_index("out")) {
            let plug = PlugRef::new(id, index as i32);
            r.held.push((plug, s.graph.stored_value(&plug).clone()));
        }
    }
    s.graph.undo_stack_mut().set_enabled(false);
    let made = make_clones(s, &mut r);
    // The first step, of no time, puts everything where it starts.
    let first = step(s, &mut r, 0.0);
    // The window steps the graph from here on.
    crate::core::push_ui_request("rtPlay|1".into());
    made.and(first)
}

/// Stops the graph if it plays, as `rtStop` does: for whoever is about to replace the scene it plays in.
pub fn stop_playing(s: &mut Session) -> CmdResult<()> {
    stop(s)
}

fn stop(s: &mut Session) -> CmdResult<()> {
    let mut r = rt().lock().unwrap();
    if !r.playing {
        return Ok(());
    }
    r.playing = false;
    for (plug, value) in std::mem::take(&mut r.held) {
        let _ = s.graph.set_value(plug, value);
    }
    for g in std::mem::take(&mut r.groups) {
        if s.graph.node(g).is_some() {
            let path = s.graph.full_path(g);
            let _ = s.run("delete", json!({"args": [path]}));
        }
    }
    r.clones.clear();
    r.memory.clear();
    r.extra.clear();
    r.was_on.clear();
    r.last.clear();
    r.time = 0.0;
    // At rest the graph shows where it starts: worked out once at time 0 with nothing pressed, so what it drives sits
    // where play will begin (a coin a latch hides is back in view).
    let mut rest = Rt::default();
    let rested = step(s, &mut rest, 0.0);
    crate::core::push_ui_request("rtPlay|0".into());
    s.graph.undo_stack_mut().set_enabled(true);
    rested
}

fn rt_input(_s: &mut Session, a: &aztek_ops::Args) -> CmdResult {
    let mut r = rt().lock().unwrap();
    if a.bool("clear") {
        r.keys.clear();
    }
    if let Some(k) = a.get("key").and_then(Value::as_str) {
        let k = key_name(k);
        if a.bool("up") {
            r.keys.remove(&k);
        } else {
            r.keys.insert(k);
        }
    }
    if let Some(m) = a.get("mouse").and_then(Value::as_array) {
        let n: Vec<f64> = m.iter().filter_map(Value::as_f64).collect();
        if n.len() == 2 {
            r.mouse = (n[0].clamp(-1.0, 1.0), n[1].clamp(-1.0, 1.0));
        }
    }
    Ok(json!(r.keys.iter().cloned().collect::<Vec<_>>()))
}

/// The folder the running program is in, with everything it needs beside it.
fn runtime_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("APPDIR").filter(|d| !d.is_empty()) {
        return Some(PathBuf::from(dir));
    }
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    // The Linux bundle keeps the program in usr/bin under the folder that holds AppRun.
    for up in [dir.parent().and_then(Path::parent), Some(dir)] {
        if let Some(d) = up {
            if d.join("AppRun").is_file() || d == dir {
                return Some(d.to_path_buf());
            }
        }
    }
    None
}

fn copy_tree(from: &Path, to: &Path) -> std::io::Result<u64> {
    let mut bytes = 0;
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let (src, dst) = (e.path(), to.join(e.file_name()));
        let kind = e.file_type()?;
        if kind.is_dir() {
            bytes += copy_tree(&src, &dst)?;
        } else if kind.is_symlink() {
            #[cfg(unix)]
            {
                let target = std::fs::read_link(&src)?;
                let _ = std::fs::remove_file(&dst);
                std::os::unix::fs::symlink(target, &dst)?;
            }
            #[cfg(not(unix))]
            {
                bytes += std::fs::copy(&src, &dst)?;
            }
        } else {
            bytes += std::fs::copy(&src, &dst)?;
        }
    }
    Ok(bytes)
}

/// The tile tokens a texture's file name can hold, in lower case.
const TILE_TOKENS: &[&str] = &["<udim>", "<uvtile>"];

/// Copies every picture the scene's image nodes read into `dir/textures` and points those nodes at the copies, as a
/// path relative to the build. Gives back what each node held, to put back once the scene is written, and how many
/// files went. A picture that cannot be found keeps its path and says so in a warning; one that cannot be copied stops
/// the build, with everything put back.
fn carry_textures(s: &mut Session, dir: &Path) -> CmdResult<(Vec<(PlugRef, String)>, usize)> {
    let project = aztek_scene::shading::project_dir(s);
    let scene_path = s.scene_path.clone();
    let mut renamed: Vec<(PlugRef, String)> = Vec::new();
    let mut taken: HashMap<String, PathBuf> = HashMap::new();
    let mut copied = 0usize;
    let put_back = |s: &mut Session, renamed: &[(PlugRef, String)]| {
        for (plug, was) in renamed {
            let _ = s.graph.set_value(*plug, PlugValue::String(was.clone()));
        }
    };
    for id in s.graph.nodes() {
        let Some(n) = s.graph.node(id) else { continue };
        let attr = if n.ty().is_a("file") {
            "fileTextureName"
        } else if n.ty().name == "aiImage" {
            "filename"
        } else {
            continue;
        };
        let Some(index) = n.ty().attr_index(attr) else { continue };
        let node_name = n.name().to_string();
        let written = string(&s.graph, id, attr);
        if written.trim().is_empty() {
            continue;
        }
        // The files the node reads: one, or every tile of a tiled name.
        let lower = written.to_lowercase();
        let sources: Vec<PathBuf> = if let Some(token) = TILE_TOKENS.iter().find(|t| lower.contains(*t)) {
            let at = lower.find(token).unwrap_or(0);
            let (head, tail) = (&written[..at], &written[at + token.len()..]);
            let folder_written = Path::new(head).parent().map(Path::to_path_buf).unwrap_or_default();
            let prefix = Path::new(head).file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
            let mut places = vec![folder_written.clone()];
            if folder_written.is_relative() {
                for base in project.iter().map(PathBuf::from).chain(scene_path.as_deref().and_then(|p| Path::new(p).parent()).map(Path::to_path_buf)) {
                    places.push(base.join(&folder_written));
                }
            }
            let folder = places.into_iter().find(|p| p.is_dir());
            let mut tiles: Vec<PathBuf> = folder
                .and_then(|f| std::fs::read_dir(f).ok())
                .into_iter()
                .flatten()
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.is_file() && p.file_name().map(|f| f.to_string_lossy().into_owned()).is_some_and(|f| f.len() > prefix.len() + tail.len() && f.starts_with(&prefix) && f.ends_with(tail)))
                .collect();
            tiles.sort();
            tiles
        } else {
            aztek_scene::shading::resolve_texture_uncached(&written, scene_path.as_deref(), project.as_deref()).into_iter().collect()
        };
        if sources.is_empty() {
            log::warn!("rtBuild: {node_name}: {written} was not found, so the build has no copy of it");
            continue;
        }
        // One folder per node only when two different files would take the same name.
        let names: Vec<String> = sources.iter().map(|p| p.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default()).collect();
        let clash = sources.iter().zip(&names).any(|(p, n)| taken.get(n).is_some_and(|q| q != p));
        let sub = if clash { format!("textures/{node_name}") } else { "textures".to_string() };
        let to = dir.join(&sub);
        if let Err(e) = std::fs::create_dir_all(&to) {
            put_back(s, &renamed);
            fail!("rtBuild: {}: {e}", to.display());
        }
        for (from, name) in sources.iter().zip(&names) {
            if !clash && taken.get(name) == Some(from) {
                continue;
            }
            if let Err(e) = std::fs::copy(from, to.join(name)) {
                put_back(s, &renamed);
                fail!("rtBuild: copying {}: {e}", from.display());
            }
            copied += 1;
            if !clash {
                taken.insert(name.clone(), from.clone());
            }
        }
        let file_part = Path::new(&written).file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
        let now = format!("{sub}/{}", if sources.len() == 1 && !TILE_TOKENS.iter().any(|t| lower.contains(t)) { names[0].clone() } else { file_part });
        let plug = PlugRef::new(id, index as i32);
        renamed.push((plug, written));
        let _ = s.graph.set_value(plug, PlugValue::String(now));
    }
    Ok((renamed, copied))
}

fn rt_build(s: &mut Session, a: &aztek_ops::Args) -> CmdResult {
    let Some(output) = a.get("output").and_then(Value::as_str).filter(|o| !o.is_empty()) else { fail!("rtBuild: give -output, the folder the build goes in") };
    if playing() {
        fail!("rtBuild: stop the play first: the scene is built as it is when nothing runs");
    }
    let scene_name = s.scene_path.as_deref().and_then(|p| Path::new(p).file_stem()).map(|n| n.to_string_lossy().into_owned());
    let name: String = a.get("name").and_then(Value::as_str).map(str::to_string).or(scene_name).unwrap_or_else(|| "aztekBuild".into());
    let name: String = name.chars().filter(|c| c.is_ascii_alphanumeric() || "-_".contains(*c)).collect();
    if name.is_empty() {
        fail!("rtBuild: the name has to have letters or digits in it");
    }
    // A full path is used as written; a name or a relative path is a folder of the project, so a build never lands
    // in the folder the program was started from.
    let output = output.trim();
    let dir = if crate::pipeline::full_path(output) { PathBuf::from(output) } else { crate::pipeline::project_dir(s, "").join(output) }.join(&name);
    std::fs::create_dir_all(&dir).map_err(|e| CommandError::new(format!("rtBuild: {}: {e}", dir.display())))?;
    // The scene as it is now, whether or not it has been saved: written beside the launcher without touching the
    // scene's own file or name. The pictures it reads go into textures/ beside it and the scene written names them
    // there, so the build looks the same on a machine that has none of the files; the scene keeps its own paths.
    let scene = dir.join("scene.ma");
    let (renamed, textures) = carry_textures(s, &dir)?;
    let exported = s.run("file", json!({"args": [scene.to_string_lossy()], "exportAll": true, "force": true, "type": "mayaAscii"}));
    for (plug, was) in renamed {
        let _ = s.graph.set_value(plug, PlugValue::String(was));
    }
    exported?;
    let full = !a.bool("noRuntime");
    let mut written = vec![json!(scene.to_string_lossy())];
    if textures > 0 {
        written.push(json!(dir.join("textures").to_string_lossy()));
    }
    let program = if full {
        let Some(from) = runtime_dir() else { fail!("rtBuild: cannot tell where this program is installed; give -noRuntime for a build that uses the aztek on the machine it runs on") };
        let to = dir.join("runtime");
        copy_tree(&from, &to).map_err(|e| CommandError::new(format!("rtBuild: copying {} : {e}", from.display())))?;
        written.push(json!(to.to_string_lossy()));
        if cfg!(windows) {
            "\"%~dp0runtime\\aztek.exe\"".to_string()
        } else if to.join("AppRun").is_file() {
            "\"$here/runtime/AppRun\"".to_string()
        } else {
            let exe = std::env::current_exe().ok().and_then(|e| e.file_name().map(|n| n.to_string_lossy().into_owned())).unwrap_or_else(|| "aztek".into());
            format!("\"$here/runtime/{exe}\"")
        }
    } else {
        "aztek".to_string()
    };
    let launcher = if cfg!(windows) {
        let p = dir.join(format!("{name}.bat"));
        std::fs::write(&p, format!("@echo off\r\n{program} --play \"%~dp0scene.ma\" %*\r\n")).map_err(|e| CommandError::new(format!("rtBuild: {}: {e}", p.display())))?;
        p
    } else {
        let p = dir.join(&name);
        std::fs::write(&p, format!("#!/bin/sh\n# Runs this build: the scene beside it, played by the program beside it.\nhere=\"$(cd \"$(dirname \"$0\")\" && pwd)\"\nexec {program} --play \"$here/scene.ma\" \"$@\"\n")).map_err(|e| CommandError::new(format!("rtBuild: {}: {e}", p.display())))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755));
        }
        p
    };
    written.insert(0, json!(launcher.to_string_lossy()));
    Ok(json!(written))
}

pub fn register(s: &mut Session) {
    register_types();
    let f = |l: &str, sh: &str, t: ArgType, d: &str| FlagDef::new(l, sh, t, Value::Null, d);
    s.register(CommandDef::<Session>::new("rtPlay", "Starts the real-time graph: every azRt node is worked out each step and drives what it is wired into. Nothing goes on the undo queue until rtStop. Aztek's own.", |s, _| play(s).map(|_| Value::Null)).undoable(false));
    s.register(CommandDef::<Session>::new("rtStop", "Ends the real-time graph and puts the scene back as it was before rtPlay. Aztek's own.", |s, _| stop(s).map(|_| Value::Null)).undoable(false));
    s.register(
        CommandDef::<Session>::new(
            "rtStep",
            "Moves the playing real-time graph on by -dt seconds (1/60 without it), -count times. The window does this every frame; a script does it by hand. Returns the seconds played so far. Aztek's own.",
            |s, a| {
                let dt = a.get("dt").and_then(Value::as_f64).unwrap_or(1.0 / 60.0).clamp(0.0, 1.0);
                let count = a.get("count").and_then(Value::as_i64).unwrap_or(1).clamp(1, 100_000);
                let mut r = rt().lock().unwrap();
                if !r.playing {
                    fail!("rtStep: nothing is playing: rtPlay first");
                }
                for _ in 0..count {
                    step(s, &mut r, dt)?;
                }
                Ok(json!(r.time))
            },
        )
        .undoable(false)
        .flag(f("dt", "d", ArgType::Float, "Seconds in a step."))
        .flag(f("count", "c", ArgType::Int, "Steps taken.")),
    );
    s.register(
        CommandDef::<Session>::new("rtInput", "Tells the real-time graph what is pressed: -key name with -down or -up, -mouse x y from -1 to 1 across the view, -clear lets every key go. Returns the keys held. Aztek's own.", rt_input)
            .undoable(false)
            .flag(f("key", "k", ArgType::String, "A key's name: a letter or digit, space, left, right, up, down, shift, control, return."))
            .flag(f("down", "d", ArgType::Bool, "The key is pressed (what -key means alone)."))
            .flag(f("up", "u", ArgType::Bool, "The key is let go."))
            .flag(f("mouse", "m", ArgType::Any, "The pointer's place across and up the view, each from -1 to 1."))
            .flag(f("clear", "c", ArgType::Bool, "Every key is let go.")),
    );
    s.register(CommandDef::<Session>::new("rtPlaying", "Whether the real-time graph is playing. Aztek's own.", |_, _| Ok(json!(playing()))).undoable(false));
    s.register(
        CommandDef::<Session>::new(
            "rtBuild",
            "Writes a build that runs on its own into -output/<name>: the scene, a launcher named for it, and the program that plays it (aztek --play). -noRuntime leaves the program out, for a machine that has Aztek. Returns the launcher, the scene and the runtime folder. Aztek's own.",
            rt_build,
        )
        .undoable(false)
        .flag(f("output", "o", ArgType::String, "The folder the build's own folder is made in. A name or a relative path is a folder of the project."))
        .flag(f("name", "n", ArgType::String, "The build's name: its folder and its launcher. The scene's name without it."))
        .flag(f("noRuntime", "nr", ArgType::Bool, "Leave the program out: the launcher runs the aztek installed on the machine.")),
    );
}

/// What the view's play loop needs each frame: whether the graph plays.
pub fn state() -> Value {
    let r = rt().lock().unwrap();
    json!({"playing": r.playing, "time": r.time, "keys": r.keys.iter().cloned().collect::<Vec<_>>()})
}
