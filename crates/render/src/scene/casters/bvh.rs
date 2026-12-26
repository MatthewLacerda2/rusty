use std::collections::{BTreeSet, HashMap};

use glam::Vec3;

use crate::Frustum;

/// Entries a leaf holds at most.
const LEAF: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Entry {
    id: u32,
    slot: u32,
    lo: Vec3,
    hi: Vec3,
    casts: Casts,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Casts {
    Baked,
    /// Static, at the LOD and size the camera sees.
    ByView,
    EachFrame,
    /// Each frame, not from its bounds here.
    Posed,
}

#[derive(Clone, Copy, Debug)]
struct Node {
    lo: Vec3,
    hi: Vec3,
    /// Its entries, contiguous.
    first: u32,
    end: u32,
    /// Its second child, the first being next; 0 for a leaf.
    second: u32,
}

#[derive(Default)]
pub(crate) struct CasterIndex {
    slots: HashMap<u32, u32>,
    entries: Vec<Entry>,
    nodes: Vec<Node>,
    loose: Vec<u32>,
    posed: Vec<u32>,
    each_frame: Vec<u32>,
    by_view: Vec<u32>,
    strays: BTreeSet<u32>,
    /// By entry: touched since the build.
    stale: Vec<bool>,
}

impl CasterIndex {
    /// Of each object's (id, slot), bounds, and when its shadow is drawn.
    pub(crate) fn build(
        objects: impl Iterator<Item = ((u32, u32), Option<(Vec3, Vec3)>, Casts)>,
    ) -> Self {
        let (mut entries, mut loose) = (Vec::new(), Vec::new());
        let (mut posed, mut each_frame, mut by_view) = (Vec::new(), Vec::new(), Vec::new());
        for ((id, slot), bounds, casts) in objects {
            if casts == Casts::Posed {
                posed.push(id);
            }
            match casts {
                Casts::Baked => {}
                Casts::ByView => by_view.push(id),
                Casts::EachFrame | Casts::Posed => each_frame.push(id),
            }
            match bounds.filter(|(lo, hi)| lo.is_finite() && hi.is_finite()) {
                Some((lo, hi)) => entries.push(Entry {
                    id,
                    slot,
                    lo,
                    hi,
                    casts,
                }),
                None => loose.push(id),
            }
        }
        let mut nodes = Vec::with_capacity(entries.len() / 2 + 1);
        if !entries.is_empty() {
            split(&mut nodes, &mut entries, 0);
        }
        let slots = entries.iter().enumerate();
        let slots = slots.map(|(i, e)| (e.id, i as u32)).collect();
        Self {
            slots,
            stale: vec![false; entries.len()],
            entries,
            nodes,
            loose,
            posed,
            each_frame,
            by_view,
            strays: BTreeSet::new(),
        }
    }

    #[cfg(test)]
    pub(crate) fn of_baked(boxes: impl Iterator<Item = (u32, (Vec3, Vec3))>) -> Self {
        Self::build(boxes.map(|(id, b)| ((id, 0), Some(b), Casts::Baked)))
    }

    /// The object changed since the build: [`Self::visit`] no longer answers for it, and
    /// [`Self::unanswered`] lists it until the next build.
    pub(crate) fn touch(&mut self, id: u32) {
        if let Some(at) = self.slots.remove(&id) {
            self.stale[at as usize] = true;
        }
        self.strays.insert(id);
    }

    pub(crate) fn strays(&self) -> usize {
        self.strays.len()
    }

    pub(crate) fn near(&self, frustums: &[Frustum]) -> Vec<u32> {
        let mut ids = Vec::new();
        for frustum in frustums {
            self.visit(frustum, |e| ids.push(self.entries[e as usize].id));
        }
        ids
    }

    /// With the posed. An id may repeat.
    pub(crate) fn per_frame(&self, frustums: &[Frustum], wanted: &[Casts]) -> Vec<u32> {
        let mut ids = self.posed.clone();
        let by_view = wanted.contains(&Casts::ByView) && !self.by_view.is_empty();
        if self.each_frame.len() == self.posed.len() && !by_view {
            return ids;
        }
        for frustum in frustums {
            self.visit(frustum, |e| {
                let entry = &self.entries[e as usize];
                if wanted.contains(&entry.casts) {
                    ids.push(entry.id);
                }
            });
        }
        ids
    }

    /// Posed or not.
    pub(crate) fn each_frame(&self) -> &[u32] {
        &self.each_frame
    }

    pub(crate) fn by_view(&self) -> &[u32] {
        &self.by_view
    }

    pub(crate) fn unanswered(&self) -> impl Iterator<Item = u32> + '_ {
        self.loose.iter().chain(&self.strays).copied()
    }

    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }

    pub(crate) fn entry(&self, id: u32, bounds: Option<(Vec3, Vec3)>) -> Option<u32> {
        let at = *self.slots.get(&id)?;
        let e = &self.entries[at as usize];
        (bounds == Some((e.lo, e.hi))).then_some(at)
    }

    pub(crate) fn id(&self, entry: u32) -> u32 {
        self.entries[entry as usize].id
    }

    pub(crate) fn slot(&self, entry: u32) -> u32 {
        self.entries[entry as usize].slot
    }

    /// Each entry whose bounds meet `frustum`, but those touched since the build.
    pub(crate) fn visit(&self, frustum: &Frustum, mut hit: impl FnMut(u32)) {
        let mut stack = Vec::new();
        if !self.nodes.is_empty() {
            stack.push(0u32);
        }
        while let Some(at) = stack.pop() {
            let node = self.nodes[at as usize];
            if !frustum.intersects_aabb(node.lo, node.hi) {
                continue;
            }
            let inside = frustum.contains_aabb(node.lo, node.hi);
            if !inside && node.second != 0 {
                stack.extend([node.second, at + 1]);
                continue;
            }
            for e in node.first..node.end {
                let (stale, entry) = (self.stale[e as usize], &self.entries[e as usize]);
                if !stale && (inside || frustum.intersects_aabb(entry.lo, entry.hi)) {
                    hit(e);
                }
            }
        }
    }
}

fn split(nodes: &mut Vec<Node>, entries: &mut [Entry], base: u32) {
    let (lo, hi) = entries.iter().fold(
        (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)),
        |(lo, hi), e| (lo.min(e.lo), hi.max(e.hi)),
    );
    let at = nodes.len();
    nodes.push(Node {
        lo,
        hi,
        first: base,
        end: base + entries.len() as u32,
        second: 0,
    });
    if entries.len() <= LEAF {
        return;
    }
    let centre = |e: &Entry| e.lo + e.hi;
    let (clo, chi) = entries.iter().fold(
        (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)),
        |(lo, hi), e| (lo.min(centre(e)), hi.max(centre(e))),
    );
    let axis = (chi - clo).max_position();
    let mid = entries.len() / 2;
    entries.select_nth_unstable_by(mid, |a, b| centre(a)[axis].total_cmp(&centre(b)[axis]));
    let (left, right) = entries.split_at_mut(mid);
    split(nodes, left, base);
    let second = nodes.len() as u32;
    split(nodes, right, base + mid as u32);
    nodes[at].second = second;
}

#[cfg(test)]
#[path = "bvh_tests.rs"]
mod tests;
