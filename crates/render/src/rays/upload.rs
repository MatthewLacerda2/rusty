use super::gpu::{Feed, GpuTree};
use super::{top, Path, RayTree};
use crate::stats::RenderSwitch;
use crate::Renderer;
use rusty_scene::SceneId;

impl RayTree {
    /// What the hardware's structures need of every mesh `used`, taking over what `gone` held.
    fn feed(&self, gone: Option<GpuTree>, places: [Vec<top::Place>; 2]) -> Feed {
        let used = self.used();
        let mut kept = gone
            .and_then(|g| g.hardware)
            .map_or_else(Default::default, |h| h.blases);
        kept.retain(|h, (rev, _)| {
            used.contains(h) && self.meshes.get(h).is_some_and(|(held, _)| held == rev)
        });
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
            if kept.top(gpu, &tree.placed) == Ok(true) {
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
