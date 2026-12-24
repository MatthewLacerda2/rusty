use glam::{Mat4, Vec3};
use std::collections::HashMap;
use std::sync::Arc;

use super::glass::StillGlass;
use crate::gpu::draw_buffers::JointMatrix;
use crate::scene::{Poses, Seen};
use crate::InstanceData;
use rusty_core::collections::Map;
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
            cuts: scene.cameras.cuts.of(base),
            origin: scene.loaded.origin.offset_f32(),
        }
    }

    pub(crate) fn continues(&self, last: &Self) -> bool {
        let view = |k: &Self| (k.scene, k.base, k.playing, k.cuts);
        view(self) == view(last)
    }

    /// What a World position drawn under `last` moved by to be drawn under `self`.
    pub(crate) fn moved_since(&self, last: &Self) -> Vec3 {
        last.origin - self.origin
    }
}

/// A view-projection kept from before a shift of `by`, for positions drawn after it.
pub(crate) fn shifted_view(view_proj: Mat4, by: Vec3) -> Mat4 {
    view_proj * Mat4::from_translation(-by)
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Pose {
    pub model: Mat4,
    pub palette: Vec<Mat4>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Drawn<'a> {
    pub model: Mat4,
    pub palette: &'a [Mat4],
}

struct DrawnStatics {
    poses: Arc<Poses>,
    seen: Seen,
    shift: Vec3,
}

#[derive(Default)]
pub(crate) struct MotionHistory {
    key: Option<HistoryKey>,
    /// By camera entity, not stack place: a camera swapped in there starts with no last frame.
    cameras: HashMap<Option<u32>, Mat4>,
    prev: Map<u32, Pose>,
    next: Map<u32, Pose>,
    prev_statics: Vec<DrawnStatics>,
    next_statics: Vec<DrawnStatics>,
    pub(crate) still: StillGlass,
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
        self.next.clear();
        self.next_statics.clear();
        self.still.begin();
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
        for pose in self.prev.values_mut() {
            pose.model = Mat4::from_translation(by) * pose.model;
        }
        for statics in &mut self.prev_statics {
            statics.shift += by;
        }
    }

    /// Call after `begin`, which forgets the last frame's time on a cut.
    pub(crate) fn game_time(&mut self, now: f32) -> f32 {
        self.time.replace(now).unwrap_or(now)
    }

    pub(crate) fn cut(&self) -> bool {
        self.cut
    }

    pub(crate) fn pose(&self, id: u32) -> Option<Drawn<'_>> {
        if let Some(Pose { model, palette }) = self.prev.get(&id) {
            let model = *model;
            return Some(Drawn { model, palette });
        }
        self.prev_statics.iter().find_map(|statics| {
            let row = statics.poses.row_of(id);
            let row = row.filter(|&row| statics.seen.contains(row))?;
            let model = match statics.poses.world(row) {
                still if statics.shift == Vec3::ZERO => still,
                moved => Mat4::from_translation(statics.shift) * moved,
            };
            Some(Drawn {
                model,
                palette: &[],
            })
        })
    }

    /// Whether one drawn last frame is gone.
    pub(crate) fn lost(&self, shown: impl Fn(u32) -> bool) -> bool {
        self.prev.keys().any(|&id| !shown(id))
    }

    pub(crate) fn drew(&self, poses: &Arc<Poses>) -> bool {
        let same = |s: &DrawnStatics| Arc::ptr_eq(&s.poses, poses) && s.shift == Vec3::ZERO;
        !self.prev_statics.is_empty() && self.prev_statics.iter().all(same)
    }

    pub(crate) fn record_statics(&mut self, poses: Arc<Poses>, seen: Seen) {
        self.next_statics.push(DrawnStatics {
            poses,
            seen,
            shift: Vec3::ZERO,
        });
    }

    pub(crate) fn record(&mut self, id: u32, model: Mat4, palette: &[Mat4]) {
        let pose = Pose {
            model,
            palette: palette.to_vec(),
        };
        self.next.insert(id, pose);
    }

    pub(crate) fn end(&mut self) {
        std::mem::swap(&mut self.prev, &mut self.next);
        self.still.end();
        std::mem::swap(&mut self.prev_statics, &mut self.next_statics);
    }

    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }
}

/// A still unskinned object keeps `motion` 0: the shader's product is the same.
pub(crate) fn track(
    history: &mut MotionHistory,
    id: u32,
    (model, palette): (Mat4, &[Mat4]),
    joints: &mut Vec<JointMatrix>,
    instance: &mut InstanceData,
) {
    if let Some(prev) = history.pose(id) {
        let still = palette.is_empty() && prev.palette.is_empty() && prev.model == model;
        if !still {
            // +1: the upload puts the identity at element 0;
            // `vertex_to_world_prev` reads `bones[motion]`.
            instance.motion = joints.len() as u32 + 1;
            joints.push(prev.model.to_cols_array());
        }
        if !palette.is_empty() {
            let skin = match prev.palette.len() == palette.len() {
                true => prev.palette,
                false => palette,
            };
            joints.extend(skin.iter().map(Mat4::to_cols_array));
        }
    }
    history.record(id, model, palette);
}
