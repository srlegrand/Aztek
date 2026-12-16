//! One light model: Harold's direct light on a white matte surface equals the viewport's lighting formula
//! (`lights::viewport_diffuse`, which the viewport's shader mirrors) for every light type, decay rate and setting.
//! Lights with a surface are compared far enough away that one point of them stands for all of it, as the viewport takes
//! it; closer in, the soft light is what only the renderer has.

use std::sync::Arc;

use aztek_render::bsdf::{Bsdf, Category};
use aztek_render::geom::{quad, Instance, SurfacePoint};
use aztek_render::integrator::Tracer;
use aztek_render::math::Sampler;
use aztek_render::scene::{Options, Scene};
use aztek_scene::harold::lights::viewport_light;
use aztek_scene::lights::{scene_light, viewport_diffuse};
use aztek_scene::Session;
use glam::{DVec3, Mat4, Vec2, Vec3};
use serde_json::{json, Value};

fn run(s: &mut Session, name: &str, call: Value) -> Value {
    s.run(name, call).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn set(s: &mut Session, plug: &str, v: Value) {
    let mut args = vec![json!(plug)];
    match v {
        Value::Array(a) => args.extend(a),
        other => args.push(other),
    }
    run(s, "setAttr", json!({ "args": args }));
}

fn session() -> Session {
    let mut s = Session::new();
    aztek_scene::cameras::make_defaults(&mut s.graph);
    s
}

/// Points around the origin and normals turned various ways: what is compared.
fn probes() -> Vec<(DVec3, DVec3)> {
    let mut out = Vec::new();
    for (k, p) in [DVec3::new(0.0, 0.0, 0.0), DVec3::new(1.5, -0.5, 0.7), DVec3::new(-2.0, 0.3, -1.0), DVec3::new(0.4, 1.2, 2.5), DVec3::new(-0.8, -1.7, 0.2)].iter().enumerate() {
        for n in [DVec3::Y, DVec3::new(0.3, 0.8, -0.5), DVec3::new(-0.6, 0.2, 0.77), DVec3::new(0.1, -0.2, 1.0), DVec3::new(0.9, 0.4, 0.1)] {
            out.push((*p + DVec3::splat(k as f64 * 0.01), n.normalize()));
        }
    }
    out
}

/// Harold's direct light from one light on a white matte surface at p with normal n, averaged over samples.
fn harold_at(scene: &Scene, p: DVec3, n: DVec3, samples: u32) -> Vec3 {
    let t = Tracer::new(scene);
    let (pf, nf) = (p.as_vec3(), n.as_vec3());
    let sp = SurfacePoint { p: pf, ng: nf, n: nf, uv: Vec2::ZERO, dpdu: Vec3::X, dpdv: Vec3::Z, tangent: glam::Vec4::ZERO, front: true, uv_density: 1.0, inst: 0, prim: 0, shader: 0, curve_h: None };
    let b = Bsdf::lambert(Vec3::ONE, nf, nf);
    let mut sum = Vec3::ZERO;
    for k in 0..samples {
        let mut sampler = Sampler::new(7, 11, k, 3);
        let mut groups = [Vec3::ZERO; aztek_render::integrator::MAX_GROUPS];
        // No BSDF samples are taken here, so the light's own carry full weight: cont is empty.
        let d = t.direct(&sp, &b, nf, Category::Diffuse.bit(), 0, &[1.0; 6], false, 0, 0.5, &mut sampler, &mut groups);
        sum += d[0];
    }
    sum / samples as f32
}

/// Compares the renderer and the viewport for the light shape `shape` in the session, at every probe.
fn compare(s: &mut Session, shape: &str, samples: u32, tol: f32, label: &str) {
    let id = s.graph.find(shape).unwrap().unwrap();
    s.graph.evaluate();
    let sl = scene_light(&mut s.graph, id).unwrap();
    let mut scene = Scene::new(Options { low_light_threshold: 0.0, ..Default::default() });
    // Something to hit far off, for the shadow rays' hierarchy; nothing in the way.
    scene.geo.meshes.push(Arc::new(quad(Vec3::new(1e5, 1e5, 1e5), Vec3::new(1e5 + 1.0, 1e5, 1e5), Vec3::new(1e5 + 1.0, 1e5 + 1.0, 1e5), Vec3::new(1e5, 1e5 + 1.0, 1e5))));
    scene.geo.instances.push(Instance::new("far", 0, Mat4::IDENTITY, vec![0]));
    scene.lights.push(viewport_light(&sl, "light", 0.0, 0.0, 0.0));
    scene.prepare();
    let mut worst = 0.0f32;
    for (p, n) in probes() {
        let want = viewport_diffuse(&sl, p, n).as_vec3();
        let got = harold_at(&scene, p, n, samples);
        let scale = want.max_element().max(1e-3);
        let err = (got - want).abs().max_element() / scale;
        worst = worst.max(err);
        assert!(err <= tol, "{label}: at {p} n {n}: renderer {got}, viewport {want}");
    }
    eprintln!("{label}: worst relative difference {worst:.5}");
}

#[test]
fn point_and_spot_lights_every_decay_rate() {
    for rate in 0..4 {
        let mut s = session();
        run(&mut s, "pointLight", json!({"name": "pt", "intensity": 3.0, "rgb": [1.0, 0.5, 0.25], "position": [0.5, 4.0, 1.0]}));
        set(&mut s, "ptShape.decayRate", json!(rate));
        compare(&mut s, "ptShape", 1, 1e-3, &format!("point, decay {rate}"));
        let mut s = session();
        run(&mut s, "spotLight", json!({"name": "sp", "intensity": 2.0, "rgb": [0.2, 1.0, 0.3], "coneAngle": 70.0}));
        set(&mut s, "spShape.decayRate", json!(rate));
        set(&mut s, "spShape.penumbraAngle", json!(10.0));
        set(&mut s, "spShape.dropoff", json!(2.0));
        run(&mut s, "move", json!({"args": [0.0, 5.0, 1.0, "sp"], "absolute": true}));
        run(&mut s, "rotate", json!({"args": [-80.0, 0.0, 0.0, "sp"], "absolute": true}));
        compare(&mut s, "spShape", 1, 1e-3, &format!("spot, decay {rate}"));
        // A negative penumbra narrows the edge inside the cone.
        set(&mut s, "spShape.penumbraAngle", json!(-15.0));
        compare(&mut s, "spShape", 1, 1e-3, &format!("spot, inner penumbra, decay {rate}"));
    }
}

#[test]
fn directional_and_ambient_lights() {
    let mut s = session();
    run(&mut s, "directionalLight", json!({"name": "sun", "intensity": 0.7, "rgb": [1.0, 0.95, 0.85]}));
    run(&mut s, "rotate", json!({"args": [-50.0, -30.0, 0.0, "sun"], "absolute": true}));
    compare(&mut s, "sunShape", 1, 1e-3, "directional");
    for shade in [0.0, 0.45, 1.0] {
        let mut s = session();
        run(&mut s, "ambientLight", json!({"name": "fill", "intensity": 0.6}));
        run(&mut s, "move", json!({"args": [2.0, 6.0, 1.0, "fill"], "absolute": true}));
        set(&mut s, "fillShape.ambientShade", json!(shade));
        // All round is sampled: a few thousand samples and a looser bound.
        compare(&mut s, "fillShape", 4096, 0.03, &format!("ambient, shade {shade}"));
    }
}

#[test]
fn emit_diffuse_off_takes_nothing() {
    let mut s = session();
    run(&mut s, "pointLight", json!({"name": "pt", "position": [0.0, 3.0, 0.0]}));
    set(&mut s, "ptShape.emitDiffuse", json!(false));
    compare(&mut s, "ptShape", 1, 1e-3, "point, emitDiffuse off");
}

#[test]
fn area_lights_far_off_every_decay_rate() {
    for rate in 0..4 {
        for normalize in [true, false] {
            let mut s = session();
            run(&mut s, "shadingNode", json!({"args": ["areaLight"], "asLight": true}));
            set(&mut s, "areaLightShape1.decayRate", json!(rate));
            set(&mut s, "areaLightShape1.normalize", json!(normalize));
            set(&mut s, "areaLightShape1.intensity", json!(50.0));
            // Small and far: the viewport lights from the rectangle's nearest point, the renderer from all of it; 200 units
            // off they agree to a fraction of a percent. Closer, the difference is the soft light only a renderer has.
            run(&mut s, "move", json!({"args": [0.0, 200.0, 0.0, "areaLight1"], "absolute": true}));
            run(&mut s, "rotate", json!({"args": [-90.0, 0.0, 0.0, "areaLight1"], "absolute": true}));
            run(&mut s, "scale", json!({"args": [0.2, 0.3, 1.0, "areaLight1"], "absolute": true}));
            compare(&mut s, "areaLightShape1", 64, 0.01, &format!("area, decay {rate}, normalize {normalize}"));
        }
    }
}

#[test]
fn volume_lights_every_shape_and_direction() {
    for shape in 0..4 {
        for dir in 0..3 {
            for ambient in [false, true] {
                let mut s = session();
                run(&mut s, "shadingNode", json!({"args": ["volumeLight"], "asLight": true}));
                set(&mut s, "volumeLightShape1.lightShape", json!(shape));
                set(&mut s, "volumeLightShape1.volumeLightDir", json!(dir));
                set(&mut s, "volumeLightShape1.emitAmbient", json!(ambient));
                set(&mut s, "volumeLightShape1.intensity", json!(2.0));
                run(&mut s, "move", json!({"args": [0.3, 1.0, 0.2, "volumeLight1"], "absolute": true}));
                run(&mut s, "scale", json!({"args": [4.0, 3.0, 5.0, "volumeLight1"], "absolute": true}));
                let samples = if ambient { 4096 } else { 1 };
                let tol = if ambient { 0.03 } else { 1e-3 };
                compare(&mut s, "volumeLightShape1", samples, tol, &format!("volume, shape {shape}, direction {dir}, ambient {ambient}"));
            }
        }
    }
}

fn connect(s: &mut Session, from: &str, to: &str) {
    run(s, "connectAttr", json!({"args": [from, to], "nextAvailable": true}));
}

fn filter(s: &mut Session, ty: &str, light: &str) -> String {
    let node = run(s, "createNode", json!({"args": [ty]})).as_str().unwrap().to_string();
    connect(s, &format!("{node}.message"), &format!("{light}.aiFilters"));
    node
}

/// A blocker as a transform over its shape: moved, turned and scaled.
fn blocker(s: &mut Session, light: &str, at: [f64; 3], rot: [f64; 3], scale: [f64; 3]) -> String {
    let shape = filter(s, "aiLightBlocker", light);
    let tr = run(s, "listRelatives", json!({"args": [shape.clone()], "parent": true}))[0].as_str().unwrap().to_string();
    run(s, "move", json!({"args": [at[0], at[1], at[2], tr.clone()], "absolute": true}));
    run(s, "rotate", json!({"args": [rot[0], rot[1], rot[2], tr.clone()], "absolute": true}));
    run(s, "scale", json!({"args": [scale[0], scale[1], scale[2], tr.clone()], "absolute": true}));
    set(s, &format!("{shape}.density"), json!(1.0));
    shape
}

/// The viewport's lighting reads a light's blockers, decays and barn doors as Harold does, and lights by them.
#[test]
fn filtered_lights() {
    // A point light half cut off by a soft, rounded, tinted box blocker.
    let mut s = session();
    run(&mut s, "pointLight", json!({"name": "pt", "intensity": 3.0, "position": [0.0, 4.0, 0.5]}));
    let b = blocker(&mut s, "ptShape", [0.7, 2.6, 0.3], [10.0, 20.0, 0.0], [2.0, 0.4, 3.0]);
    set(&mut s, &format!("{b}.widthEdge"), json!(0.4));
    set(&mut s, &format!("{b}.roundness"), json!(0.5));
    run(&mut s, "setAttr", json!({"args": [format!("{b}.shader"), 0.3, 0.1, 0.0], "type": "double3"}));
    s.graph.evaluate();
    let id = s.graph.find("ptShape").unwrap().unwrap();
    assert_eq!(scene_light(&mut s.graph, id).unwrap().filters.len(), 1);
    compare(&mut s, "ptShape", 1, 1e-3, "point, box blocker");
    // A sphere, a cylinder and a plane blocker, ramped along an axis.
    for (shape, label) in [(1, "sphere"), (2, "plane"), (3, "cylinder")] {
        set(&mut s, &format!("{b}.geometryType"), json!(shape));
        set(&mut s, &format!("{b}.ramp"), json!(0.6));
        set(&mut s, &format!("{b}.axis"), json!(1));
        compare(&mut s, "ptShape", 1, 1e-3, &format!("point, {label} blocker"));
    }

    // A spot faded in near and out far by a decay filter, then cut by barn doors.
    let mut s = session();
    run(&mut s, "spotLight", json!({"name": "sp", "intensity": 4.0, "coneAngle": 80.0}));
    run(&mut s, "move", json!({"args": [0.3, 4.0, 1.0, "sp"], "absolute": true}));
    run(&mut s, "rotate", json!({"args": [-85.0, 5.0, 0.0, "sp"], "absolute": true}));
    let d = filter(&mut s, "aiLightDecay", "spShape");
    for (a, v) in [("useNearAtten", 1.0), ("nearStart", 3.0), ("nearEnd", 4.5), ("useFarAtten", 1.0), ("farStart", 5.0), ("farEnd", 7.0)] {
        set(&mut s, &format!("{d}.{a}"), json!(v));
    }
    compare(&mut s, "spShape", 1, 1e-3, "spot, decay filter");
    let bd = filter(&mut s, "aiBarndoor", "spShape");
    for (a, v) in [("barndoorTopLeft", 0.3), ("barndoorTopRight", 0.45), ("barndoorTopEdge", 0.1), ("barndoorLeftTop", 0.2), ("barndoorLeftBottom", 0.35), ("barndoorRightTop", 0.8), ("barndoorBottomRight", 0.7), ("barndoorBottomEdge", 0.2)] {
        set(&mut s, &format!("{bd}.{a}"), json!(v));
    }
    s.graph.evaluate();
    let id = s.graph.find("spShape").unwrap().unwrap();
    assert_eq!(scene_light(&mut s.graph, id).unwrap().filters.len(), 2);
    compare(&mut s, "spShape", 1, 1e-3, "spot, decay and barn doors");

    // A directional light under a plane blocker: no distance, so its way is cut far out, and the decay leaves it be.
    let mut s = session();
    run(&mut s, "directionalLight", json!({"name": "sun", "intensity": 0.9}));
    run(&mut s, "rotate", json!({"args": [-60.0, 20.0, 0.0, "sun"], "absolute": true}));
    let b = blocker(&mut s, "sunShape", [0.0, 3.0, 0.0], [90.0, 0.0, 0.0], [3.0, 3.0, 1.0]);
    set(&mut s, &format!("{b}.geometryType"), json!(2));
    set(&mut s, &format!("{b}.heightEdge"), json!(0.5));
    let d = filter(&mut s, "aiLightDecay", "sunShape");
    set(&mut s, &format!("{d}.useFarAtten"), json!(1.0));
    compare(&mut s, "sunShape", 1, 1e-3, "directional, plane blocker");
}

/// A gobo's slide in the viewport's lighting: a plain colour, then a checker through the slide's network, turned,
/// scaled, moved, wrapped each way and met with the light by each mode, beside barn doors.
#[test]
fn gobo_lights() {
    let mut s = session();
    run(&mut s, "spotLight", json!({"name": "sp", "intensity": 4.0, "coneAngle": 90.0}));
    run(&mut s, "move", json!({"args": [0.3, 4.0, 1.0, "sp"], "absolute": true}));
    run(&mut s, "rotate", json!({"args": [-85.0, 5.0, 0.0, "sp"], "absolute": true}));
    let g = filter(&mut s, "aiGobo", "spShape");
    set(&mut s, &format!("{g}.slidemap"), json!([0.9, 0.5, 0.2]));
    s.graph.evaluate();
    let id = s.graph.find("spShape").unwrap().unwrap();
    assert_eq!(scene_light(&mut s.graph, id).unwrap().filters.len(), 1);
    compare(&mut s, "spShape", 1, 1e-3, "spot, plain gobo");
    let checker = run(&mut s, "shadingNode", json!({"args": ["checker"], "asTexture": true})).as_str().unwrap().to_string();
    run(&mut s, "setAttr", json!({"args": [format!("{checker}.color1"), 1.0, 0.9, 0.3], "type": "double3"}));
    run(&mut s, "setAttr", json!({"args": [format!("{checker}.color2"), 0.05, 0.1, 0.4], "type": "double3"}));
    run(&mut s, "connectAttr", json!({"args": [format!("{checker}.outColor"), format!("{g}.slidemap")]}));
    for (a, v) in [("rotate", json!(25.0)), ("scaleS", json!(2.0)), ("scaleT", json!(1.5)), ("offset", json!([0.1, -0.2]))] {
        set(&mut s, &format!("{g}.{a}"), v);
    }
    for mode in 0..5 {
        for wrap in 0..4 {
            set(&mut s, &format!("{g}.filterMode"), json!(mode));
            set(&mut s, &format!("{g}.wrapS"), json!(wrap));
            set(&mut s, &format!("{g}.wrapT"), json!((wrap + 1) % 4));
            set(&mut s, &format!("{g}.density"), json!(0.2 * mode as f64));
            compare(&mut s, "spShape", 1, 1e-3, &format!("spot, checker gobo, mode {mode}, wrap {wrap}"));
        }
    }
    let bd = filter(&mut s, "aiBarndoor", "spShape");
    set(&mut s, &format!("{bd}.barndoorTopLeft"), json!(0.3));
    s.graph.evaluate();
    assert_eq!(scene_light(&mut s.graph, id).unwrap().filters.len(), 2);
    compare(&mut s, "spShape", 1, 1e-3, "spot, checker gobo and barn doors");
}

/// The view bakes a slide once: moving the light or the camera, or turning the gobo, takes the same slide again; a
/// change upstream of slidemap bakes a new one.
#[test]
fn the_views_slide_is_baked_once() {
    use aztek_scene::harold::lights::view_slide;
    let mut s = session();
    run(&mut s, "spotLight", json!({"name": "sp"}));
    let g = filter(&mut s, "aiGobo", "spShape");
    let noise = run(&mut s, "shadingNode", json!({"args": ["noise"], "asTexture": true})).as_str().unwrap().to_string();
    run(&mut s, "connectAttr", json!({"args": [format!("{noise}.outColor"), format!("{g}.slidemap")]}));
    s.graph.evaluate();
    let gid = s.graph.find(&g).unwrap().unwrap();
    let first = view_slide(&mut s.graph, gid, None, None);
    assert_eq!((first.w, first.h, first.texels.len()), (256, 256, 256 * 256));
    run(&mut s, "move", json!({"args": [1.0, 2.0, 3.0, "sp"], "absolute": true}));
    set(&mut s, &format!("{g}.rotate"), json!(40.0));
    s.graph.evaluate();
    assert!(Arc::ptr_eq(&first, &view_slide(&mut s.graph, gid, None, None)), "moving the light or turning the gobo baked again");
    set(&mut s, &format!("{noise}.frequency"), json!(30.0));
    s.graph.evaluate();
    let second = view_slide(&mut s.graph, gid, None, None);
    assert!(!Arc::ptr_eq(&first, &second));
    assert_ne!(first.texels, second.texels);
    // Disconnected: the slide is slidemap's colour again.
    run(&mut s, "disconnectAttr", json!({"args": [format!("{noise}.outColor"), format!("{g}.slidemap")]}));
    set(&mut s, &format!("{g}.slidemap"), json!([0.25, 0.5, 0.75]));
    let plain = view_slide(&mut s.graph, gid, None, None);
    assert_eq!((plain.w, plain.h), (1, 1));
    assert_eq!(plain.texels[0], [0.25, 0.5, 0.75]);
}

/// What the viewport cannot take, or a filter that means nothing on that light, is passed over without a word: a gobo
/// and barn doors on a point light, and a node that is not a filter.
#[test]
fn filters_the_view_passes_over() {
    let mut s = session();
    run(&mut s, "pointLight", json!({"name": "pt", "position": [0.0, 3.0, 0.0]}));
    filter(&mut s, "aiBarndoor", "ptShape");
    filter(&mut s, "aiGobo", "ptShape");
    filter(&mut s, "lambert", "ptShape");
    s.graph.evaluate();
    let id = s.graph.find("ptShape").unwrap().unwrap();
    assert!(scene_light(&mut s.graph, id).unwrap().filters.is_empty());
    // Nothing on the light at all.
    let mut s = session();
    run(&mut s, "spotLight", json!({"name": "sp"}));
    s.graph.evaluate();
    let id = s.graph.find("spShape").unwrap().unwrap();
    assert!(scene_light(&mut s.graph, id).unwrap().filters.is_empty());
}
