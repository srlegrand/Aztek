//! A mesh edit whose result would not fit in the memory that is free is refused before it is made.
//!
//! Smoothing, dividing, extruding and bevelling multiply a mesh's corners, so a few of them in a row (or one with many
//! divisions) can ask for more memory than the machine has, and the system then ends Aztek. Before such an edit runs,
//! the corners it would make are worked out from its settings and the faces it works on, and the edit is refused with
//! both figures when they, with the copies the scene keeps of a result, need more than is free. A command that is refused makes no node and says why; a history node
//! whose input grew past what it can hold passes its input through with a warning, so the scene still draws.

use std::cell::Cell;

use aztek_geo::Mesh;
use aztek_ops::{Args, CommandError};

use crate::components::{ComponentMode, Ids};

/// What one corner of a mesh holds in Aztek, with its share of points, edges, normals and UVs, measured on smoothed
/// spheres (15/12/2026): about 170 bytes, rounded up for the copy a history node keeps.
pub const BYTES_PER_CORNER: u64 = 200;

/// The copies of a result the scene makes besides the edit's own: the shape's, each deformer's after it, the view's
/// buffers and what the edit works with on the way. An edit wants room for this many results. The stability pass over
/// Geometry (15/12/2026) was still ended by the system with room for one, and again with room for three.
pub const COPIES: u64 = 6;

/// Below this an edit is not checked: asking the system costs more than the edit.
const SMALL: f64 = 64.0 * 1024.0 * 1024.0;

thread_local! {
    static PRETEND: Cell<Option<u64>> = const { Cell::new(None) };
}

/// Tells this thread how much memory is free in place of asking the system; `None` asks the system again. For tests.
pub fn pretend_free_memory(bytes: Option<u64>) {
    PRETEND.with(|p| p.set(bytes));
}

/// The memory free now, in bytes: what the system says is available, or less when this process runs under a lower
/// limit (a container's, a farm job's). `None` when nothing says.
pub fn free_memory() -> Option<u64> {
    if let Some(b) = PRETEND.with(Cell::get) {
        return Some(b);
    }
    let mut s = sysinfo::System::new();
    s.refresh_memory();
    let mut free = s.available_memory();
    if let Some(limit) = container_free() {
        free = free.min(limit);
    }
    (free > 0).then_some(free)
}

/// What is free under the memory limits this process runs inside (a container's, a job's on a farm): the smallest
/// over its control group and every group above it. What a group's programs hold of their own comes off its limit;
/// what they hold of files read does not, since that is given back when memory is wanted. `None` where there is no
/// limit to read (and off Linux).
pub fn container_free() -> Option<u64> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    let own = std::fs::read_to_string("/proc/self/cgroup").ok()?;
    let number = |p: &std::path::Path| std::fs::read_to_string(p).ok().and_then(|t| t.trim().parse::<u64>().ok());
    let mut free: Option<u64> = None;
    for line in own.lines() {
        let mut parts = line.splitn(3, ':');
        let (Some(_), Some(controllers), Some(path)) = (parts.next(), parts.next(), parts.next()) else { continue };
        // The one hierarchy of the newer layout, or the memory hierarchy of the older.
        let (root, limit, held) = if controllers.is_empty() {
            ("/sys/fs/cgroup", "memory.max", "anon")
        } else if controllers.split(',').any(|c| c == "memory") {
            ("/sys/fs/cgroup/memory", "memory.limit_in_bytes", "total_rss")
        } else {
            continue;
        };
        let root = std::path::Path::new(root);
        let mut dir = root.join(path.trim_start_matches('/'));
        while dir.starts_with(root) {
            // No limit reads as a word or as a number larger than any machine: neither lowers what is free.
            if let Some(max) = number(&dir.join(limit)) {
                let stat = std::fs::read_to_string(dir.join("memory.stat")).unwrap_or_default();
                let holds = stat.lines().find_map(|l| l.strip_prefix(held).and_then(|v| v.trim().parse::<u64>().ok().filter(|_| v.starts_with(' '))));
                if let Some(holds) = holds {
                    let left = max.saturating_sub(holds);
                    free = Some(free.map_or(left, |f| f.min(left)));
                }
            }
            if dir == root || !dir.pop() {
                break;
            }
        }
    }
    free
}

/// How many times an edit multiplies the corners of the faces it works on, from its settings. 1 for edits that do not
/// add faces.
pub fn growth(node_type: &str, a: &Args) -> f64 {
    let int = |name: &str, default: i64| a.int(name, default);
    match node_type {
        // Each corner becomes a quad, and each further level quarters every quad.
        "polySmoothFace" => {
            let levels = int("divisions", 1).clamp(0, 6);
            let per = if int("method", 0) == 1 { int("divisionsPerEdge", 1).max(1) } else { 1 };
            4f64.powi((levels * per) as i32)
        }
        "polySubdFace" => 4f64.powi(int("divisions", 1).clamp(0, 64) as i32),
        "polySubdEdge" => 1.0 + int("divisions", 1).clamp(0, 1 << 20) as f64,
        // A quad extruded gains four side quads for each division.
        "polyExtrudeFace" | "polySmartExtrude" | "polyExtrudeEdge" | "polyExtrudeVertex" | "polyDuplicateEdge" | "polyChipOff" => {
            1.0 + 4.0 * int("divisions", 1).clamp(1, 1 << 20) as f64
        }
        // Each edge becomes a strip of quads and each point a cap.
        "polyBevel3" | "polyChamfer" => 3.0 + 4.0 * int("segments", 1).clamp(1, 1 << 20) as f64,
        "polyMirror" => 2.0,
        // An n-sided face becomes n triangles.
        "polyPoke" | "polyTriangulate" | "polyWedgeFace" => 3.0,
        "polySplitRingsFace" | "polySplitRingsEdge" | "polySplitRing" => 2.0 + int("divisions", 1).clamp(1, 1 << 20) as f64,
        // No more faces, but the work holds about as much again as the mesh (a quadric and a queue per point).
        "polyReduce" | "polyRemesh" | "polyRetopo" => 2.0,
        _ => 1.0,
    }
}

/// Refuses the edit when its result, with the copies the scene keeps of it, needs more memory than is free. `ids` are
/// the components it works on (all of them when empty); only faces narrow it, since an edge or point touches faces on
/// both sides. Every edit makes a whole new mesh, so one that adds nothing is checked too: a mesh grown large enough
/// can no longer be edited where the memory is short.
pub fn check(node_type: &str, command: &str, a: &Args, m: &Mesh, kind: ComponentMode, ids: &Ids) -> Result<(), CommandError> {
    let factor = growth(node_type, a).max(1.0);
    let all = m.num_corners() as f64;
    let worked = if kind == ComponentMode::Face && !ids.is_empty() {
        ids.iter().filter(|&&f| m.face_valid(f)).map(|&f| m.face_size(f) as f64).sum::<f64>().min(all)
    } else {
        all
    };
    let corners = all + worked * (factor - 1.0);
    // An index is 32 bits: past that no amount of memory holds it.
    let limit = u32::MAX as f64;
    let needs = corners * (BYTES_PER_CORNER * COPIES) as f64;
    if corners > limit {
        return Err(CommandError::new(format!(
            "{command}: the result would have about {} corners, more than a mesh can hold ({}); nothing was changed",
            count(corners),
            count(limit)
        )));
    }
    if needs < SMALL {
        return Ok(());
    }
    match free_memory() {
        Some(free) if needs > free as f64 => Err(CommandError::new(format!(
            "{command}: the result would have about {} faces and need about {} of memory, and {} is free; nothing was changed",
            count(corners / 4.0),
            said(needs),
            said(free as f64)
        ))),
        _ => Ok(()),
    }
}

fn count(n: f64) -> String {
    if n >= 1e9 {
        format!("{:.1} billion", n / 1e9)
    } else if n >= 1e6 {
        format!("{:.1} million", n / 1e6)
    } else {
        format!("{}", n.round() as u64)
    }
}

/// Bytes as a person reads them: 3.2 GB, 640 MB.
pub fn said(bytes: f64) -> String {
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    if bytes >= GB {
        format!("{:.1} GB", bytes / GB)
    } else {
        format!("{:.0} MB", (bytes / MB).max(1.0))
    }
}
