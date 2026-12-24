//! The screen-door cross-fade between a piece's stand-in and its objects, on the game clock.

use glam::Vec3;

use super::{kept::Kept, StandIns, World};
use crate::lod::LodSelection;
use crate::scene::{MeshHandle, RenderObject};
use crate::Renderer;
use rusty_scene::{Camera, Scene, SceneId};

/// Unity's `LODGroup.crossFadeAnimationDuration`.
pub(super) const FADE_SECONDS: f32 = 0.5;
const FADE_IN: u8 = 1 << 7;

pub(crate) type Ghosts = Vec<(u32, RenderObject)>;

#[derive(Default)]
pub(super) struct Piece {
    pub(super) members: Option<Vec<u32>>,
    pub(super) kept: Kept,
    pub(super) lightmap_base: Option<u32>,
    since: Option<f32>,
    /// Objects that left the World, held to be drawn.
    pub(super) ghosts: Ghosts,
    /// The 128ths of the pixels the side fading out keeps; 0 is no fade.
    keeps: u8,
}

impl Piece {
    pub(super) fn stand_in(&self, shown: bool) -> Option<u8> {
        match (self.keeps, shown) {
            (0, false) => None,
            (0, true) => Some(0),
            (keeps, true) => Some(keeps | FADE_IN),
            (keeps, false) => Some(keeps),
        }
    }

    fn objects(&self) -> impl Iterator<Item = (u32, u8)> + '_ {
        let arriving = self.members.as_deref().filter(|_| self.keeps != 0);
        let arriving = arriving.into_iter().flatten();
        let arriving = arriving.map(|&id| (id, self.keeps | FADE_IN));
        let leaving = self.ghosts.iter().map(|&(id, _)| (id, self.keeps));
        arriving.chain(leaving)
    }

    /// A switch turned back midway goes on from where it stands.
    fn start(&mut self, now: f32) {
        let done = self
            .since
            .map_or(FADE_SECONDS, |at| (now - at).min(FADE_SECONDS));
        self.since = Some(now - (FADE_SECONDS - done));
    }

    fn end(&mut self, freed: &mut Ghosts) {
        self.since = None;
        self.keeps = 0;
        freed.append(&mut self.ghosts);
    }

    fn arrive(
        &mut self,
        scene: &Scene,
        handle: u32,
        (now, shift): (f32, Vec3),
        fades: bool,
        freed: &mut Ghosts,
    ) {
        let members = scene.members(Some(handle));
        let drawn = members.iter().any(|&id| scene.world.mesh(id).is_some());
        self.kept = Kept::of(scene, handle, &members, shift);
        self.members = Some(members);
        freed.append(&mut self.ghosts);
        if fades && drawn {
            self.start(now);
        } else {
            self.end(freed);
        }
    }

    fn step(&mut self, now: f32, freed: &mut Ghosts) {
        let Some(since) = self.since else {
            return;
        };
        let left = 1.0 - (now - since) / FADE_SECONDS;
        if left > 0.0 {
            // 128 is the bit that marks the side fading in.
            self.keeps = (left * 128.0).round().clamp(1.0, 127.0) as u8;
        } else {
            self.end(freed);
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Seen {
    time: f32,
    shift: Vec3,
    /// A rewritten texture or shader leaves a ghost's keys stale.
    inputs: u64,
}

impl StandIns {
    pub(crate) fn fade_objects(&self, scene: SceneId, camera: &Camera, lod: &mut LodSelection) {
        let world = self.world.as_ref().filter(|w| w.scene == scene);
        for piece in world.iter().flat_map(|w| &w.pieces) {
            if !piece.ghosts.is_empty() {
                piece.kept.select(camera, self.shift, lod);
            }
            for (id, fade) in piece.objects() {
                lod.fade_piece(id, fade);
            }
        }
    }

    pub(crate) fn ghost_meshes(&self) -> impl Iterator<Item = MeshHandle> + '_ {
        let pieces = self.world.iter().flat_map(|w| &w.pieces);
        pieces.flat_map(|p| p.ghosts.iter().map(|(_, o)| o.mesh))
    }

    pub(crate) fn take_ghosts(&mut self, scene: SceneId) -> Vec<Ghosts> {
        let world = self.world.as_mut().filter(|w| w.scene == scene);
        let pieces = world.into_iter().flat_map(|w| &mut w.pieces);
        pieces.map(|p| std::mem::take(&mut p.ghosts)).collect()
    }

    pub(crate) fn keep_ghosts(&mut self, scene: SceneId, ghosts: Vec<Ghosts>) {
        let world = self.world.as_mut().filter(|w| w.scene == scene);
        let pieces = world.into_iter().flat_map(|w| &mut w.pieces);
        for (piece, ghosts) in pieces.zip(ghosts) {
            piece.ghosts = ghosts;
        }
    }
}

impl World {
    pub(super) fn ghosts_into(&mut self, freed: &mut Ghosts) {
        for piece in &mut self.pieces {
            freed.append(&mut piece.ghosts);
        }
    }
}

impl Renderer {
    pub(super) fn release_ghosts(&mut self, freed: Ghosts) {
        if !freed.is_empty() {
            self.retained.residency.ask_release();
        }
        for (_, object) in freed {
            self.retained.objects.release(object.slot);
        }
    }

    /// Before the extract, which drops what left. A frame older than the fade is no start.
    pub(super) fn fade_stand_ins(&mut self, scene: &Scene, shown: &[bool], shift: Vec3) {
        let Some(mut world) = self.stand_ins.world.take() else {
            return;
        };
        let now = scene.shader_time;
        let inputs = self.retained.inputs();
        let recent = world.seen.is_some_and(|seen| {
            (0.0..=FADE_SECONDS).contains(&(now - seen.time))
                && seen.shift == shift
                && seen.inputs == inputs
        });
        let mut freed = Ghosts::new();
        for (at, piece) in world.pieces.iter_mut().enumerate() {
            if !recent {
                piece.end(&mut freed);
            }
            let is_shown = shown.get(at).copied().unwrap_or(false);
            let was_shown = world.shown.get(at).copied().unwrap_or(false);
            let fades = recent && world.objects[at].is_some();
            let handle = (!is_shown)
                .then(|| scene.loaded.handle_of(&world.files[at].piece))
                .flatten();
            match (piece.members.is_some(), handle) {
                (false, Some(handle)) => {
                    let start = fades && was_shown;
                    piece.arrive(scene, handle, (now, shift), start, &mut freed);
                }
                (true, None) => {
                    let members = piece.members.take().unwrap_or_default();
                    let ghosts = match fades && is_shown {
                        true => self.take_departed(scene, &members),
                        false => Ghosts::new(),
                    };
                    if ghosts.is_empty() {
                        piece.end(&mut freed);
                    } else {
                        piece.start(now);
                        piece.ghosts = ghosts;
                    }
                }
                _ => {}
            }
            piece.step(now, &mut freed);
        }
        world.seen = Some(Seen {
            time: now,
            shift,
            inputs,
        });
        self.stand_ins.world = Some(world);
        self.release_ghosts(freed);
    }
}
