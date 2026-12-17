//! Lights, each sampled for direct lighting and, where it has a surface, found by rays so that its light is weighted by
//! multiple importance sampling against the material's own samples. A light's colour is radiant intensity for point
//! lights (radiance for lights with a surface); `decay` is the exponent of its falloff with distance. The scene's
//! translation sets these so a light lights a matte surface as the viewport's lighting does.

use std::sync::Arc;

use glam::{Mat4, Vec2, Vec3};

use crate::math::{uniform_cone, uniform_sphere, uniform_triangle, Frame, Ray, PI, TAU};
use crate::texture::Image;

/// A photometric profile: candela by vertical and horizontal angle (degrees), read from an IES file.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct Ies {
    pub vertical: Vec<f32>,
    pub horizontal: Vec<f32>,
    /// candela[h][v]
    pub candela: Vec<Vec<f32>>,
    pub max: f32,
}

impl Ies {
    /// Reads LM-63 text with TILT=NONE.
    pub fn parse(text: &str) -> Option<Ies> {
        let at = text.find("TILT=")?;
        let rest = &text[at..];
        let line_end = rest.find('\n')?;
        if !rest[..line_end].contains("NONE") {
            return None;
        }
        let nums: Vec<f32> = rest[line_end..].split(|c: char| c.is_whitespace() || c == ',').filter(|s| !s.is_empty()).filter_map(|s| s.parse().ok()).collect();
        if nums.len() < 13 {
            return None;
        }
        let multiplier = nums[2];
        let (nv, nh) = (nums[3] as usize, nums[4] as usize);
        let mut k = 13;
        let vertical: Vec<f32> = nums.get(k..k + nv)?.to_vec();
        k += nv;
        let horizontal: Vec<f32> = nums.get(k..k + nh)?.to_vec();
        k += nh;
        let mut candela = Vec::with_capacity(nh);
        for _ in 0..nh {
            candela.push(nums.get(k..k + nv)?.iter().map(|c| c * multiplier).collect::<Vec<f32>>());
            k += nv;
        }
        let max = candela.iter().flatten().fold(0.0f32, |a, &b| a.max(b));
        Some(Ies { vertical, horizontal, candela, max })
    }

    /// Relative intensity, 0 to 1, for a direction in the light's frame (-z down the beam).
    pub fn at(&self, d: Vec3) -> f32 {
        if self.max <= 0.0 {
            return 0.0;
        }
        let v = (-d.z).clamp(-1.0, 1.0).acos().to_degrees();
        let mut h = d.y.atan2(d.x).to_degrees().rem_euclid(360.0);
        let hmax = *self.horizontal.last().unwrap_or(&0.0);
        if hmax <= 0.0 {
            h = 0.0;
        } else if hmax <= 90.0 {
            h = if h > 180.0 { 360.0 - h } else { h };
            h = if h > 90.0 { 180.0 - h } else { h };
        } else if hmax <= 180.0 && h > 180.0 {
            h = 360.0 - h;
        }
        let interp = |xs: &[f32], x: f32| -> (usize, usize, f32) {
            if xs.len() < 2 || x <= xs[0] {
                return (0, 0, 0.0);
            }
            for i in 1..xs.len() {
                if x <= xs[i] {
                    return (i - 1, i, (x - xs[i - 1]) / (xs[i] - xs[i - 1]).max(1e-6));
                }
            }
            (xs.len() - 1, xs.len() - 1, 0.0)
        };
        let (va, vb, vf) = interp(&self.vertical, v);
        if v > *self.vertical.last().unwrap_or(&180.0) {
            return 0.0;
        }
        let (ha, hb, hf) = interp(&self.horizontal, h);
        let c = |hi: usize| self.candela[hi][va] * (1.0 - vf) + self.candela[hi][vb] * vf;
        (c(ha) * (1.0 - hf) + c(hb) * hf) / self.max
    }
}

/// A piecewise constant 2D distribution over an image's pixels, for importance sampling the dome.
#[derive(Clone, Debug)]
pub struct Distribution2d {
    pub w: usize,
    pub h: usize,
    /// Per row, the cumulative of its columns, normalised.
    cond: Vec<Vec<f32>>,
    marg: Vec<f32>,
    total: f32,
    func: Vec<f32>,
}

fn cdf_of(f: &[f32]) -> (Vec<f32>, f32) {
    let mut c = Vec::with_capacity(f.len() + 1);
    c.push(0.0);
    let mut s = 0.0;
    for &x in f {
        s += x;
        c.push(s);
    }
    if s > 0.0 {
        for x in &mut c {
            *x /= s;
        }
    } else {
        for (i, x) in c.iter_mut().enumerate() {
            *x = i as f32 / f.len() as f32;
        }
    }
    (c, s)
}

fn sample_cdf(c: &[f32], u: f32) -> (usize, f32) {
    let n = c.len() - 1;
    let i = c.partition_point(|&x| x <= u).saturating_sub(1).min(n - 1);
    let span = (c[i + 1] - c[i]).max(1e-12);
    (i, ((u - c[i]) / span).clamp(0.0, 0.999_999))
}

impl Distribution2d {
    pub fn new(func: Vec<f32>, w: usize, h: usize) -> Distribution2d {
        let mut cond = Vec::with_capacity(h);
        let mut rows = Vec::with_capacity(h);
        for y in 0..h {
            let (c, s) = cdf_of(&func[y * w..(y + 1) * w]);
            cond.push(c);
            rows.push(s);
        }
        let (marg, total) = cdf_of(&rows);
        Distribution2d { w, h, cond, marg, total, func }
    }
    /// A point in [0,1]^2 and its density there.
    pub fn sample(&self, u: Vec2) -> (Vec2, f32) {
        let (y, fy) = sample_cdf(&self.marg, u.y);
        let (x, fx) = sample_cdf(&self.cond[y], u.x);
        let p = Vec2::new((x as f32 + fx) / self.w as f32, (y as f32 + fy) / self.h as f32);
        (p, self.pdf(p))
    }
    pub fn pdf(&self, p: Vec2) -> f32 {
        if self.total <= 0.0 {
            return 1.0;
        }
        let x = ((p.x * self.w as f32) as usize).min(self.w - 1);
        let y = ((p.y * self.h as f32) as usize).min(self.h - 1);
        self.func[y * self.w + x] * (self.w * self.h) as f32 / self.total
    }
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub enum Shape {
    /// A sphere of the radius, or a point at radius 0.
    Point { pos: Vec3, radius: f32 },
    Spot { pos: Vec3, radius: f32, frame: Frame, cos_outer: f32, cos_inner: f32, dropoff: f32 },
    /// Light arriving from `dir` (towards the light) across a cone of the given cosine.
    Distant { dir: Vec3, cos_half: f32 },
    /// A parallelogram from `corner` along `u` and `v`, emitting along `n`.
    Quad { corner: Vec3, u: Vec3, v: Vec3, n: Vec3, two_sided: bool, spread: f32 },
    Disk { center: Vec3, frame: Frame, radius: f32, two_sided: bool },
    /// From a to b (the axis) at the radius, emitting outward.
    Cylinder { a: Vec3, b: Vec3, radius: f32 },
    /// The environment: rotation, and an image or a constant colour.
    /// `source` is the image's file, which a scene file keeps and `prepare` loads.
    Dome {
        to_local: Mat4,
        #[serde(skip)]
        image: Option<Arc<Image>>,
        #[serde(skip)]
        dist: Option<Arc<Distribution2d>>,
        #[serde(default)]
        source: Option<crate::texture::TextureKey>,
    },
    /// Emitting triangles of an instance, chosen by area.
    Mesh { inst: u32, tris: Vec<u32>, cdf: Vec<f32>, area: f32 },
    /// The reference's ambient light: light from all around unshadowed, and the shade part from its position.
    Ambient { pos: Vec3, shade: f32 },
    /// The reference's volume light: light inside a box, sphere, cylinder or cone (shape 0 to 3) in the unit space of
    /// `to_unit`, fading from the middle to the boundary; coming from the centre (mode 0), towards it (1) or down the
    /// axis (2); or from all round, unshadowed, when `ambient`.
    Volume { pos: Vec3, to_unit: Mat4, shape: i32, mode: i32, ambient: bool, axis: Vec3 },
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct Light {
    pub name: String,
    pub shape: Shape,
    /// Colour times intensity times 2^exposure; radiance for area lights after normalising.
    pub color: Vec3,
    /// The light's own colour from a texture (a dome's image is its own shape's).
    pub samples: u32,
    pub cast_shadows: bool,
    pub shadow_color: Vec3,
    pub shadow_density: f32,
    pub diffuse: f32,
    pub specular: f32,
    pub sss: f32,
    pub transmission: f32,
    pub volume: f32,
    pub max_bounces: u32,
    /// Which light group AOV gets its light.
    pub group: u16,
    /// Seen directly by camera rays (domes are; area lights are not, by default).
    pub camera: f32,
    pub ies: Option<Arc<Ies>>,
    /// Decay exponent: 2 physical, 0 none.
    pub decay: f32,
    /// What the light's contribution at a point is multiplied by, in order: blockers and decay filters.
    #[serde(default)]
    pub filters: Vec<Filter>,
}

/// The shape a light blocker blocks with, in its own space: a box and a sphere one unit across, a unit square in X and
/// Y, a cylinder one unit across and high along Y.
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockerShape {
    Box,
    Sphere,
    Plane,
    Cylinder,
}

/// A light filter: a factor on what a light gives a point.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub enum Filter {
    /// Light faded in from `near` (start, end) and out from `far` (start, end) by distance from the light. Lights at
    /// no distance (distant lights, the dome) are not faded.
    Decay { near: Option<(f32, f32)>, far: Option<(f32, f32)> },
    /// A shape that stops light on its way to a point. `to_local` takes the world into the shape's space. Where the
    /// way crosses it, light is taken towards `color` by `density`, less near the edges (`width_edge` across X,
    /// `height_edge` across Y, as a part of the half width) and along `axis` by `ramp`. `roundness` turns the box's
    /// and the plane's square section into a circle.
    Blocker { to_local: Mat4, shape: BlockerShape, density: f32, roundness: f32, width_edge: f32, height_edge: f32, ramp: f32, axis: u8, color: Vec3 },
    /// A slide in front of a spot light: light leaving the spot is coloured by the slide, which spans the spot's cone
    /// (`tan_half` is the tangent of half its angle). `to_light` takes world directions into the light's space, where it
    /// points down -Z with +Y up.
    Gobo(Box<Gobo>),
    /// Four flaps over a spot light's opening that cut its light off from the top, right, bottom and left.
    BarnDoor(Box<BarnDoor>),
}

/// How a gobo's slide meets the light (`filterMode`).
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum GoboMode {
    /// The light times the slide, towards the plain light by density.
    Blend,
    /// The slide alone, whatever the density.
    Replace,
    /// The light plus the slide.
    Add,
    /// The light less the slide.
    Sub,
    /// As blend.
    Mix,
}

/// What a gobo's slide does past its edges (`wrapS`, `wrapT`).
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum GoboWrap {
    Periodic,
    Black,
    Clamp,
    Mirror,
}

/// A slide: its colours on a grid, row 0 at the bottom (V up), sampled with bilinear filtering.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct Slide {
    pub w: u32,
    pub h: u32,
    pub texels: Vec<[f32; 3]>,
}

impl Slide {
    /// One colour everywhere.
    pub fn plain(c: Vec3) -> Slide {
        Slide { w: 1, h: 1, texels: vec![c.to_array()] }
    }

    /// The slide at (s, t) in 0..1, already wrapped.
    pub fn at(&self, s: f32, t: f32) -> Vec3 {
        let (w, h) = (self.w.max(1) as usize, self.h.max(1) as usize);
        if self.texels.len() < w * h {
            return Vec3::ONE;
        }
        if w * h == 1 {
            return Vec3::from_array(self.texels[0]);
        }
        let x = (s * w as f32 - 0.5).clamp(0.0, (w - 1) as f32);
        let y = (t * h as f32 - 0.5).clamp(0.0, (h - 1) as f32);
        let (x0, y0) = (x.floor() as usize, y.floor() as usize);
        let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
        let (fx, fy) = (x - x0 as f32, y - y0 as f32);
        let p = |x: usize, y: usize| Vec3::from_array(self.texels[y * w + x]);
        p(x0, y0).lerp(p(x1, y0), fx).lerp(p(x0, y1).lerp(p(x1, y1), fx), fy)
    }
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct Gobo {
    pub to_light: Mat4,
    pub tan_half: f32,
    pub slide: Slide,
    /// Turn of the slide about its middle, in radians.
    pub rotate: f32,
    pub offset: Vec2,
    /// How many times the slide fits across the cone in S and T.
    pub scale: Vec2,
    pub wrap: [GoboWrap; 2],
    /// 0: the slide in full; 1: no slide.
    pub density: f32,
    pub mode: GoboMode,
}

/// The flaps of a barn door, in the spot's square where S runs from the left (0) to the right (1) of its cone and T
/// from the top (0) to the bottom (1). Each flap's inner edge runs between its two ends (top: left and right ends as
/// heights; right: top and bottom ends as widths, and so on); `edge` softens it over that width.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct BarnDoor {
    pub to_light: Mat4,
    pub tan_half: f32,
    /// Top flap: the edge's T at the left and at the right, and its softness.
    pub top: [f32; 3],
    /// Right flap: the edge's S at the top and at the bottom, and its softness.
    pub right: [f32; 3],
    /// Bottom flap: the edge's T at the left and at the right, and its softness.
    pub bottom: [f32; 3],
    /// Left flap: the edge's S at the top and at the bottom, and its softness.
    pub left: [f32; 3],
}

/// Where light leaving a spot towards `-wi` crosses its square: (S, T) with S right and T up, 0.5 in the middle,
/// 0 and 1 at the cone's edge. None behind the light.
fn spot_square(to_light: &Mat4, tan_half: f32, wi: Vec3) -> Option<(f32, f32)> {
    let d = to_light.transform_vector3(-wi);
    let ahead = -d.z;
    if !(ahead > 1e-9) || !(tan_half > 1e-6) || !tan_half.is_finite() {
        return None;
    }
    let s = 0.5 + d.x / ahead / (2.0 * tan_half);
    let t = 0.5 + d.y / ahead / (2.0 * tan_half);
    (s.is_finite() && t.is_finite()).then_some((s, t))
}

fn wrap(w: GoboWrap, x: f32) -> Option<f32> {
    match w {
        GoboWrap::Periodic => Some(x - x.floor()),
        GoboWrap::Black => (0.0..=1.0).contains(&x).then_some(x),
        GoboWrap::Clamp => Some(x.clamp(0.0, 1.0)),
        GoboWrap::Mirror => {
            let m = x.rem_euclid(2.0);
            Some(if m > 1.0 { 2.0 - m } else { m })
        }
    }
}

impl Gobo {
    /// The slide's colour on light leaving the spot towards `-wi`.
    pub fn at(&self, wi: Vec3) -> Vec3 {
        let Some((s, t)) = spot_square(&self.to_light, self.tan_half, wi) else { return Vec3::ONE };
        // About the middle: turned, scaled, then moved.
        let (sin, cos) = self.rotate.sin_cos();
        let (x, y) = (s - 0.5, t - 0.5);
        let (x, y) = (x * cos + y * sin, -x * sin + y * cos);
        let sc = |v: f32| if v.is_finite() && v.abs() > 1e-6 { v } else { 1.0 };
        let u = x * sc(self.scale.x) + 0.5 + if self.offset.x.is_finite() { self.offset.x } else { 0.0 };
        let v = y * sc(self.scale.y) + 0.5 + if self.offset.y.is_finite() { self.offset.y } else { 0.0 };
        let slide = match (wrap(self.wrap[0], u), wrap(self.wrap[1], v)) {
            (Some(u), Some(v)) => self.slide.at(u, v),
            _ => Vec3::ZERO,
        }
        .max(Vec3::ZERO);
        let a = 1.0 - if self.density.is_finite() { self.density.clamp(0.0, 1.0) } else { 0.0 };
        let out = match self.mode {
            GoboMode::Blend | GoboMode::Mix => Vec3::ONE + (slide - Vec3::ONE) * a,
            GoboMode::Replace => slide,
            GoboMode::Add => Vec3::ONE + slide * a,
            GoboMode::Sub => (Vec3::ONE - slide * a).max(Vec3::ZERO),
        };
        if out.is_finite() {
            out
        } else {
            Vec3::ONE
        }
    }
}

impl BarnDoor {
    /// How much of the light leaving the spot towards `-wi` the flaps let by.
    pub fn at(&self, wi: Vec3) -> f32 {
        let Some((s, t_up)) = spot_square(&self.to_light, self.tan_half, wi) else { return 1.0 };
        let t = 1.0 - t_up;
        let lerp = |a: f32, b: f32, x: f32| a + (b - a) * x.clamp(0.0, 1.0);
        // Let by past an edge at `at`, softened over `e` centred on it.
        let past = |at: f32, e: f32, x: f32| {
            let e = if e.is_finite() { e.max(0.0) } else { 0.0 };
            if !at.is_finite() {
                return 1.0;
            }
            smooth_between(at - e * 0.5, at + e * 0.5, x)
        };
        let mut f = 1.0;
        // A flap at its open end (top and left at 0 or less, bottom and right at 1 or more) cuts nothing, not even
        // the penumbra past the cone.
        if self.top[0] > 0.0 || self.top[1] > 0.0 {
            f *= past(lerp(self.top[0], self.top[1], s), self.top[2], t);
        }
        if self.bottom[0] < 1.0 || self.bottom[1] < 1.0 {
            f *= 1.0 - past(lerp(self.bottom[0], self.bottom[1], s), self.bottom[2], t);
        }
        if self.left[0] > 0.0 || self.left[1] > 0.0 {
            f *= past(lerp(self.left[0], self.left[1], t), self.left[2], s);
        }
        if self.right[0] < 1.0 || self.right[1] < 1.0 {
            f *= 1.0 - past(lerp(self.right[0], self.right[1], t), self.right[2], s);
        }
        f.clamp(0.0, 1.0)
    }
}

/// 0 at `a`, 1 at `b`, smooth between; a step at `a` when they meet.
fn smooth_between(a: f32, b: f32, x: f32) -> f32 {
    if (b - a).abs() < 1e-9 {
        return if x >= a { 1.0 } else { 0.0 };
    }
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Where along a segment from `o` along `d` (t in 0..1) it is inside the unit shape: (t in, t out).
fn blocker_span(shape: BlockerShape, o: Vec3, d: Vec3) -> Option<(f32, f32)> {
    let span = match shape {
        BlockerShape::Box => {
            let (mut t0, mut t1) = (0.0f32, 1.0f32);
            for k in 0..3 {
                if d[k].abs() < 1e-12 {
                    if o[k].abs() > 0.5 {
                        return None;
                    }
                    continue;
                }
                let a = (-0.5 - o[k]) / d[k];
                let b = (0.5 - o[k]) / d[k];
                t0 = t0.max(a.min(b));
                t1 = t1.min(a.max(b));
            }
            (t0, t1)
        }
        BlockerShape::Sphere => {
            let a = d.dot(d);
            let b = o.dot(d);
            let c = o.dot(o) - 0.25;
            let disc = b * b - a * c;
            if disc < 0.0 || a <= 0.0 {
                return None;
            }
            let r = disc.sqrt();
            (((-b - r) / a).max(0.0), ((-b + r) / a).min(1.0))
        }
        BlockerShape::Cylinder => {
            let (oq, dq) = (glam::Vec2::new(o.x, o.z), glam::Vec2::new(d.x, d.z));
            let (mut t0, mut t1) = (0.0f32, 1.0f32);
            let a = dq.dot(dq);
            if a < 1e-12 {
                if oq.length_squared() > 0.25 {
                    return None;
                }
            } else {
                let b = oq.dot(dq);
                let disc = b * b - a * (oq.dot(oq) - 0.25);
                if disc < 0.0 {
                    return None;
                }
                let r = disc.sqrt();
                t0 = t0.max((-b - r) / a);
                t1 = t1.min((-b + r) / a);
            }
            if d.y.abs() < 1e-12 {
                if o.y.abs() > 0.5 {
                    return None;
                }
            } else {
                let a = (-0.5 - o.y) / d.y;
                let b = (0.5 - o.y) / d.y;
                t0 = t0.max(a.min(b));
                t1 = t1.min(a.max(b));
            }
            (t0, t1)
        }
        BlockerShape::Plane => {
            if d.z.abs() < 1e-12 {
                return None;
            }
            let t = -o.z / d.z;
            (t, t)
        }
    };
    (span.0 <= span.1 && span.1 >= 0.0 && span.0 <= 1.0).then_some(span)
}

impl Filter {
    /// The factor on light that reaches `p` from a point `dist` away along `wi` (infinite for lights at no distance).
    pub fn at(&self, p: Vec3, wi: Vec3, dist: f32) -> Vec3 {
        match self {
            Filter::Decay { near, far } => {
                if !dist.is_finite() {
                    return Vec3::ONE;
                }
                let mut f = 1.0;
                if let Some((a, b)) = near {
                    f *= smooth_between(*a, *b, dist);
                }
                if let Some((a, b)) = far {
                    f *= 1.0 - smooth_between(*a, *b, dist);
                }
                Vec3::splat(f)
            }
            Filter::Blocker { to_local, shape, density, roundness, width_edge, height_edge, ramp, axis, color } => {
                if *density <= 0.0 {
                    return Vec3::ONE;
                }
                // The way to the light, cut short for lights at no distance: far past any blocker in the scene.
                let len = if dist.is_finite() { dist } else { 1e7 };
                let o = to_local.transform_point3(p);
                let e = to_local.transform_point3(p + wi * len);
                if !(o.is_finite() && e.is_finite()) {
                    return Vec3::ONE;
                }
                let Some((t0, t1)) = blocker_span(*shape, o, e - o) else { return Vec3::ONE };
                let q = o + (e - o) * (0.5 * (t0.max(0.0) + t1.min(1.0)));
                // How far out from the middle, as a part of the half width: across X and Y, or round for a sphere.
                let (x, y) = match shape {
                    BlockerShape::Sphere => {
                        let r = (q * 2.0).length();
                        (r, r)
                    }
                    BlockerShape::Cylinder => (glam::Vec2::new(q.x, q.z).length() * 2.0, (q.y * 2.0).abs()),
                    _ => ((q.x * 2.0).abs(), (q.y * 2.0).abs()),
                };
                if x > 1.0 + 1e-6 || y > 1.0 + 1e-6 {
                    return Vec3::ONE;
                }
                let r = roundness.clamp(0.0, 1.0);
                let edge = |v: f32, w: f32| if w > 0.0 { smooth_between(1.0, 1.0 - w.min(1.0), v) } else { 1.0 };
                let mut cover = if r > 0.0 && matches!(shape, BlockerShape::Box | BlockerShape::Plane) {
                    // A superellipse from the square (r 0) to the circle (r 1).
                    let k = 2.0 + (1.0 - r) * 30.0;
                    let d = (x.powf(k) + y.powf(k)).powf(1.0 / k);
                    if d > 1.0 {
                        return Vec3::ONE;
                    }
                    edge(d, width_edge.max(*height_edge))
                } else if matches!(shape, BlockerShape::Sphere) {
                    edge(x, *width_edge)
                } else {
                    edge(x, *width_edge) * edge(y, *height_edge)
                };
                if *ramp > 0.0 {
                    let s = (q[(*axis as usize).min(2)] + 0.5).clamp(0.0, 1.0);
                    cover *= 1.0 - ramp.min(1.0) * (1.0 - s);
                }
                let a = (density.min(1.0) * cover).clamp(0.0, 1.0);
                Vec3::ONE + (*color - Vec3::ONE) * a
            }
            Filter::Gobo(g) => g.at(wi),
            Filter::BarnDoor(b) => Vec3::splat(b.at(wi)),
        }
    }
}

impl Light {
    /// The product of the light's filters for light reaching `p` along `wi` from `dist` away.
    pub fn filtered(&self, p: Vec3, wi: Vec3, dist: f32) -> Vec3 {
        let mut f = Vec3::ONE;
        for flt in &self.filters {
            f *= flt.at(p, wi, dist);
            if f.max_element() <= 0.0 {
                break;
            }
        }
        f
    }
}

impl Light {
    pub fn new(name: &str, shape: Shape, color: Vec3) -> Light {
        let camera = if matches!(shape, Shape::Dome { .. }) { 1.0 } else { 0.0 };
        Light { name: name.into(), shape, color, samples: 1, cast_shadows: true, shadow_color: Vec3::ZERO, shadow_density: 1.0, diffuse: 1.0, specular: 1.0, sss: 1.0, transmission: 1.0, volume: 1.0, max_bounces: 999, group: 0, camera, ies: None, decay: 2.0, filters: Vec::new() }
    }

    pub fn is_delta(&self) -> bool {
        match &self.shape {
            Shape::Point { radius, .. } | Shape::Spot { radius, .. } => *radius <= 0.0,
            Shape::Distant { cos_half, .. } => *cos_half >= 1.0,
            Shape::Volume { ambient, .. } => !ambient,
            _ => false,
        }
    }

    /// Lights with a surface fall off with the square of distance by geometry; another decay rate takes the
    /// difference, so the light falls off by its rate as a point light of the same rate does.
    pub fn surface_decay(&self, d: f32) -> f32 {
        if (self.decay - 2.0).abs() < 1e-6 {
            1.0
        } else {
            d.max(1e-3).powf(2.0 - self.decay)
        }
    }

    pub fn is_dome(&self) -> bool {
        matches!(self.shape, Shape::Dome { .. })
    }

    /// The weight a material lobe category gives this light.
    pub fn weight_for(&self, cat: crate::bsdf::Category) -> f32 {
        use crate::bsdf::Category::*;
        match cat {
            Diffuse | Sheen => self.diffuse,
            Specular | Coat => self.specular,
            Transmission => self.transmission,
            Sss => self.sss,
        }
    }
}

/// A sampled direction towards a light.
#[derive(Clone, Copy, Debug)]
pub struct LightSample {
    pub wi: Vec3,
    pub dist: f32,
    /// Incoming radiance before shadowing; for mesh lights the emission is looked up by the caller.
    pub le: Vec3,
    /// Solid angle density; for delta lights 1 with `delta` set.
    pub pdf: f32,
    pub delta: bool,
    /// Skip the shadow ray.
    pub unshadowed: bool,
    /// A mesh light's point: instance, triangle and barycentrics, for the caller to shade.
    pub mesh: Option<(u32, u32, f32, f32)>,
}

pub fn latlong_uv(d: Vec3) -> Vec2 {
    let u = 0.5 + d.x.atan2(-d.z) / TAU;
    let v = d.y.clamp(-1.0, 1.0).acos() / PI;
    Vec2::new(u.rem_euclid(1.0), v)
}

pub fn latlong_dir(uv: Vec2) -> Vec3 {
    let phi = (uv.x - 0.5) * TAU;
    let th = uv.y * PI;
    Vec3::new(th.sin() * phi.sin(), th.cos(), -th.sin() * phi.cos())
}

/// Dome radiance for a world direction, image looked up at the given width in UV.
pub fn dome_radiance(to_local: &Mat4, image: &Option<Arc<Image>>, color: Vec3, d: Vec3) -> Vec3 {
    match image {
        None => color,
        Some(img) => {
            let l = to_local.transform_vector3(d).normalize_or_zero();
            let uv = latlong_uv(l);
            // Image rows go down with v; sample() takes v up.
            img.sample(Vec2::new(uv.x, 1.0 - uv.y), 0.0).truncate() * color
        }
    }
}

/// The distribution of a dome image's light over directions, at a size cheap enough to build.
pub fn dome_distribution(img: &Image) -> Distribution2d {
    let w = img.width.clamp(8, 512) as usize;
    let h = (w / 2).max(4);
    let mut lum = vec![0.0f32; w * h];
    for y in 0..h {
        let v = (y as f32 + 0.5) / h as f32;
        for x in 0..w {
            let u = (x as f32 + 0.5) / w as f32;
            let c = img.sample(Vec2::new(u, 1.0 - v), 1.0 / w as f32).truncate();
            lum[y * w + x] = crate::math::luminance(c).max(0.0);
        }
    }
    // Each cell takes the brightest of its neighbours: radiance is looked up between texels, and a dim cell beside the
    // sun must not be sampled too rarely for the light that spills into it.
    let mut f = vec![0.0; w * h];
    for y in 0..h {
        let s = ((y as f32 + 0.5) / h as f32 * PI).sin();
        for x in 0..w {
            let mut m = 0.0f32;
            for dy in -1i32..=1 {
                let yy = (y as i32 + dy).clamp(0, h as i32 - 1) as usize;
                for dx in -1i32..=1 {
                    let xx = (x as i32 + dx).rem_euclid(w as i32) as usize;
                    m = m.max(lum[yy * w + xx]);
                }
            }
            f[y * w + x] = (m + 1e-4) * s;
        }
    }
    Distribution2d::new(f, w, h)
}

fn sphere_sample(c: Vec3, r: f32, p: Vec3, u: Vec2) -> Option<(Vec3, f32, f32)> {
    let to = c - p;
    let d2 = to.length_squared();
    if d2 <= r * r {
        return None;
    }
    let d = d2.sqrt();
    let sin2 = r * r / d2;
    let cos_max = (1.0 - sin2).max(0.0).sqrt();
    let f = Frame::from_n(to / d);
    let wi = f.to_world(uniform_cone(u, cos_max));
    // Distance to the sphere's near side along wi.
    let b = wi.dot(to);
    let disc = (b * b - (d2 - r * r)).max(0.0);
    let t = b - disc.sqrt();
    Some((wi, t.max(0.0), 1.0 / (TAU * (1.0 - cos_max)).max(1e-12)))
}

fn sphere_pdf(c: Vec3, r: f32, p: Vec3) -> f32 {
    let d2 = (c - p).length_squared();
    if d2 <= r * r {
        return 0.0;
    }
    let cos_max = (1.0 - r * r / d2).max(0.0).sqrt();
    1.0 / (TAU * (1.0 - cos_max)).max(1e-12)
}

fn ray_sphere(c: Vec3, r: f32, ray: &Ray, tmax: f32) -> Option<f32> {
    let oc = ray.o - c;
    let b = oc.dot(ray.d);
    let cc = oc.length_squared() - r * r;
    let disc = b * b - cc;
    if disc < 0.0 {
        return None;
    }
    let s = disc.sqrt();
    let t = if -b - s > 1e-5 { -b - s } else { -b + s };
    (t > 1e-5 && t < tmax).then_some(t)
}

impl Light {
    /// Samples a direction from point p (normal n, for lights from all around) towards the light.
    pub fn sample(&self, p: Vec3, n: Vec3, u: Vec2) -> Option<LightSample> {
        let mut ls = self.sample_unfiltered(p, n, u)?;
        if !self.filters.is_empty() {
            ls.le *= self.filtered(p, ls.wi, ls.dist);
        }
        Some(ls)
    }

    fn sample_unfiltered(&self, p: Vec3, n: Vec3, u: Vec2) -> Option<LightSample> {
        let none = |wi: Vec3, dist: f32, le: Vec3, pdf: f32, delta: bool| Some(LightSample { wi, dist, le, pdf, delta, unshadowed: false, mesh: None });
        match &self.shape {
            Shape::Point { pos, radius } => {
                if *radius > 0.0 {
                    let (wi, t, pdf) = sphere_sample(*pos, *radius, p, u)?;
                    let le = self.color / (PI * radius * radius) * self.surface_decay(t);
                    return none(wi, t, le, pdf, false);
                }
                let to = *pos - p;
                let d = to.length();
                none(to / d, d, self.color / d.powf(self.decay).max(1e-12), 1.0, true)
            }
            Shape::Spot { pos, radius, frame, cos_outer, cos_inner, dropoff } => {
                let (wi, dist, mut le, pdf, delta) = if *radius > 0.0 {
                    // A disk facing down the beam.
                    let d = crate::math::concentric_disk(u) * *radius;
                    let q = *pos + frame.t * d.x + frame.b * d.y;
                    let to = q - p;
                    let dist = to.length();
                    let wi = to / dist;
                    let cos_l = (-wi).dot(frame.n);
                    if cos_l <= 0.0 {
                        return None;
                    }
                    let area = PI * radius * radius;
                    (wi, dist, self.color / area * self.surface_decay(dist), dist * dist / (cos_l * area), false)
                } else {
                    let to = *pos - p;
                    let d = to.length();
                    (to / d, d, self.color / d.powf(self.decay).max(1e-12), 1.0, true)
                };
                let c = (-wi).dot(frame.n);
                le *= spot_falloff(c, *cos_outer, *cos_inner, *dropoff);
                if let Some(ies) = &self.ies {
                    le *= ies.at(frame.to_local(-wi) * Vec3::new(1.0, 1.0, -1.0));
                }
                if le.max_element() <= 0.0 {
                    return None;
                }
                none(wi, dist, le, pdf, delta)
            }
            Shape::Distant { dir, cos_half } => {
                if *cos_half >= 1.0 {
                    return none(*dir, f32::INFINITY, self.color, 1.0, true);
                }
                let f = Frame::from_n(*dir);
                let wi = f.to_world(uniform_cone(u, *cos_half));
                let solid = TAU * (1.0 - cos_half);
                // Irradiance from the cone equals the light's intensity, as the reference renderer's distant light.
                none(wi, f32::INFINITY, self.color / solid, 1.0 / solid, false)
            }
            Shape::Quad { corner, u: eu, v: ev, n: ln, two_sided, spread } => {
                let q = *corner + *eu * u.x + *ev * u.y;
                let to = q - p;
                let dist = to.length();
                let wi = to / dist;
                let mut cos_l = (-wi).dot(*ln);
                if *two_sided {
                    cos_l = cos_l.abs();
                }
                if cos_l <= 1e-6 {
                    return None;
                }
                let area = eu.cross(*ev).length();
                let le = self.color * spread_falloff(cos_l, *spread) * self.surface_decay(dist);
                none(wi, dist, le, dist * dist / (cos_l * area), false)
            }
            Shape::Disk { center, frame, radius, two_sided } => {
                let d = crate::math::concentric_disk(u) * *radius;
                let q = *center + frame.t * d.x + frame.b * d.y;
                let to = q - p;
                let dist = to.length();
                let wi = to / dist;
                let mut cos_l = (-wi).dot(frame.n);
                if *two_sided {
                    cos_l = cos_l.abs();
                }
                if cos_l <= 1e-6 {
                    return None;
                }
                let area = PI * radius * radius;
                none(wi, dist, self.color * self.surface_decay(dist), dist * dist / (cos_l * area), false)
            }
            Shape::Cylinder { a, b, radius } => {
                let axis = *b - *a;
                let len = axis.length();
                let f = Frame::from_n(axis / len.max(1e-9));
                let phi = TAU * u.y;
                let nrm = f.t * phi.cos() + f.b * phi.sin();
                let q = *a + axis * u.x + nrm * *radius;
                let to = q - p;
                let dist = to.length();
                let wi = to / dist;
                let cos_l = (-wi).dot(nrm);
                if cos_l <= 1e-6 {
                    return None;
                }
                let area = TAU * radius * len;
                none(wi, dist, self.color * self.surface_decay(dist), dist * dist / (cos_l * area), false)
            }
            Shape::Dome { to_local, image, dist, .. } => {
                let (wi, pdf) = match dist {
                    Some(d) => {
                        let (uv, pdf_uv) = d.sample(u);
                        let l = latlong_dir(uv);
                        let s = (uv.y * PI).sin();
                        if s <= 1e-6 {
                            return None;
                        }
                        (to_local.inverse().transform_vector3(l).normalize(), pdf_uv / (2.0 * PI * PI * s))
                    }
                    None => {
                        // Cosine about the normal for a constant dome: less noise than uniform.
                        let f = Frame::from_n(n);
                        let d = crate::math::cosine_hemisphere(u);
                        (f.to_world(d), d.z / PI)
                    }
                };
                if pdf <= 0.0 {
                    return None;
                }
                let le = dome_radiance(to_local, image, self.color, wi);
                none(wi, f32::INFINITY, le, pdf, false)
            }
            Shape::Mesh { .. } => None,
            Shape::Ambient { pos, shade } => {
                if u.x < 0.5 {
                    let f = Frame::from_n(n);
                    let d = crate::math::cosine_hemisphere(Vec2::new(u.x * 2.0, u.y));
                    // No ray finds this light, so its own samples are the only ones: full weight, as a delta light's.
                    let s = LightSample { wi: f.to_world(d), dist: f32::INFINITY, le: self.color * (1.0 - shade) / PI, pdf: d.z / PI * 0.5, delta: true, unshadowed: true, mesh: None };
                    return Some(s);
                }
                let to = *pos - p;
                let dist = to.length();
                Some(LightSample { wi: to / dist, dist, le: self.color * *shade * 2.0, pdf: 1.0, delta: true, unshadowed: true, mesh: None })
            }
            Shape::Volume { pos, to_unit, shape, mode, ambient, axis } => {
                let fade = (1.0 - volume_reach(to_unit.transform_point3(p), *shape)).clamp(0.0, 1.0);
                if fade <= 0.0 {
                    return None;
                }
                if *ambient {
                    let f = Frame::from_n(n);
                    let d = crate::math::cosine_hemisphere(u);
                    return Some(LightSample { wi: f.to_world(d), dist: f32::INFINITY, le: self.color * fade / PI, pdf: d.z / PI, delta: true, unshadowed: true, mesh: None });
                }
                let to = *pos - p;
                let d = to.length();
                let toward = if d > 1e-4 { to / d } else { n };
                match mode {
                    1 => Some(LightSample { wi: -toward, dist: f32::INFINITY, le: self.color * fade, pdf: 1.0, delta: true, unshadowed: true, mesh: None }),
                    2 => Some(LightSample { wi: -*axis, dist: f32::INFINITY, le: self.color * fade, pdf: 1.0, delta: true, unshadowed: true, mesh: None }),
                    _ => none(toward, d, self.color * fade, 1.0, true),
                }
            }
        }
    }

    /// A mesh light's sample: a point on one of its triangles. The caller has the geometry.
    pub fn sample_mesh(&self, geo: &crate::geom::Geometry, p: Vec3, time: f32, u: Vec2, u2: f32) -> Option<LightSample> {
        let mut ls = self.sample_mesh_unfiltered(geo, p, time, u, u2)?;
        if !self.filters.is_empty() {
            ls.le *= self.filtered(p, ls.wi, ls.dist);
        }
        Some(ls)
    }

    fn sample_mesh_unfiltered(&self, geo: &crate::geom::Geometry, p: Vec3, time: f32, u: Vec2, u2: f32) -> Option<LightSample> {
        let Shape::Mesh { inst, tris, cdf, area } = &self.shape else { return None };
        let k = cdf.partition_point(|&c| c <= u2).min(tris.len().saturating_sub(1));
        let prim = *tris.get(k)?;
        let ins = &geo.instances[*inst as usize];
        let mesh = &geo.meshes[ins.mesh as usize];
        let (m, _) = ins.xform_at(time);
        let (a, b, c) = mesh.tri_points(prim, time);
        let (a, b, c) = (m.transform_point3(a), m.transform_point3(b), m.transform_point3(c));
        let (b1, b2) = uniform_triangle(u);
        let q = a * (1.0 - b1 - b2) + b * b1 + c * b2;
        let ng = (b - a).cross(c - a).normalize_or_zero();
        let to = q - p;
        let dist = to.length();
        let wi = to / dist;
        let cos_l = wi.dot(ng).abs();
        if cos_l <= 1e-6 || *area <= 0.0 {
            return None;
        }
        Some(LightSample { wi, dist, le: self.color, pdf: dist * dist / (cos_l * area), delta: false, unshadowed: false, mesh: Some((*inst, prim, b1, b2)) })
    }

    /// Density, per solid angle from p, of this light's sampling having picked direction wi that met it at distance t
    /// with surface cosine cos_l (for area and mesh lights).
    pub fn pdf_area(&self, dist: f32, cos_l: f32) -> f32 {
        let area = match &self.shape {
            Shape::Quad { u, v, .. } => u.cross(*v).length(),
            Shape::Disk { radius, .. } => PI * radius * radius,
            Shape::Cylinder { a, b, radius } => TAU * radius * (*b - *a).length(),
            Shape::Mesh { area, .. } => *area,
            Shape::Spot { radius, .. } => PI * radius * radius,
            _ => return 0.0,
        };
        if area <= 0.0 || cos_l <= 0.0 {
            return 0.0;
        }
        dist * dist / (cos_l * area)
    }

    /// Where a ray meets this light's own surface: distance, radiance, and the solid angle density of sampling it.
    /// Mesh lights are part of the geometry and are found there instead.
    pub fn intersect(&self, ray: &Ray, tmax: f32) -> Option<(f32, Vec3, f32)> {
        let (t, le, pdf) = self.intersect_unfiltered(ray, tmax)?;
        let f = if self.filters.is_empty() { Vec3::ONE } else { self.filtered(ray.o, ray.d, t) };
        Some((t, le * f, pdf))
    }

    fn intersect_unfiltered(&self, ray: &Ray, tmax: f32) -> Option<(f32, Vec3, f32)> {
        match &self.shape {
            Shape::Point { pos, radius } if *radius > 0.0 => {
                let t = ray_sphere(*pos, *radius, ray, tmax)?;
                Some((t, self.color / (PI * radius * radius) * self.surface_decay(t), sphere_pdf(*pos, *radius, ray.o)))
            }
            Shape::Quad { corner, u, v, n, two_sided, spread } => {
                let denom = ray.d.dot(*n);
                if denom.abs() < 1e-9 {
                    return None;
                }
                let t = (*corner - ray.o).dot(*n) / denom;
                if t <= 1e-5 || t >= tmax {
                    return None;
                }
                let q = ray.at(t) - *corner;
                let (uu, vv) = (u.dot(*u), v.dot(*v));
                let (a, b) = (q.dot(*u) / uu, q.dot(*v) / vv);
                if !(0.0..=1.0).contains(&a) || !(0.0..=1.0).contains(&b) {
                    return None;
                }
                let mut cos_l = -denom;
                if *two_sided {
                    cos_l = cos_l.abs();
                }
                if cos_l <= 0.0 {
                    return None;
                }
                Some((t, self.color * spread_falloff(cos_l, *spread) * self.surface_decay(t), self.pdf_area(t, cos_l)))
            }
            Shape::Disk { center, frame, radius, two_sided } => {
                let denom = ray.d.dot(frame.n);
                if denom.abs() < 1e-9 {
                    return None;
                }
                let t = (*center - ray.o).dot(frame.n) / denom;
                if t <= 1e-5 || t >= tmax || (ray.at(t) - *center).length_squared() > radius * radius {
                    return None;
                }
                let mut cos_l = -denom;
                if *two_sided {
                    cos_l = cos_l.abs();
                }
                if cos_l <= 0.0 {
                    return None;
                }
                Some((t, self.color * self.surface_decay(t), self.pdf_area(t, cos_l)))
            }
            Shape::Cylinder { a, b, radius } => {
                let axis = (*b - *a).normalize();
                let len = (*b - *a).length();
                let oc = ray.o - *a;
                let d = ray.d - axis * ray.d.dot(axis);
                let o = oc - axis * oc.dot(axis);
                let qa = d.dot(d);
                let qb = 2.0 * d.dot(o);
                let qc = o.dot(o) - radius * radius;
                let disc = qb * qb - 4.0 * qa * qc;
                if qa < 1e-12 || disc < 0.0 {
                    return None;
                }
                let s = disc.sqrt();
                for t in [(-qb - s) / (2.0 * qa), (-qb + s) / (2.0 * qa)] {
                    if t <= 1e-5 || t >= tmax {
                        continue;
                    }
                    let h = (ray.at(t) - *a).dot(axis);
                    if h < 0.0 || h > len {
                        continue;
                    }
                    let nrm = (ray.at(t) - *a - axis * h).normalize();
                    let cos_l = -ray.d.dot(nrm);
                    if cos_l <= 0.0 {
                        return None;
                    }
                    return Some((t, self.color * self.surface_decay(t), self.pdf_area(t, cos_l)));
                }
                None
            }
            _ => None,
        }
    }

    /// The dome's radiance in a direction, and its sampling density there.
    pub fn dome_eval(&self, d: Vec3, n: Vec3) -> Option<(Vec3, f32)> {
        let Shape::Dome { to_local, image, dist, .. } = &self.shape else { return None };
        let le = dome_radiance(to_local, image, self.color, d);
        let pdf = match dist {
            Some(dd) => {
                let uv = latlong_uv(to_local.transform_vector3(d).normalize_or_zero());
                let s = (uv.y * PI).sin();
                if s <= 1e-6 {
                    0.0
                } else {
                    dd.pdf(uv) / (2.0 * PI * PI * s)
                }
            }
            None => d.dot(n).max(0.0) / PI,
        };
        Some((le, pdf))
    }

    /// Total power, roughly: for choosing lights and for statistics.
    pub fn power(&self) -> f32 {
        crate::math::luminance(self.color)
    }
}

/// A spot's falloff: full inside the inner cone, linear to nothing at the outer, and cos^dropoff.
/// The colour of a black body at the temperature in kelvin, in linear Rec.709 with a luminance of one: the CIE 1931
/// chromaticity of the Planckian locus (Kim and others' cubic fit, 1667 K to 25000 K; outside it the nearest end).
pub fn blackbody(kelvin: f32) -> Vec3 {
    let t = (kelvin as f64).clamp(1667.0, 25000.0);
    let (t2, t3) = (t * t, t * t * t);
    let x = if t <= 4000.0 { -0.2661239e9 / t3 - 0.2343589e6 / t2 + 0.8776956e3 / t + 0.179910 } else { -3.0258469e9 / t3 + 2.1070379e6 / t2 + 0.2226347e3 / t + 0.240390 };
    let (x2, x3) = (x * x, x * x * x);
    let y = if t <= 2222.0 {
        -1.1063814 * x3 - 1.34811020 * x2 + 2.18555832 * x - 0.20219683
    } else if t <= 4000.0 {
        -0.9549476 * x3 - 1.37418593 * x2 + 2.09137015 * x - 0.16748867
    } else {
        3.0817580 * x3 - 5.87338670 * x2 + 3.75112997 * x - 0.37001483
    };
    let (cx, cy, cz) = (x / y, 1.0, (1.0 - x - y) / y);
    let r = (3.2404542 * cx - 1.5371385 * cy - 0.4985314 * cz).max(0.0);
    let g = (-0.9692660 * cx + 1.8760108 * cy + 0.0415560 * cz).max(0.0);
    let b = (0.0556434 * cx - 0.2040259 * cy + 1.0572252 * cz).max(0.0);
    let lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    if lum <= 0.0 {
        return Vec3::ONE;
    }
    Vec3::new((r / lum) as f32, (g / lum) as f32, (b / lum) as f32)
}

pub fn spot_falloff(c: f32, cos_outer: f32, cos_inner: f32, dropoff: f32) -> f32 {
    if c <= cos_outer {
        return 0.0;
    }
    // Linear across the penumbra, as the viewport's.
    let mut f = ((c - cos_outer) / (cos_inner - cos_outer).max(1e-5)).clamp(0.0, 1.0);
    if dropoff > 0.0 {
        f *= c.max(0.0).powf(dropoff);
    }
    f
}

/// How far through a volume light's shape a unit space point is: 0 at its middle, 1 at its boundary.
pub fn volume_reach(u: Vec3, shape: i32) -> f32 {
    match shape {
        0 => u.x.abs().max(u.y.abs()).max(u.z.abs()),
        1 => u.length(),
        _ => {
            let radius = if shape == 2 { 1.0 } else { (1.0 - (u.z + 1.0) * 0.5).clamp(0.0, 1.0) };
            (glam::Vec2::new(u.x, u.y).length() / radius.max(0.001)).max(u.z.abs())
        }
    }
}

/// Quad light spread, as the reference's renderer has it: 1 is diffuse, smaller focuses the light along the normal.
fn spread_falloff(cos_l: f32, spread: f32) -> f32 {
    if spread >= 1.0 {
        return 1.0;
    }
    let s = spread.max(1e-3);
    let p = (1.0 / s - 1.0).max(0.0) * 2.0;
    cos_l.powf(p) * (p + 2.0) / 2.0
}

/// A mesh light's triangles by area.
pub fn mesh_light_shape(geo: &crate::geom::Geometry, inst: u32, tris: Option<Vec<u32>>) -> Shape {
    let ins = &geo.instances[inst as usize];
    let mesh = &geo.meshes[ins.mesh as usize];
    let (m, _) = ins.xform_at(0.5);
    let tris = tris.unwrap_or_else(|| (0..mesh.tris.len() as u32).collect());
    let mut cdf = Vec::with_capacity(tris.len());
    let mut total = 0.0;
    for &t in &tris {
        let (a, b, c) = mesh.tri_points(t, 0.5);
        let (a, b, c) = (m.transform_point3(a), m.transform_point3(b), m.transform_point3(c));
        total += 0.5 * (b - a).cross(c - a).length();
        cdf.push(total);
    }
    for c in &mut cdf {
        *c /= total.max(1e-30);
    }
    Shape::Mesh { inst, tris, cdf, area: total }
}

pub fn sample_sphere_dir(u: Vec2) -> Vec3 {
    uniform_sphere(u)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distribution_follows_function() {
        let d = Distribution2d::new(vec![1.0, 3.0, 0.0, 0.0], 2, 2);
        let mut right = 0;
        let mut rng = crate::math::Pcg::new(3);
        for _ in 0..10000 {
            let (p, pdf) = d.sample(rng.next_2d());
            assert!(p.y < 0.5 && pdf > 0.0);
            if p.x > 0.5 {
                right += 1;
            }
        }
        assert!((right as f32 / 10000.0 - 0.75).abs() < 0.02);
        assert!((d.pdf(Vec2::new(0.75, 0.25)) - 3.0).abs() < 1e-5);
    }

    #[test]
    fn latlong_round_trip() {
        for d in [Vec3::X, -Vec3::Z, Vec3::new(0.3, 0.5, 0.2).normalize()] {
            let back = latlong_dir(latlong_uv(d));
            assert!((back - d).length() < 1e-4, "{d} {back}");
        }
    }

    #[test]
    fn sphere_light_irradiance_matches_point() {
        // A sphere light of intensity I gives I / d^2 at distance d, the same as a point light.
        let l = Light::new("s", Shape::Point { pos: Vec3::new(0.0, 0.0, 10.0), radius: 1.0 }, Vec3::ONE * 100.0);
        let mut rng = crate::math::Pcg::new(9);
        let n = 20000;
        let mut e = 0.0;
        for _ in 0..n {
            if let Some(s) = l.sample(Vec3::ZERO, Vec3::Z, rng.next_2d()) {
                e += s.le.x * s.wi.z / s.pdf;
            }
        }
        let e = e / n as f32;
        assert!((e - 1.0).abs() < 0.01, "{e}");
    }

    #[test]
    fn ies_reads() {
        let text = "IESNA:LM-63-2002\nTILT=NONE\n1 1000 1 3 1 1 2 0 0 0\n1 1 100\n0 45 90\n0\n100 50 0\n";
        let ies = Ies::parse(text).unwrap();
        assert!((ies.at(Vec3::new(0.0, 0.0, -1.0)) - 1.0).abs() < 1e-4);
        assert!((ies.at(Vec3::new(1.0, 0.0, 0.0)) - 0.0).abs() < 1e-4);
    }
}

#[cfg(test)]
mod filter_tests {
    #[test]
    fn a_black_body_is_warm_when_cool_and_near_white_at_6500() {
        let w = super::blackbody(6500.0);
        assert!((w.x - 1.0).abs() < 0.08 && (w.y - 1.0).abs() < 0.08 && (w.z - 1.0).abs() < 0.12, "{w:?}");
        let warm = super::blackbody(2700.0);
        assert!(warm.x > warm.y && warm.y > warm.z, "{warm:?}");
        let cool = super::blackbody(12000.0);
        assert!(cool.z > cool.x, "{cool:?}");
        for k in [500.0, 1000.0, 40000.0] {
            let c = super::blackbody(k);
            assert!(c.is_finite() && c.min_element() >= 0.0, "{k}: {c:?}");
        }
    }

    use super::*;

    fn blocker(shape: BlockerShape, at: Vec3) -> Filter {
        Filter::Blocker { to_local: Mat4::from_translation(-at), shape, density: 1.0, roundness: 0.0, width_edge: 0.0, height_edge: 0.0, ramp: 0.0, axis: 0, color: Vec3::ZERO }
    }

    #[test]
    fn decay_fades_in_and_out() {
        let f = Filter::Decay { near: Some((1.0, 2.0)), far: Some((5.0, 10.0)) };
        assert_eq!(f.at(Vec3::ZERO, Vec3::Y, 0.5).x, 0.0);
        assert_eq!(f.at(Vec3::ZERO, Vec3::Y, 3.0).x, 1.0);
        assert!((f.at(Vec3::ZERO, Vec3::Y, 7.5).x - 0.5).abs() < 1e-5);
        assert_eq!(f.at(Vec3::ZERO, Vec3::Y, 11.0).x, 0.0);
        // No distance: not faded.
        assert_eq!(f.at(Vec3::ZERO, Vec3::Y, f32::INFINITY).x, 1.0);
        // Start and end the same: a step.
        let step = Filter::Decay { near: None, far: Some((4.0, 4.0)) };
        assert_eq!(step.at(Vec3::ZERO, Vec3::Y, 3.9).x, 1.0);
        assert_eq!(step.at(Vec3::ZERO, Vec3::Y, 4.1).x, 0.0);
    }

    #[test]
    fn each_shape_blocks_what_crosses_it() {
        for shape in [BlockerShape::Box, BlockerShape::Sphere, BlockerShape::Cylinder, BlockerShape::Plane] {
            let b = blocker(shape, Vec3::new(0.0, 2.0, 0.0));
            // Through the middle, towards a light at 4: blocked.
            let through = if shape == BlockerShape::Plane { Vec3::Z } else { Vec3::Y };
            let from = if shape == BlockerShape::Plane { Vec3::new(0.0, 2.0, -2.0) } else { Vec3::ZERO };
            assert_eq!(b.at(from, through, 4.0), Vec3::ZERO, "{shape:?}");
            // The light nearer than the blocker: not blocked.
            assert_eq!(b.at(from, through, 1.0), Vec3::ONE, "{shape:?}");
            // Past its side: not blocked.
            assert_eq!(b.at(from + Vec3::X * 2.0, through, 4.0), Vec3::ONE, "{shape:?}");
            // A light at no distance beyond it: blocked.
            assert_eq!(b.at(from, through, f32::INFINITY), Vec3::ZERO, "{shape:?}");
        }
    }

    #[test]
    fn density_colour_edges_and_ramp() {
        let mut b = blocker(BlockerShape::Box, Vec3::new(0.0, 2.0, 0.0));
        if let Filter::Blocker { density, color, .. } = &mut b {
            *density = 0.5;
            *color = Vec3::new(1.0, 0.0, 0.0);
        }
        let v = b.at(Vec3::ZERO, Vec3::Y, 4.0);
        assert!((v - Vec3::new(1.0, 0.5, 0.5)).length() < 1e-5, "{v}");
        // A soft edge: full in the middle, less near the side.
        let mut soft = blocker(BlockerShape::Box, Vec3::new(0.0, 0.0, 2.0));
        if let Filter::Blocker { width_edge, .. } = &mut soft {
            *width_edge = 0.5;
        }
        assert_eq!(soft.at(Vec3::ZERO, Vec3::Z, 4.0), Vec3::ZERO);
        let near_side = soft.at(Vec3::new(0.45, 0.0, 0.0), Vec3::Z, 4.0).x;
        assert!(near_side > 0.2 && near_side < 1.0, "{near_side}");
        // Roundness 1: a corner of the square lets light by.
        let mut round = blocker(BlockerShape::Plane, Vec3::new(0.0, 0.0, 2.0));
        if let Filter::Blocker { roundness, .. } = &mut round {
            *roundness = 1.0;
        }
        assert_eq!(round.at(Vec3::new(0.45, 0.45, 0.0), Vec3::Z, 4.0), Vec3::ONE);
        assert_eq!(round.at(Vec3::new(0.1, 0.1, 0.0), Vec3::Z, 4.0), Vec3::ZERO);
        // A ramp along X: blocks fully at +X, not at all at -X.
        let mut ramp = blocker(BlockerShape::Box, Vec3::new(0.0, 0.0, 2.0));
        if let Filter::Blocker { ramp: r, .. } = &mut ramp {
            *r = 1.0;
        }
        assert!(ramp.at(Vec3::new(0.49, 0.0, 0.0), Vec3::Z, 4.0).x < 0.05);
        assert!(ramp.at(Vec3::new(-0.49, 0.0, 0.0), Vec3::Z, 4.0).x > 0.95);
    }

    #[test]
    fn bad_inputs_do_not_panic() {
        let b = Filter::Blocker { to_local: Mat4::from_scale(Vec3::ZERO), shape: BlockerShape::Box, density: 1.0, roundness: 0.5, width_edge: 2.0, height_edge: -1.0, ramp: 5.0, axis: 9, color: Vec3::ZERO };
        for d in [0.0, 1.0, f32::INFINITY, f32::NAN] {
            let v = b.at(Vec3::ZERO, Vec3::Y, d);
            assert!(v.is_finite() || v.is_nan());
        }
        let ok = blocker(BlockerShape::Sphere, Vec3::ZERO);
        let v = ok.at(Vec3::ZERO, Vec3::ZERO, 1.0);
        assert!(v.is_finite());
        let decay = Filter::Decay { near: Some((5.0, 1.0)), far: Some((f32::NAN, 2.0)) };
        let _ = decay.at(Vec3::ZERO, Vec3::Y, 3.0);
    }

    /// A spot at the origin pointing down -Z, its cone 90 degrees across (tan_half 1).
    fn gobo(slide: Slide) -> Gobo {
        Gobo { to_light: Mat4::IDENTITY, tan_half: 1.0, slide, rotate: 0.0, offset: Vec2::ZERO, scale: Vec2::ONE, wrap: [GoboWrap::Periodic; 2], density: 0.0, mode: GoboMode::Blend }
    }

    /// The direction from a point back to the spot, for light leaving it at (s, t) of its square.
    fn towards_light(s: f32, t: f32) -> Vec3 {
        -Vec3::new((s - 0.5) * 2.0, (t - 0.5) * 2.0, -1.0).normalize()
    }

    /// Left half red, right half blue; bottom row dark, top row light.
    fn halves() -> Slide {
        Slide { w: 2, h: 2, texels: vec![[0.5, 0.0, 0.0], [0.0, 0.0, 0.5], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]] }
    }

    #[test]
    fn a_gobo_colours_the_spot_by_its_slide() {
        let g = gobo(halves());
        let left_top = g.at(towards_light(0.1, 0.9));
        assert!(left_top.x > 0.9 && left_top.z < 0.05, "{left_top}");
        let right_bottom = g.at(towards_light(0.9, 0.1));
        assert!(right_bottom.z > 0.45 && right_bottom.z < 0.55 && right_bottom.x < 0.05, "{right_bottom}");
        // Behind the light: nothing to colour.
        assert_eq!(g.at(Vec3::NEG_Z), Vec3::ONE);
        // Density 1: no slide; a half: half way to it.
        let mut d = gobo(Slide::plain(Vec3::ZERO));
        d.density = 1.0;
        assert_eq!(d.at(towards_light(0.5, 0.5)), Vec3::ONE);
        d.density = 0.5;
        assert!((d.at(towards_light(0.5, 0.5)) - Vec3::splat(0.5)).length() < 1e-5);
        // Replace ignores density; add and sub put the slide on and take it off.
        d.mode = GoboMode::Replace;
        assert_eq!(d.at(towards_light(0.5, 0.5)), Vec3::ZERO);
        let mut a = gobo(Slide::plain(Vec3::splat(0.25)));
        a.mode = GoboMode::Add;
        assert!((a.at(towards_light(0.5, 0.5)).x - 1.25).abs() < 1e-5);
        a.mode = GoboMode::Sub;
        assert!((a.at(towards_light(0.5, 0.5)).x - 0.75).abs() < 1e-5);
    }

    #[test]
    fn a_gobo_turns_scales_moves_and_wraps() {
        // Turned half a turn: the left is now the right.
        let mut g = gobo(halves());
        g.rotate = std::f32::consts::PI;
        assert!(g.at(towards_light(0.1, 0.5)).z > 0.45);
        // Moved by half across: the same.
        let mut g = gobo(halves());
        g.offset = Vec2::new(0.5, 0.0);
        assert!(g.at(towards_light(0.3, 0.5)).z > 0.45);
        // Scaled 3 times, periodic: the slide three times across, so S 0.45 falls at 0.35 of a copy, its left half.
        let mut g = gobo(halves());
        g.scale = Vec2::new(3.0, 1.0);
        assert!(g.at(towards_light(0.45, 0.5)).x > 0.45);
        // Black past the edge.
        g.wrap = [GoboWrap::Black, GoboWrap::Black];
        assert_eq!(g.at(towards_light(0.05, 0.5)), Vec3::ZERO);
        // Clamp and mirror stay on the slide.
        g.wrap = [GoboWrap::Clamp, GoboWrap::Clamp];
        assert!(g.at(towards_light(0.05, 0.5)).x > 0.45);
        g.wrap = [GoboWrap::Mirror, GoboWrap::Mirror];
        assert!(g.at(towards_light(0.05, 0.5)).max_element() > 0.45);
    }

    fn open_doors() -> BarnDoor {
        BarnDoor { to_light: Mat4::IDENTITY, tan_half: 1.0, top: [0.0, 0.0, 0.0], right: [1.0, 1.0, 0.0], bottom: [1.0, 1.0, 0.0], left: [0.0, 0.0, 0.0] }
    }

    #[test]
    fn barn_doors_cut_from_each_side() {
        let open = open_doors();
        for (s, t) in [(0.5, 0.5), (0.01, 0.99), (0.99, 0.01), (1.3, 0.5)] {
            assert_eq!(open.at(towards_light(s, t)), 1.0, "open at {s} {t}");
        }
        // The top flap down a quarter: the top quarter dark (T counts down from the top).
        let mut d = open_doors();
        d.top = [0.25, 0.25, 0.0];
        assert_eq!(d.at(towards_light(0.5, 0.9)), 0.0);
        assert_eq!(d.at(towards_light(0.5, 0.6)), 1.0);
        // Slanted: down a half at the left, none at the right.
        d.top = [0.5, 0.0, 0.0];
        assert_eq!(d.at(towards_light(0.1, 0.6)), 0.0);
        assert_eq!(d.at(towards_light(0.9, 0.6)), 1.0);
        // The right flap in to 0.75, softened over 0.2.
        let mut r = open_doors();
        r.right = [0.75, 0.75, 0.2];
        assert_eq!(r.at(towards_light(0.5, 0.5)), 1.0);
        assert!((r.at(towards_light(0.75, 0.5)) - 0.5).abs() < 1e-3);
        assert_eq!(r.at(towards_light(0.9, 0.5)), 0.0);
        // The bottom and the left.
        let mut b = open_doors();
        b.bottom = [0.8, 0.8, 0.0];
        b.left = [0.3, 0.3, 0.0];
        assert_eq!(b.at(towards_light(0.5, 0.1)), 0.0);
        assert_eq!(b.at(towards_light(0.2, 0.5)), 0.0);
        assert_eq!(b.at(towards_light(0.5, 0.5)), 1.0);
        // Behind the light, and the doors closed on each other: no panic, a factor in 0..1.
        assert_eq!(b.at(Vec3::NEG_Z), 1.0);
        let shut = BarnDoor { to_light: Mat4::IDENTITY, tan_half: 1.0, top: [1.0, 1.0, 0.0], right: [0.0, 0.0, 0.0], bottom: [0.0, 0.0, 0.0], left: [1.0, 1.0, 0.0] };
        assert_eq!(shut.at(towards_light(0.5, 0.5)), 0.0);
    }

    #[test]
    fn gobo_and_doors_with_bad_values() {
        let mut g = gobo(Slide { w: 4, h: 4, texels: vec![[1.0; 3]; 3] });
        g.tan_half = 0.0;
        assert_eq!(g.at(towards_light(0.5, 0.5)), Vec3::ONE);
        g.tan_half = f32::NAN;
        g.scale = Vec2::new(0.0, f32::NAN);
        g.offset = Vec2::splat(f32::INFINITY);
        g.density = f32::NAN;
        g.rotate = f32::NAN;
        assert!(g.at(towards_light(0.5, 0.5)).is_finite());
        g.tan_half = 1.0;
        // Fewer texels than the grid says: plain light, no panic.
        assert_eq!(g.at(towards_light(0.5, 0.5)), Vec3::ONE);
        let empty = gobo(Slide { w: 0, h: 0, texels: Vec::new() });
        assert!(empty.at(towards_light(0.5, 0.5)).is_finite());
        let d = BarnDoor { to_light: Mat4::from_scale(Vec3::ZERO), tan_half: f32::INFINITY, top: [f32::NAN, 2.0, -1.0], right: [f32::NAN; 3], bottom: [-5.0, 9.0, f32::INFINITY], left: [0.5, 0.5, f32::NAN] };
        let v = d.at(towards_light(0.5, 0.5));
        assert!((0.0..=1.0).contains(&v));
    }

    #[test]
    fn a_spot_through_a_gobo_and_doors() {
        let mut l = Light::new("spot", Shape::Spot { pos: Vec3::new(0.0, 0.0, 4.0), radius: 0.0, frame: Frame::from_n(Vec3::NEG_Z), cos_outer: 0.5, cos_inner: 0.6, dropoff: 0.0 }, Vec3::ONE);
        let to_light = Mat4::from_translation(Vec3::new(0.0, 0.0, 4.0)).inverse();
        l.filters.push(Filter::Gobo(Box::new(Gobo { to_light, ..gobo(Slide::plain(Vec3::new(1.0, 0.5, 0.0))) })));
        let le = l.sample(Vec3::ZERO, Vec3::Z, Vec2::ZERO).unwrap().le;
        assert!(le.x > 0.0 && (le.y / le.x - 0.5).abs() < 1e-4 && le.z == 0.0, "{le}");
        l.filters.push(Filter::BarnDoor(Box::new(BarnDoor { to_light, top: [0.6, 0.6, 0.0], ..open_doors() })));
        assert_eq!(l.sample(Vec3::ZERO, Vec3::Z, Vec2::ZERO).unwrap().le, Vec3::ZERO);
        // Lower down, below the flap's edge: lit.
        assert!(l.sample(Vec3::new(0.0, -2.0, 0.0), Vec3::Z, Vec2::ZERO).unwrap().le.x > 0.0);
    }

    #[test]
    fn a_light_multiplies_its_filters() {
        let mut l = Light::new("key", Shape::Point { pos: Vec3::new(0.0, 4.0, 0.0), radius: 0.0 }, Vec3::ONE);
        let open = l.sample(Vec3::ZERO, Vec3::Y, glam::Vec2::ZERO).unwrap().le;
        assert!(open.x > 0.0);
        l.filters.push(Filter::Decay { near: None, far: Some((1.0, 2.0)) });
        assert_eq!(l.sample(Vec3::ZERO, Vec3::Y, glam::Vec2::ZERO).unwrap().le, Vec3::ZERO);
    }
}
