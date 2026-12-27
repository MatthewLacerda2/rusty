//! No rebuild from the model redoes a saved piece's position, so it follows the Scale Factor it was
//! written in (`MeshComponent::offset_scale`): live on a change, and in each document read.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use glam::Vec3;
use serde_json::{json, Value};

use rusty_asset::AssetRef;
use rusty_components::{Entity, MeshComponent};
use rusty_scene::prefab_link::is_model_source;
use rusty_scene::Scene;

/// Each model's sidecar, read once.
#[derive(Default)]
struct Factors(BTreeMap<String, Option<f32>>);

impl Factors {
    fn of(&mut self, path: &str) -> Option<f32> {
        let read = |p: &String| {
            let source = Path::new(p);
            let found = source.exists().then(|| rusty_asset::sidecar::load(source));
            found?.ok().map(|s| s.scale)
        };
        *self.0.entry(path.to_string()).or_insert_with_key(read)
    }

    /// `(ratio, now)` for a piece of `mesh` under a whole drawing `drawn`; `None` to leave it.
    fn change<'a>(
        &mut self,
        mesh: &MeshComponent,
        mut drawn: impl Iterator<Item = &'a MeshComponent>,
    ) -> Option<(f32, f32)> {
        let was = mesh.offset_scale?;
        let path = model_of(mesh)?;
        if !drawn.any(|d| model_of(d).as_ref() == Some(&path)) {
            return None;
        }
        let now = self.of(&path)?;
        let ratio = now / was;
        (ratio.is_finite() && ratio > 0.0 && ratio != 1.0).then_some((ratio, now))
    }
}

fn model_of(mesh: &MeshComponent) -> Option<String> {
    Some(AssetRef::parse(mesh.asset_ref.as_deref()?).ok()?.path)
}

pub(crate) fn stamp(scene: &mut Scene, id: u32) {
    let path = scene.world.mesh(id).and_then(|m| model_of(&m));
    let now = path.and_then(|p| Factors::default().of(&p));
    if let Some(mut mesh) = scene.world.mesh_mut(id) {
        mesh.offset_scale = now;
    }
}

/// A `.prefab` instance's own edit of a piece's position follows too; a whole-model instance's
/// keeps its place.
pub(crate) fn follow_scale(entities: &mut [Entity]) {
    let mut factors = Factors::default();
    let at: BTreeMap<u32, usize> = entities.iter().map(|e| e.id).zip(0..).collect();
    let mesh = |id: u32| at.get(&id).and_then(|&i| entities[i].mesh.as_ref());
    let changes: Vec<(usize, f32, f32)> = (entities.iter().enumerate())
        .filter_map(|(i, e)| {
            let whole = &entities[*at.get(&e.parent_id?)?];
            let levels = whole.lod_group.iter().flat_map(|g| &g.levels);
            let renderers = levels.flat_map(|l| &l.renderers).filter_map(|&r| mesh(r));
            let (ratio, now) =
                factors.change(e.mesh.as_ref()?, whole.mesh.iter().chain(renderers))?;
            Some((i, ratio, now))
        })
        .collect();
    for (i, ratio, now) in changes {
        let entity = &mut entities[i];
        entity.transform.position *= ratio;
        if let Some(mesh) = entity.mesh.as_mut() {
            mesh.offset_scale = Some(now);
        }
        let Some(link) = entity.prefab_link.as_mut() else {
            continue;
        };
        let edits = link.overrides.modifications.iter_mut();
        let edits = edits.filter(|(path, _)| path.starts_with("/transform/position"));
        if is_model_source(&link.source) {
            entity.transform.position = with_edits(entity.transform.position, edits);
        } else {
            edits.for_each(|(_, value)| scale_numbers(value, ratio));
        }
    }
}

/// An edit may name one axis only.
fn with_edits<'a>(
    position: Vec3,
    edits: impl Iterator<Item = (&'a String, &'a mut Value)>,
) -> Vec3 {
    let mut doc = json!({ "transform": { "position": position } });
    for (path, value) in edits {
        if let Some(slot) = doc.pointer_mut(path) {
            *slot = value.clone();
        }
    }
    serde_json::from_value(doc["transform"]["position"].take()).unwrap_or(position)
}

/// A linked piece's baseline moves with it: no override.
pub(crate) fn rescale_pieces(scene: &mut Scene) {
    let mut factors = Factors::default();
    let mut moved = false;
    for id in scene.world.ids_with_mesh() {
        let Some((ratio, now)) = change_of(scene, &mut factors, id) else {
            continue;
        };
        if let Some(mut t) = scene.world.transform_mut(id) {
            t.position *= ratio;
        }
        if let Some(mut mesh) = scene.world.mesh_mut(id) {
            mesh.offset_scale = Some(now);
        }
        if let Some(mut link) = scene.world.prefab_link_mut(id) {
            if let Some(base) = link.baseline.as_mut().map(Arc::make_mut) {
                scale_baseline(base, ratio, now);
            }
        }
        moved = true;
    }
    if moved {
        scene.update_all_colliders();
    }
}

fn change_of(scene: &Scene, factors: &mut Factors, id: u32) -> Option<(f32, f32)> {
    let mesh = scene.world.mesh(id)?;
    mesh.offset_scale?;
    let parent = scene.world.parent_id(id)?;
    let group = scene.world.lod_group(parent);
    let levels = group.iter().flat_map(|g| &g.levels);
    let renderers = levels.flat_map(|l| &l.renderers);
    let ids = std::iter::once(parent).chain(renderers.copied());
    let drawn: Vec<_> = ids.filter_map(|d| scene.world.mesh(d)).collect();
    factors.change(&mesh, drawn.iter().map(|d| &**d))
}

fn scale_baseline(base: &mut Value, ratio: f32, now: f32) {
    let position = base.pointer_mut("/transform/position");
    if let Some(value) = position {
        if let Ok(at) = serde_json::from_value::<Vec3>(value.clone()) {
            *value = json!(at * ratio);
        }
    }
    if let Some(value) = base.pointer_mut("/mesh/offset_scale") {
        *value = json!(now);
    }
}

/// A vector, or one of its axes.
fn scale_numbers(value: &mut Value, ratio: f32) {
    match value {
        Value::Array(items) => items.iter_mut().for_each(|v| scale_numbers(v, ratio)),
        _ => {
            if let Some(n) = value.as_f64() {
                *value = json!(n as f32 * ratio);
            }
        }
    }
}
