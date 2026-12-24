//! The picture as the last level of its object's `LODGroup`.

use rusty_components::{LodGroupComponent, LodLevel};
use rusty_scene::Scene;

use super::subject::Subject;
use super::{DEFAULT_HEIGHT, SHADER};

/// Worked out, and refused, before anything is drawn or written.
pub(super) struct Plan {
    root: u32,
    group: LodGroupComponent,
    /// An earlier bake's pictures.
    stale: Vec<u32>,
}

pub(super) fn is_picture(scene: &Scene, id: u32) -> bool {
    let worn = scene.material_entry_at(id, 0);
    worn.is_some_and(|(_, m)| m.shader.as_deref() == Some(SHADER))
}

impl Plan {
    pub(super) fn of(
        scene: &Scene,
        root: u32,
        subject: &Subject,
        height: Option<f32>,
    ) -> Result<Self, String> {
        let group = scene.world.lod_group(root).map(|g| g.clone());
        let mut group = group.unwrap_or_else(|| LodGroupComponent {
            levels: vec![LodLevel {
                screen_height: 0.0,
                renderers: subject.drawn.clone(),
                ..LodLevel::default()
            }],
            size: subject.size(),
            ..LodGroupComponent::default()
        });
        let mut stale = Vec::new();
        let pictures = |l: &LodLevel| {
            !l.renderers.is_empty() && l.renderers.iter().all(|&r| is_picture(scene, r))
        };
        while let Some(old) = group.levels.pop_if(|l| pictures(l)) {
            stale.extend(old.renderers);
        }
        let finer = group.levels.iter().rev().nth(1);
        let ceiling = finer.map_or(1.0, |l| l.screen_height);
        let last = group.levels.last_mut().ok_or("its LODGroup has no level")?;
        let height = match height {
            Some(height) => height,
            None if last.screen_height > 0.0 => last.screen_height,
            None => DEFAULT_HEIGHT.min(ceiling * 0.5),
        };
        if !(height > 0.0 && height <= ceiling) {
            return Err(format!(
                "height must be over 0 and at most {ceiling}, where the level before begins"
            ));
        }
        last.screen_height = height;
        Ok(Self { root, group, stale })
    }

    pub(super) fn apply(mut self, scene: &mut Scene, picture: u32) -> Result<(), String> {
        for old in self.stale {
            if scene.world.contains(old) {
                scene.destroy_entity(old);
            }
        }
        scene.set_parent(picture, Some(self.root))?;
        self.group.levels.push(LodLevel {
            screen_height: 0.0,
            renderers: vec![picture],
            ..LodLevel::default()
        });
        scene.world.set_lod_group(self.root, Some(self.group));
        Ok(())
    }
}
