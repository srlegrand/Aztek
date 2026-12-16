//! A view's lights for the material shader: which lights its Lighting menu asks for, as a uniform block in view space, the
//! table of highlights the materials index, and which lights each shape is linked to.
//!
//! Each view has its own two buffers, written between frames: a view has one frame in flight, and begin_frame has waited
//! for it. With Use Default Lighting the shader takes its old path and nothing here is written per frame.

use std::collections::HashMap;

use ash::vk;
use aztek_scene::graph::Graph;
use aztek_scene::light_cmds::LinkTable;
use aztek_scene::lights::{self, Kind, SceneLight};
use aztek_scene::plug::NodeId;
use aztek_scene::shading::{DrawMaterial, SpecularModel};
use bytemuck::{Pod, Zeroable};
use aztek_render::lights::{BlockerShape, Filter, GoboMode, GoboWrap};
use glam::{DMat4, DVec3, Mat4};

use crate::gpu::{Buffer, Gpu};
use crate::render::Renderer;

/// Lights a view draws with. The reference's own default limit is 8; past this the first ones in the scene are used.
pub const MAX_LIGHTS: usize = 16;
/// Highlights held per view: the most a uniform block is sure to allow is 16 KiB. Past it, a material has no highlight.
pub const MAX_SPECULARS: usize = 512;
/// IES profile layers in the viewport's atlas: one per photometric light it can bake.
pub const MAX_IES: usize = 16;
/// Rows (vec4) of light filters a view holds for all its lights together. Past them, a light's later filters are left
/// out, whole: the block stays inside the 16 KiB a uniform block is sure to have.
pub const MAX_FILTER_ROWS: usize = 512;
/// Texels of gobo slides a view holds for all its lights together: four slides baked as a render bakes them (256 a
/// side), or many plain colours. Past them, a gobo is left out whole, as a filter past the rows is.
pub const MAX_SLIDE_TEXELS: usize = 4 * 256 * 256;
/// Every light: the bits of the mask a shape draws with.
pub const ALL_LIGHTS: u32 = 0xFFFF;

/// The Lighting menu, `modelEditor -displayLights`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum LightMode {
    #[default]
    Default,
    All,
    /// "active" and "selected": the selected lights, as the selection changes.
    Selected,
    Flat,
    None,
}

impl LightMode {
    pub fn parse(s: &str) -> Option<LightMode> {
        Some(match s {
            "default" => LightMode::Default,
            "all" => LightMode::All,
            "selected" | "active" => LightMode::Selected,
            "flat" => LightMode::Flat,
            "none" => LightMode::None,
            _ => return None,
        })
    }
    pub fn name(self) -> &'static str {
        match self {
            LightMode::Default => "default",
            LightMode::All => "all",
            LightMode::Selected => "active",
            LightMode::Flat => "flat",
            LightMode::None => "none",
        }
    }
    /// The shader's path: 0 the fixed two lights, 1 the block's lights, 2 no lights, 3 flat.
    fn shader_mode(self) -> i32 {
        match self {
            LightMode::Default => 0,
            LightMode::All | LightMode::Selected => 1,
            LightMode::None => 2,
            LightMode::Flat => 3,
        }
    }
}

/// std140: all vec4, so it matches the shader's struct by construction.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct GpuLight {
    /// Position in view space; w the kind (0 ambient, 1 directional, 2 point, 3 spot, 4 area, 5 volume).
    pub pos: [f32; 4],
    /// Which way it shines in view space; w the decay rate.
    pub dir: [f32; 4],
    /// Colour times intensity; w: 1 emits diffuse, 2 emits specular.
    pub color: [f32; 4],
    /// Spot: cos outer, cos inner, dropoff. Ambient: x ambientShade. Volume: shape, direction, emits ambient, cone end radius.
    pub params: [f32; 4],
    /// Area: half its width and height in view space. Volume: the first rows from view space to the light's unit space.
    pub a: [f32; 4],
    pub b: [f32; 4],
    /// Volume: the third row.
    pub c: [f32; 4],
    /// The light's filters: the first row of them in the block's `filt`, and how many filters there are.
    pub f: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct LightBlock {
    /// Clip space to view space: gives the shader each vertex's position in view space from its clip position.
    pub inv_proj: [f32; 16],
    /// Path, light count, two sided, orthographic.
    pub head: [i32; 4],
    /// The realtime renderer's one shadow map: world to the light's clip space.
    pub shadow_matrix: [f32; 16],
    /// One map texel, in world units (0 for a cube, where the shader works it out per receiver); one over the map's
    /// size, the light it shadows, and the map's kind.
    pub shadow: [f32; 4],
    /// A point light's view-space position; unused by a 2D map.
    pub shadow_pos: [f32; 4],
    /// A cube map's near and far planes, for turning its depth back into a distance.
    pub shadow_range: [f32; 4],
    /// The sky dome's colour and strength; w is 1 when an image feeds it.
    pub env: [f32; 4],
    /// World to the dome's space, so a latlong image turns with it.
    pub env_rot: [f32; 4],
    /// View space back to world, so a reflection can be looked up in a world-space environment.
    pub view_to_world: [f32; 16],
    /// Where the eye is in view space: the origin, or the mirrored camera when the planar reflection draws, so the
    /// side a mirrored surface shows is lit as that side (#336).
    pub eye: [f32; 4],
    pub lights: [GpuLight; MAX_LIGHTS],
    /// Every light's filters, one after another, in view space (`encode_filter` says the layout).
    pub filt: [[f32; 4]; MAX_FILTER_ROWS],
}

fn f4(v: DVec3, w: f32) -> [f32; 4] {
    let a = v.as_vec3().to_array();
    [a[0], a[1], a[2], w]
}

/// A light in view space, as the shader wants it.
pub fn gpu_light(l: &SceneLight, view: &DMat4) -> GpuLight {
    let vw = *view * l.world;
    let pos = vw.w_axis.truncate();
    let dir = (-vw.z_axis.truncate()).normalize_or_zero();
    let kind = match l.kind {
        Kind::Ambient => 0.0,
        Kind::Directional => 1.0,
        Kind::Point => 2.0,
        Kind::Spot => 3.0,
        Kind::Area => 4.0,
        Kind::Volume => 5.0,
    };
    let emits = l.diffuse as i32 as f32 + 2.0 * (l.specular as i32 as f32);
    // aiExposure, as Harold applies it too: the same light settings give the same result in both.
    let gain = 2f64.powf(l.exposure) as f32;
    let mut out = GpuLight { pos: f4(pos, kind), dir: f4(dir, l.decay as f32), color: [l.color[0] * gain, l.color[1] * gain, l.color[2] * gain, emits], params: [0.0; 4], a: [0.0; 4], b: [0.0; 4], c: [0.0; 4], f: [0.0; 4] };
    match l.kind {
        Kind::Ambient => out.params[0] = l.ambient_shade as f32,
        Kind::Spot => {
            let half = l.cone_deg * 0.5;
            // A positive penumbra widens the edge outside the cone, a negative one inside it.
            let (inner, outer) = if l.penumbra_deg >= 0.0 { (half, half + l.penumbra_deg) } else { (half + l.penumbra_deg, half) };
            out.params = [outer.clamp(0.0, 180.0).to_radians().cos() as f32, inner.clamp(0.0, 180.0).to_radians().cos() as f32, l.dropoff as f32, 0.0];
            // A photometric light's IES profile as 12 vertical samples, averaged around each ring: the viewport's
            // compact form of the profile. Harold samples the full two-dimensional table.
            if let Some(ies) = l.ies.as_ref() {
                let mut s = [0.0f32; 12];
                for (k, value) in s.iter_mut().enumerate() {
                    let vert = k as f32 / 11.0 * std::f32::consts::PI;
                    let mut sum = 0.0f32;
                    const H: usize = 32;
                    for h in 0..H {
                        let horiz = h as f32 / H as f32 * std::f32::consts::TAU;
                        let d = glam::Vec3::new(vert.sin() * horiz.cos(), vert.sin() * horiz.sin(), -vert.cos());
                        sum += ies.at(d);
                    }
                    *value = sum / H as f32;
                }
                out.a = [s[0], s[1], s[2], s[3]];
                out.b = [s[4], s[5], s[6], s[7]];
                out.c = [s[8], s[9], s[10], s[11]];
            }
        }
        Kind::Area => {
            let (u, v) = (vw.x_axis.truncate(), vw.y_axis.truncate());
            out.a = f4(u, 0.0);
            out.b = f4(v, 0.0);
            // u and v are half its sides. x: what its radiance takes of the colour, spread over the area when the light
            // is normalised, as Harold's. y: the nearest-point light's scale when it isn't normalised.
            let area = 4.0 * u.cross(v).length() as f32;
            out.params[0] = if l.by_area { 1.0 } else { 1.0 / area.max(1e-6) };
            out.params[1] = if l.by_area { (u.length() * v.length()) as f32 } else { 1.0 };
        }
        Kind::Volume => {
            let to_unit = vw.inverse().transpose();
            let row = |c: glam::DVec4| [c.x as f32, c.y as f32, c.z as f32, c.w as f32];
            out.a = row(to_unit.x_axis);
            out.b = row(to_unit.y_axis);
            out.c = row(to_unit.z_axis);
            out.params = [l.volume_shape as f32, l.volume_dir as f32, l.volume_ambient as i32 as f32, 0.0];
        }
        _ => {}
    }
    out
}

/// Rows one filter takes in the block: a decay 2, a blocker 6, barn doors 8, a gobo 7.
fn filter_rows(f: &Filter) -> usize {
    match f {
        Filter::Decay { .. } => 2,
        Filter::Blocker { .. } => 6,
        Filter::BarnDoor(_) => 8,
        Filter::Gobo(_) => 7,
    }
}

/// Texels one filter takes of the view's slides: a gobo's slide, one for a plain colour (or a grid short of what it
/// says, which Harold takes for white).
fn filter_texels(f: &Filter) -> usize {
    match f {
        Filter::Gobo(g) => {
            let n = g.slide.w.max(1) as usize * g.slide.h.max(1) as usize;
            if g.slide.texels.len() < n {
                1
            } else {
                n
            }
        }
        _ => 0,
    }
}

/// The slides of a frame's gobos, one after another: three floats a texel, rows from the bottom, as `Slide` holds them.
#[derive(Default, Clone, PartialEq)]
pub struct SlideTexels {
    pub values: Vec<f32>,
}

impl SlideTexels {
    pub fn texels(&self) -> usize {
        self.values.len() / 3
    }
}

fn row3(m: &Mat4, r: usize) -> [f32; 4] {
    let t = m.transpose();
    t.col(r).to_array()
}

/// One filter as the shader reads it, in view space (`view` takes the world there), from row `at` of `out`. The first
/// row says the kind in x (1 decay, 2 blocker, 3 barn doors).
/// Decay: (1, near on, far on, 0), (near start, near end, far start, far end).
/// Blocker: (2, shape, density, roundness), (width edge, height edge, ramp, axis), (colour, 0), then view space to the
/// blocker's own as three rows.
/// Barn doors: (3, tan of half the cone, 0, 0), the top, right, bottom and left flaps (two ends and the edge), then view
/// space directions to the spot's as three rows.
/// Gobo: (4, tan of half the cone, 1 less the density, mode: 0 blend or mix, 1 replace, 2 add, 3 sub), (cosine and
/// sine of the turn, offset), (scale, wrap in S and T: 0 periodic, 1 black, 2 clamp, 3 mirror), (first texel of its
/// slide in `slides`, width, height, 0), then view space directions to the spot's as three rows. What `Gobo::at`
/// mends (a scale of 0, an offset or density that is no number) is mended here, so the shader need not.
fn encode_filter(f: &Filter, view_inv: &Mat4, out: &mut [[f32; 4]], at: usize, slides: &mut SlideTexels) {
    match f {
        Filter::Decay { near, far } => {
            let (n, fa) = (near.unwrap_or((0.0, 0.0)), far.unwrap_or((0.0, 0.0)));
            out[at] = [1.0, near.is_some() as i32 as f32, far.is_some() as i32 as f32, 0.0];
            out[at + 1] = [n.0, n.1, fa.0, fa.1];
        }
        Filter::Blocker { to_local, shape, density, roundness, width_edge, height_edge, ramp, axis, color } => {
            let shape = match shape {
                BlockerShape::Box => 0.0,
                BlockerShape::Sphere => 1.0,
                BlockerShape::Plane => 2.0,
                BlockerShape::Cylinder => 3.0,
            };
            out[at] = [2.0, shape, *density, *roundness];
            out[at + 1] = [*width_edge, *height_edge, *ramp, *axis as f32];
            out[at + 2] = [color.x, color.y, color.z, 0.0];
            let m = *to_local * *view_inv;
            for r in 0..3 {
                out[at + 3 + r] = row3(&m, r);
            }
        }
        Filter::BarnDoor(b) => {
            out[at] = [3.0, b.tan_half, 0.0, 0.0];
            for (k, side) in [b.top, b.right, b.bottom, b.left].iter().enumerate() {
                out[at + 1 + k] = [side[0], side[1], side[2], 0.0];
            }
            // Directions only: the light's rotation after the view's.
            let m = b.to_light * *view_inv;
            for r in 0..3 {
                let mut row = row3(&m, r);
                row[3] = 0.0;
                out[at + 5 + r] = row;
            }
        }
        Filter::Gobo(g) => {
            let first = slides.texels();
            let n = g.slide.w.max(1) as usize * g.slide.h.max(1) as usize;
            let (w, h) = if g.slide.texels.len() < n {
                slides.values.extend([1.0; 3]);
                (1, 1)
            } else {
                for t in &g.slide.texels[..n] {
                    slides.values.extend(*t);
                }
                (g.slide.w.max(1), g.slide.h.max(1))
            };
            let finite = |v: f32| if v.is_finite() { v } else { 0.0 };
            let scale = |v: f32| if v.is_finite() && v.abs() > 1e-6 { v } else { 1.0 };
            let a = 1.0 - if g.density.is_finite() { g.density.clamp(0.0, 1.0) } else { 0.0 };
            let mode = match g.mode {
                GoboMode::Blend | GoboMode::Mix => 0.0,
                GoboMode::Replace => 1.0,
                GoboMode::Add => 2.0,
                GoboMode::Sub => 3.0,
            };
            let wrap = |w: GoboWrap| match w {
                GoboWrap::Periodic => 0.0,
                GoboWrap::Black => 1.0,
                GoboWrap::Clamp => 2.0,
                GoboWrap::Mirror => 3.0,
            };
            // A cone the square cannot be worked out for lets the light by, as `Gobo::at` does: no tangent.
            let tan_half = if g.tan_half.is_finite() { g.tan_half } else { 0.0 };
            let (sin, cos) = g.rotate.sin_cos();
            let (sin, cos) = if sin.is_finite() && cos.is_finite() { (sin, cos) } else { (0.0, 1.0) };
            out[at] = [4.0, tan_half, a, mode];
            out[at + 1] = [cos, sin, finite(g.offset.x), finite(g.offset.y)];
            out[at + 2] = [scale(g.scale.x), scale(g.scale.y), wrap(g.wrap[0]), wrap(g.wrap[1])];
            out[at + 3] = [first as f32, w as f32, h as f32, 0.0];
            let m = g.to_light * *view_inv;
            for r in 0..3 {
                let mut row = row3(&m, r);
                row[3] = 0.0;
                out[at + 4 + r] = row;
            }
        }
    }
}

/// A light's filters into the block from row `*rows`, and its gobos' slides after those already in `slides`: where they
/// start and how many went in. A filter that does not fit, in the rows or in the slides, is left out with those after it.
fn encode_filters(l: &SceneLight, view: &DMat4, out: &mut [[f32; 4]; MAX_FILTER_ROWS], rows: &mut usize, slides: &mut SlideTexels) -> (usize, usize) {
    let first = *rows;
    let mut count = 0;
    if l.filters.is_empty() {
        return (first, 0);
    }
    let view_inv = view.inverse().as_mat4();
    for f in &l.filters {
        let n = filter_rows(f);
        if n == 0 {
            continue;
        }
        if *rows + n > MAX_FILTER_ROWS || slides.texels() + filter_texels(f) > MAX_SLIDE_TEXELS {
            break;
        }
        encode_filter(f, &view_inv, out, *rows, slides);
        *rows += n;
        count += 1;
    }
    (first, count)
}

/// One highlight: colour and model, then the shininess and roll off.
pub fn specular_entry(m: &DrawMaterial) -> Option<[[f32; 4]; 2]> {
    let s = m.specular.as_ref()?;
    let model = match s.model {
        SpecularModel::Phong => 1.0,
        SpecularModel::Blinn => 2.0,
    };
    Some([[s.color[0], s.color[1], s.color[2], model], [s.shininess, s.roll_off, 0.0, 0.0]])
}

/// Which of the drawn lights light a shape: a bit for each, in the block's order.
pub fn mask_for(g: &Graph, links: &LinkTable, used: &[NodeId], shape: NodeId) -> u32 {
    let mut mask = 0;
    for (i, &light) in used.iter().enumerate().take(MAX_LIGHTS) {
        if links.lights(g, light, shape) {
            mask |= 1 << i;
        }
    }
    mask
}

/// The lights a mode draws, in scene order, up to the limit. Hidden lights light nothing. A gobo's image is found from
/// the scene file and the project as a render finds it.
pub fn chosen(g: &mut Graph, mode: LightMode, shown: impl Fn(&Graph, NodeId) -> bool, scene: Option<&str>, project: Option<&str>) -> Vec<SceneLight> {
    if !matches!(mode, LightMode::All | LightMode::Selected) {
        return Vec::new();
    }
    let sel = g.selection().to_vec();
    let mut out = Vec::new();
    for sh in lights::all_shapes(g) {
        if !shown(g, sh) {
            continue;
        }
        if mode == LightMode::Selected {
            let tr = aztek_scene::dag::transform_of(g, sh);
            if !sel.contains(&sh) && !sel.contains(&tr) {
                continue;
            }
        }
        if let Some(l) = lights::scene_light_in(g, sh, scene, project) {
            out.push(l);
        }
        if out.len() == MAX_LIGHTS {
            break;
        }
    }
    out
}

/// The sky dome the light mode draws, read as the Realtime renderer's environment.
pub fn chosen_environment(g: &mut Graph, mode: LightMode, shown: impl Fn(&Graph, NodeId) -> bool, scene: Option<&str>, project: Option<&str>) -> Option<lights::EnvironmentLight> {
    if !matches!(mode, LightMode::All | LightMode::Selected) {
        return None;
    }
    let sel = g.selection().to_vec();
    for sh in lights::all_shapes(g) {
        if g.node(sh).is_none_or(|n| n.ty().name != "aiSkyDomeLight") || !shown(g, sh) {
            continue;
        }
        if mode == LightMode::Selected {
            let tr = aztek_scene::dag::transform_of(g, sh);
            if !sel.contains(&sh) && !sel.contains(&tr) {
                continue;
            }
        }
        if let Some(e) = lights::environment_of(g, sh, scene, project) {
            return Some(e);
        }
    }
    None
}

/// One light's shadow: which light, how its map is drawn, and how far a surface is offset along its normal to keep a
/// caster from shadowing itself.
#[derive(Clone, Copy, Debug)]
pub struct ShadowPlan {
    pub light: usize,
    pub camera: ShadowCamera,
    /// One map texel in world units for a single map; 0 for a cube, where the shader works it out per receiver.
    pub bias: f32,
    /// One map texel in world units at the scene's middle, for the contact shadow's reach.
    pub texel: f32,
}

#[derive(Clone, Copy, Debug)]
pub enum ShadowCamera {
    /// A directional or spot light: one map, world to the light's clip space.
    Map2D(DMat4),
    /// A point, area or volume light: six faces looking out along the world's axes. The light's position and the far
    /// plane are kept for the shader.
    Cube { faces: [DMat4; 6], position: DVec3, near: f32, far: f32 },
}

/// What `ViewLights` writes for a frame's shadow map.
#[derive(Clone, Copy, Debug)]
pub struct ShadowBlock {
    pub light: usize,
    pub matrix: [f32; 16],
    pub pos: [f32; 4],
    pub mode: f32,
    pub bias: f32,
    pub near: f32,
    pub far: f32,
}

impl ShadowPlan {
    /// The block's fields, in the camera's view space.
    pub fn block(&self, view: &DMat4) -> ShadowBlock {
        match self.camera {
            ShadowCamera::Map2D(matrix) => ShadowBlock {
                light: self.light,
                matrix: (matrix * view.inverse()).as_mat4().to_cols_array(),
                pos: [0.0; 4],
                mode: 1.0,
                bias: self.bias,
                near: 0.0,
                far: 0.0,
            },
            ShadowCamera::Cube { position, near, far, .. } => {
                let p = view.transform_point3(position);
                ShadowBlock { light: self.light, matrix: DMat4::IDENTITY.as_mat4().to_cols_array(), pos: [p.x as f32, p.y as f32, p.z as f32, far], near, far, mode: 2.0, bias: self.bias }
            }
        }
    }
}

/// The six faces of a cube shadow map, in the order the shader selects them: +X, -X, +Y, -Y, +Z, -Z.
fn cube_faces(eye: DVec3, near: f64, far: f64) -> [DMat4; 6] {
    // (forward, up): the up axis is chosen so the face's u runs right and v runs down, as the shader looks them up.
    let faces = [
        (DVec3::X, -DVec3::Y),
        (-DVec3::X, -DVec3::Y),
        (DVec3::Y, DVec3::Z),
        (-DVec3::Y, -DVec3::Z),
        (DVec3::Z, -DVec3::Y),
        (-DVec3::Z, -DVec3::Y),
    ];
    // Each face sees a quarter turn from the light, as it does: the shader turns the depth back into the distance along
    // the face's axis to compare.
    let proj = DMat4::perspective_rh(std::f64::consts::FRAC_PI_2, 1.0, near, far);
    let mut out = [DMat4::IDENTITY; 6];
    for (i, (f, up)) in faces.iter().enumerate() {
        out[i] = proj * DMat4::look_to_rh(eye, *f, *up);
    }
    out
}

/// The shadow camera for the first light of the frame that casts one. A directional light or spot gets one map; a
/// point, area or volume light gets six, from its position.
pub fn shadow_plan(lights: &[SceneLight], items: &[crate::viewport::DrawItem]) -> Option<ShadowPlan> {
    let index = lights.iter().position(|l| l.cast_shadows && !matches!(l.kind, Kind::Ambient))?;
    let light = &lights[index];
    let (lo, hi) = scene_bounds(items);
    let center = (lo + hi) * 0.5;
    let radius = ((hi - lo).length() * 0.5).max(1e-3) as f64;
    let axis = (-light.world.z_axis.truncate()).normalize_or_zero();
    let res = crate::realtime::SHADOW_SIZE as f64;
    match light.kind {
        Kind::Directional => {
            let eye = center - axis * (radius * 3.0 + 1.0);
            let up = if axis.dot(DVec3::Y).abs() > 0.95 { DVec3::Z } else { DVec3::Y };
            let view = DMat4::look_at_rh(eye, center, up);
            let r = radius * 1.15;
            let proj = DMat4::orthographic_rh(-r, r, -r, r, 0.01, radius * 8.0 + 2.0);
            // One texel of the orthographic map, in world units.
            let texel = (2.0 * r / res) as f32;
            Some(ShadowPlan { light: index, camera: ShadowCamera::Map2D(proj * view), bias: texel, texel })
        }
        Kind::Spot => {
            let eye = light.world.w_axis.truncate();
            let (near, far) = scene_distance_range(items, eye);
            let up = if axis.dot(DVec3::Y).abs() > 0.95 { DVec3::Z } else { DVec3::Y };
            let view = DMat4::look_at_rh(eye, eye + axis, up);
            // A map is a flat window on the cone: a very wide spot (a photometric light's 180 degrees) is held to 170,
            // where the projection is still finite.
            let half = ((light.cone_deg + light.penumbra_deg.abs()) * 0.5).clamp(1.0, 85.0).to_radians();
            // The near plane as close to the scene as it can be: perspective depth has most of its precision near it, and
            // a far plane far past the scene leaves too little to tell a caster from what it shadows.
            let proj = DMat4::perspective_rh(2.0 * half, 1.0, near.max(0.01), far.max(near + 0.1));
            // One texel of the perspective map where the scene's middle sits, in world units.
            let texel = (2.0 * half.tan() * (center - eye).length() / res) as f32;
            Some(ShadowPlan { light: index, camera: ShadowCamera::Map2D(proj * view), bias: texel, texel })
        }
        Kind::Point | Kind::Area | Kind::Volume => {
            let position = light.world.w_axis.truncate();
            let (near, far) = scene_distance_range(items, position);
            let faces = cube_faces(position, near.max(0.01), far.max(near + 0.1));
            // A cube face's texel grows with the receiver's distance: the shader works it out where it shades. The
            // scene's middle still gives the contact shadow a reach.
            let texel = (2.0 * (center - position).length() / res) as f32;
            Some(ShadowPlan { light: index, camera: ShadowCamera::Cube { faces, position, near: near.max(0.01) as f32, far: far.max(near + 0.1) as f32 }, bias: 0.0, texel })
        }
        Kind::Ambient => None,
    }
}

/// How near and far the scene is from a light: the closest and farthest mesh point.
fn scene_distance_range(items: &[crate::viewport::DrawItem], eye: DVec3) -> (f64, f64) {
    let mut near = f64::MAX;
    let mut far = 0.0f64;
    for it in items {
        let m = &it.mesh;
        for p in 0..m.point_capacity() {
            if m.point_valid(p) {
                let d = (it.world.transform_point3(m.position(p)) - eye).length();
                near = near.min(d);
                far = far.max(d);
            }
        }
    }
    if near > far {
        (0.1, 100.0)
    } else {
        ((near * 0.5).max(0.01), (far * 1.05 + 0.1).max(near + 0.1))
    }
}

/// The world bounds of what the view draws, for a shadow camera to cover.
fn scene_bounds(items: &[crate::viewport::DrawItem]) -> (DVec3, DVec3) {
    let mut lo = DVec3::splat(f64::MAX);
    let mut hi = DVec3::splat(f64::MIN);
    for it in items {
        let m = &it.mesh;
        for p in 0..m.point_capacity() {
            if m.point_valid(p) {
                let w = it.world.transform_point3(m.position(p));
                lo = lo.min(w);
                hi = hi.max(w);
            }
        }
    }
    if lo.x > hi.x {
        (DVec3::splat(-1.0), DVec3::splat(1.0))
    } else {
        (lo, hi)
    }
}

/// A view's lighting buffers and descriptor set.
pub struct ViewLights {
    block: Buffer,
    planar_block: Buffer,
    speculars: Buffer,
    /// The gobos' slides, both blocks' (`SlideTexels`), and what was last written there.
    slides: Buffer,
    slides_written: SlideTexels,
    pool: vk::DescriptorPool,
    pub set: vk::DescriptorSet,
    pub planar_set: vk::DescriptorSet,
    /// Indices into the highlight table, by shading group. 0 is no highlight.
    pub index: HashMap<NodeId, u32>,
    /// The shapes whose mask isn't all lights.
    pub masks: HashMap<NodeId, u32>,
    mask_key: Option<(u64, Vec<NodeId>)>,
    spec_version: Option<u64>,
    written_default: bool,
    /// The sky dome for the Realtime renderer: its loaded image set, colour, rotation and strength.
    pub env_set: Option<vk::DescriptorSet>,
    env_key: Option<String>,
    /// The dome as diffuse surfaces take it (aiDiffuse), and as reflections see it (aiSpecular) (#345).
    env: [f32; 4],
    env_spec: [f32; 4],
    env_rot: [f32; 4],
}

fn write<T: Pod>(b: &Buffer, data: &[T]) {
    let bytes: &[u8] = bytemuck::cast_slice(data);
    if let Some(ptr) = b.alloc.as_ref().and_then(|a| a.mapped_ptr()) {
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr.as_ptr() as *mut u8, bytes.len()) };
    }
}

impl ViewLights {
    pub fn new(gpu: &Gpu, r: &Renderer) -> ViewLights {
        let start = LightBlock {
            inv_proj: DMat4::IDENTITY.as_mat4().to_cols_array(),
            head: [0; 4],
            shadow_matrix: DMat4::IDENTITY.as_mat4().to_cols_array(),
            shadow: [-1.0; 4],
            shadow_pos: [0.0; 4],
            shadow_range: [0.0; 4],
            env: [0.0; 4],
            env_rot: [0.0, 0.0, 0.0, 1.0],
            view_to_world: DMat4::IDENTITY.as_mat4().to_cols_array(),
            eye: [0.0; 4],
            lights: [GpuLight::zeroed(); MAX_LIGHTS],
            filt: [[0.0; 4]; MAX_FILTER_ROWS],
        };
        let block = gpu.buffer_with(vk::BufferUsageFlags::UNIFORM_BUFFER, std::slice::from_ref(&start));
        let planar_block = gpu.buffer_with(vk::BufferUsageFlags::UNIFORM_BUFFER, std::slice::from_ref(&start));
        let speculars = gpu.buffer_with(vk::BufferUsageFlags::UNIFORM_BUFFER, &vec![[[0.0f32; 4]; 2]; MAX_SPECULARS]);
        let slides = gpu.buffer_with(vk::BufferUsageFlags::STORAGE_BUFFER, &vec![0.0f32; MAX_SLIDE_TEXELS * 3]);
        unsafe {
            let d = &gpu.device;
            let sizes = [vk::DescriptorPoolSize::default().ty(vk::DescriptorType::UNIFORM_BUFFER).descriptor_count(4), vk::DescriptorPoolSize::default().ty(vk::DescriptorType::STORAGE_BUFFER).descriptor_count(2)];
            let pool = d.create_descriptor_pool(&vk::DescriptorPoolCreateInfo::default().max_sets(2).pool_sizes(&sizes), None).expect("light pool");
            let layouts = [r.light_layout, r.light_layout];
            let sets = d.allocate_descriptor_sets(&vk::DescriptorSetAllocateInfo::default().descriptor_pool(pool).set_layouts(&layouts));
            let (set, planar_set) = (sets.as_ref().expect("light sets")[0], sets.as_ref().expect("light sets")[1]);
            let infos = [
                [vk::DescriptorBufferInfo::default().buffer(block.buffer).offset(0).range(std::mem::size_of::<LightBlock>() as u64)],
                [vk::DescriptorBufferInfo::default().buffer(speculars.buffer).offset(0).range((MAX_SPECULARS * 32) as u64)],
                [vk::DescriptorBufferInfo::default().buffer(planar_block.buffer).offset(0).range(std::mem::size_of::<LightBlock>() as u64)],
                [vk::DescriptorBufferInfo::default().buffer(slides.buffer).offset(0).range((MAX_SLIDE_TEXELS * 3 * 4) as u64)],
            ];
            let writes = [
                vk::WriteDescriptorSet::default().dst_set(set).dst_binding(0).descriptor_type(vk::DescriptorType::UNIFORM_BUFFER).buffer_info(&infos[0]),
                vk::WriteDescriptorSet::default().dst_set(set).dst_binding(1).descriptor_type(vk::DescriptorType::UNIFORM_BUFFER).buffer_info(&infos[1]),
                vk::WriteDescriptorSet::default().dst_set(planar_set).dst_binding(0).descriptor_type(vk::DescriptorType::UNIFORM_BUFFER).buffer_info(&infos[2]),
                vk::WriteDescriptorSet::default().dst_set(planar_set).dst_binding(1).descriptor_type(vk::DescriptorType::UNIFORM_BUFFER).buffer_info(&infos[1]),
                vk::WriteDescriptorSet::default().dst_set(set).dst_binding(2).descriptor_type(vk::DescriptorType::STORAGE_BUFFER).buffer_info(&infos[3]),
                vk::WriteDescriptorSet::default().dst_set(planar_set).dst_binding(2).descriptor_type(vk::DescriptorType::STORAGE_BUFFER).buffer_info(&infos[3]),
            ];
            d.update_descriptor_sets(&writes, &[]);
            ViewLights {
                block,
                planar_block,
                speculars,
                slides,
                slides_written: SlideTexels::default(),
                pool,
                set,
                planar_set,
                index: HashMap::new(),
                masks: HashMap::new(),
                mask_key: None,
                spec_version: None,
                written_default: true,
                env_set: None,
                env_key: None,
                env: [0.0; 4],
                env_spec: [0.0; 4],
                env_rot: [0.0, 0.0, 0.0, 1.0],
            }
        }
    }

    /// The highlights, when the materials have been read again.
    pub fn write_speculars<'a>(&mut self, version: u64, materials: impl Iterator<Item = (&'a NodeId, &'a DrawMaterial)>) {
        if self.spec_version == Some(version) {
            return;
        }
        self.spec_version = Some(version);
        self.index.clear();
        let mut table = vec![[[0.0f32; 4]; 2]; MAX_SPECULARS];
        let mut next = 1;
        for (sg, m) in materials {
            let Some(e) = specular_entry(m) else { continue };
            if next < MAX_SPECULARS {
                table[next] = e;
                self.index.insert(*sg, next as u32);
                next += 1;
            }
        }
        write(&self.speculars, &table);
    }

    /// The sky dome image for this frame, or white when there is none. The colour and rotation go in the block.
    pub fn write_environment(&mut self, gpu: &Gpu, env: Option<&aztek_scene::lights::EnvironmentLight>) {
        self.env = [0.0; 4];
        self.env_spec = [0.0; 4];
        self.env_rot = [0.0, 0.0, 0.0, 1.0];
        let mut key = None;
        if let Some(e) = env {
            self.env = [e.color[0] * e.diffuse, e.color[1] * e.diffuse, e.color[2] * e.diffuse, 1.0];
            self.env_spec = [e.color[0] * e.specular, e.color[1] * e.specular, e.color[2] * e.specular, 1.0];
            let q = e.rotation;
            self.env_rot = [q.x as f32, q.y as f32, q.z as f32, q.w as f32];
            if let Some(t) = &e.image {
                let path = t.resolved.clone();
                key = path.clone();
                if self.env_key != path || self.env_set.is_none() {
                    // An image file or aiImage is loaded whole; any other network feeding the dome comes as its picture
                    // over the UV square, which is the latlong the dome reads (#345).
                    self.env_set = crate::textures::with_cache(gpu, |c| match &t.baked {
                        Some(pic) => c.get_picture(gpu, pic),
                        None => path.as_ref().and_then(|p| c.get(gpu, p, t.srgb)),
                    })
                    .map(|l| l.set);
                }
            }
        }
        if self.env_key != key {
            self.env_key = key;
            if self.env_key.is_none() {
                self.env_set = None;
            }
        }
    }

    /// This frame's block. `lights` are what the mode chose; `shadow` the light and its world-to-clip matrix when the
    /// Realtime renderer draws one.
    pub fn write_block(&mut self, mode: LightMode, lights: &[SceneLight], view: &DMat4, proj: &DMat4, two_sided: bool, ortho: bool, shadow: Option<ShadowBlock>) {
        self.write_block_at(false, mode, lights, view, proj.inverse(), DVec3::ZERO, two_sided, ortho, shadow);
    }

    /// The planar reflection uses the main lights and shadows with its own clip-to-view transform, seen from `eye`, the
    /// mirrored camera in view space.
    pub fn write_planar_block(&mut self, mode: LightMode, lights: &[SceneLight], view: &DMat4, clip_to_view: DMat4, eye: DVec3, two_sided: bool, ortho: bool, shadow: Option<ShadowBlock>) {
        self.write_block_at(true, mode, lights, view, clip_to_view, eye, two_sided, ortho, shadow);
    }

    fn write_block_at(&mut self, planar: bool, mode: LightMode, lights: &[SceneLight], view: &DMat4, clip_to_view: DMat4, eye: DVec3, two_sided: bool, ortho: bool, shadow: Option<ShadowBlock>) {
        let target = if planar { &self.planar_block } else { &self.block };
        let path = mode.shader_mode();
        // The default path reads only its head and the inverse projection, which the view's position and size change
        // every frame; writing it is cheap.
        if path == 0 {
            write(
                target,
                std::slice::from_ref(&LightBlock {
                    inv_proj: clip_to_view.as_mat4().to_cols_array(),
                    head: [0; 4],
                    shadow_matrix: DMat4::IDENTITY.as_mat4().to_cols_array(),
                    shadow: [-1.0; 4],
                    shadow_pos: [0.0; 4],
                    shadow_range: [0.0; 4],
                    env: [0.0; 4],
                    env_rot: [0.0, 0.0, 0.0, 1.0],
                    view_to_world: view.inverse().as_mat4().to_cols_array(),
                    eye: f4(eye, 1.0),
                    lights: [GpuLight::zeroed(); MAX_LIGHTS],
                    filt: [[0.0; 4]; MAX_FILTER_ROWS],
                }),
            );
            self.written_default = true;
            return;
        }
        self.written_default = false;
        let mut block = LightBlock {
            inv_proj: clip_to_view.as_mat4().to_cols_array(),
            head: [path, lights.len().min(MAX_LIGHTS) as i32, two_sided as i32, ortho as i32],
            shadow_matrix: DMat4::IDENTITY.as_mat4().to_cols_array(),
            shadow: [-1.0; 4],
            shadow_pos: [0.0; 4],
            shadow_range: [0.0; 4],
            env: self.env,
            env_rot: self.env_rot,
            view_to_world: view.inverse().as_mat4().to_cols_array(),
            eye: f4(eye, 1.0),
            lights: [GpuLight::zeroed(); MAX_LIGHTS],
            filt: [[0.0; 4]; MAX_FILTER_ROWS],
        };
        if let Some(s) = shadow {
            block.shadow_matrix = s.matrix;
            block.shadow = [s.bias, 1.0 / crate::realtime::SHADOW_SIZE as f32, s.light as f32, s.mode];
            block.shadow_pos = s.pos;
            block.shadow_range = [s.near, s.far, 0.0, 0.0];
        }
        let mut rows = 0usize;
        let mut slides = SlideTexels::default();
        for (i, l) in lights.iter().take(MAX_LIGHTS).enumerate() {
            let mut g = gpu_light(l, view);
            if l.ies.is_some() {
                g.params[3] = 1.0;
            }
            let (first, count) = encode_filters(l, view, &mut block.filt, &mut rows, &mut slides);
            g.f = [first as f32, count as f32, 0.0, 0.0];
            block.lights[i] = g;
        }
        write(target, std::slice::from_ref(&block));
        // The slides are the same for both blocks, and seldom change: written only when they do.
        if slides != self.slides_written && slides.values.len() <= MAX_SLIDE_TEXELS * 3 {
            write(&self.slides, &slides.values);
            self.slides_written = slides;
        }
    }

    /// Which lights each drawn shape takes, when the scene or the lights have changed. Empty, and cheap, while every light
    /// is in the default set and nothing is linked.
    pub fn update_masks(&mut self, g: &Graph, used: &[NodeId], shapes: impl Iterator<Item = NodeId>) {
        let key = (g.version(), used.to_vec());
        if self.mask_key.as_ref() == Some(&key) {
            return;
        }
        self.mask_key = Some(key);
        self.masks.clear();
        let links = LinkTable::read(g);
        if links.is_empty() && used.iter().all(|&l| lights::illuminates_by_default(g, l)) {
            return;
        }
        for sh in shapes {
            let m = mask_for(g, &links, used, sh);
            if m != low_bits(used.len()) {
                self.masks.insert(sh, m);
            }
        }
    }

    pub fn mask(&self, shape: NodeId) -> u32 {
        self.masks.get(&shape).copied().unwrap_or(ALL_LIGHTS)
    }

    /// The sky dome the frame's reflection pass falls back on: its colour and strength (w 1 with an image), its rotation,
    /// and the descriptor set holding the image.
    pub fn environment(&self) -> ([f32; 4], [f32; 4], Option<vk::DescriptorSet>) {
        (self.env_spec, self.env_rot, self.env_set)
    }

    pub fn release(self, gpu: &mut Gpu) {
        unsafe { gpu.device.destroy_descriptor_pool(self.pool, None) };
        gpu.drop_buffer(self.block);
        gpu.drop_buffer(self.planar_block);
        gpu.drop_buffer(self.speculars);
        gpu.drop_buffer(self.slides);
    }
}

fn low_bits(n: usize) -> u32 {
    if n >= 16 {
        ALL_LIGHTS
    } else {
        (1u32 << n) - 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn lit_by(filters: Vec<Filter>) -> SceneLight {
        SceneLight {
            shape: aztek_scene::plug::NO_NODE,
            transform: aztek_scene::plug::NO_NODE,
            kind: Kind::Spot,
            world: DMat4::IDENTITY,
            color: [1.0; 3],
            diffuse: true,
            specular: true,
            decay: 0,
            cone_deg: 40.0,
            penumbra_deg: 0.0,
            dropoff: 0.0,
            ambient_shade: 0.45,
            by_area: false,
            volume_shape: 1,
            volume_dir: 0,
            volume_ambient: false,
            cast_shadows: false,
            exposure: 0.0,
            ies: None,
            filters,
        }
    }

    fn a_blocker(at: glam::Vec3) -> Filter {
        let to_local = glam::Mat4::from_scale_rotation_translation(glam::Vec3::new(2.0, 1.0, 0.5), glam::Quat::from_rotation_y(0.4), at).inverse();
        Filter::Blocker { to_local, shape: BlockerShape::Cylinder, density: 0.8, roundness: 0.2, width_edge: 0.1, height_edge: 0.3, ramp: 0.5, axis: 2, color: glam::Vec3::new(0.1, 0.2, 0.3) }
    }

    /// The filters go into the block as the shader reads them: the blocker's rows take a point in view space where its
    /// own matrix takes the same point in the world, the barn doors' rows turn a view direction as theirs turn the world's.
    #[test]
    fn a_lights_filters_are_laid_out_in_view_space() {
        let view = DMat4::look_at_rh(DVec3::new(3.0, 5.0, 8.0), DVec3::ZERO, DVec3::Y);
        let to_light = glam::Mat4::from_rotation_x(-1.2).inverse();
        let doors = Filter::BarnDoor(Box::new(aztek_render::lights::BarnDoor { to_light, tan_half: 0.6, top: [0.1, 0.2, 0.05], right: [0.9, 0.8, 0.0], bottom: [1.0, 1.0, 0.0], left: [0.0, 0.0, 0.0] }));
        let decay = Filter::Decay { near: Some((1.0, 2.0)), far: None };
        let gobo = Filter::Gobo(Box::new(aztek_render::lights::Gobo { to_light, tan_half: 0.6, slide: aztek_render::lights::Slide::plain(glam::Vec3::ONE), rotate: 0.0, offset: glam::Vec2::ZERO, scale: glam::Vec2::ONE, wrap: [aztek_render::lights::GoboWrap::Periodic; 2], density: 0.0, mode: aztek_render::lights::GoboMode::Blend }));
        let blocker = a_blocker(glam::Vec3::new(0.5, 2.0, -1.0));
        let l = lit_by(vec![decay, gobo, blocker.clone(), doors.clone()]);
        let mut out = [[0.0f32; 4]; MAX_FILTER_ROWS];
        let mut rows = 4;
        let mut slides = SlideTexels { values: vec![0.5; 6] };
        // Four filters, 2 + 7 + 6 + 8 rows, after the four already there; the gobo's plain slide one texel after two.
        assert_eq!(encode_filters(&l, &view, &mut out, &mut rows, &mut slides), (4, 4));
        assert_eq!(rows, 4 + 23);
        assert_eq!(slides.values, vec![0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 1.0, 1.0, 1.0]);
        assert_eq!(out[4], [1.0, 1.0, 0.0, 0.0]);
        assert_eq!(out[5], [1.0, 2.0, 0.0, 0.0]);
        assert_eq!(out[6], [4.0, 0.6, 1.0, 0.0]);
        assert_eq!(out[9], [2.0, 1.0, 1.0, 0.0]);
        assert_eq!(out[13][0], 2.0);
        assert_eq!(out[13][1], 3.0);
        assert_eq!(out[15], [0.1, 0.2, 0.3, 0.0]);
        let Filter::Blocker { to_local, .. } = blocker else { unreachable!() };
        let world = glam::Vec3::new(0.7, 1.9, -0.6);
        let in_view = view.as_mat4().transform_point3(world);
        let q = glam::Vec4::from((in_view, 1.0));
        let got = glam::Vec3::new(glam::Vec4::from(out[16]).dot(q), glam::Vec4::from(out[17]).dot(q), glam::Vec4::from(out[18]).dot(q));
        assert!((got - to_local.transform_point3(world)).length() < 1e-4, "{got} {}", to_local.transform_point3(world));
        assert_eq!(out[19][0], 3.0);
        assert_eq!(out[20], [0.1, 0.2, 0.05, 0.0]);
        let dir = glam::Vec3::new(0.2, -0.9, 0.3).normalize();
        let dv = view.as_mat4().transform_vector3(dir);
        // The barn doors' directions, then the gobo's.
        for k in [24, 10] {
            let got = glam::Vec3::new(glam::Vec3::from_slice(&out[k][..3]).dot(dv), glam::Vec3::from_slice(&out[k + 1][..3]).dot(dv), glam::Vec3::from_slice(&out[k + 2][..3]).dot(dv));
            assert!((got - to_light.transform_vector3(dir)).length() < 1e-4, "rows {k}");
        }
    }

    /// `filter_gobo` and what it calls in the lit shaders (render.rs), line for line: the block's rows and the slides'
    /// texels as the GPU reads them.
    fn shader_gobo(filt: &[[f32; 4]], k: usize, sl: &[f32], wi: glam::Vec3) -> glam::Vec3 {
        use glam::{Vec2, Vec3, Vec4};
        let texel = |base: i32, w: i32, x: i32, y: i32| {
            let i = ((base + y * w + x) * 3) as usize;
            Vec3::new(sl[i], sl[i + 1], sl[i + 2])
        };
        let slide_at = |base: i32, w: i32, h: i32, s: f32, t: f32| {
            if w * h <= 1 {
                return texel(base, 1, 0, 0);
            }
            let x = (s * w as f32 - 0.5).clamp(0.0, (w - 1) as f32);
            let y = (t * h as f32 - 0.5).clamp(0.0, (h - 1) as f32);
            let (x0, y0) = (x.floor() as i32, y.floor() as i32);
            let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
            let (fx, fy) = (x - x0 as f32, y - y0 as f32);
            let lo = texel(base, w, x0, y0).lerp(texel(base, w, x1, y0), fx);
            let hi = texel(base, w, x0, y1).lerp(texel(base, w, x1, y1), fx);
            lo.lerp(hi, fy)
        };
        let wrap = |mode: f32, x: f32| {
            if mode < 0.5 {
                Vec2::new(x - x.floor(), 1.0)
            } else if mode < 1.5 {
                Vec2::new(x, if (0.0..=1.0).contains(&x) { 1.0 } else { 0.0 })
            } else if mode < 2.5 {
                Vec2::new(x.clamp(0.0, 1.0), 1.0)
            } else {
                let m = x - 2.0 * (x * 0.5).floor();
                Vec2::new(if m > 1.0 { 2.0 - m } else { m }, 1.0)
            }
        };
        let (h, turn, sc, at) = (Vec4::from(filt[k]), Vec4::from(filt[k + 1]), Vec4::from(filt[k + 2]), Vec4::from(filt[k + 3]));
        let row = |r: usize| Vec3::from_slice(&filt[k + 4 + r][..3]);
        let d = Vec3::new(row(0).dot(-wi), row(1).dot(-wi), row(2).dot(-wi));
        let ahead = -d.z;
        if !(ahead > 1e-9) || !(h.y > 1e-6) {
            return Vec3::ONE;
        }
        let x = d.x / ahead / (2.0 * h.y);
        let y = d.y / ahead / (2.0 * h.y);
        let xr = x * turn.x + y * turn.y;
        let yr = -x * turn.y + y * turn.x;
        let u = wrap(sc.z, xr * sc.x + 0.5 + turn.z);
        let v = wrap(sc.w, yr * sc.y + 0.5 + turn.w);
        let mut slide = Vec3::ZERO;
        if u.y > 0.5 && v.y > 0.5 {
            slide = slide_at(at.x as i32, at.y as i32, at.z as i32, u.x, v.x).max(Vec3::ZERO);
        }
        let a = h.z;
        if h.w < 0.5 {
            Vec3::ONE + (slide - Vec3::ONE) * a
        } else if h.w < 1.5 {
            slide
        } else if h.w < 2.5 {
            Vec3::ONE + slide * a
        } else {
            (Vec3::ONE - slide * a).max(Vec3::ZERO)
        }
    }

    /// The view's gobo colours light as Harold's does: for every mode and wrap, turned, scaled and moved, a slide of
    /// texels and a plain one, the shader's reading of the block gives `Gobo::at` in every direction.
    #[test]
    fn the_views_gobo_is_harolds() {
        use aztek_render::lights::{Gobo, GoboMode, GoboWrap, Slide};
        let view = DMat4::look_at_rh(DVec3::new(-4.0, 6.0, 9.0), DVec3::new(0.0, 1.0, 0.0), DVec3::Y);
        let to_light = (glam::Mat4::from_translation(glam::Vec3::new(1.0, 5.0, 2.0)) * glam::Mat4::from_rotation_x(-1.1) * glam::Mat4::from_rotation_z(0.3)).inverse();
        let grid = Slide { w: 5, h: 3, texels: (0..15).map(|i| [(i % 5) as f32 / 4.0, (i / 5) as f32 * 0.5, 2.0 - i as f32 * 0.1]).collect() };
        let short = Slide { w: 8, h: 8, texels: vec![[0.2; 3]; 3] };
        let modes = [GoboMode::Blend, GoboMode::Replace, GoboMode::Add, GoboMode::Sub, GoboMode::Mix];
        let wraps = [GoboWrap::Periodic, GoboWrap::Black, GoboWrap::Clamp, GoboWrap::Mirror];
        let mut tried = 0;
        for (n, slide) in [grid, Slide::plain(glam::Vec3::new(0.9, 0.4, 0.1)), short].into_iter().enumerate() {
            for (m, mode) in modes.iter().enumerate() {
                for (w, wrap) in wraps.iter().enumerate() {
                    let gobo = Gobo {
                        to_light,
                        tan_half: 0.5,
                        slide: slide.clone(),
                        rotate: 0.4 * (m as f32 - 1.0),
                        offset: glam::Vec2::new(0.13 * w as f32, -0.07 * n as f32),
                        scale: glam::Vec2::new(1.0 + 0.6 * w as f32, if m == 2 { 0.0 } else { 1.7 }),
                        wrap: [*wrap, wraps[(w + m) % 4]],
                        density: [0.0, 0.3, 1.0, -2.0, f32::NAN][m],
                        mode: *mode,
                    };
                    let l = lit_by(vec![Filter::Gobo(Box::new(gobo.clone()))]);
                    let mut out = [[0.0f32; 4]; MAX_FILTER_ROWS];
                    let (mut rows, mut slides) = (0, SlideTexels::default());
                    assert_eq!(encode_filters(&l, &view, &mut out, &mut rows, &mut slides), (0, 1));
                    for i in 0..400 {
                        let a = i as f32 * 0.731;
                        let b = i as f32 * 0.377;
                        // Towards the light from points around and in front of it, past the cone's edge too.
                        let spread = 1.6 * (i as f32 / 400.0);
                        let out_dir = glam::Vec3::new(a.cos() * spread, b.sin() * spread, -1.0).normalize();
                        let world_dir = to_light.inverse().transform_vector3(out_dir);
                        let wi = -world_dir;
                        let want = gobo.at(wi);
                        let got = shader_gobo(&out, 0, &slides.values, view.as_mat4().transform_vector3(wi));
                        assert!((got - want).abs().max_element() < 2e-3, "slide {n} mode {m} wrap {w} dir {i}: {got} against {want}");
                        tried += 1;
                    }
                }
            }
        }
        assert_eq!(tried, 3 * 5 * 4 * 400);
    }

    /// More slides than the view holds: four textured gobos go in, the fifth and what follows it on that light are left
    /// out whole, and another light's plain gobo still finds room for its one texel.
    #[test]
    fn too_many_slides_stop_at_the_views_end() {
        use aztek_render::lights::{Gobo, GoboMode, GoboWrap, Slide};
        let big = Slide { w: 256, h: 256, texels: vec![[0.5; 3]; 256 * 256] };
        let gobo = |slide: Slide| Filter::Gobo(Box::new(Gobo { to_light: glam::Mat4::IDENTITY, tan_half: 0.4, slide, rotate: 0.0, offset: glam::Vec2::ZERO, scale: glam::Vec2::ONE, wrap: [GoboWrap::Periodic; 2], density: 0.0, mode: GoboMode::Blend }));
        let decay = Filter::Decay { near: Some((0.0, 1.0)), far: None };
        let l = lit_by(vec![gobo(big.clone()), gobo(big.clone()), gobo(big.clone()), gobo(big.clone()), gobo(big.clone()), decay]);
        let mut out = [[0.0f32; 4]; MAX_FILTER_ROWS];
        let (mut rows, mut slides) = (0, SlideTexels::default());
        assert_eq!(encode_filters(&l, &DMat4::IDENTITY, &mut out, &mut rows, &mut slides), (0, 4));
        assert_eq!(slides.texels(), MAX_SLIDE_TEXELS);
        assert_eq!(rows, 4 * 7);
        // Full: a plain slide's one texel does not fit either; a filter with no slide does.
        let plain = lit_by(vec![gobo(Slide::plain(glam::Vec3::ONE))]);
        assert_eq!(encode_filters(&plain, &DMat4::IDENTITY, &mut out, &mut rows, &mut slides), (28, 0));
        let decay_only = lit_by(vec![Filter::Decay { near: Some((0.0, 1.0)), far: None }]);
        assert_eq!(encode_filters(&decay_only, &DMat4::IDENTITY, &mut out, &mut rows, &mut slides), (28, 1));
        // Three textured and a plain: all in, the plain one's texel after the rest.
        let l = lit_by(vec![gobo(big.clone()), gobo(Slide::plain(glam::Vec3::X)), gobo(big.clone()), gobo(big)]);
        let (mut rows, mut slides) = (0, SlideTexels::default());
        assert_eq!(encode_filters(&l, &DMat4::IDENTITY, &mut out, &mut rows, &mut slides), (0, 4));
        assert_eq!(slides.texels(), 3 * 256 * 256 + 1);
        assert_eq!(out[7 + 3][0], (256 * 256) as f32);
        assert_eq!(out[14 + 3][0], (256 * 256 + 1) as f32);
    }

    /// More filters than the block holds: the ones that fit go in whole and the rest are left out, never written past it.
    #[test]
    fn too_many_filters_stop_at_the_blocks_end() {
        let view = DMat4::IDENTITY;
        let l = lit_by((0..100).map(|k| a_blocker(glam::Vec3::splat(k as f32))).collect());
        let mut out = [[0.0f32; 4]; MAX_FILTER_ROWS];
        let mut rows = 0;
        let mut slides = SlideTexels::default();
        let (first, count) = encode_filters(&l, &view, &mut out, &mut rows, &mut slides);
        assert_eq!((first, count), (0, MAX_FILTER_ROWS / 6));
        assert!(rows <= MAX_FILTER_ROWS);
        // The next light finds the block full.
        assert_eq!(encode_filters(&l, &view, &mut out, &mut rows, &mut slides), (rows, 0));
        // None at all: nothing written.
        let mut rows = 0;
        assert_eq!(encode_filters(&lit_by(Vec::new()), &view, &mut out, &mut rows, &mut slides), (0, 0));
        assert_eq!(rows, 0);
    }

    #[test]
    fn a_point_lights_faces_look_out_at_the_scene() {
        let eye = DVec3::new(10.0, 18.0, 10.0);
        let faces = cube_faces(eye, 1.0, 100.0);
        // The scene is below and behind the light: the -Y face sees it.
        let p = DVec3::ZERO;
        let clip = faces[3] * p.extend(1.0);
        assert!(clip.w > 0.0, "in front: {clip:?}");
        let ndc = clip.truncate() / clip.w;
        assert!(ndc.x.abs() <= 1.0 && ndc.y.abs() <= 1.0 && (0.0..=1.0).contains(&ndc.z), "inside the -Y face: {ndc:?}");
        // The +Y face looks away: the point is behind its near plane.
        let up = faces[2] * p.extend(1.0);
        let ndc_up = up.truncate() / up.w;
        assert!(!(0.0..=1.0).contains(&ndc_up.z) || ndc_up.x.abs() > 1.0 || ndc_up.y.abs() > 1.0, "+Y looks away: {ndc_up:?}");
    }

    /// A cube face's depth image holds the distance along its own axis, not the ray's length: that is what the
    /// shader's `cube_distance` decodes, and what it must compare the receiver against.
    #[test]
    fn a_cube_face_stores_its_own_axis_distance() {
        let eye = DVec3::new(10.0, 18.0, 10.0);
        let (near, far) = (1.0f64, 100.0f64);
        let faces = cube_faces(eye, near, far);
        let at = eye + DVec3::new(5.0, 3.0, 0.0);
        let clip = faces[0] * at.extend(1.0);
        let decoded = far * near / (far + (clip.z / clip.w) * (near - far));
        assert!((decoded - 5.0).abs() < 1e-6, "{decoded}");
        // The ray is longer than the axis, so comparing against its length would shadow too little.
        assert!((at - eye).length() > 5.5);
        // The axis is a world-space maximum. A turned frame changes which component is largest, which is why the
        // shader must take it from the vector it sampled the cube with, not from the view-space one.
        let turned = DMat4::from_rotation_y(0.7) * (at - eye).extend(0.0);
        let (world, view) = (DVec3::new(5.0, 3.0, 0.0), turned.truncate());
        let axis = |v: DVec3| v.x.abs().max(v.y.abs()).max(v.z.abs());
        assert!((axis(world) - 5.0).abs() < 1e-6);
        assert!((axis(view) - 5.0).abs() > 1e-3, "the view-space maximum moved: {}", axis(view));
    }

    #[test]
    fn the_shadow_camera_covers_the_scene_in_vulkans_clip_space() {
        let mut s = aztek_scene::Session::new();
        aztek_scene::cameras::make_defaults(&mut s.graph);
        s.run("polyCube", json!({})).unwrap();
        s.run("directionalLight", json!({})).unwrap();
        let items = crate::viewport::gather(&mut s.graph);
        let light = aztek_scene::lights::all_shapes(&s.graph).into_iter().find_map(|id| aztek_scene::lights::scene_light(&mut s.graph, id)).unwrap();
        let plan = shadow_plan(&[light], &items).unwrap();
        let matrix = match plan.camera {
            ShadowCamera::Map2D(m) => m,
            ShadowCamera::Cube { .. } => panic!("a directional light has one map"),
        };
        let mut seen = false;
        for it in &items {
            for p in 0..it.mesh.point_capacity() {
                if !it.mesh.point_valid(p) {
                    continue;
                }
                let world = it.world.transform_point3(it.mesh.position(p));
                let clip = matrix * world.extend(1.0);
                // Vulkan: clip x and y in -w..w, clip z in 0..w.
                assert!(clip.z >= -1e-6 && clip.z <= clip.w + 1e-6, "clip {clip:?}");
                assert!(clip.x.abs() <= clip.w + 1e-6 && clip.y.abs() <= clip.w + 1e-6, "clip {clip:?}");
                seen = true;
            }
        }
        assert!(seen);
    }
}
