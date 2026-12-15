//! What each proxy shape draws, read from its stage once and shared: the viewport draws it, and the bounds the scene asks
//! for (`boundingBoxMin`, `exactWorldBoundingBox`, framing) come from it, so a stage's box is what it shows.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use aztek_scene::graph::Graph;
use aztek_scene::plug::NodeId;
use glam::DVec3;

use crate::draw::{Filter, Purposes, Scene};
use crate::stages;
use crate::util;

struct Slot {
    entry_id: i64,
    scene: Rc<RefCell<Scene>>,
}

thread_local! {
    static SCENES: RefCell<HashMap<NodeId, Slot>> = RefCell::new(HashMap::new());
}

/// Which prims a proxy shows: its prim path, the prims it leaves out, and the purposes it draws.
pub fn filter_of(g: &mut Graph, shape: NodeId) -> Filter {
    let on = |g: &mut Graph, n: &str, d: bool| util::get_f64(g, shape, n).map_or(d, |v| v != 0.0);
    let mut p = Purposes { render: on(g, "drawRenderPurpose", false), proxy: on(g, "drawProxyPurpose", true), guide: on(g, "drawGuidePurpose", false) };
    p.guide |= on(g, "displayGuides", false);
    p.render |= on(g, "displayRenderGuides", false);
    let exclude = util::get_str(g, shape, "excludePrimPaths").unwrap_or_default().split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect();
    Filter { root: util::get_str(g, shape, "primPath").unwrap_or_default(), exclude, purposes: p }
}

/// Reads more of a proxy's stage, for at most `budget`. Returns the scene and whether it is finished, or the reason the
/// stage could not be opened.
pub fn update(g: &mut Graph, shape: NodeId, budget: Duration) -> Result<(Rc<RefCell<Scene>>, bool), String> {
    let entry = stages::entry_of(g, shape)?;
    let filter = filter_of(g, shape);
    let time = stages::time_of(g, shape);
    let scene = SCENES.with(|m| {
        let mut m = m.borrow_mut();
        let slot = m.entry(shape).or_insert_with(|| Slot { entry_id: entry.id, scene: Rc::default() });
        // Another stage behind the same node (a new file): start over.
        if slot.entry_id != entry.id {
            *slot = Slot { entry_id: entry.id, scene: Rc::default() };
        }
        slot.scene.clone()
    });
    // A scene already being read further up the stack (it cannot be, as nothing it calls reads the graph) is left be.
    let finished = match scene.try_borrow_mut() {
        Ok(mut sc) => sc.update(&entry.stage, entry.version.get(), &entry.changes.borrow(), &filter, time, budget),
        Err(_) => false,
    };
    Ok((scene, finished))
}

/// The scene of a proxy as last read, if it has been.
pub fn scene_of(shape: NodeId) -> Option<Rc<RefCell<Scene>>> {
    SCENES.with(|m| m.borrow().get(&shape).map(|s| s.scene.clone()))
}

/// Forgets the scenes of proxies no longer in `shapes`.
pub fn retain(shapes: &[NodeId]) {
    SCENES.with(|m| m.borrow_mut().retain(|k, _| shapes.contains(k)));
}

/// Forgets every scene: a new scene file starts over.
pub fn forget_all() {
    SCENES.with(|m| m.borrow_mut().clear());
}

/// A proxy's bounds in its own space, the stage's: what it draws at its time, with its prim path, exclusions and
/// purposes. Finishes reading the stage first. None for a stage that cannot be opened or draws nothing.
pub fn stage_bounds(g: &mut Graph, shape: NodeId) -> Option<(DVec3, DVec3)> {
    let (scene, _) = update(g, shape, Duration::from_secs(24 * 3600)).ok()?;
    let sc = scene.try_borrow().ok()?;
    sc.bounds(None)
}
