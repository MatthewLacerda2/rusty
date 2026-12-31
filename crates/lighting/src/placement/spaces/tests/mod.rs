use glam::Vec3;

use super::{Cut, Opening, Space, Spaces, Volume, CELL};
use crate::placement::Solid;
use rusty_components::ColliderShape;
use rusty_scene::Scene;

mod cuts;
mod dropped;
mod levels;
mod limits;
mod shapes;
mod sizes;
mod streets;

/// The level's boxes, turned as they stand.
pub(in crate::placement) fn solids(scene: &Scene) -> Vec<Solid> {
    let world = &scene.world;
    let mut ids = world.ids_with_collider();
    ids.sort_unstable();
    (ids.into_iter())
        .filter_map(|id| {
            let ColliderShape::Box { size } = world.collider(id)?.shape else {
                return None;
            };
            let pose = world.world_pose(id)?;
            let size = size * world.transform(id)?.scale;
            let mut solid = Solid::cuboid(size * -0.5, size * 0.5);
            for v in &mut solid.vertices {
                *v = pose.pos + pose.rot * *v;
            }
            Some(solid)
        })
        .collect()
}

fn block(min: [f32; 3], max: [f32; 3]) -> Solid {
    Solid::cuboid(Vec3::from(min), Vec3::from(max))
}

/// A closed box of walls round the air from `min` to `max`.
fn room(min: [f32; 3], max: [f32; 3]) -> Vec<Solid> {
    let (min, max) = (Vec3::from(min), Vec3::from(max));
    let mut out = Vec::new();
    for axis in 0..3 {
        for (at, out_to) in [(min, -0.5), (max, 0.5)] {
            let (mut lo, mut hi) = (min - 0.5, max + 0.5);
            lo[axis] = at[axis].min(at[axis] + out_to);
            hi[axis] = at[axis].max(at[axis] + out_to);
            out.push(Solid::cuboid(lo, hi));
        }
    }
    out
}

/// Two rooms 10 m a side and 4 m high; the wall between runs over `z`, in pieces.
fn two_rooms(pieces: &[(f32, f32)]) -> Vec<Solid> {
    let mut all = room([0.0, 0.0, 0.0], [20.5, 4.0, 10.0]);
    all.extend((pieces.iter()).map(|&(a, b)| block([10.0, 0.0, a], [10.5, 4.0, b])));
    all
}

fn find(solids: &[Solid]) -> Spaces {
    Spaces::find(solids, CELL).expect("something solid")
}

/// Those with walls or a roof.
fn walled(s: &Spaces) -> Vec<Space> {
    s.spaces.iter().filter(|s| !s.open).copied().collect()
}

fn doors(s: &Spaces) -> Vec<Opening> {
    let walled = |o: &&Opening| o.spaces.iter().all(|&k| !s.spaces[k].open);
    s.openings.iter().filter(walled).copied().collect()
}
