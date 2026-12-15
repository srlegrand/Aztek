//! `azUsdOut`: a USD export of the scene as an output of the Compute context. Aztek's own.
//!
//! The node holds what the reference's USD exporter is asked: the objects (wired, named, or none for the whole scene),
//! the file, and the exporter's options as attributes of the same names (`exportUVs`, `exportSkels`,
//! `mergeTransformAndShape` and the rest). Anything the attributes do not hold goes in `options`, written as the
//! export dialog writes them (`name=value;name=value`), and wins over the attributes. `animation` off writes one
//! static sample at the current time; on, the node's frames, into the one file. In a job it is one task.
//!
//! The file is written beside its place under another name and moved there once whole, so a failed or stopped export
//! never leaves half a file where the old one was.

use crate::pipeline::{self, float, full_path, int, number_text, project_rule_dir, short, string, text, wired, Frames};
use aztek_ops::{fail, CmdResult, CommandError};
use aztek_scene::attr_defs::{bool_attr, enum_attr};
use aztek_scene::graph::Graph;
use aztek_scene::plug::{flags, AttrDef, NodeId};
use aztek_scene::session::Session;
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

pub const FORMATS: &[&str] = &["usdc", "usda"];
pub const SKELS: &[&str] = &["none", "auto", "explicit"];
pub const SCHEMES: &[&str] = &["catmullClark", "none", "loop", "bilinear"];
pub const ROOT_TYPES: &[&str] = &["scope", "xform"];
pub const TEXTURES: &[&str] = &["automatic", "absolute", "relative"];
pub const UP_AXES: &[&str] = &["mayaPrefs", "y", "z"];

/// The exporter's switches the node holds, with the exporter's own defaults: name, short name, default, doc.
const SWITCHES: &[(&str, &str, bool, &str)] = &[
    ("exportUVs", "euv", true, "UV sets as st primvars."),
    ("exportColorSets", "ecs", true, "Colour sets as primvars."),
    ("exportDisplayColor", "edc", false, "The material's colour as primvars:displayColor."),
    ("exportVisibility", "evi", true, "Visibility, animated or not."),
    ("exportInstances", "ein", true, "Instanced shapes as USD instances."),
    ("exportBlendShapes", "ebs", false, "Blend shapes as BlendShape prims."),
    ("exportMaterials", "emt", true, "Materials. Off, no material is written (shadingMode none)."),
    ("exportAssignedMaterials", "eam", true, "Only materials something uses."),
    ("mergeTransformAndShape", "mts", true, "A transform and its one shape become one prim."),
    ("stripNamespaces", "sns", false, "Drop namespaces from prim names."),
    ("eulerFilter", "efl", false, "Keep animated rotations from jumping by whole turns."),
    ("worldspace", "wsp", false, "Root prims take their world matrix."),
    ("defaultCameras", "dcm", false, "Include persp, top, front and side."),
    ("includeEmptyTransforms", "iet", true, "Keep transforms with nothing below them."),
    ("preserveUVSetNames", "puv", false, "Keep UV set names rather than st1, st2."),
    ("exportStagesAsRefs", "sar", true, "USD stages in the scene as references to their files."),
    ("flatten", "flt", false, "Aztek's: the stage written composed into one layer, references and payloads resolved into it."),
];

/// The exporter's choices the node holds: name, short name, choices, doc.
const CHOICES: &[(&str, &str, &[&str], &str)] = &[
    ("defaultUSDFormat", "duf", FORMATS, "The encoding of a .usd file: usdc (binary) or usda (text). A .usda or .usdc file is written as its ending says."),
    ("exportSkels", "esk", SKELS, "Skeletons as Skeleton prims: none, auto (every one), explicit (the ones bound)."),
    ("exportSkin", "esn", SKELS, "Skin clusters through UsdSkel: none, auto, explicit."),
    ("defaultMeshScheme", "dms", SCHEMES, "The subdivision scheme of meshes that say nothing."),
    ("rootPrimType", "rpt", ROOT_TYPES, "The type of rootPrim: Scope or Xform."),
    ("exportRelativeTextures", "rtx", TEXTURES, "Texture paths: automatic, absolute, or relative to the file."),
    ("upAxis", "upa", UP_AXES, "The up axis written: the preferences', Y or Z."),
];

/// The exporter's texts the node holds: name, short name, default, doc.
const TEXTS: &[(&str, &str, &str, &str)] = &[
    ("materialsScopeName", "msn", "Looks", "The scope materials go under."),
    ("rootPrim", "rpm", "", "A prim everything is written under. Empty: none."),
    ("defaultPrim", "dpr", "", "The layer's default prim. Empty: the exporter's choice."),
    ("kind", "knd", "", "The kind root prims take. Empty: none."),
];

/// Names the options string may not set: the node's own `file` says where it goes, and what is exported is the
/// node's `objects`, `objectNames` or the whole scene.
const NOT_IN_OPTIONS: &[&str] = &["file", "selection"];

/// The node's own attributes; the frame range's and `after` are added by the caller, as for every output.
pub(crate) fn attrs() -> Vec<AttrDef> {
    let mut out = vec![
        pipeline::wires_in("objects", "obj", "The objects exported, each with what is below it: wire each one's message here. None wired, objectNames is used."),
        text("objectNames", "on", "", "Names of the objects exported, space separated, when none is wired in. Empty and none wired: the whole scene."),
        AttrDef {
            flags: flags::INPUT | flags::STORABLE | flags::FILE | flags::FILE_WRITTEN,
            ..text("file", "f", "", "The file written: .usd, .usda, .usdc or .usdz. A full path is used as written; a name or a relative path goes under the folder the project's scene rule names; empty is <node>.usd there.")
        },
        short(bool_attr("animation", false, "Write the frames of the range, into one file. Off: one static sample at the current time."), "anm"),
    ];
    for (name, sn, choices, doc) in CHOICES {
        out.push(short(enum_attr(name, choices, 0, doc), sn));
    }
    for (name, sn, d, doc) in SWITCHES {
        out.push(short(bool_attr(name, *d, doc), sn));
    }
    for (name, sn, d, doc) in TEXTS {
        out.push(text(name, sn, d, doc));
    }
    out.push(AttrDef { min_value: Some(0.0), ..pipeline::number("metersPerUnit", "mpu", 0.0, "metersPerUnit written. 0: the scene's unit (0.01 for centimetres).") });
    out.push(text(
        "options",
        "opt",
        "",
        "More of the exporter's options, as the export dialog writes them: name=value separated by ; (filterTypes=[nurbsCurve];frameSample=[0,0.5]). They win over the attributes. file and selection are the node's own.",
    ));
    out
}

/// The file the node writes. A full path is used as written; a name or a relative path goes under the folder of the
/// project's `scene` rule, where the reference's export dialog starts; empty is `<node>.usd` there.
pub(crate) fn usd_file(s: &mut Session, id: NodeId) -> PathBuf {
    let file = string(&s.graph, id, "file").trim().to_string();
    if full_path(&file) {
        return PathBuf::from(file);
    }
    let dir = project_rule_dir(s, "scene", "scenes");
    if file.is_empty() {
        let leaf = s.graph.node(id).map(|n| n.name().to_string()).unwrap_or_default();
        dir.join(format!("{leaf}.usd"))
    } else {
        dir.join(file)
    }
}

/// Whether the node writes frames, not one static sample.
pub(crate) fn animated(g: &Graph, id: NodeId) -> bool {
    int(g, id, "animation") != 0
}

/// The exporter's call the node makes, all but `file`: its attributes, then its options string over them. Gives the
/// names in the options string the exporter does not know, which are left out.
pub(crate) fn call(s: &Session, id: NodeId, roots: &[String], frames: Option<Frames>) -> CmdResult<(Map<String, Value>, Vec<String>)> {
    let g = &s.graph;
    let mut m = Map::new();
    for (name, _, choices, _) in CHOICES {
        let i = int(g, id, name).clamp(0, choices.len() as i64 - 1) as usize;
        let v = match *name {
            "rootPrimType" => if i == 1 { "Xform" } else { "Scope" },
            _ => choices[i],
        };
        m.insert((*name).into(), json!(v));
    }
    for (name, _, _, _) in SWITCHES {
        m.insert((*name).into(), json!(int(g, id, name) != 0));
    }
    if int(g, id, "exportMaterials") == 0 {
        m.insert("shadingMode".into(), json!("none"));
    }
    for (name, _, _, _) in TEXTS {
        let v = string(g, id, name);
        if !v.trim().is_empty() {
            m.insert((*name).into(), json!(v.trim()));
        }
    }
    let mpu = float(g, id, "metersPerUnit");
    if mpu > 0.0 {
        m.insert("metersPerUnit".into(), json!(mpu));
    }
    if !roots.is_empty() {
        m.insert("exportRoots".into(), json!(roots));
    }
    if let Some((a, b, by)) = frames {
        m.insert("frameRange".into(), json!([a, b]));
        m.insert("frameStride".into(), json!(by));
    }
    let known: Vec<String> = s.commands.find("mayaUSDExport").map(|d| d.flags.iter().flat_map(|f| [f.name.clone(), f.short_name.clone()]).collect()).unwrap_or_default();
    let mut unknown = Vec::new();
    let name = g.path(id);
    for (k, v) in aztek_usd::file_cmd::parse_options(&string(g, id, "options")) {
        if NOT_IN_OPTIONS.contains(&k.as_str()) {
            fail!("{name}: options sets {k}, which is the node's own: set {}", if k == "file" { "its file" } else { "its objects or objectNames" });
        }
        if !known.iter().any(|n| *n == k) {
            unknown.push(k);
            continue;
        }
        // A short name is put under the long one, so it takes the attribute's place.
        let long = s.commands.find("mayaUSDExport").and_then(|d| d.flags.iter().find(|f| f.name == k || f.short_name == k).map(|f| f.name.clone())).unwrap_or(k);
        m.insert(long, v);
    }
    Ok((m, unknown))
}

/// The objects exported: wired, else named, else none (the whole scene).
fn roots_of(s: &Session, id: NodeId, name: &str) -> CmdResult<Vec<String>> {
    let mut roots: Vec<String> = wired(&s.graph, id, "objects").into_iter().map(|n| s.graph.full_path(n)).collect();
    if roots.is_empty() {
        for n in string(&s.graph, id, "objectNames").split_whitespace() {
            let Some(found) = s.graph.find(n).map_err(|e| CommandError::new(e.to_string()))? else { fail!("{name}: No object matches name: {n}") };
            roots.push(s.graph.full_path(found));
        }
    }
    Ok(roots)
}

/// The name a file is written under before it is moved into place: beside it, with the same ending, so the format
/// and the paths of textures and references are the ones the file will have.
fn writing_name(file: &Path) -> PathBuf {
    let stem = file.file_stem().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default();
    let ext = file.extension().map(|x| format!(".{}", x.to_string_lossy())).unwrap_or_default();
    file.with_file_name(format!("{stem}.writing-{}{ext}", std::process::id()))
}

/// Runs the export: over `frames` (its own when None) when animated, else one static sample at the current time or,
/// with frames given, at their first. Returns the file.
pub(crate) fn run(s: &mut Session, id: NodeId, frames: Option<Frames>) -> CmdResult<Vec<Value>> {
    let name = s.graph.path(id);
    let roots = roots_of(s, id, &name)?;
    let file = usd_file(s, id);
    let ending = file.extension().map(|x| x.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    if !["usd", "usda", "usdc", "usdz"].contains(&ending.as_str()) {
        fail!("{name}: {} does not end in .usd, .usda, .usdc or .usdz", pipeline::slashed(&file));
    }
    let animated = animated(&s.graph, id);
    let range = if animated { Some(frames.unwrap_or_else(|| pipeline::frame_range(s, id))) } else { None };
    let (mut m, unknown) = call(s, id, &roots, range)?;
    for k in &unknown {
        log::warn!("{name}: options names {k}, which the USD exporter does not take: left out");
    }
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| CommandError::new(format!("{name}: {}: {e}", dir.display())))?;
    }
    let temp = writing_name(&file);
    m.insert("file".into(), json!(temp.to_string_lossy()));
    // A static export of frames given is at their first; the time is put back after, as a render leaves it.
    let at = if animated { None } else { frames.map(|f| f.0) };
    let was = aztek_scene::anim::frame(&s.graph);
    if let Some(t) = at.filter(|t| (t - was).abs() > 1e-9) {
        s.run("currentTime", json!({"args": [t]}))?;
    }
    let result = s.run("mayaUSDExport", Value::Object(m));
    if at.is_some_and(|t| (t - was).abs() > 1e-9) {
        let _ = s.run("currentTime", json!({"args": [was]}));
    }
    if let Err(e) = result {
        let _ = std::fs::remove_file(&temp);
        let text = e.to_string();
        let text = text.strip_prefix("mayaUSDExport: ").unwrap_or(&text).to_string();
        fail!("{name}: {text}");
    }
    if !temp.exists() {
        fail!("{name}: the exporter wrote nothing");
    }
    // Moved into place whole. On a system where a move does not replace a file, the old one goes first.
    if std::fs::rename(&temp, &file).is_err() {
        let _ = std::fs::remove_file(&file);
        if let Err(e) = std::fs::rename(&temp, &file) {
            let _ = std::fs::remove_file(&temp);
            fail!("{name}: {}: {e}", pipeline::slashed(&file));
        }
    }
    Ok(vec![json!(pipeline::slashed(&file))])
}

/// The line under the node in the Context View: the file's name, and static or the frames.
pub(crate) fn summary(s_graph: &Graph, id: NodeId) -> String {
    let file = string(s_graph, id, "file");
    let leaf = s_graph.node(id).map(|n| n.name().to_string()).unwrap_or_default();
    let shown = if file.trim().is_empty() {
        format!("{leaf}.usd")
    } else {
        Path::new(file.trim()).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or(file)
    };
    let objects = wired(s_graph, id, "objects").len() + string(s_graph, id, "objectNames").split_whitespace().count();
    let what = match objects {
        0 => "the scene".to_string(),
        1 => "1 object".to_string(),
        n => format!("{n} objects"),
    };
    let when = if !animated(s_graph, id) {
        "static".to_string()
    } else if int(s_graph, id, "useTimeSlider") != 0 {
        "the time slider's frames".to_string()
    } else {
        format!("frames {} to {}", number_text(float(s_graph, id, "startFrame")), number_text(float(s_graph, id, "endFrame")))
    };
    format!("{what} to {shown}, {when}")
}

/// The task a job makes of the node: one, over its range when animated, at the current time when not.
pub(crate) fn task_frames(s: &mut Session, id: NodeId) -> Frames {
    if animated(&s.graph, id) {
        pipeline::frame_range(s, id)
    } else {
        let t = aztek_scene::anim::frame(&s.graph);
        (t, t, 1.0)
    }
}
