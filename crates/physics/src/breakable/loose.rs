use std::cmp::Reverse;

use rusty_ecs::World;
use rusty_scene::Scene;
use rusty_time::FIXED_DELTA_TIME;

/// Loose pieces alive at once, over every loaded scene.
pub const MAX_PIECES: usize = 256;

/// One tick older; a piece past its `lifetime` is destroyed at the tick's tail.
pub fn age_pieces(scene: &mut Scene) {
    for id in scene.world.ids_with_breakable() {
        let loose = scene.world.breakable(id).and_then(|b| b.loose);
        let Some(age) = loose.map(|age| age.saturating_add(1)) else {
            continue;
        };
        let Some(mut b) = scene.world.breakable_mut(id) else {
            continue;
        };
        b.loose = Some(age);
        let over = b.lifetime > 0.0 && age >= ticks(b.lifetime);
        drop(b);
        if over {
            scene.destroy(id);
        }
    }
}

fn ticks(seconds: f32) -> u32 {
    (seconds / FIXED_DELTA_TIME).round() as u32
}

/// rapier zeroes a body's velocity as it puts it to sleep.
fn settled(world: &World, id: u32, age: u32) -> bool {
    let still = |rb: &rusty_components::RigidBodyComponent| {
        rb.velocity == glam::Vec3::ZERO && rb.angular_velocity == glam::Vec3::ZERO
    };
    age > 0 && world.rigidbody(id).is_none_or(|rb| still(&rb))
}

pub(super) fn hold_limit(scene: &mut Scene) {
    let w = &scene.world;
    let mut alive: Vec<(bool, Reverse<u32>, u32)> = w
        .ids_with_breakable()
        .into_iter()
        .filter_map(|id| Some((id, w.breakable(id)?.loose?)))
        .filter(|&(id, _)| !scene.is_doomed(id))
        .map(|(id, age)| (!settled(w, id, age), Reverse(age), id))
        .collect();
    let over = alive.len().saturating_sub(MAX_PIECES);
    alive.sort_unstable();
    for &(_, _, id) in &alive[..over] {
        scene.destroy(id);
    }
}
