//! From the kept meshes and the placed objects to the GPU, and what is done when they do not go.

use super::RayTree;
use super::Where;
use super::{Objects, RayGpu};
use crate::gpu::{GpuTree, Need, Refused};
use crate::hardware::Path;
use crate::hardware::Top;
use rusty_scene::SceneId;

impl RayTree {
    fn need(&self) -> Need {
        let meshes = self.meshes.values().map(|k| &k.extent);
        Need::of(meshes, [&self.placed, &self.moving.placed])
    }

    /// Whether all it traces fits, letting go of the meshes nothing places if that is what it
    /// takes.
    pub(crate) fn fits(&mut self, device: &wgpu::Device, path: Path) -> Result<(), Refused> {
        if self.need().fits(device, path).is_ok() {
            return Ok(());
        }
        let used = self.used();
        self.meshes.retain(|h, _| used.contains(h));
        self.need().fits(device, path)
    }

    /// Every mesh built again from its source at the next refresh: what the GPU holds is not
    /// read back.
    pub(crate) fn start_over(&mut self) {
        self.meshes.clear();
        self.gpu = None;
        self.touch();
        self.touch_moving();
    }

    fn move_all(&mut self, from: fn(&Where) -> bool, to: fn() -> Where) {
        let moved = self.meshes.values_mut().filter(|k| from(&k.at));
        moved.for_each(|k| k.at = to());
    }

    /// The growths it took, none when it was refused; `None` when it must start over.
    pub(crate) fn upload(&mut self, gpu: RayGpu, which: Top, from: &Objects) -> Option<u32> {
        let (on, path) = (gpu.parts(), gpu.path());
        // Buffers made anew hold neither top, and a mover's upload writes only its own.
        let statics = matches!(which, Top::Statics);
        let roomy = |g: &mut GpuTree| statics && g.path() == Path::Hardware && g.is_roomy();
        let refused = self.refused.is_some();
        let mut gone = self.gpu.take_if(|g| refused || roomy(g));
        if self.gpu.is_none() {
            if self.refused.is_none() {
                self.move_all(|at| matches!(at, Where::Placed), || Where::Copy(None));
            }
            if let Err(refused) = self.fits(gpu.device, path) {
                self.refuse(gpu, refused, from.scene);
                return Some(0);
            }
            if self.meshes.values().any(|k| matches!(k.at, Where::Lost)) {
                return None;
            }
            let tops = [&self.placed, &self.moving.placed].map(Vec::len);
            let mut made = GpuTree::new(on, self.need(), (path, tops))?;
            let held = gone.as_mut().and_then(|g| g.hardware.as_mut());
            if let Some((old, new)) = held.zip(made.hardware.as_mut()) {
                new.blases = std::mem::take(&mut old.blases);
                new.blases
                    .retain(|worn, _| self.meshes.contains_key(&worn.mesh));
            }
            (self.gpu, self.refused) = (Some(made), None);
        }
        let others = |scene: Option<SceneId>| match scene {
            Some(id) => (from.trees)(id)?.gpu.as_ref(),
            None => gone.as_ref(),
        };
        let placed = match which {
            Top::Statics => &self.placed,
            Top::Movers => &self.moving.placed,
        };
        let meshes = (&mut self.meshes, &others as _);
        let held = self.gpu.as_mut()?;
        let grown = held.place(on, meshes, (which, placed));
        // The statics' headers walk no mover.
        held.moving_written |= self.moving.placed.is_empty();
        if grown.is_none() {
            if let Err(refused) = self.fits(gpu.device, gpu.path()) {
                self.refuse(gpu, refused, from.scene);
                return Some(0);
            }
        }
        grown
    }

    fn refuse(&mut self, gpu: RayGpu, refused: Refused, id: SceneId) {
        if self.refused.is_none() {
            log::warn!(
                "[Render] the ray-traced tree of scene {id:?} is not uploaded: its {} buffer \
                 would take {} bytes, past this GPU's limit of {}; rays miss \
                 everything in the scene until it fits",
                refused.buffer,
                refused.bytes,
                refused.limit
            );
        }
        self.move_all(|at| !matches!(at, Where::Tree(_)), || Where::Lost);
        self.refused = Some(refused);
        self.gpu = Some(GpuTree::empty(gpu.parts()));
    }
}
