//! What TAA's `Auto` reactivity keeps from frame to frame, and down a camera stack.

use super::still::Eye;
use rusty_core::collections::Map;

#[derive(Clone, Copy, Debug)]
pub(crate) struct StackCamera {
    /// `None` without TAA, or once it travelled.
    pub eye: Option<Eye>,
    /// Not even turned.
    pub fixed: bool,
    pub traces: bool,
    pub overlay: bool,
}

/// By entity, a hash of its pose and material.
#[derive(Default)]
pub(crate) struct StillGlass {
    /// `None` keeps nothing: no TAA, or the camera or one it draws over moved.
    eye: Option<Eye>,
    pub traces: bool,
    overlay: bool,
    /// This and `stirred`: of the cameras whose picture the next overlay keeps.
    lower_moved: bool,
    stirred: bool,
    /// An overlay showed that picture, this frame and the last: else `stirred` is not looked for.
    asks: bool,
    asked: bool,
    /// The moving ray top's generation, this frame's and the last's.
    rays: [Option<u64>; 2],
    prev: Map<u32, u64>,
    next: Map<u32, u64>,
    #[cfg(test)]
    pub never: bool,
}

impl StillGlass {
    pub(super) fn begin(&mut self) {
        self.eye = None;
        self.next.clear();
        self.asked = std::mem::take(&mut self.asks);
        self.rays = [None, self.rays[0]];
    }

    pub(super) fn end(&mut self) {
        std::mem::swap(&mut self.prev, &mut self.next);
    }

    pub(crate) fn see_from(&mut self, camera: StackCamera) {
        if !camera.overlay {
            (self.lower_moved, self.stirred) = (false, !self.asked);
        }
        // An overlay's translucent is reprojected by the lower cameras' motion, not its own.
        self.eye = camera.eye.filter(|_| !self.lower_moved);
        self.lower_moved |= camera.eye.is_none() || !camera.fixed;
        (self.traces, self.overlay) = (camera.traces, camera.overlay);
        #[cfg(test)]
        if self.never {
            self.eye = None;
        }
    }

    pub(crate) fn eye(&self) -> Option<Eye> {
        self.eye
    }

    pub(crate) fn shows(&mut self, opaque: bool) {
        self.asks |= self.overlay && opaque;
    }

    pub(crate) fn lower_stirred(&self) -> bool {
        self.overlay && self.stirred
    }

    pub(crate) fn watched(&self) -> bool {
        self.asked && !self.stirred
    }

    pub(crate) fn stir(&mut self, moved: bool) {
        self.stirred |= moved;
    }

    pub(crate) fn rays_moved(&mut self, generation: u64) -> bool {
        self.rays[0] = Some(generation);
        self.rays[1] != self.rays[0]
    }

    pub(crate) fn keeps(&mut self, id: u32, look: u64) -> bool {
        self.next.insert(id, look);
        self.prev.get(&id) == Some(&look)
    }
}
