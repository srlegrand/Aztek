//! Points (particles) drawn as spheres and as disks: where a ray meets them, how they shade, and what bad input does.

use std::sync::Arc;

use aztek_render::camera::Camera;
use aztek_render::geom::{sphere, CurveMode, Instance, MeshData};
use aztek_render::lights::{Light, Shape};
use aztek_render::scene::{Options, Scene};
use aztek_render::shader::{Input, Material, Standard};
use glam::{Mat4, Vec3, Vec4};

fn opts(w: u32, h: u32, aa: u32) -> Options {
    Options { width: w, height: h, aa_samples: aa, diffuse_samples: 2, specular_samples: 2, diffuse_depth: 16, specular_depth: 16, total_depth: 32, low_light_threshold: 0.0, indirect_clamp: 1e9, filter_width: 1.0, ..Default::default() }
}

fn white() -> Material {
    Material::Standard(Box::new(Standard { base: Input::c(1.0), base_color: Input::c(1.0), specular: Input::c(0.0), ..Default::default() }))
}

fn render(mut scene: Scene) -> Vec<Vec4> {
    scene.prepare();
    let (film, _) = aztek_render::render::render(Arc::new(scene), 2);
    let i = film.index_of("RGBA").unwrap();
    film.pixels(i)
}

fn mean(img: &[Vec4], w: u32, r2: i32) -> Vec3 {
    let (mut s, mut n) = (Vec3::ZERO, 0);
    for (i, p) in img.iter().enumerate() {
        let (x, y) = ((i as u32 % w) as i32 - w as i32 / 2, (i as u32 / w) as i32 - w as i32 / 2);
        if x * x + y * y < r2 {
            s += p.truncate();
            n += 1;
        }
    }
    s / n.max(1) as f32
}

/// One mesh at the origin, white, lit by a sun from the upper left and seen from +z.
fn lit(mesh: MeshData) -> Vec<Vec4> {
    let mut s = Scene::new(opts(48, 48, 4));
    s.camera = Camera::looking(Vec3::new(0.0, 0.0, 5.0), Vec3::ZERO, 40.0);
    s.geo.meshes.push(Arc::new(mesh));
    let m = s.add_material("white", white());
    s.geo.instances.push(Instance::new("thing", 0, Mat4::IDENTITY, vec![m]));
    s.lights.push(Light::new("sun", Shape::Distant { dir: Vec3::new(-1.0, 1.0, 1.0).normalize(), cos_half: 1.0 }, Vec3::splat(3.0)));
    render(s)
}

#[test]
fn a_point_sphere_is_hit_where_a_sphere_is() {
    let m = MeshData::particles("p", &[Vec3::new(0.0, 0.0, 0.0), Vec3::new(5.0, 0.0, 0.0)], &[1.0, 0.5], Vec::new(), CurveMode::Sphere);
    // Straight at the first: the front of the sphere, 4 away from z = 5.
    let (t, prim, _, _) = m.nearest(Vec3::new(0.0, 0.0, 5.0), Vec3::NEG_Z, 0.0, f32::MAX).expect("a hit");
    assert!((t - 4.0).abs() < 1e-4, "t {t}");
    assert_eq!(prim, 0);
    // Off to the side by less than its radius: deeper in, as on a sphere.
    let (t, _, _, _) = m.nearest(Vec3::new(0.6, 0.0, 5.0), Vec3::NEG_Z, 0.0, f32::MAX).expect("a hit");
    assert!((t - (5.0 - 0.8)).abs() < 1e-4, "t {t}");
    // The second, by its own radius.
    let (t, prim, _, _) = m.nearest(Vec3::new(5.0, 0.4, 5.0), Vec3::NEG_Z, 0.0, f32::MAX).expect("a hit");
    assert_eq!(prim, 1);
    assert!((t - (5.0 - 0.3)).abs() < 1e-4, "t {t}");
    // Past its radius: nothing.
    assert!(m.nearest(Vec3::new(5.0, 0.6, 5.0), Vec3::NEG_Z, 0.0, f32::MAX).is_none());
    // From inside, or with it behind: nothing, so a ray leaving its surface does not meet it again.
    assert!(m.nearest(Vec3::ZERO, Vec3::X, 0.0, 4.4).is_none());
    assert!(m.nearest(Vec3::new(0.0, 0.0, 5.0), Vec3::Z, 0.0, f32::MAX).is_none());
}

#[test]
fn a_point_disk_is_hit_at_its_middle_and_faces_the_ray() {
    let m = MeshData::particles("p", &[Vec3::ZERO], &[1.0], Vec::new(), CurveMode::Disk);
    let (t, _, _, _) = m.nearest(Vec3::new(0.9, 0.0, 5.0), Vec3::NEG_Z, 0.0, f32::MAX).expect("a hit");
    assert!((t - 5.0).abs() < 1e-4, "a disk is flat across the ray: t {t}");
    assert!(m.nearest(Vec3::new(1.1, 0.0, 5.0), Vec3::NEG_Z, 0.0, f32::MAX).is_none());
}

/// A point drawn as a sphere shades as a sphere made of triangles does, lit side and dark side.
#[test]
fn a_point_sphere_shades_as_a_mesh_sphere() {
    let a = lit(MeshData::particles("p", &[Vec3::ZERO], &[1.0], Vec::new(), CurveMode::Sphere));
    let b = lit(sphere(Vec3::ZERO, 1.0, 48, 96));
    for (name, x, y) in [("lit side", -6, -6), ("dark side", 6, 6), ("middle", 0, 0)] {
        let at = |img: &[Vec4]| {
            let mut s = Vec3::ZERO;
            for dy in -1..=1 {
                for dx in -1..=1 {
                    s += img[((24 + y + dy) * 48 + 24 + x + dx) as usize].truncate();
                }
            }
            s / 9.0
        };
        let (pa, pb) = (at(&a), at(&b));
        assert!((pa - pb).abs().max_element() < 0.06, "{name}: points {pa}, mesh {pb}");
    }
    assert!(mean(&a, 48, 30).x > 0.05);
}

/// A white sphere point in a white environment gives the environment back, as a white mesh sphere does.
#[test]
fn a_point_sphere_in_a_furnace() {
    let mut s = Scene::new(opts(32, 32, 4));
    s.camera = Camera::looking(Vec3::new(0.0, 0.0, 5.0), Vec3::ZERO, 50.0);
    s.geo.meshes.push(Arc::new(MeshData::particles("p", &[Vec3::ZERO], &[1.0], Vec::new(), CurveMode::Sphere)));
    let m = s.add_material("white", white());
    s.geo.instances.push(Instance::new("ball", 0, Mat4::IDENTITY, vec![m]));
    s.lights.push(Light::new("dome", Shape::Dome { to_local: Mat4::IDENTITY, image: None, dist: None, source: None }, Vec3::ONE));
    let c = mean(&render(s), 32, 36);
    assert!((c.x - 1.0).abs() < 0.03, "furnace: {c}");
}

/// Bad input renders, not panics: no points, a point with no radius, one at infinity or NaN, fewer radii than points.
#[test]
fn bad_points_render() {
    for (pts, rad) in [
        (vec![], vec![]),
        (vec![Vec3::ZERO], vec![0.0]),
        (vec![Vec3::new(f32::NAN, 0.0, 0.0), Vec3::new(f32::INFINITY, 1.0, 0.0)], vec![f32::NAN, 1.0]),
        (vec![Vec3::ZERO, Vec3::X, Vec3::Y], vec![0.3]),
        (vec![Vec3::ZERO; 3], vec![]),
    ] {
        let img = lit(MeshData::particles("p", &pts, &rad, Vec::new(), CurveMode::Sphere));
        assert!(img.iter().all(|p| p.is_finite()));
    }
    // Ten thousand points in one place and spread about.
    let many: Vec<Vec3> = (0..10_000).map(|i| Vec3::new((i % 100) as f32 * 0.02 - 1.0, (i / 100) as f32 * 0.02 - 1.0, 0.0)).collect();
    let img = lit(MeshData::particles("p", &many, &[0.015], Vec::new(), CurveMode::Disk));
    assert!(mean(&img, 48, 100).x > 0.05);
}
