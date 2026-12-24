//! The picture as the last level of its object's `LODGroup`.

use glam::{Mat3, Mat4, Vec3};

use rusty_components::{LodGroupComponent, LodLevel, TransformComponent};
use rusty_scene::Scene;

use super::subject::Subject;
use super::{DEFAULT_HEIGHT, DIR};

/// The entity whose `LODGroup` the picture joins, and its place in the object baked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Holder {
    pub id: u32,
    /// Where the picture's up axis stands, in the object's space.
    pub at: Vec3,
    /// The picture as the holder's child, unturned in the object's space.
    place: Mat4,
}

impl Holder {
    /// `root`, or the one `LODGroup` under it that holds all it shows, as an import makes.
    pub(super) fn of(scene: &Scene, root: u32) -> Result<Self, String> {
        let world = &scene.world;
        if world.has_lod_group(root) {
            return Ok(Self::itself(root));
        }
        let shown: Vec<u32> = (world.self_and_descendants(root))
            .filter(|&id| super::subject::is_shown(scene, id))
            .collect();
        let holds = |group: u32, id: u32| {
            let group = world.lod_group(group);
            group.is_some_and(|g| g.renderers().any(|r| r == id))
        };
        let groups: Vec<u32> = (world.self_and_descendants(root))
            .filter(|&id| world.is_active_in_hierarchy(id))
            .filter(|&group| shown.iter().any(|&id| holds(group, id)))
            .collect();
        match groups[..] {
            [] => Ok(Self::itself(root)),
            [group] if shown.iter().all(|&id| holds(group, id)) => Self::under(scene, root, group),
            _ => Err(format!(
                "it has no LODGroup of its own, and the ones under it (entities {groups:?}) do not \
                 share one picture: bake each by its id, or give the object one LODGroup over all"
            )),
        }
    }

    fn itself(id: u32) -> Self {
        Self {
            id,
            at: Vec3::ZERO,
            place: Mat4::IDENTITY,
        }
    }

    fn under(scene: &Scene, root: u32, id: u32) -> Result<Self, String> {
        let chain = scene.world.self_and_ancestors(id);
        let chain = chain.take_while(|&up| up != root);
        let own = |up| scene.world.transform(up).map(|t| t.to_matrix());
        let to_root = (chain.filter_map(own)).fold(Mat4::IDENTITY, |below, up| up * below);
        let place = Mat4::from_mat3(Mat3::from_mat4(to_root).inverse());
        match place.is_finite() {
            true => Ok(Self {
                id,
                at: to_root.w_axis.truncate(),
                place,
            }),
            false => Err(format!("its LODGroup, entity {id}, is scaled to nothing")),
        }
    }
}

/// Worked out, and refused, before anything is drawn or written.
pub(super) struct Plan {
    holder: Holder,
    group: LodGroupComponent,
    /// An earlier bake's pictures.
    stale: Vec<u32>,
}

/// By its mesh: its material may wear any shader.
pub(super) fn is_picture(scene: &Scene, id: u32) -> bool {
    let mesh = scene.world.mesh(id);
    let file = mesh.as_ref().and_then(|m| m.asset_ref.as_deref());
    file.and_then(|f| f.strip_prefix(DIR))
        .is_some_and(|f| f.starts_with('/'))
}

impl Plan {
    pub(super) fn of(
        scene: &Scene,
        subject: &Subject,
        height: Option<f32>,
    ) -> Result<Self, String> {
        let group = scene.world.lod_group(subject.holder.id).map(|g| g.clone());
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
        Ok(Self {
            holder: subject.holder,
            group,
            stale,
        })
    }

    pub(super) fn apply(mut self, scene: &mut Scene, picture: u32) -> Result<(), String> {
        for old in self.stale {
            if scene.world.contains(old) {
                scene.destroy_entity(old);
            }
        }
        scene.set_parent(picture, Some(self.holder.id))?;
        if let Some(mut own) = scene.world.transform_mut(picture) {
            *own = TransformComponent::from_matrix(self.holder.place);
        }
        self.group.levels.push(LodLevel {
            screen_height: 0.0,
            renderers: vec![picture],
            ..LodLevel::default()
        });
        scene.world.set_lod_group(self.holder.id, Some(self.group));
        Ok(())
    }
}
