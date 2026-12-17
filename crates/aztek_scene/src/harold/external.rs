//! Surfaces from outside the dependency graph that Harold renders beside the scene's own shapes: what the USD stages
//! proxy shapes hold, and the lights they hold. A source registers once and is asked for its surfaces and lights at
//! every translation.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, Weak};

use aztek_render::geom::MeshData;
use glam::{DMat4, Vec2, Vec3};

use crate::plug::NodeId;
use crate::session::Session;

/// Triangles in their own space, shared by every surface drawing them.
#[derive(Clone, Debug, Default)]
pub struct Geometry {
    pub positions: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub uvs: Vec<Vec2>,
    pub tris: Vec<[u32; 3]>,
}

/// How a surface looks: a UsdPreviewSurface's colour or texture, roughness, metalness and opacity.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub color: Vec3,
    pub opacity: f32,
    pub roughness: f32,
    pub metallic: f32,
    /// The texture file and its colour space as the file says; an empty space is `auto`.
    pub texture: Option<(String, String)>,
}

/// One placement of a geometry.
pub struct Surface {
    /// The node it belongs to: its visibility and light links are that node's.
    pub shape: NodeId,
    pub name: String,
    /// Its path inside what it comes from (a prim's path in its stage), which a light's links name.
    pub prim: String,
    pub geometry: Arc<Geometry>,
    pub world: DMat4,
    pub look: Look,
}

pub type Source = fn(&mut Session) -> Vec<Surface>;

/// What kind of light, as UsdLux has them, with each one's own sizes.
#[derive(Clone, Debug, PartialEq)]
pub enum LightKind {
    /// A sphere of the radius (a point at 0), or a spot when shaped by a cone of `cone` degrees (half angle) whose
    /// edge softens over `softness` (0 to 1) of it.
    Sphere { radius: f32, cone: Option<(f32, f32)> },
    /// From far away along the light's -Z, across `angle` degrees.
    Distant { angle: f32 },
    /// A rectangle `width` by `height` in the light's XY plane, facing -Z.
    Rect { width: f32, height: f32 },
    /// A disc of the radius in XY, facing -Z.
    Disk { radius: f32 },
    /// A tube along the light's X.
    Cylinder { radius: f32, length: f32 },
    /// The environment, a lat-long image or a colour.
    Dome { texture: Option<String> },
}

/// Which prims of its own stage a light lights: UsdLux's `collection:lightLink`. A path is in when the nearest of
/// the includes and excludes at or above it is an include, or when none is and the root is included.
#[derive(Clone, Debug, PartialEq)]
pub struct Links {
    pub include_root: bool,
    pub includes: Vec<String>,
    pub excludes: Vec<String>,
}

impl Default for Links {
    fn default() -> Self {
        Links { include_root: true, includes: Vec::new(), excludes: Vec::new() }
    }
}

fn at_or_under(path: &str, root: &str) -> bool {
    root == "/" || path == root || (path.starts_with(root) && path.as_bytes().get(root.len()) == Some(&b'/'))
}

impl Links {
    /// Whether everything is lit: the root included and nothing left out.
    pub fn all(&self) -> bool {
        self.include_root && self.excludes.is_empty()
    }

    /// Whether the prim at the path is lit.
    pub fn lights(&self, path: &str) -> bool {
        let inc = self.includes.iter().filter(|r| at_or_under(path, r)).map(String::len).max();
        let exc = self.excludes.iter().filter(|r| at_or_under(path, r)).map(String::len).max();
        match (inc, exc) {
            (Some(i), Some(e)) => i > e,
            (Some(_), None) => true,
            (None, Some(_)) => false,
            (None, None) => self.include_root,
        }
    }
}

/// A light from outside the dependency graph: a UsdLux light a proxy's stage holds.
#[derive(Clone, Debug)]
pub struct ExtLight {
    /// The node it belongs to (the proxy shape): its visibility is that node's, and its links name that node's prims.
    pub shape: NodeId,
    pub name: String,
    pub prim: String,
    pub kind: LightKind,
    /// Its transform to the world.
    pub world: DMat4,
    /// Colour, with its colour temperature already in it.
    pub color: Vec3,
    pub intensity: f32,
    pub exposure: f32,
    pub normalize: bool,
    pub diffuse: f32,
    pub specular: f32,
    pub shadows: bool,
    pub shadow_color: Vec3,
    pub links: Links,
}

pub type LightSource = fn(&mut Session) -> Vec<ExtLight>;

fn light_sources() -> &'static Mutex<Vec<(&'static str, LightSource)>> {
    static S: Mutex<Vec<(&'static str, LightSource)>> = Mutex::new(Vec::new());
    &S
}

/// Registers a source of lights by name; a second registration under the same name replaces the first.
pub fn register_lights(name: &'static str, f: LightSource) {
    let mut s = light_sources().lock().unwrap_or_else(|e| e.into_inner());
    s.retain(|(n, _)| *n != name);
    s.push((name, f));
}

/// Every registered source's lights now.
pub fn gather_lights(s: &mut Session) -> Vec<ExtLight> {
    let list: Vec<LightSource> = light_sources().lock().unwrap_or_else(|e| e.into_inner()).iter().map(|(_, f)| *f).collect();
    list.into_iter().flat_map(|f| f(s)).collect()
}

fn sources() -> &'static Mutex<Vec<(&'static str, Source)>> {
    static S: Mutex<Vec<(&'static str, Source)>> = Mutex::new(Vec::new());
    &S
}

/// Registers a source of surfaces by name; a second registration under the same name replaces the first.
pub fn register(name: &'static str, f: Source) {
    let mut s = sources().lock().unwrap();
    s.retain(|(n, _)| *n != name);
    s.push((name, f));
}

/// Every registered source's surfaces now.
pub fn gather(s: &mut Session) -> Vec<Surface> {
    let list: Vec<Source> = sources().lock().unwrap().iter().map(|(_, f)| *f).collect();
    list.into_iter().flat_map(|f| f(s)).collect()
}

/// The renderer's meshes for geometries, kept while their geometry lives.
#[derive(Default)]
pub struct Meshes(HashMap<usize, (Weak<Geometry>, Arc<MeshData>)>);

impl Meshes {
    pub fn get(&mut self, name: &str, g: &Arc<Geometry>) -> Arc<MeshData> {
        self.0.retain(|_, (w, _)| w.strong_count() > 0);
        let key = Arc::as_ptr(g) as usize;
        if let Some((w, d)) = self.0.get(&key) {
            if w.upgrade().is_some_and(|x| Arc::ptr_eq(&x, g)) {
                return d.clone();
            }
        }
        let n = g.tris.len();
        let d = Arc::new(MeshData::new(name, g.positions.clone(), g.normals.clone(), g.uvs.clone(), g.tris.clone(), vec![0; n]));
        self.0.insert(key, (Arc::downgrade(g), d.clone()));
        d
    }
}

/// The colour of a black body at the temperature, as Harold tints a light by its colour temperature.
pub fn blackbody(kelvin: f32) -> Vec3 {
    aztek_render::lights::blackbody(kelvin)
}
