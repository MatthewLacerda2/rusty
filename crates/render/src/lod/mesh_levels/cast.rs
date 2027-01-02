//! The level a shadow casts: the one the cameras draw its object at. Shadow maps are drawn first,
//! so it asks what each camera is about to pick.

use super::{Aabb, KeptLevels, LevelEye, Look, MeshLevels};
use crate::{RenderView, ScreenStack, TextureCamera};
use rusty_scene::SceneId;

/// Every camera of a frame, and the levels it last drew. None of them: every mesh casts in full.
#[derive(Default)]
pub(crate) struct CastLevels<'a> {
    eyes: Vec<(LevelEye, Option<&'a KeptLevels>)>,
}

impl<'a> CastLevels<'a> {
    pub(super) fn new(eyes: impl Iterator<Item = (LevelEye, Option<&'a KeptLevels>)>) -> Self {
        Self {
            eyes: eyes.filter(|(eye, _)| eye.threshold > 0.0).collect(),
        }
    }

    /// The finest any camera takes, one that does not see the object included.
    pub(crate) fn of(
        &self,
        (id, slot): (u32, u32),
        mesh: &MeshLevels,
        (bounds, look): (Option<Aabb>, Look),
    ) -> usize {
        let Some(bounds) = bounds else {
            return 0;
        };
        let level = |(eye, kept): &(LevelEye, Option<&KeptLevels>)| {
            let last = kept.map_or(0, |kept| kept.get(id, slot));
            eye.pick(mesh, (bounds, look), last)
        };
        self.eyes.iter().map(level).min().unwrap_or(0)
    }
}

impl RenderView {
    /// `textures`: the render-texture cameras the frame shows.
    pub(crate) fn cast_levels(
        &self,
        scene: SceneId,
        (screen, textures): (&ScreenStack, &[TextureCamera]),
        threshold: f32,
    ) -> CastLevels<'_> {
        let own = screen.cameras.iter().zip(&screen.entities).enumerate();
        let own = own.map(|(at, (cam, &id))| (self, cam, (scene, id, at)));
        let shown = textures.iter().filter_map(|t| {
            let view = self.render_textures.view(&t.target.path())?;
            Some((view, &t.camera, (scene, Some(t.id), 0)))
        });
        CastLevels::new(own.chain(shown).map(|(view, cam, key)| {
            let eye = LevelEye::new(cam, view.scene_size().height, threshold);
            (eye, view.mesh_levels.drawn(key))
        }))
    }
}
