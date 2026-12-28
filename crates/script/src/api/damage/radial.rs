use std::cell::RefCell;
use std::collections::BTreeMap;

use glam::Vec3;
use mlua::{Lua, Table};

use super::cover::{clear, solid_on, SKIN};
use super::{deliver, enter, finite, push, vec_table, Common};
use crate::api::{breakable, ApiCell};
use rusty_physics::{breakable_above, PhysicsWorld};
use rusty_scene::Scene;
use rusty_ui::events::is_under;

pub(super) struct Blast {
    pub(super) origin: Vec3,
    amount: f64,
    inner: f32,
    outer: f32,
    min: f64,
    falloff: f64,
    layer_mask: Option<u32>,
    pub(super) blocking_mask: Option<u32>,
}

impl Blast {
    fn read(origin: Vec3, amount: f64, opts: &Table) -> mlua::Result<Self> {
        let num = |key: &str, default: Option<f64>| -> mlua::Result<f64> {
            let v = opts.get::<Option<f64>>(key)?.or(default).ok_or_else(|| {
                mlua::Error::RuntimeError(format!("Damage.ApplyRadial: opts.{key} is required"))
            })?;
            finite("ApplyRadial", &format!("opts.{key}"), v)
        };
        let outer = num("outer", None)?;
        let inner = num("inner", Some(0.0))?;
        let falloff = num("falloff", Some(1.0))?;
        if !(0.0..=outer).contains(&inner) || falloff <= 0.0 {
            return Err(mlua::Error::RuntimeError(format!(
                "Damage.ApplyRadial: needs 0 <= inner <= outer and falloff > 0 \
                 (inner {inner}, outer {outer}, falloff {falloff})"
            )));
        }
        Ok(Self {
            origin,
            amount: finite("ApplyRadial", "amount", amount)?,
            inner: inner as f32,
            outer: outer as f32,
            min: num("min", Some(0.0))?,
            falloff,
            layer_mask: opts.get("layer_mask")?,
            blocking_mask: opts.get("blocking_mask")?,
        })
    }

    fn damage(&self, scale: f64) -> f64 {
        self.min + (self.amount - self.min) * scale
    }

    fn scale(&self, distance: f32) -> Option<f64> {
        if distance > self.outer {
            return None;
        }
        if distance <= self.inner {
            return Some(1.0);
        }
        let t = ((distance - self.inner) / (self.outer - self.inner)) as f64;
        Some((1.0 - t).max(0.0).powf(self.falloff))
    }
}

struct Row {
    owner: u32,
    receives: bool,
    id: u32,
    body: u32,
    distance: f32,
    point: Vec3,
}

struct Group {
    nearest: Row,
    bodies: Vec<(u32, Vec3, u32)>,
    /// Each `Breakable` reached, at its nearest reached collider's distance and point.
    wholes: Vec<(u32, f32, Vec3)>,
}

fn rows(
    lua: &Lua,
    scene: &Scene,
    physics: &PhysicsWorld,
    blast: &Blast,
    causer: Option<u32>,
) -> Vec<Row> {
    let world = &scene.world;
    let ids = physics.overlap_sphere(blast.origin, blast.outer, |id| {
        solid_on(scene, id, blast.layer_mask) && causer.is_none_or(|c| !is_under(world, id, c))
    });
    let mut rows: Vec<Row> = ids
        .into_iter()
        .filter_map(|id| {
            let point = physics.closest_point_on(id, blast.origin)?;
            let body = world.body_carrier(id).unwrap_or(id);
            let receiver = deliver::receiver(lua, scene, id);
            Some(Row {
                owner: receiver.unwrap_or(body),
                receives: receiver.is_some(),
                id,
                body,
                distance: point.distance(blast.origin),
                point,
            })
        })
        .collect();
    // Owner first: `groups` merges only adjacent rows; `group` takes the first reached as nearest.
    rows.sort_by(|a, b| {
        (a.owner, a.distance, a.id)
            .partial_cmp(&(b.owner, b.distance, b.id))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    rows
}

fn reached(scene: &Scene, physics: &PhysicsWorld, ctx: (&Blast, Option<u32>), row: &Row) -> bool {
    let centre = scene
        .world
        .collider_bounds(row.id)
        .map(|(lo, hi)| (lo + hi) * 0.5);
    clear(scene, physics, ctx, row.owner, row.point)
        || centre.is_some_and(|c| clear(scene, physics, ctx, row.owner, c))
}

fn group(
    scene: &Scene,
    physics: &PhysicsWorld,
    ctx: (&Blast, Option<u32>),
    rows: Vec<Row>,
) -> Option<Group> {
    let mut bodies: Vec<(u32, Vec3, u32)> = Vec::new();
    for r in &rows {
        if !bodies.iter().any(|(b, _, _)| *b == r.body) {
            bodies.push((r.body, r.point, r.id));
        }
    }
    let mut wholes: Vec<(u32, f32, Vec3)> = Vec::new();
    for r in &rows {
        let Some(whole) = breakable_above(&scene.world, r.id) else {
            continue;
        };
        let known = wholes.iter().any(|w| w.0 == whole);
        if !known && reached(scene, physics, ctx, r) {
            wholes.push((whole, r.distance, r.point));
        }
    }
    let nearest = rows.into_iter().find(|r| reached(scene, physics, ctx, r))?;
    Some(Group {
        nearest,
        bodies,
        wholes,
    })
}

fn groups(
    lua: &Lua,
    scene: &Scene,
    physics: &PhysicsWorld,
    blast: &Blast,
    causer: Option<u32>,
) -> Vec<Group> {
    let mut by_owner: Vec<Vec<Row>> = Vec::new();
    for row in rows(lua, scene, physics, blast, causer) {
        match by_owner.last_mut() {
            Some(g) if g[0].owner == row.owner => g.push(row),
            _ => by_owner.push(vec![row]),
        }
    }
    let mut out: Vec<Group> = by_owner
        .into_iter()
        .filter_map(|rows| group(scene, physics, (blast, causer), rows))
        .collect();
    out.sort_by(|a, b| {
        (a.nearest.distance, a.nearest.owner)
            .partial_cmp(&(b.nearest.distance, b.nearest.owner))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    out
}

fn away(scene: &RefCell<Scene>, origin: Vec3, point: Vec3, id: u32) -> Vec3 {
    if point.distance(origin) > SKIN {
        return (point - origin).normalize_or_zero();
    }
    let bounds = scene.borrow().world.collider_bounds(id);
    bounds.map_or(Vec3::ZERO, |(lo, hi)| {
        ((lo + hi) * 0.5 - origin).normalize_or_zero()
    })
}

/// As any body in reach, at its centre: the physics world has not seen it loose yet.
fn push_pieces(scene: &RefCell<Scene>, blast: &Blast, impulse: f32, pieces: &[u32]) {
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

pub(super) fn function(
    lua: &Lua,
    scene: ApiCell<Scene>,
    physics: ApiCell<Option<PhysicsWorld>>,
) -> mlua::Result<mlua::Function> {
    type Args = (f32, f32, f32, f64, Table);
    lua.create_function(move |lua, (x, y, z, amount, opts): Args| {
        let _depth = enter(lua, "ApplyRadial")?;
        let origin = Vec3::new(x, y, z);
        finite("ApplyRadial", "the origin", origin.length() as f64)?;
        let blast = Blast::read(origin, amount, &opts)?;
        let common = Common::read("ApplyRadial", Some(&opts))?;
        let cells = (scene, physics);
        let scene = &*scene.get(lua)?;
        let found = gather(lua, scene, &*physics.get(lua)?, &blast, common.causer);
        let results = lua.create_table()?;
        let mut sensed: BTreeMap<u32, f64> = BTreeMap::new();
        for g in found {
            let Some(scale) = blast.scale(g.nearest.distance) else {
                continue;
            };
            let owner = g.nearest.owner;
            let active = scene.borrow().world.is_active_in_hierarchy(owner);
            let damage = blast.damage(scale);
            let perceiver = rusty_ai::perception::perceiver_of(&scene.borrow(), g.nearest.id);
            if let Some(p) = perceiver {
                let most = sensed.entry(p).or_insert(damage);
                *most = most.max(damage);
            }
            let mut answered = None;
            if g.nearest.receives && active {
                let event = common.event(lua, "radial")?;
                event.set("origin", vec_table(lua, origin)?)?;
                event.set("distance", g.nearest.distance)?;
                let taken = deliver::call(lua, g.nearest.owner, damage, &event)?;
                let row = lua.create_table()?;
                row.set("id", g.nearest.owner)?;
                row.set("amount", taken)?;
                row.set("distance", g.nearest.distance)?;
                results.push(row)?;
                answered = Some(taken);
            }
            for (whole, distance, point) in g.wholes {
                let own = || blast.scale(distance).map(|s| blast.damage(s));
                let Some(damage) = answered.or_else(own) else {
                    continue;
                };
                let hit = breakable::hit(lua, cells, whole, damage, Some(point))?;
                let Some(broken) = hit else {
                    continue;
                };
                push_pieces(scene, &blast, common.impulse, &broken.pieces);
                breakable::tell(lua, &broken)?;
            }
            let strength = common.impulse * scale as f32;
            for (body, point, id) in g.bodies {
                let dir = away(scene, origin, point, id);
                push(lua, body, dir * strength, point)?;
            }
        }
        for (p, damage) in sensed {
            let hit = (damage, common.kind.as_str());
            deliver::sense(scene, p, common.instigator, origin, hit);
        }
        Ok(results)
    })
}

/// The groups, found under the scene and physics borrows, which end before any handler runs.
fn gather(
    lua: &Lua,
    scene: &RefCell<Scene>,
    physics: &RefCell<Option<PhysicsWorld>>,
    blast: &Blast,
    causer: Option<u32>,
) -> Vec<Group> {
    let physics = physics.borrow();
    let Some(world) = physics.as_ref() else {
        return Vec::new();
    };
    groups(lua, &scene.borrow(), world, blast, causer)
}
