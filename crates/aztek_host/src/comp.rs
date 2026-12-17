//! The Compositing context's nodes and commands. They are Aztek's: the reference has neither.
//!
//! A network of images flows from Read nodes (`azCompRead`) through Merge, Grade, Transform, Blur, Keyer and Shuffle
//! nodes into Write nodes (`azCompWrite`). An image goes from node to node down a message wire: the node that gives
//! it is wired by its `message` into the next one's `input` (a Merge has `background` and `foreground`). The nodes are
//! plain nodes, so `.ma` holds a network as it holds any other nodes and connections, and the reference, which does
//! not know them, keeps them as unknown nodes.
//!
//! `compRun` writes a Write node's frames; `compInfo` says what an image at any node holds. The image operations are
//! `aztek_comp`'s and know nothing of the scene. Every frame is worked out on its own: the time is set to it, so a
//! keyed grade or move takes the frame's values, and then put back.
//!
//! Nothing a network asks for can end Aztek. A missing file, an unknown layer, a loop of wires, a node with nothing
//! wired in, an image too large for the memory free: each stops the frame with a line that says which node and why,
//! and the Write node's line in the Context View says it too. A fault in an operation itself is caught and becomes such
//! a line. What was written before stays; a frame being written is moved into place only once it is whole.

use aztek_comp::Image;
use aztek_ops::{fail, ArgType, CmdResult, CommandDef, CommandError, FlagDef};
use aztek_scene::attr_defs::{bool_attr, enum_attr, vec3_attr};
use aztek_scene::graph::Graph;
use aztek_scene::node::{types, NodeType, Plain};
use aztek_scene::plug::{flags, AttrDef, NodeId, PlugValue};
use aztek_scene::session::Session;
use glam::DVec3;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::pipeline::{float, int, number, short, string, text, wired, wires_in};

pub const READ: &str = "azCompRead";
pub const MERGE: &str = "azCompMerge";
pub const GRADE: &str = "azCompGrade";
pub const TRANSFORM: &str = "azCompTransform";
pub const BLUR: &str = "azCompBlur";
pub const KEYER: &str = "azCompKeyer";
pub const SHUFFLE: &str = "azCompShuffle";
pub const WRITE: &str = "azCompWrite";
/// Every compositing node type, in the order the Tab menu lists them.
pub const TYPES: &[&str] = &[READ, MERGE, GRADE, TRANSFORM, BLUR, KEYER, SHUFFLE, WRITE];

/// The inputs a node takes its image from, by attribute: a Merge's two, every other node but a Read its one.
pub fn inputs_of(type_name: &str) -> &'static [&'static str] {
    match type_name {
        READ => &[],
        MERGE => &["background", "foreground"],
        _ => &["input"],
    }
}

pub fn is_comp(type_name: &str) -> bool {
    TYPES.contains(&type_name)
}

/// A node and every node whose image reaches it, by the wires into its inputs.
pub fn upstream(g: &Graph, id: NodeId) -> Vec<NodeId> {
    let mut reached = vec![id];
    let mut at = 0;
    while at < reached.len() {
        let n = reached[at];
        let ty = g.node(n).map(|x| x.ty().name.clone()).unwrap_or_default();
        for attr in inputs_of(&ty) {
            for from in wired(g, n, attr) {
                if !reached.contains(&from) {
                    reached.push(from);
                }
            }
        }
        at += 1;
    }
    reached
}

fn colour(name: &str, short: &str, v: f64, doc: &str) -> AttrDef {
    vec3_attr(name, short, DVec3::splat(v), flags::INPUT | flags::STORABLE | flags::KEYABLE | flags::COLOR, doc)
}

fn keyable(a: AttrDef) -> AttrDef {
    AttrDef { flags: a.flags | flags::KEYABLE, ..a }
}

pub fn register_types() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let make = |name: &str, icon: &str, doc: &str, attrs: Vec<AttrDef>| {
            let _ = types::register_type(NodeType { name: name.into(), icon: icon.into(), doc: doc.into(), own_attrs: attrs, create: Some(Arc::new(|| Box::new(Plain))), ..Default::default() });
        };
        let input = || wires_in("input", "in", "The image this node works on: wire the message of the node that gives it here.");
        make(
            READ,
            "photo",
            "An image read from a file, or a frame of a sequence: every channel of an EXR (a render's AOVs as layers), the colour of a PNG, JPEG, TIFF or HDR made linear.",
            vec![
                AttrDef { flags: flags::INPUT | flags::STORABLE | flags::FILE, ..text("file", "f", "", "The image. #### (as many # as digits) or %04d is the frame number, <f> the frame as it is. A name that is not a full path is looked for beside the scene, in the project, then in the project's images.") },
                short(crate::pipeline::whole("frameOffset", "fo", 0, -1.0e9, "Added to the frame before it is put into the name."), "fo"),
            ],
        );
        make(
            MERGE,
            "layers-intersect",
            "The foreground image put on the background one by an operation (over by default), faded in by mix. The result is the background's size; the background's other channels go through.",
            vec![
                wires_in("background", "bg", "The image underneath (B): wire its message here."),
                wires_in("foreground", "fg", "The image put on it (A): wire its message here. None wired: the background goes through."),
                short(enum_attr("operation", aztek_comp::MERGE_OPS, 0, "How the foreground goes on the background."), "op"),
                keyable(number("mix", "mx", 1.0, "0 leaves the background as it was, 1 is the operation in full.")),
            ],
        );
        make(
            GRADE,
            "adjustments",
            "The colour graded: the input's blackpoint and whitepoint taken to lift and gain, then multiply, offset and gamma. Alpha and the other channels go through.",
            vec![
                input(),
                colour("blackpoint", "bp", 0.0, "The input level taken as black."),
                colour("whitepoint", "wp", 1.0, "The input level taken as white."),
                colour("lift", "lft", 0.0, "What black becomes."),
                colour("gain", "gn", 1.0, "What white becomes."),
                colour("multiply", "mul", 1.0, "The result multiplied by this."),
                colour("offset", "ofs", 0.0, "Added to the result."),
                colour("gamma", "gam", 1.0, "Above 1 brightens the middle tones, below 1 darkens them."),
                short(bool_attr("clampBlack", true, "Values below 0 after the grade are made 0."), "cb"),
                keyable(number("mix", "mx", 1.0, "0 leaves the input as it was, 1 is the grade in full.")),
            ],
        );
        make(
            TRANSFORM,
            "transform",
            "The picture moved, turned and scaled about a centre, every channel. The image keeps its size; what comes in from past the edges is clear.",
            vec![
                input(),
                keyable(number("translateX", "tx", 0.0, "Pixels to the right.")),
                keyable(number("translateY", "ty", 0.0, "Pixels up.")),
                keyable(number("rotate", "r", 0.0, "Degrees, anticlockwise.")),
                keyable(number("scaleX", "sx", 1.0, "Across.")),
                keyable(number("scaleY", "sy", 1.0, "Up.")),
                short(bool_attr("useCenter", false, "Turn and scale about centerX and centerY; off, about the middle of the image."), "uc"),
                keyable(number("centerX", "cx", 0.0, "Pixels from the left, with useCenter on.")),
                keyable(number("centerY", "cy", 0.0, "Pixels from the bottom, with useCenter on.")),
            ],
        );
        make(
            BLUR,
            "blur",
            "A soft blur of every channel, sizeX and sizeY pixels across. Past the edges the edge pixels go on.",
            vec![
                input(),
                keyable(AttrDef { min_value: Some(0.0), ..number("sizeX", "szx", 4.0, "Pixels across.") }),
                keyable(AttrDef { min_value: Some(0.0), ..number("sizeY", "szy", 4.0, "Pixels up and down.") }),
            ],
        );
        make(
            KEYER,
            "color-filter",
            "A new alpha from the picture's colour: a green or blue backing taken away, or the dark parts by brightness.",
            vec![
                input(),
                short(enum_attr("keyOn", aztek_comp::KEY_ON, 1, "What is taken away: the dark (luminance), a green backing or a blue one."), "ko"),
                keyable(number("low", "lo", 0.05, "Below it: clear for luminance, kept for a backing. Smooth between low and high.")),
                keyable(number("high", "hi", 0.3, "Above it: kept for luminance, clear for a backing.")),
                short(bool_attr("despill", true, "The backing's colour taken out of the edges that are kept."), "ds"),
                short(bool_attr("premultiply", true, "The colour multiplied by the new alpha."), "pm"),
            ],
        );
        make(
            SHUFFLE,
            "arrows-shuffle",
            "One layer's channels copied into another: an AOV (diffuse, specular, Z) into the main picture so the network works on it, or the main picture kept aside as a layer. The other channels go through.",
            vec![
                input(),
                text("inLayer", "il", "rgba", "The layer copied: rgba is the main picture; diffuse is diffuse.R, G, B; a channel alone (Z) fills the colour."),
                text("outLayer", "ol", "rgba", "The layer it goes into."),
            ],
        );
        let write = vec![
            input(),
            AttrDef {
                flags: flags::INPUT | flags::STORABLE | flags::FILE | flags::FILE_WRITTEN,
                ..text("file", "f", "", "The file written: .exr, .png, .jpg or .tif; #### (as many # as digits) is the frame. A name that is not a full path goes under the project's images. Empty: <node>.####.exr there.")
            },
            short(bool_attr("allChannels", true, "EXR: every channel, the AOV layers too; off, the main picture alone."), "ac"),
            short(bool_attr("halfFloat", true, "EXR: half floats; off, full floats."), "hf"),
            short(bool_attr("useTimeSlider", true, "Take the frames from the time slider's range; off, from startFrame and endFrame."), "uts"),
            number("startFrame", "sf", 1.0, "First frame, with useTimeSlider off."),
            number("endFrame", "ef", 24.0, "Last frame, with useTimeSlider off."),
            AttrDef { min_value: Some(0.001), ..number("byFrame", "bf", 1.0, "Frames between the ones written.") },
        ];
        make(WRITE, "device-floppy", "The image wired in written to a file for each frame of its range. compRun writes it; its button in the Compositing context runs it.", write);
    });
}

/// Where relative names are taken from: the scene's folder, the project and its images.
#[derive(Clone, Debug, Default)]
pub struct Places {
    pub scene: Option<String>,
    pub scene_dir: Option<PathBuf>,
    pub project: PathBuf,
    pub images: PathBuf,
}

impl Places {
    pub fn of(s: &mut Session) -> Places {
        let project = crate::pipeline::project_dir(s, "");
        let images = crate::pipeline::project_rule_dir(s, "images", "images");
        let scene_dir = s.scene_path.as_deref().and_then(|p| Path::new(p).parent().map(Path::to_path_buf)).filter(|p| !p.as_os_str().is_empty());
        Places { scene: s.scene_path.clone(), scene_dir, project, images }
    }

    /// A Read's file for a frame: as written when full, else the first of beside the scene, in the project, in its
    /// images that is there, then where a file texture's image would be found (a sourceimages folder of the project
    /// or above the scene); the project's when none is.
    pub fn read_path(&self, written: &str, frame: i64) -> PathBuf {
        let name = aztek_comp::frame_path(written, frame);
        if crate::pipeline::full_path(&name) {
            return PathBuf::from(name);
        }
        let mut tried = Vec::new();
        if let Some(d) = &self.scene_dir {
            tried.push(d.join(&name));
        }
        tried.push(self.project.join(&name));
        tried.push(self.images.join(&name));
        if let Some(p) = tried.iter().find(|p| p.is_file()) {
            return p.clone();
        }
        let project = self.project.to_string_lossy().to_string();
        aztek_scene::shading::resolve_texture_uncached(&name, self.scene.as_deref(), Some(&project)).unwrap_or_else(|| self.project.join(&name))
    }

    /// A Write's file for a frame.
    pub fn write_path(&self, g: &Graph, id: NodeId, frame: i64) -> PathBuf {
        let mut written = string(g, id, "file").trim().to_string();
        if written.is_empty() {
            written = format!("{}.####.exr", g.node(id).map(|n| n.name().to_string()).unwrap_or_else(|| "comp".into()));
        }
        let name = aztek_comp::frame_path(&written, frame);
        if crate::pipeline::full_path(&name) {
            PathBuf::from(name)
        } else {
            self.images.join(name)
        }
    }
}

fn node_name(g: &Graph, id: NodeId) -> String {
    g.node(id).map(|n| n.name().to_string()).unwrap_or_default()
}

fn type_of(g: &Graph, id: NodeId) -> String {
    g.node(id).map(|n| n.ty().name.clone()).unwrap_or_default()
}

fn vec3(g: &Graph, id: NodeId, attr: &str) -> [f32; 3] {
    match crate::pipeline::value(g, id, attr) {
        Some(PlugValue::Vec3(v)) => [v.x as f32, v.y as f32, v.z as f32],
        Some(PlugValue::Float(f)) => [f as f32; 3],
        _ => [0.0; 3],
    }
}

/// One frame of a network worked out: each node's image once, however many nodes read it.
pub struct Frame<'a> {
    g: &'a Graph,
    places: &'a Places,
    frame: i64,
    done: HashMap<NodeId, Arc<Image>>,
    path: Vec<NodeId>,
    /// The memory a frame may use, in bytes; None, no limit known.
    budget: Option<u64>,
    held: u64,
}

impl<'a> Frame<'a> {
    pub fn new(g: &'a Graph, places: &'a Places, frame: i64, budget: Option<u64>) -> Frame<'a> {
        Frame { g, places, frame, done: HashMap::new(), path: Vec::new(), budget, held: 0 }
    }

    /// The image at a node, or why there is none: `node: reason`.
    pub fn image(&mut self, id: NodeId) -> Result<Arc<Image>, String> {
        if let Some(img) = self.done.get(&id) {
            return Ok(img.clone());
        }
        let g = self.g;
        let name = node_name(g, id);
        if self.path.contains(&id) {
            let mut loop_names: Vec<String> = self.path.iter().skip_while(|&&n| n != id).map(|&n| node_name(g, n)).collect();
            loop_names.push(name.clone());
            return Err(format!("{name}: its image comes back round to it ({})", loop_names.join(" -> ")));
        }
        let ty = type_of(g, id);
        if !is_comp(&ty) {
            return Err(format!("{name} is a {ty}, not a compositing node: it gives no image"));
        }
        self.path.push(id);
        let made = self.make(id, &ty, &name);
        self.path.pop();
        let img = Arc::new(made?);
        self.held += img.bytes();
        if let Some(b) = self.budget.filter(|b| self.held > *b) {
            return Err(format!(
                "{name}: the frame needs more memory than is free ({} MB held so far, {} MB free); make the images smaller or the network shorter",
                self.held / (1 << 20),
                b / (1 << 20)
            ));
        }
        self.done.insert(id, img.clone());
        Ok(img)
    }

    fn input(&mut self, id: NodeId, attr: &str, name: &str) -> Result<Option<Arc<Image>>, String> {
        match wired(self.g, id, attr).first() {
            Some(&from) => self.image(from).map(Some),
            None => {
                let _ = name;
                Ok(None)
            }
        }
    }

    fn needed(&mut self, id: NodeId, attr: &str, name: &str) -> Result<Arc<Image>, String> {
        self.input(id, attr, name)?.ok_or_else(|| format!("{name}: nothing is wired into its {attr}"))
    }

    fn make(&mut self, id: NodeId, ty: &str, name: &str) -> Result<Image, String> {
        let g = self.g;
        let f = |attr: &str| float(g, id, attr) as f32;
        let on = |attr: &str| int(g, id, attr) != 0;
        // An operation's own fault is caught here and said as the node's, never let past.
        let guard = |work: &dyn Fn() -> Result<Image, String>| -> Result<Image, String> {
            match std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)) {
                Ok(r) => r,
                Err(p) => {
                    let why = p.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| p.downcast_ref::<String>().cloned()).unwrap_or_else(|| "a fault".into());
                    Err(format!("{name}: the operation failed ({why})"))
                }
            }
        };
        match ty {
            READ => {
                let written = string(g, id, "file");
                if written.trim().is_empty() {
                    return Err(format!("{name}: no file is named yet"));
                }
                let frame = self.frame + int(g, id, "frameOffset");
                let path = self.places.read_path(written.trim(), frame);
                let img = guard(&|| aztek_comp::read(&path)).map_err(|e| if e.starts_with(name) { e } else { format!("{name}: {e}") })?;
                Ok(img)
            }
            MERGE => {
                let b = self.input(id, "background", name)?;
                let a = self.input(id, "foreground", name)?;
                let op = aztek_comp::MergeOp::from_index(int(g, id, "operation").max(0) as usize);
                match (b, a) {
                    (Some(b), Some(a)) => guard(&|| Ok(aztek_comp::merge(&b, &a, op, f("mix")))),
                    (Some(b), None) => Ok((*b).clone()),
                    (None, Some(a)) => {
                        let clear = Image::new(a.width, a.height);
                        guard(&|| Ok(aztek_comp::merge(&clear, &a, op, f("mix"))))
                    }
                    (None, None) => Err(format!("{name}: nothing is wired into its background or foreground")),
                }
            }
            GRADE => {
                let img = self.needed(id, "input", name)?;
                let grade = aztek_comp::Grade {
                    blackpoint: vec3(g, id, "blackpoint"),
                    whitepoint: vec3(g, id, "whitepoint"),
                    lift: vec3(g, id, "lift"),
                    gain: vec3(g, id, "gain"),
                    multiply: vec3(g, id, "multiply"),
                    offset: vec3(g, id, "offset"),
                    gamma: vec3(g, id, "gamma"),
                    clamp_black: on("clampBlack"),
                    mix: f("mix"),
                };
                guard(&|| Ok(aztek_comp::grade(&img, &grade)))
            }
            TRANSFORM => {
                let img = self.needed(id, "input", name)?;
                let t = aztek_comp::Transform {
                    translate: [f("translateX"), f("translateY")],
                    rotate: f("rotate"),
                    scale: [f("scaleX"), f("scaleY")],
                    center: on("useCenter").then(|| [f("centerX"), f("centerY")]),
                };
                guard(&|| Ok(aztek_comp::transform(&img, &t)))
            }
            BLUR => {
                let img = self.needed(id, "input", name)?;
                let size = [f("sizeX"), f("sizeY")];
                guard(&|| Ok(aztek_comp::blur(&img, size)))
            }
            KEYER => {
                let img = self.needed(id, "input", name)?;
                let key = aztek_comp::Key { on: aztek_comp::KeyOn::from_index(int(g, id, "keyOn").max(0) as usize), low: f("low"), high: f("high"), despill: on("despill"), premultiply: on("premultiply") };
                guard(&|| Ok(aztek_comp::keyer(&img, &key)))
            }
            SHUFFLE => {
                let img = self.needed(id, "input", name)?;
                let (from, into) = (string(g, id, "inLayer"), string(g, id, "outLayer"));
                let (from, into) = (if from.trim().is_empty() { "rgba".to_string() } else { from.trim().to_string() }, if into.trim().is_empty() { "rgba".to_string() } else { into.trim().to_string() });
                guard(&|| aztek_comp::shuffle(&img, &from, &into)).map_err(|e| if e.starts_with(name) { e } else { format!("{name}: {e}") })
            }
            WRITE => self.needed(id, "input", name).map(|i| (*i).clone()),
            _ => Err(format!("{name}: {ty} gives no image")),
        }
    }
}

thread_local! {
    /// What each Write node's last run said, for its line in the Context View: by scene and node.
    static LAST: RefCell<HashMap<(u64, NodeId), String>> = RefCell::new(HashMap::new());
}

/// The line a Write node's last run left, if it ran in this scene.
pub fn last_run(g: &Graph, id: NodeId) -> Option<String> {
    LAST.with(|l| l.borrow().get(&(g.scene_serial(), id)).cloned())
}

fn set_last(g: &Graph, id: NodeId, line: String) {
    LAST.with(|l| {
        l.borrow_mut().insert((g.scene_serial(), id), line);
    });
}

/// A number for a node's line: at most two places after the point.
fn short_number(v: f64) -> String {
    crate::mel::fmt_float((v * 100.0).round() / 100.0)
}

/// The line the Context View shows under a compositing node.
pub fn line(g: &Graph, id: NodeId) -> String {
    let file_name = |attr: &str| {
        let f = string(g, id, attr);
        let f = f.trim();
        f.rsplit(['/', '\\']).next().unwrap_or(f).to_string()
    };
    let no_input = |attrs: &[&str]| attrs.iter().all(|a| wired(g, id, a).is_empty());
    match type_of(g, id).as_str() {
        READ => {
            let f = file_name("file");
            if f.is_empty() {
                "no image yet".into()
            } else {
                f
            }
        }
        MERGE if no_input(&["background", "foreground"]) => "nothing wired in yet".into(),
        MERGE => {
            let op = aztek_comp::MergeOp::from_index(int(g, id, "operation").max(0) as usize).name();
            let mix = float(g, id, "mix");
            if (mix - 1.0).abs() > 1e-9 {
                format!("{op}, mix {}", short_number(mix))
            } else {
                op.to_string()
            }
        }
        WRITE => {
            if let Some(l) = last_run(g, id) {
                return l;
            }
            let mut f = file_name("file");
            if f.is_empty() {
                f = format!("{}.####.exr", node_name(g, id));
            }
            if no_input(&["input"]) {
                format!("{f}, nothing wired in yet")
            } else {
                format!("writes {f}")
            }
        }
        _ if no_input(&["input"]) => "nothing wired in yet".into(),
        GRADE => {
            let mut parts = Vec::new();
            for (attr, neutral) in [("gain", 1.0), ("lift", 0.0), ("gamma", 1.0), ("multiply", 1.0), ("offset", 0.0)] {
                let v = vec3(g, id, attr);
                if v.iter().any(|x| (*x as f64 - neutral).abs() > 1e-6) {
                    let same = v[0] == v[1] && v[1] == v[2];
                    let t = if same { short_number(v[0] as f64) } else { v.iter().map(|x| short_number(*x as f64)).collect::<Vec<_>>().join(" ") };
                    parts.push(format!("{attr} {t}"));
                }
            }
            if parts.is_empty() {
                "as it comes".into()
            } else {
                parts.join(", ")
            }
        }
        TRANSFORM => {
            let mut parts = Vec::new();
            let (tx, ty) = (float(g, id, "translateX"), float(g, id, "translateY"));
            if tx != 0.0 || ty != 0.0 {
                parts.push(format!("move {} {}", short_number(tx), short_number(ty)));
            }
            let r = float(g, id, "rotate");
            if r != 0.0 {
                parts.push(format!("turn {}", short_number(r)));
            }
            let (sx, sy) = (float(g, id, "scaleX"), float(g, id, "scaleY"));
            if sx != 1.0 || sy != 1.0 {
                parts.push(if sx == sy { format!("scale {}", short_number(sx)) } else { format!("scale {} {}", short_number(sx), short_number(sy)) });
            }
            if parts.is_empty() {
                "as it comes".into()
            } else {
                parts.join(", ")
            }
        }
        BLUR => {
            let (x, y) = (float(g, id, "sizeX"), float(g, id, "sizeY"));
            if x == y {
                format!("{} pixels", short_number(x))
            } else {
                format!("{} by {} pixels", short_number(x), short_number(y))
            }
        }
        KEYER => {
            let on = aztek_comp::KEY_ON.get(int(g, id, "keyOn").max(0) as usize).copied().unwrap_or("luminance");
            match on {
                "greenScreen" => "green taken away".into(),
                "blueScreen" => "blue taken away".into(),
                _ => "dark taken away".into(),
            }
        }
        SHUFFLE => {
            let (a, b) = (string(g, id, "inLayer"), string(g, id, "outLayer"));
            format!("{} into {}", if a.trim().is_empty() { "rgba" } else { a.trim() }, if b.trim().is_empty() { "rgba" } else { b.trim() })
        }
        _ => String::new(),
    }
}

/// A Write node's frames: first, last, step.
fn write_frames(s: &mut Session, id: NodeId) -> Vec<i64> {
    let range = crate::pipeline::frame_range(s, id);
    let mut out: Vec<i64> = crate::pipeline::frames_of(range).into_iter().map(|f| f.round() as i64).collect();
    out.dedup();
    out
}

fn parse_frames(text: &str) -> CmdResult<Vec<i64>> {
    let n: Vec<f64> = text.split_whitespace().filter_map(|x| x.parse().ok()).collect();
    let range = match n.as_slice() {
        [one] => (*one, *one, 1.0),
        [x, y] => (*x, y.max(*x), 1.0),
        [x, y, by] if *by > 0.0 => (*x, y.max(*x), *by),
        _ => fail!("compRun: -frames takes \"first last\", \"first last step\" or one frame"),
    };
    let mut out: Vec<i64> = crate::pipeline::frames_of(range).into_iter().map(|f| f.round() as i64).collect();
    out.dedup();
    Ok(out)
}

/// What a frame may hold: most of the memory free now, leaving room for the rest of Aztek.
fn budget() -> Option<u64> {
    aztek_scene::mesh_budget::free_memory().map(|b| b / 4 * 3)
}

/// One frame of a node worked out at that frame's time. The time is put back by the caller.
fn image_at(s: &mut Session, places: &Places, id: NodeId, frame: i64) -> Result<Arc<Image>, String> {
    let now = aztek_scene::anim::frame(&s.graph);
    if (now - frame as f64).abs() > 1e-9 {
        s.run("currentTime", json!({"args": [frame as f64]})).map_err(|e| e.to_string())?;
    }
    s.graph.evaluate();
    let mut f = Frame::new(&s.graph, places, frame, budget());
    f.image(id)
}

fn comp_node(s: &Session, name: &str, wanted: &[&str], what: &str) -> CmdResult<NodeId> {
    crate::pipeline::find(&s.graph, name, wanted, what)
}

fn named(a: &aztek_ops::Args, s: &Session) -> Vec<String> {
    let mut names: Vec<String> = a.positional.iter().filter_map(Value::as_str).map(str::to_string).collect();
    if names.is_empty() {
        names = s.graph.selection().iter().map(|&n| s.graph.path(n)).collect();
    }
    names
}

/// Writes Write nodes' frames here. Returns the files written.
fn comp_run(s: &mut Session, a: &aztek_ops::Args) -> CmdResult {
    let names = named(a, s);
    if names.is_empty() {
        fail!("compRun: name the Write nodes (azCompWrite) to run, or select them");
    }
    let mut ids = Vec::new();
    for n in &names {
        ids.push(comp_node(s, n, &[WRITE], "a Write node (azCompWrite)")?);
    }
    let asked = if a.has("frame") {
        Some(vec![a.float("frame", 1.0).round() as i64])
    } else if let Some(t) = a.get("frames").and_then(Value::as_str) {
        Some(parse_frames(t)?)
    } else {
        None
    };
    let places = Places::of(s);
    let was = aztek_scene::anim::frame(&s.graph);
    let mut written: Vec<String> = Vec::new();
    let mut failed: Option<String> = None;
    'nodes: for id in ids {
        let frames = asked.clone().unwrap_or_else(|| write_frames(s, id));
        let opts = aztek_comp::WriteOptions { all_channels: int(&s.graph, id, "allChannels") != 0, half: int(&s.graph, id, "halfFloat") != 0 };
        let mut count = 0;
        for &frame in &frames {
            let result = image_at(s, &places, id, frame).and_then(|img| {
                let path = places.write_path(&s.graph, id, frame);
                aztek_comp::write(&img, &path, opts).map_err(|e| format!("{}: {e}", node_name(&s.graph, id))).map(|()| path)
            });
            match result {
                Ok(path) => {
                    written.push(crate::pipeline::slashed(&path));
                    count += 1;
                }
                Err(e) => {
                    let line = format!("frame {frame} failed: {e}");
                    set_last(&s.graph, id, if count > 0 { format!("wrote {count} frame{}, then {line}", if count == 1 { "" } else { "s" }) } else { line.clone() });
                    failed = Some(format!("compRun: {}: {line}", node_name(&s.graph, id)));
                    break 'nodes;
                }
            }
        }
        let last = written.last().map(|p| p.rsplit('/').next().unwrap_or(p).to_string()).unwrap_or_default();
        set_last(&s.graph, id, if count == 1 { format!("wrote {last}") } else { format!("wrote {count} frames, last {last}") });
    }
    if (aztek_scene::anim::frame(&s.graph) - was).abs() > 1e-9 {
        let _ = s.run("currentTime", json!({"args": [was]}));
    }
    match failed {
        Some(e) => {
            if !written.is_empty() {
                log::warn!("compRun: written before it stopped: {}", written.join(", "));
            }
            Err(CommandError::new(e))
        }
        None => Ok(json!(written)),
    }
}

/// What the image at a node holds.
fn comp_info(s: &mut Session, a: &aztek_ops::Args) -> CmdResult {
    let names = named(a, s);
    let [name] = names.as_slice() else { fail!("compInfo: name one compositing node") };
    let id = comp_node(s, name, TYPES, "a compositing node")?;
    let places = Places::of(s);
    let was = aztek_scene::anim::frame(&s.graph);
    let frame = if a.has("frame") { a.float("frame", was).round() as i64 } else { was.round() as i64 };
    let result = image_at(s, &places, id, frame);
    if (aztek_scene::anim::frame(&s.graph) - was).abs() > 1e-9 {
        let _ = s.run("currentTime", json!({"args": [was]}));
    }
    let img = result.map_err(|e| CommandError::new(format!("compInfo: {e}")))?;
    if a.bool("layers") {
        return Ok(json!(img.layers()));
    }
    if a.bool("channels") {
        return Ok(json!(img.channels.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>()));
    }
    if let Some(t) = a.get("pixel").and_then(Value::as_str) {
        let xy: Vec<i64> = t.split_whitespace().filter_map(|v| v.parse().ok()).collect();
        let [x, y] = xy.as_slice() else { fail!("compInfo: -pixel takes \"x y\", from the bottom left") };
        if *x < 0 || *y < 0 || *x as usize >= img.width || *y as usize >= img.height {
            fail!("compInfo: pixel {x} {y} is outside the image of {} by {}", img.width, img.height);
        }
        let i = (img.height - 1 - *y as usize) * img.width + *x as usize;
        return Ok(json!(img.rgba_at(i).iter().map(|v| *v as f64).collect::<Vec<_>>()));
    }
    Ok(json!([img.width, img.height]))
}

pub fn register(s: &mut Session) {
    register_types();
    s.register(
        CommandDef::<Session>::new(
            "compRun",
            "Writes compositing Write nodes (azCompWrite), the ones named or selected: each frame of the node's own range, or of -frame or -frames, worked out at that frame's time and written to its file. Returns the files written. A frame that cannot be made stops the run with a line saying which node and why; what was written before stays. Aztek's own.",
            comp_run,
        )
        .positional("Write nodes")
        .undoable(false)
        .flag(FlagDef::new("frame", "fr", ArgType::Float, Value::Null, "One frame, in place of the node's range."))
        .flag(FlagDef::new("frames", "f", ArgType::String, Value::Null, "\"first last\", \"first last step\" or one frame, in place of the node's range.")),
    );
    s.register(
        CommandDef::<Session>::new(
            "compInfo",
            "The image at a compositing node, at the current frame or -frame: its width and height, or its layers, its channels, or one pixel's RGBA. Fails, saying why, where the network gives no image. Aztek's own.",
            comp_info,
        )
        .positional("compositing node")
        .undoable(false)
        .flag(FlagDef::new("frame", "fr", ArgType::Float, Value::Null, "The frame worked out."))
        .flag(FlagDef::new("layers", "l", ArgType::Bool, Value::Null, "The layers: rgba, then each AOV layer and channel of its own."))
        .flag(FlagDef::new("channels", "ch", ArgType::Bool, Value::Null, "Every channel's name."))
        .flag(FlagDef::new("pixel", "px", ArgType::String, Value::Null, "\"x y\" from the bottom left: that pixel's R G B A.")),
    );
}
