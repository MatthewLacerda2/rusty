use glam::{Mat4, Vec3};
use std::collections::HashMap;

use crate::gpu::draw_buffers::JointMatrix;
use crate::InstanceData;
use rusty_scene::{Scene, SceneId};

/// No `PartialEq`: a floating-origin shift continues a history, moved
/// ([`HistoryKey::continues`], [`HistoryKey::moved_since`]).
#[derive(Clone, Copy, Debug)]
pub(crate) struct HistoryKey {
    pub scene: SceneId,
    pub base: Option<u32>,
    pub playing: bool,
    pub cuts: u32,
    pub origin: Vec3,
}

impl HistoryKey {
    pub(crate) fn new(scene: &Scene, base: Option<u32>) -> Self {
        Self {
            scene: scene.id(),
            base,
            playing: scene.is_playing(),
            cuts: scene.history_cuts.of(base),
            origin: scene.loaded.origin.offset_f32(),
        }
    }

    pub(crate) fn continues(&self, last: &Self) -> bool {
        let view = |k: &Self| (k.scene, k.base, k.playing, k.cuts);
        view(self) == view(last)
    }

    pub(crate) fn moved_since(&self, last: &Self) -> Vec3 {
        last.origin - self.origin
    }
}

/// A view-projection kept from before a shift of `by`, for positions drawn after it.
pub(crate) fn shifted_view(view_proj: Mat4, by: Vec3) -> Mat4 {
    view_proj * Mat4::from_translation(-by)
}

/// `seen`: the frame's stamp plus one.
#[derive(Clone, Copy, Debug)]
struct Seen {
    seen: u64,
    id: u32,
    model: Mat4,
}

const UNSEEN: Seen = Seen {
    seen: 0,
    id: 0,
    model: Mat4::IDENTITY,
};

/// Model matrices by object slot, stamped, so a frame clears nothing and hashes nothing.
#[derive(Default)]
pub(crate) struct MotionHistory {
    key: Option<HistoryKey>,
    /// By camera entity, not stack place: a camera swapped in there starts with no last frame.
    cameras: HashMap<Option<u32>, Mat4>,
    frame: u64,
    prev: Vec<Seen>,
    next: Vec<Seen>,
    prev_skins: HashMap<u32, Vec<Mat4>>,
    next_skins: HashMap<u32, Vec<Mat4>>,
    time: Option<f32>,
    cut: bool,
}

impl MotionHistory {
    pub(crate) fn begin(&mut self, key: HistoryKey, cameras: &[(Option<u32>, Mat4)]) -> Vec<Mat4> {
        match self.key {
            Some(last) if key.continues(&last) => self.follow(key.moved_since(&last)),
            _ => self.clear(),
        }
        self.key = Some(key);
        self.next_skins.clear();
        self.cut = self.cameras.is_empty();
        let prev = cameras
            .iter()
            .map(|(id, now)| self.cameras.get(id).copied().unwrap_or(*now))
            .collect();
        self.cameras.clear();
        self.cameras.extend(cameras.iter().copied());
        prev
    }

    fn follow(&mut self, by: Vec3) {
        if by == Vec3::ZERO {
            return;
        }
        for view_proj in self.cameras.values_mut() {
            *view_proj = shifted_view(*view_proj, by);
        }
        let frame = self.frame;
        for pose in self.prev.iter_mut().filter(|p| p.seen == frame) {
            pose.model = Mat4::from_translation(by) * pose.model;
        }
    }

    /// Call after `begin`, which forgets the last frame's time on a cut.
    pub(crate) fn game_time(&mut self, now: f32) -> f32 {
        self.time.replace(now).unwrap_or(now)
    }

    pub(crate) fn cut(&self) -> bool {
        self.cut
    }

    pub(crate) fn pose(&self, (slot, id): (u32, u32)) -> Option<(Mat4, &[Mat4])> {
        let seen = self.prev.get(slot as usize)?;
        let last = self.frame > 0 && seen.seen == self.frame && seen.id == id;
        let skin = self.prev_skins.get(&id).map_or(&[][..], Vec::as_slice);
        last.then_some((seen.model, skin))
    }

    pub(crate) fn record(&mut self, (slot, id): (u32, u32), model: Mat4, palette: &[Mat4]) {
        let at = slot as usize;
        if self.next.len() <= at {
            self.next.resize(at + 1, UNSEEN);
        }
        let seen = self.frame + 1;
        self.next[at] = Seen { seen, id, model };
        if !palette.is_empty() {
            self.next_skins.insert(id, palette.to_vec());
        }
    }

    pub(crate) fn end(&mut self) {
        std::mem::swap(&mut self.prev, &mut self.next);
        std::mem::swap(&mut self.prev_skins, &mut self.next_skins);
        self.frame += 1;
    }

    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }
}

/// A still unskinned object keeps `motion` 0: the shader's product is the same.
pub(crate) fn track(
    history: &mut MotionHistory,
    at: (u32, u32),
    (model, palette): (Mat4, &[Mat4]),
    joints: &mut Vec<JointMatrix>,
    instance: &mut InstanceData,
) {
    if let Some((prev, skin)) = history.pose(at) {
        let still = palette.is_empty() && skin.is_empty() && prev == model;
        if !still {
            // +1: the upload puts the identity at element 0;
            // `vertex_to_world_prev` reads `bones[motion]`.
            instance.motion = joints.len() as u32 + 1;
            joints.push(prev.to_cols_array());
        }
        if !palette.is_empty() {
            let skin = match skin.len() == palette.len() {
                true => skin,
                false => palette,
            };
            joints.extend(skin.iter().map(Mat4::to_cols_array));
        }
    }
    history.record(at, model, palette);
}
