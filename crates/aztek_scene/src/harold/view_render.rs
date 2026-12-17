//! Harold in a viewport: a progressive render through the view's own camera at the view's own size, which the view
//! shows in place of its own drawing of the surfaces (the Renderer menu's Harold).
//!
//! Each view keeps one of these. Every frame the view asks for it with what it looks through; the render starts again
//! when the scene, the frame, the camera or the size changed, and otherwise goes on refining. The render runs on
//! Harold's own threads, so the view never waits for it: what the view gets is the picture as far as it has got.
//!
//! What goes wrong becomes a message, never the end of the program: a scene that cannot be translated, a picture
//! larger than the memory that is free, a render whose thread failed. A failure is said once, and the same request is
//! not tried again until something changes.

use std::sync::Arc;

use aztek_render::render::{JobOptions, Render, Status};
use glam::DMat4;

use super::swatch::Picture;
use super::{Request, Translator};
use crate::session::Session;

/// What a view looks through: its camera to world (looking down its -z, y up), its horizontal field of view in
/// degrees, and whether it is orthographic and how wide.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewCamera {
    pub to_world: DMat4,
    pub hfov: f64,
    pub orthographic: bool,
    pub ortho_width: f64,
}

/// What a render was started from. Another key starts it again.
#[derive(Clone, Debug, PartialEq)]
struct Key {
    version: u64,
    time: u64,
    camera_node: String,
    camera: [u64; 19],
    width: u32,
    height: u32,
}

fn key(s: &Session, camera_node: &str, cam: Option<&ViewCamera>, width: u32, height: u32) -> Key {
    // Through a camera node as it is, its place and lens are in the scene's version.
    let mut c = [0u64; 19];
    if let Some(cam) = cam {
        for (i, v) in cam.to_world.to_cols_array().iter().enumerate() {
            c[i] = v.to_bits();
        }
        c[16] = cam.hfov.to_bits();
        c[17] = cam.orthographic as u64;
        c[18] = cam.ortho_width.to_bits();
    }
    Key { version: s.graph.version(), time: s.graph.time().to_bits(), camera_node: camera_node.to_string(), camera: c, width, height }
}

/// Bytes a render of this size holds per pixel, for the check against free memory: each image of the film (the
/// beauty, its AOVs and the sums and weights behind them) in 32 bit floats, the coarse preview, and the picture handed
/// to the view and its copy on the way.
fn bytes_per_pixel(aovs: usize) -> u64 {
    (aovs as u64 + 2) * 32 + 16 + 8
}

/// Harold's render for one view.
#[derive(Default)]
pub struct ViewRender {
    translator: Translator,
    job: Option<Render>,
    /// What the running render (or the last failure) was started from.
    key: Option<Key>,
    /// Why the last start failed, kept so the same request is not tried again every frame.
    failed: Option<String>,
    /// The passes of the picture last handed out, and whether it was the preview, so an unchanged render hands out
    /// nothing.
    shown: Option<(u32, bool, u64)>,
    /// Counts renders started, so a picture's key changes with each.
    started: u64,
    /// A render's own failure, said once.
    told_failure: bool,
}

impl ViewRender {
    /// Starts the render again when what it looks at changed. `Ok(true)` when a render was started, `Ok(false)` when
    /// the running one goes on (or the same request failed before and was said then), `Err` with the reason when a
    /// start failed, once per request.
    pub fn update(&mut self, s: &mut Session, camera_node: &str, cam: &ViewCamera, width: u32, height: u32) -> Result<bool, String> {
        self.update_with(s, camera_node, Some(cam), width, height)
    }

    /// As `update`, through a camera node as it stands in the scene (its own place, lens and film fit), as a render
    /// through it is: the Lighting context's preview.
    pub fn update_through_camera(&mut self, s: &mut Session, camera_node: &str, width: u32, height: u32) -> Result<bool, String> {
        self.update_with(s, camera_node, None, width, height)
    }

    fn update_with(&mut self, s: &mut Session, camera_node: &str, cam: Option<&ViewCamera>, width: u32, height: u32) -> Result<bool, String> {
        let (width, height) = (width.max(1), height.max(1));
        let k = key(s, camera_node, cam, width, height);
        if self.key.as_ref() == Some(&k) {
            return Ok(false);
        }
        self.stop();
        self.failed = None;
        self.told_failure = false;
        let started = self.start(s, camera_node, cam, width, height);
        // Taken after: translating evaluates the scene, which may move its version, and that is not a change to
        // start again for.
        self.key = Some(key(s, camera_node, cam, width, height));
        match started {
            Ok(()) => Ok(true),
            Err(e) => {
                self.failed = Some(e.clone());
                Err(e)
            }
        }
    }

    fn start(&mut self, s: &mut Session, camera_node: &str, cam: Option<&ViewCamera>, width: u32, height: u32) -> Result<(), String> {
        // Through the view's camera when it is one, for its depth of field and the rest of its lens; a view through a
        // light renders through the scene's camera, moved to where the view is.
        let through = super::find_camera(&s.graph, Some(camera_node)).map(|_| camera_node.to_string());
        if cam.is_none() && through.is_none() {
            return Err(format!("{camera_node} is not a camera"));
        }
        let req = Request { camera: through, width: Some(width), height: Some(height), interactive: true, ..Default::default() };
        let mut tr = std::mem::take(&mut self.translator);
        let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| super::translate(s, &mut tr, &req)));
        self.translator = tr;
        let (mut scene, _) = match made {
            Ok(r) => r?,
            Err(_) => {
                // A translation that failed half way may have left its caches wrong: start them afresh.
                self.translator = Translator::default();
                return Err("Harold could not translate the scene".into());
            }
        };
        let wanted = width as u64 * height as u64 * bytes_per_pixel(scene.options.aovs.len());
        if let Some(free) = crate::mesh_budget::free_memory() {
            if wanted > free {
                return Err(format!("Harold needs {} MB for a {width} by {height} picture and {} MB is free", wanted / 1_048_576, free / 1_048_576));
            }
        }
        if let Some(cam) = cam {
            let c = &mut scene.camera;
            // The view's own eye, without scale, as the camera node's is read.
            let (_, r, t) = cam.to_world.to_scale_rotation_translation();
            c.xforms = vec![glam::Mat4::from_rotation_translation(r.as_quat(), t.as_vec3())];
            c.orthographic = cam.orthographic;
            c.ortho_width = cam.ortho_width.max(1e-6) as f32;
            // The view's field of view across its width, through the camera's film back.
            c.film_fit = aztek_render::camera::FilmFit::Horizontal;
            c.film_offset = glam::Vec2::ZERO;
            c.lens_squeeze = 1.0;
            let half = (cam.hfov.clamp(1e-3, 179.0).to_radians() * 0.5).tan();
            c.focal_mm = (c.h_aperture as f64 * 25.4 * 0.5 / half) as f32;
        }
        let threads = scene.options.threads;
        self.started += 1;
        self.shown = None;
        self.job = Some(Render::start(Arc::new(scene), JobOptions { preview: true, threads }));
        Ok(())
    }

    /// Stops the render, as the view goes back to another renderer or closes.
    pub fn stop(&mut self) {
        if let Some(mut j) = self.job.take() {
            j.cancel();
        }
        self.key = None;
        self.shown = None;
    }

    /// The render's status, when there is one.
    pub fn status(&self) -> Option<Status> {
        self.job.as_ref().map(Render::status)
    }

    /// Why the last start failed, if it did.
    pub fn failure(&self) -> Option<&str> {
        self.failed.as_deref()
    }

    /// When the render itself failed (its thread stopped on an error), the reason, once.
    pub fn take_render_failure(&mut self) -> Option<String> {
        if self.told_failure {
            return None;
        }
        let why = self.status()?.failed?;
        self.told_failure = true;
        Some(why)
    }

    /// The picture as far as the render has got, through the scene's view transform as the Render View shows it, 8
    /// bit sRGB encoded, top row first; `None` when there is nothing new since the last one handed out. `view_id`
    /// tells the views apart in the picture's key.
    pub fn picture(&mut self, view_id: u64) -> Option<Picture> {
        let job = self.job.as_ref()?;
        let st = job.status();
        let now = (st.pass, st.preview, self.started);
        if self.shown == Some(now) {
            return None;
        }
        let (w, h, px) = job.image("RGBA")?;
        self.shown = Some(now);
        let rgba = aztek_render::output::view_rgba8(&px, 0.0, 1.0);
        let n = (rgba.len() / 4).max(1) as f32;
        let mut mean = [0.0f32; 3];
        for p in &px {
            mean[0] += p.x / n;
            mean[1] += p.y / n;
            mean[2] += p.z / n;
        }
        Some(Picture { key: format!("swatch:harold-view-{view_id}:{}-{}-{}", self.started, st.pass, st.preview as u8), width: w, height: h, rgba, mean })
    }
}
