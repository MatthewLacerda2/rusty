use glam::Mat4;
use rusty_acoustics::{Input, OCCLUDER_LAYERS};
use rusty_components::ColliderShape;
use rusty_core::hash::{content, Content};

use crate::nav_settings::NavMeshSettings;
use crate::physics_material::effective;
use crate::Scene;

/// Whether a sound route goes round it: a static collider that would muffle it, never a trigger
/// nor what moves.
pub fn blocks_routes(scene: &Scene, id: u32) -> bool {
    let world = &scene.world;
    world.is_static(id)
        && world.is_active_in_hierarchy(id)
        && crate::layer_in_mask(world.layer(id), OCCLUDER_LAYERS)
        && (world.collider(id))
            .is_some_and(|c| c.active && !c.is_trigger && effective(&c).sound_blocking > 0.0)
}

/// The active scene's that do.
pub fn occluders(scene: &Scene) -> Vec<u32> {
    let world = &scene.world;
    let blocks = |&id: &u32| scene.in_active_scene(id) && blocks_routes(scene, id);
    let mut ids: Vec<u32> = (world.ids_with_collider().into_iter())
        .filter(blocks)
        .collect();
    ids.sort_unstable();
    ids
}

/// The `occluders`, and what a bake reads of each.
pub fn collider_inputs(scene: &Scene) -> (Vec<u32>, Vec<Input>) {
    let input = |id: u32| {
        let pose = scene.world.world_pose(id)?;
        let mut shape = Content::default();
        let collider = scene.world.collider(id)?;
        // `Debug` prints an `f32` as its shortest round trip, on every platform.
        shape.write(format!("{:?} {:?}", collider.shape, pose.scale).as_bytes());
        if matches!(collider.shape, ColliderShape::Mesh { .. }) {
            geometry(scene, id, &mut shape);
        }
        let at = format!("{:?} {:?}", pose.pos, pose.rot);
        Some((
            id,
            Input {
                shape: short(shape.finish()),
                pose: short(content(at.as_bytes())),
                surface: effective(&collider).sound_absorption.to_bits(),
            },
        ))
    };
    occluders(scene).into_iter().filter_map(input).unzip()
}

/// The mesh the physics builds the shape from.
fn geometry(scene: &Scene, id: u32, hash: &mut Content) {
    let mut write = |positions: &mut dyn Iterator<Item = [f32; 3]>, indices: &[u32]| {
        for f in positions.flatten() {
            hash.write(&f.to_bits().to_le_bytes());
        }
        for i in indices {
            hash.write(&i.to_le_bytes());
        }
    };
    let Some(collider) = scene.world.collider(id) else {
        return;
    };
    let mesh = scene.world.mesh(id);
    if let Some(m) = collider.built_collision_mesh() {
        write(&mut m.positions.iter().copied(), &m.indices);
    } else if let Some(m) = mesh {
        write(&mut m.vertices.iter().map(|v| v.position), &m.indices);
    } else if let Some(m) = &collider.shared_mesh {
        write(&mut m.positions.iter().copied(), &m.indices);
    }
}

/// A `SoundZone`'s box: the unit cube about the origin under `to_world`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HandZone {
    pub id: u32,
    pub to_world: Mat4,
    pub input: Input,
}

/// The active scene's, by id.
pub fn hand_zones(scene: &Scene) -> Vec<HandZone> {
    let world = &scene.world;
    let mut ids = world.ids_with_sound_zone();
    ids.sort_unstable();
    let zone = |id: u32| {
        let zone = world.sound_zone(id)?;
        let on = zone.active && world.is_active_in_hierarchy(id) && scene.in_active_scene(id);
        let place = world.local_to_world(id);
        let boxed = Mat4::from_translation(zone.center) * Mat4::from_scale(zone.size);
        let shape = content(format!("{:?}", zone.size).as_bytes());
        let pose = content(format!("{:?} {place:?}", zone.center).as_bytes());
        on.then_some(HandZone {
            id,
            to_world: place * boxed,
            input: Input {
                shape: short(shape),
                pose: short(pose),
                surface: 0,
            },
        })
    };
    ids.into_iter().filter_map(zone).collect()
}

/// Of the settings that say where a navmesh lets one stand; never 0.
pub fn floor_hash(settings: &NavMeshSettings) -> u32 {
    let shape = NavMeshSettings {
        areas: Vec::new(),
        ..settings.clone()
    };
    let text = serde_json::to_string(&shape).unwrap_or_default();
    short(content(text.as_bytes())).max(1)
}

fn short(hash: u64) -> u32 {
    (hash ^ (hash >> 32)) as u32
}
