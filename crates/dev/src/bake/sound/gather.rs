use glam::Vec3;

use rusty_acoustics::{BakedFrom, Settings};
use rusty_lighting::occlusion::Reach;
use rusty_lighting::placement::spaces::Volume;
use rusty_lighting::placement::Solid;
use rusty_navigation::NavigationGraph;
use rusty_physics::collider_world_triangles;
use rusty_scene::lighting::occlusion::FloorSource;
use rusty_scene::physics_material::effective;
use rusty_scene::sound_paths::{collider_inputs, floor_hash, hand_zones};
use rusty_scene::Scene;

/// All a bake reads, so it runs off the scene's thread.
pub struct SoundInput {
    pub(super) from: BakedFrom,
    pub(super) solids: Vec<Solid>,
    /// Of each solid, the part of a sound that meets it, `0..1`.
    pub(super) absorbs: Vec<f32>,
    pub(super) by_hand: Vec<Volume>,
    /// Where a head can be, a box over each walkable place; `None` with no navmesh to say.
    pub(super) floor: Option<Floor>,
}

pub(super) struct Floor {
    pub columns: Vec<(Vec3, Vec3)>,
    /// How far each box is widened, to reach the walls the walkable floor stops short of.
    pub inset: f32,
}

impl SoundInput {
    pub fn gather(scene: &Scene, nav: Option<&NavigationGraph>, settings: Settings) -> Self {
        let (ids, colliders) = collider_inputs(scene);
        let solid = |id: u32| {
            let t = collider_world_triangles(scene, id)?;
            let solid = Solid {
                vertices: t.vertices,
                triangles: t.triangles,
                convex: t.convex,
                collider: true,
            };
            let material = effective(&*scene.world.collider(id)?);
            Some((solid, material.sound_absorption))
        };
        let (solids, absorbs) = ids.into_iter().filter_map(solid).unzip();
        let zones = hand_zones(scene);
        let reach = crate::bake::occlusion::reach(scene, nav);
        let told = reach.source == FloorSource::Navmesh;
        Self {
            solids,
            absorbs,
            by_hand: (zones.iter())
                .filter_map(|z| Volume::new(z.to_world))
                .collect(),
            floor: told.then(|| floor(&reach)),
            from: BakedFrom {
                settings,
                cell: 0.0,
                floor: if told {
                    floor_hash(&scene.nav_settings)
                } else {
                    0
                },
                colliders,
                hand_zones: zones.iter().map(|z| z.input).collect(),
            },
        }
    }
}

fn floor(reach: &Reach) -> Floor {
    Floor {
        columns: reach.standable_columns().to_vec(),
        inset: reach.inset,
    }
}
