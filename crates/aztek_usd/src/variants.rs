//! The variant sets a proxy shape's stage holds, read for the Lighting context: each prim with a variant set, the set,
//! its variants and the one chosen. Choosing another is `usdPrim -setVariant`, on the undo stack; what the stage then
//! composes (lights, geometry, looks) is what Harold renders.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use aztek_scene::graph::Graph;
use aztek_scene::plug::NodeId;
use openusd::usd::PrimPredicate;

use crate::stages::{self, Entry};
use crate::util::get_str;

/// One variant set on one prim.
#[derive(Clone, Debug, PartialEq)]
pub struct StageVariant {
    /// The prim's path in the stage.
    pub path: String,
    pub set: String,
    /// Its variants, in the order the layers give them.
    pub options: Vec<String>,
    /// The variant chosen; empty when none is.
    pub selection: String,
}

impl StageVariant {
    /// The variant after the chosen one, round to the first; the first when none is chosen or the chosen one is not
    /// among them. None when the set has no variants.
    pub fn next(&self) -> Option<&str> {
        if self.options.is_empty() {
            return None;
        }
        let i = self.options.iter().position(|o| *o == self.selection).map_or(0, |i| (i + 1) % self.options.len());
        Some(&self.options[i])
    }

    /// Whether the chosen variant is one of the set's own (an empty or unknown choice composes none of them).
    pub fn chosen_is_known(&self) -> bool {
        self.options.contains(&self.selection)
    }
}

fn under(p: &str, root: &str) -> bool {
    root.is_empty() || root == "/" || p == root || p.strip_prefix(root).is_some_and(|r| r.starts_with('/'))
}

/// Every variant set of a stage's prims under `root` and not under any of `exclude`, in the stage's order.
pub fn read_stage(entry: &Entry, root: &str, exclude: &[String]) -> Vec<StageVariant> {
    let mut paths = Vec::new();
    if entry.stage.traverse(PrimPredicate::DEFAULT, |p| paths.push(p.clone())).is_err() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for p in paths {
        let s = p.as_str();
        if !under(s, root) || exclude.iter().any(|x| !x.is_empty() && under(s, x)) {
            continue;
        }
        let Ok(prim) = entry.stage.prim(p.clone()) else { continue };
        for (set, options, selection) in crate::prim_cmds::variant_sets(&prim) {
            out.push(StageVariant { path: s.to_string(), set, options, selection });
        }
    }
    out
}

type Key = (i64, u64, String);

thread_local! {
    /// The last read of each proxy's variant sets, by what it was read from.
    static READS: RefCell<HashMap<NodeId, (Key, Rc<Vec<StageVariant>>)>> = RefCell::new(HashMap::new());
}

/// A proxy's variant sets, read again only when its stage or filter changed.
pub fn of_proxy(g: &mut Graph, shape: NodeId) -> Rc<Vec<StageVariant>> {
    let Ok(entry) = stages::entry_of(g, shape) else {
        READS.with(|r| r.borrow_mut().remove(&shape));
        return Rc::new(Vec::new());
    };
    let root = get_str(g, shape, "primPath").unwrap_or_default();
    let exclude_text = get_str(g, shape, "excludePrimPaths").unwrap_or_default();
    let key: Key = (entry.id, entry.version.get(), format!("{root}|{exclude_text}"));
    if let Some(v) = READS.with(|r| r.borrow().get(&shape).filter(|(k, _)| *k == key).map(|(_, v)| v.clone())) {
        return v;
    }
    let exclude: Vec<String> = exclude_text.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect();
    let sets = Rc::new(read_stage(&entry, &root, &exclude));
    READS.with(|r| r.borrow_mut().insert(shape, (key, sets.clone())));
    sets
}

/// The last read of a proxy's variant sets, as `of_proxy` left it, for those that only look (the Context View).
pub fn last_read(shape: NodeId) -> Option<Rc<Vec<StageVariant>>> {
    READS.with(|r| r.borrow().get(&shape).map(|(_, v)| v.clone()))
}

/// Forgets the reads of proxies no longer in the scene.
pub fn retain(shapes: &[NodeId]) {
    READS.with(|r| r.borrow_mut().retain(|k, _| shapes.contains(k)));
}
