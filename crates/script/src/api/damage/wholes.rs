use std::cell::RefCell;

use glam::Vec3;
use mlua::Lua;

use super::radial::Blast;
use crate::api::breakable::{self, Cells};
use rusty_scene::Scene;

/// A `Breakable` a blast reached, at its nearest reached collider's distance and point.
pub(super) type Whole = (u32, f32, Vec3);

/// `answered`: what the group's `OnTakeDamage` returned.
pub(super) fn break_each(
    lua: &Lua,
    cells: Cells,
    (blast, impulse): (&Blast, f32),
    wholes: &[Whole],
    answered: Option<f64>,
) -> mlua::Result<()> {
    for &(whole, distance, point) in wholes {
        let own = || blast.scale(distance).map(|s| blast.damage(s));
        let Some(damage) = answered.or_else(own) else {
            continue;
        };
        if let Some(broken) = breakable::hit(lua, cells, whole, damage, Some(point))? {
            push(&*cells.0.get(lua)?, blast, impulse, &broken.pieces);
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
