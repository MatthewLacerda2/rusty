use std::cell::RefCell;
use std::collections::BTreeMap;

use glam::Vec3;
use mlua::Lua;

use super::radial::{Blast, Group};
use crate::api::breakable::{self, Cells};
use rusty_physics::pieces_of;
use rusty_scene::Scene;

/// A `Breakable` a blast reached, at its nearest reached collider's distance and point.
pub(super) type Whole = (u32, f32, Vec3);

/// Each whole's pieces before any script answers, for the blast to push once wherever the break
/// comes from: a script that breaks its whole itself leaves the blast nothing to break.
pub(super) type Standing = BTreeMap<u32, Vec<u32>>;

pub(super) fn standing(scene: &Scene, groups: &[Group]) -> Standing {
    let wholes = groups.iter().flat_map(|g| &g.wholes);
    wholes
        .map(|&(whole, ..)| (whole, pieces_of(&scene.world, whole)))
        .collect()
}

/// `answered`: what the group's `OnTakeDamage` returned.
pub(super) fn break_each(
    lua: &Lua,
    cells: Cells,
    (blast, impulse): (&Blast, f32),
    wholes: &[Whole],
    answered: Option<f64>,
    standing: &mut Standing,
) -> mlua::Result<()> {
    for &(whole, distance, point) in wholes {
        let own = || blast.scale(distance).map(|s| blast.damage(s));
        let Some(damage) = answered.or_else(own) else {
            continue;
        };
        let broken = breakable::hit(lua, cells, whole, damage, Some(point))?;
        let scene = &*cells.0.get(lua)?;
        let is_broken = scene
            .borrow()
            .world
            .breakable(whole)
            .is_some_and(|b| b.broken);
        let thrown = is_broken.then(|| standing.remove(&whole)).flatten();
        if let Some(pieces) = thrown {
            push(scene, blast, impulse, &pieces);
        }
        if let Some(broken) = broken {
            breakable::tell(lua, &broken)?;
        }
    }
    Ok(())
}

/// As any body in reach, at its centre: the physics world has not seen it loose yet.
fn push(scene: &RefCell<Scene>, blast: &Blast, impulse: f32, pieces: &[u32]) {
    let world = &mut scene.borrow_mut().world;
    for &piece in pieces {
        let Some((lo, hi)) = world.collider_bounds(piece) else {
            continue;
        };
        let out = (lo + hi) * 0.5 - blast.origin;
        let Some(scale) = blast.scale(out.length()) else {
            continue;
        };
        if let Some(mut rb) = world.rigidbody_mut(piece) {
            let speed = impulse * scale as f32 / rb.mass.max(0.0001);
            rb.velocity += out.normalize_or_zero() * speed;
        }
    }
}
