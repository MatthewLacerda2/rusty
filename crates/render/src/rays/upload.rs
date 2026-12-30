//! From the kept meshes and the placed objects to the GPU, and what is done when they do not go.

use super::ahead::Where;
use super::gpu::{GpuTree, Need, Refused};
use super::hardware::Top;
use super::{Path, RayTree};
use crate::stats::RenderSwitch;
use crate::Renderer;
use rusty_scene::SceneId;

impl RayTree {
    fn need(&self) -> Need {
        let meshes = self.meshes.values().map(|k| &k.extent);
        Need::of(meshes, [&self.placed, &self.moving.placed])
    }

    /// Whether all it traces fits, letting go of the meshes nothing places if that is what it
    /// takes.
    pub(super) fn fits(&mut self, device: &wgpu::Device, path: Path) -> Result<(), Refused> {
        if self.need().fits(device, path).is_ok() {
            return Ok(());
        }
        let used = self.used();
        self.meshes.retain(|h, _| used.contains(h));
        self.need().fits(device, path)
    }

    /// Every mesh built again from its source at the next refresh: what the GPU holds is not
    /// read back.
    pub(super) fn start_over(&mut self) {
        self.meshes.clear();
        self.gpu = None;
        self.touch();
        self.touch_moving();
    }

    fn move_all(&mut self, from: fn(&Where) -> bool, to: fn() -> Where) {
        let moved = self.meshes.values_mut().filter(|k| from(&k.at));
        moved.for_each(|k| k.at = to());
    }
}

impl Renderer {
    /// The path a tree uploaded now takes.
    pub(crate) fn ray_path(&self) -> Path {
        let wanted = self.switches.on(RenderSwitch::HardwareRays);
        self.retained.ray_support.path(&self.device, wanted)
    }

    /// The growths it took, none when it was refused; `None` when it must start over.
    pub(super) fn upload_rays(&self, tree: &mut RayTree, which: Top, id: SceneId) -> Option<u32> {
        let gpu = (&self.device, &self.queue, &self.retained.ray_support);
        let path = self.ray_path();
        // Buffers made anew hold neither top, and a mover's upload writes only its own.
        let statics = matches!(which, Top::Statics);
        let roomy = |g: &mut GpuTree| statics && g.path() == Path::Hardware && g.is_roomy();
        let mut gone = tree.gpu.take_if(|g| tree.refused.is_some() || roomy(g));
        if tree.gpu.is_none() {
            if tree.refused.is_none() {
                tree.move_all(|at| matches!(at, Where::Placed), || Where::Copy(None));
            }
            if let Err(refused) = tree.fits(gpu.0, path) {
                self.refuse(tree, refused, id);
                return Some(0);
            }
            if tree.meshes.values().any(|k| matches!(k.at, Where::Lost)) {
                return None;
            }
            let tops = [&tree.placed, &tree.moving.placed].map(Vec::len);
            let mut made = GpuTree::new(gpu, tree.need(), (path, tops))?;
            let held = gone.as_mut().and_then(|g| g.hardware.as_mut());
            if let Some((old, new)) = held.zip(made.hardware.as_mut()) {
                new.blases = std::mem::take(&mut old.blases);
                new.blases
                    .retain(|worn, _| tree.meshes.contains_key(&worn.mesh));
            }
            (tree.gpu, tree.refused) = (Some(made), None);
        }
        let others = |scene: Option<SceneId>| match scene {
            Some(id) => self.retained.scene(id)?.rays.gpu.as_ref(),
            None => gone.as_ref(),
        };
        let placed = match which {
            Top::Statics => &tree.placed,
            Top::Movers => &tree.moving.placed,
        };
        let meshes = (&mut tree.meshes, &others as _);
        let held = tree.gpu.as_mut()?;
        let grown = held.place(gpu, meshes, (which, placed));
        // The statics' headers walk no mover.
        held.moving_written |= tree.moving.placed.is_empty();
        if grown.is_none() {
            if let Err(refused) = tree.fits(gpu.0, self.ray_path()) {
                self.refuse(tree, refused, id);
                return Some(0);
            }
        }
        grown
    }

    fn refuse(&self, tree: &mut RayTree, refused: Refused, id: SceneId) {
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
        tree.move_all(|at| !matches!(at, Where::Tree(_)), || Where::Lost);
        tree.refused = Some(refused);
        let gpu = (&self.device, &self.queue, &self.retained.ray_support);
        tree.gpu = Some(GpuTree::empty(gpu));
    }
}
