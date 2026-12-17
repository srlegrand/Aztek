//! The UsdLux lights a proxy shape's stage holds, read for Harold and for the Lighting context: each light's kind,
//! sizes, colour (with its colour temperature), intensity, exposure, normalize, diffuse and specular, shadows, where it
//! stands, and which of the stage's prims it lights (`collection:lightLink`).

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use aztek_scene::graph::Graph;
use aztek_scene::harold::external::{ExtLight, LightKind, Links};
use aztek_scene::plug::NodeId;
use aztek_scene::session::Session;
use aztek_scene::transform::DagNode;
use glam::{DMat4, Vec3};
use openusd::gf;
use openusd::sdf;
use openusd::tf::Token;
use openusd::usd::{Prim, PrimPredicate, Stage, TimeCode};

use crate::mesh_read::f64_of;
use crate::stages::{self, Entry};
use crate::util::get_str;

/// UsdLux's light types, by their type name.
pub const TYPES: [&str; 6] = ["SphereLight", "DistantLight", "RectLight", "DiskLight", "CylinderLight", "DomeLight"];

/// One light as read, in the stage's space.
#[derive(Clone, Debug)]
pub struct StageLight {
    pub path: String,
    pub ty: String,
    /// Its transform in the stage's space.
    pub local: DMat4,
    pub light: ExtLight,
    /// Whether it and everything above it is visible: an invisible light lights nothing.
    pub visible: bool,
    /// Set but not honoured: shadow links, say.
    pub unread: Vec<String>,
}

fn color_at(prim: &Prim, names: &[&str], t: f64) -> Option<Vec3> {
    for name in names {
        let a = prim.attribute(*name);
        if let Ok(Some(v)) = a.get_at::<gf::Vec3f>(TimeCode::new(t)) {
            return Some(Vec3::new(v.x, v.y, v.z));
        }
        if let Ok(Some(v)) = a.get_at::<gf::Vec3d>(TimeCode::new(t)) {
            return Some(Vec3::new(v.x as f32, v.y as f32, v.z as f32));
        }
    }
    None
}

/// A UsdLux input at the time, under `inputs:` or the older plain name.
fn input_f(prim: &Prim, name: &str, t: f64, fallback: f64) -> f32 {
    f64_of(prim, &format!("inputs:{name}"), Some(t)).or_else(|| f64_of(prim, name, Some(t))).unwrap_or(fallback) as f32
}

fn input_b(prim: &Prim, name: &str, t: f64, fallback: bool) -> bool {
    for n in [format!("inputs:{name}"), name.to_string()] {
        if let Ok(Some(v)) = prim.attribute(n.as_str()).get_at::<bool>(TimeCode::new(t)) {
            return v;
        }
    }
    fallback
}

fn input_asset(prim: &Prim, name: &str, t: f64) -> Option<String> {
    for n in [format!("inputs:{name}"), name.to_string()] {
        let a = prim.attribute(n.as_str());
        if let Ok(Some(v)) = a.get_at::<sdf::AssetPath>(TimeCode::new(t)) {
            let p = v.resolved_path().filter(|x| !x.is_empty()).unwrap_or_else(|| v.asset_path()).to_string();
            if !p.is_empty() {
                return Some(p);
            }
        }
        if let Ok(Some(v)) = a.get_at::<String>(TimeCode::new(t)) {
            return Some(v);
        }
    }
    None
}

fn targets(prim: &Prim, name: &str) -> Vec<String> {
    prim.relationship(name).targets().ok().unwrap_or_default().iter().map(|p| p.as_str().to_string()).collect()
}

/// UsdLux's `collection:lightLink`: the root included unless it says not, its includes and excludes.
pub fn links_of(prim: &Prim) -> Links {
    let include_root = prim.attribute("collection:lightLink:includeRoot").get::<bool>().ok().flatten().unwrap_or(true);
    Links { include_root, includes: targets(prim, "collection:lightLink:includes"), excludes: targets(prim, "collection:lightLink:excludes") }
}

/// Whether the prim or one above it is invisible.
fn invisible(stage: &Stage, path: &sdf::Path) -> bool {
    let mut at = Some(path.clone());
    while let Some(p) = at {
        if let Ok(prim) = stage.prim(p.clone()) {
            if prim.attribute("visibility").get::<Token>().ok().flatten().is_some_and(|v| v.as_str() == "invisible") {
                return true;
            }
        }
        at = p.parent().filter(|q| q.as_str() != "/");
    }
    false
}

fn local_world(stage: &Stage, path: &sdf::Path, t: f64) -> DMat4 {
    let mut chain: Vec<sdf::Path> = path.ancestors_below_root().collect();
    chain.reverse();
    let mut m = DMat4::IDENTITY;
    for a in chain {
        if let Ok(p) = stage.prim(a) {
            let (l, reset) = crate::prims::local_of(&p, t);
            m = if reset { l } else { m * l };
        }
    }
    m
}

fn under(p: &str, root: &str) -> bool {
    root.is_empty() || root == "/" || p == root || (p.starts_with(root) && p.as_bytes().get(root.len()) == Some(&b'/'))
}

/// One prim as a light, or None when it is not one of UsdLux's.
fn read(stage: &Stage, path: &sdf::Path, prim: &Prim, ty: &str, t: f64) -> Option<StageLight> {
    if !TYPES.contains(&ty) {
        return None;
    }
    let mut unread = Vec::new();
    let mut color = color_at(prim, &["inputs:color", "color"], t).unwrap_or(Vec3::ONE);
    if input_b(prim, "enableColorTemperature", t, false) {
        color *= aztek_scene::harold::external::blackbody(input_f(prim, "colorTemperature", t, 6500.0));
    }
    let kind = match ty {
        "SphereLight" => {
            let angle = f64_of(prim, "inputs:shaping:cone:angle", Some(t)).or_else(|| f64_of(prim, "shaping:cone:angle", Some(t)));
            let soft = f64_of(prim, "inputs:shaping:cone:softness", Some(t)).or_else(|| f64_of(prim, "shaping:cone:softness", Some(t))).unwrap_or(0.0);
            LightKind::Sphere { radius: input_f(prim, "radius", t, 0.5), cone: angle.filter(|a| *a < 90.0).map(|a| (a as f32, soft as f32)) }
        }
        "DistantLight" => LightKind::Distant { angle: input_f(prim, "angle", t, 0.53) },
        "RectLight" => {
            if input_asset(prim, "texture:file", t).is_some() {
                unread.push("its texture".to_string());
            }
            LightKind::Rect { width: input_f(prim, "width", t, 1.0), height: input_f(prim, "height", t, 1.0) }
        }
        "DiskLight" => LightKind::Disk { radius: input_f(prim, "radius", t, 0.5) },
        "CylinderLight" => LightKind::Cylinder { radius: input_f(prim, "radius", t, 0.5), length: input_f(prim, "length", t, 1.0) },
        _ => {
            let format = prim.attribute("inputs:texture:format").get::<Token>().ok().flatten().map(|x| x.as_str().to_string()).unwrap_or_default();
            if !format.is_empty() && format != "automatic" && format != "latlong" {
                unread.push(format!("the {format} format (read as latlong)"));
            }
            LightKind::Dome { texture: input_asset(prim, "texture:file", t) }
        }
    };
    if !targets(prim, "collection:shadowLink:includes").is_empty() || !targets(prim, "collection:shadowLink:excludes").is_empty() {
        unread.push("shadow links".to_string());
    }
    let light = ExtLight {
        shape: aztek_scene::plug::NO_NODE,
        name: path.as_str().to_string(),
        prim: path.as_str().to_string(),
        kind,
        world: DMat4::IDENTITY,
        color,
        intensity: input_f(prim, "intensity", t, 1.0),
        exposure: input_f(prim, "exposure", t, 0.0),
        normalize: input_b(prim, "normalize", t, false),
        diffuse: input_f(prim, "diffuse", t, 1.0),
        specular: input_f(prim, "specular", t, 1.0),
        shadows: input_b(prim, "shadow:enable", t, true),
        shadow_color: color_at(prim, &["inputs:shadow:color", "shadow:color"], t).unwrap_or(Vec3::ZERO),
        links: links_of(prim),
    };
    Some(StageLight { path: path.as_str().to_string(), ty: ty.to_string(), local: local_world(stage, path, t), light, visible: !invisible(stage, path), unread })
}

/// Every light of a stage under `root` and not under any of `exclude`, at the time, invisible ones among them.
pub fn read_stage(entry: &Entry, root: &str, exclude: &[String], t: f64) -> Vec<StageLight> {
    let mut paths = Vec::new();
    if entry.stage.traverse(PrimPredicate::DEFAULT, |p| paths.push(p.clone())).is_err() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for p in paths {
        let s = p.as_str();
        if !under(s, root) || exclude.iter().any(|x| under(s, x) && !x.is_empty()) {
            continue;
        }
        let Ok(prim) = entry.stage.prim(p.clone()) else { continue };
        let ty = prim.type_name().ok().flatten().map_or(String::new(), |t| t.as_str().to_string());
        if !TYPES.contains(&ty.as_str()) {
            continue;
        }
        if let Some(l) = read(&entry.stage, &p, &prim, &ty, t) {
            out.push(l);
        }
    }
    out
}

type Key = (i64, u64, u64, String);

thread_local! {
    /// The last read of each proxy's lights, by what it was read from.
    static READS: RefCell<HashMap<NodeId, (Key, Rc<Vec<StageLight>>)>> = RefCell::new(HashMap::new());
}

/// A proxy's lights at its time, read again only when its stage, time or filter changed.
pub fn of_proxy(g: &mut Graph, shape: NodeId) -> Rc<Vec<StageLight>> {
    let Ok(entry) = stages::entry_of(g, shape) else {
        // No stage (its file is not there): no lights, and none left over from before.
        READS.with(|r| r.borrow_mut().remove(&shape));
        return Rc::new(Vec::new());
    };
    let root = get_str(g, shape, "primPath").unwrap_or_default();
    let exclude_text = get_str(g, shape, "excludePrimPaths").unwrap_or_default();
    let t = stages::time_of(g, shape);
    let key: Key = (entry.id, entry.version.get(), t.to_bits(), format!("{root}|{exclude_text}"));
    if let Some(l) = READS.with(|r| r.borrow().get(&shape).filter(|(k, _)| *k == key).map(|(_, l)| l.clone())) {
        return l;
    }
    let exclude: Vec<String> = exclude_text.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect();
    let lights = Rc::new(read_stage(&entry, &root, &exclude, t));
    READS.with(|r| r.borrow_mut().insert(shape, (key, lights.clone())));
    lights
}

/// The last read of a proxy's lights, as `of_proxy` left it, for those that only look (the Context View).
pub fn last_read(shape: NodeId) -> Option<Rc<Vec<StageLight>>> {
    READS.with(|r| r.borrow().get(&shape).map(|(_, l)| l.clone()))
}

/// Every proxy shape's lights, in the world, for Harold.
pub fn external(s: &mut Session) -> Vec<ExtLight> {
    let g = &mut s.graph;
    let shapes = stages::all_proxies(g);
    READS.with(|r| r.borrow_mut().retain(|k, _| shapes.contains(k)));
    let mut out = Vec::new();
    for shape in shapes {
        let lights = of_proxy(g, shape);
        if lights.is_empty() {
            continue;
        }
        let world = g.node(shape).map_or(DMat4::IDENTITY, |n| n.matrix(DagNode::WORLD_MATRIX));
        let name = g.path(shape);
        for l in lights.iter().filter(|l| l.visible) {
            let mut e = l.light.clone();
            e.shape = shape;
            e.name = format!("{name},{}", l.path);
            e.world = world * l.local;
            out.push(e);
        }
    }
    out
}

/// What a light is, in a few words: `sphere`, `spot 30`, `rect 2 x 1`, `dome`, `dome sky.hdr`.
pub fn kind_text(l: &StageLight) -> String {
    let n = |x: f32| {
        let s = format!("{x:.2}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    };
    match &l.light.kind {
        LightKind::Sphere { cone: Some((a, _)), .. } => format!("spot {}", n(*a * 2.0)),
        LightKind::Sphere { radius, .. } => format!("sphere {}", n(*radius)),
        LightKind::Distant { .. } => "distant".into(),
        LightKind::Rect { width, height } => format!("rect {} x {}", n(*width), n(*height)),
        LightKind::Disk { radius } => format!("disk {}", n(*radius)),
        LightKind::Cylinder { radius, length } => format!("cylinder {} x {}", n(*radius), n(*length)),
        LightKind::Dome { texture: Some(t) } => format!("dome {}", std::path::Path::new(t).file_name().and_then(|x| x.to_str()).unwrap_or(t)),
        LightKind::Dome { texture: None } => "dome".into(),
    }
}

/// What a light lights of its stage, in a few words, by the last name in each path: `all`, `all but wall`,
/// `only statue, vase`, `none`.
pub fn links_text(l: &Links) -> String {
    let leaf = |p: &String| p.rsplit('/').find(|x| !x.is_empty()).unwrap_or("/").to_string();
    let names = |v: &[String]| v.iter().map(leaf).collect::<Vec<_>>().join(", ");
    let but = if l.excludes.is_empty() { String::new() } else { format!(" but {}", names(&l.excludes)) };
    if l.include_root || l.includes.iter().any(|p| p == "/") {
        format!("all{but}")
    } else if l.includes.is_empty() {
        "none".into()
    } else {
        format!("only {}{but}", names(&l.includes))
    }
}

/// Whether the prim is one of UsdLux's lights.
pub fn is_light(prim: &Prim) -> bool {
    prim.type_name().ok().flatten().is_some_and(|t| TYPES.contains(&t.as_str()))
}

/// Writes a light's `collection:lightLink` on the stage's edit target: the root, the includes and the excludes, an
/// empty list written as one so a weaker layer's targets do not come back.
pub fn author_links(st: &Stage, light: &sdf::Path, links: &Links) -> Result<(), String> {
    let prim = st.prim(light.clone()).map_err(|e| e.to_string())?;
    if !prim.is_valid().unwrap_or(false) || !is_light(&prim) {
        return Err(format!("{light} is not a light"));
    }
    let root = prim.attribute("collection:lightLink:includeRoot").path().clone();
    let at = st.create_attribute(root, "bool").map_err(|e| e.to_string())?;
    at.set(openusd::vt::Value::Bool(links.include_root)).map_err(|e| e.to_string())?;
    for (name, list) in [("collection:lightLink:includes", &links.includes), ("collection:lightLink:excludes", &links.excludes)] {
        let paths: Vec<sdf::Path> = list.iter().filter_map(|p| sdf::Path::new(p.as_str()).ok()).collect();
        let rel = prim.relationship(name).path().clone();
        st.relationship_builder(rel).set_targets(paths).build().map_err(|e| e.to_string())?;
    }
    Ok(())
}
