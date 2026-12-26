use super::gpu::{Feed, GpuTree};
use super::{top, Path, RayTree};
use crate::stats::RenderSwitch;
use crate::Renderer;
use rusty_scene::SceneId;

impl RayTree {
    /// What the hardware's structures need of every mesh `used`, taking over what `gone` held.
    pub(super) fn feed(&self, gone: Option<GpuTree>, places: [Vec<top::Place>; 2]) -> Feed {
        let used = self.used();
        let mut kept = gone
            .and_then(|g| g.hardware)
            .map_or_else(Default::default, |h| h.blases);
        let current = |h: &_| self.meshes.get(h).map(|m| m.0);
        kept.retain(|h, held| used.contains(h) && current(h) == Some(held.revision));
        let revisions = self.meshes.iter().map(|(&h, &(rev, _))| (h, rev));
        let meshes = revisions
            .filter(|(h, _)| used.contains(h) && !kept.contains_key(h))
            .collect();
        Feed {
            meshes,
            kept,
            places,
        }
    }
}

impl Renderer {
    /// A step towards smaller structures, which no ray's hit tells.
    pub(super) fn compact_rays(&mut self, id: SceneId) -> Option<()> {
        let rays = &mut self.retained.scene_mut(id)?.rays;
        if rays.held {
            return Some(());
        }
        let mut tree = std::mem::take(rays);
        let gpu = (&self.device, &self.queue, &self.retained.ray_support);
        let held = tree.gpu.as_mut();
        if held.is_some_and(|g| g.compact(gpu).is_none()) {
            self.upload_rays(&mut tree, false, id);
        }
        self.retained.scene_mut(id)?.rays = tree;
        Some(())
    }

    /// The path a tree uploaded now takes.
    pub(crate) fn ray_path(&self) -> Path {
        let wanted = self.switches.on(RenderSwitch::HardwareRays);
        self.retained.ray_support.path(&self.device, wanted)
    }

    /// In place when `top_only` can; else whole.
    pub(super) fn upload_rays(&self, tree: &mut RayTree, top_only: bool, id: SceneId) {
        let gpu = (&self.device, &self.queue, &self.retained.ray_support);
        let held = top_only && tree.refused.is_none() && tree.missing(&tree.placed).is_empty();
        let mut gone = tree.gpu.take();
        if let Some(kept) = gone.as_mut().filter(|_| held) {
            if kept.top(gpu, &tree.placed).is_some() {
                tree.gpu = gone;
                return;
            }
        }
        let used = tree.used();
        let meshes = || {
            let meshes = tree.meshes.iter().filter(|(h, _)| used.contains(h));
            meshes.map(|(&h, (_, t))| (h, &**t))
        };
        let tops = (&tree.placed[..], &tree.moving.placed[..]);
        let (whole, at, places) = top::pack(meshes(), tops, true);
        let hardware = self.ray_path() == Path::Hardware;
        let feed = hardware.then(|| tree.feed(gone, places));
        match GpuTree::whole(gpu, &whole, (at, top::roots(meshes()).0), feed) {
            Ok(uploaded) => {
                tree.refused = None;
                tree.gpu = Some(uploaded);
            }
            Err(refused) => {
                if tree.refused.is_none() {
                    log::warn!(
                        "[Render] the ray-traced tree of scene {id:?} is not uploaded: its {} buffer \
                         would take {} bytes, past this GPU's limit of {}; rays miss \
                         everything in the scene until it fits",
                        refused.buffer,
                        refused.bytes,
                        refused.limit
                    );
                }
                tree.refused = Some(refused);
                tree.gpu = Some(GpuTree::empty(gpu));
            }
        }
    }
}
