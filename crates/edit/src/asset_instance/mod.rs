use glam::Vec3;

use crate::lod_instance::instantiate_lod_set;
use crate::rehydrate::{self as reimports, Rig};
use rusty_asset::{Imported, ImportedAsset};
use rusty_components::{ColliderComponent, MaterialComponent};
use rusty_scene::rehydrate;
use rusty_scene::Scene;

pub fn instantiate_asset(
    scene: &mut Scene,
    reference: &str,
    name: Option<&str>,
    position: Vec3,
) -> Result<u32, String> {
    if !reference.contains(rusty_asset::REF_SEPARATOR) && rusty_asset::is_model_path(reference) {
        let asset = rusty_asset::import_and_sync_sidecar(std::path::Path::new(reference))
            .map_err(|e| e.to_string())?;
        let root = crate::model_instance::instantiate_model(scene, reference, &asset, position);
        if let Some(name) = name {
            scene.world.set_name(root, name.to_string());
        }
        return Ok(root);
    }
    let asset_ref = rusty_asset::AssetRef::parse(reference).map_err(|e| e.to_string())?;
    let asset = rusty_asset::import_and_sync_sidecar(std::path::Path::new(&asset_ref.path))
        .map_err(|e| e.to_string())?;
    let (path, sub) = (&asset_ref.path, &asset_ref.sub_object);
    instantiate_imported(scene, path, &asset, sub, name, position)
}

/// With its break pieces.
pub fn instantiate_imported(
    scene: &mut Scene,
    path: &str,
    asset: &Imported,
    sub: &str,
    name: Option<&str>,
    position: Vec3,
) -> Result<u32, String> {
    let mesh = match asset.sub_mesh(sub) {
        Some(_) => None,
        None => match rusty_asset::lod::lod_set(asset, sub) {
            Some(set) => return instantiate_lod_set(scene, path, asset, &set, name, position),
            // A whole named by its node.
            None => crate::break_instance::whole_mesh(asset, sub),
        },
    };
    let mesh = mesh.as_deref().unwrap_or(sub);
    let label = name.unwrap_or(sub);
    let id = instantiate_sub(scene, path, asset, mesh, Some(label), position)?;
    crate::break_instance::attach(scene, path, asset, sub, id)?;
    Ok(id)
}

/// No pieces: a model's node or a set's level.
pub(crate) fn instantiate_sub(
    scene: &mut Scene,
    path: &str,
    asset: &Imported,
    sub: &str,
    name: Option<&str>,
    position: Vec3,
) -> Result<u32, String> {
    let reference = rusty_asset::AssetRef::new(path, sub)
        .map_err(|e| e.to_string())?
        .to_string_ref();
    let Some(sub_mesh) = asset.sub_mesh(sub) else {
        return Err(format!(
            "asset reference '{reference}' has no such sub-object"
        ));
    };

    let label = name.unwrap_or(sub);
    let id = scene.add_entity(label.to_string());
    if let Some(mut transform) = scene.world.transform_mut(id) {
        transform.position = position;
    }
    scene.world.set_mesh(
        id,
        Some(rehydrate::asset_mesh_component_of(
            &reference,
            sub_mesh,
            asset
                .revision_of(sub)
                .unwrap_or_else(rusty_asset::MeshRevision::next),
        )),
    );
    scene.sync_skeleton(id);
    give_animator(scene, id);

    apply_material(scene, id, asset, sub);
    if sync_collider(scene, id, path, asset, sub) {
        scene.update_all_colliders();
    }
    Ok(id)
}

fn give_animator(scene: &mut Scene, id: u32) {
    let first = scene.world.mesh(id).and_then(|m| {
        m.skin.as_ref()?;
        m.clips.first().map(|c| c.name.clone())
    });
    if let Some(name) = first {
        scene.world.set_animator(
            id,
            Some(rusty_components::AnimatorComponent {
                base: rusty_components::Playback {
                    current_clip: name,
                    ..Default::default()
                },
                speed: 1.0,
                is_playing: true,
                ..Default::default()
            }),
        );
    }
}

/// A slot's key is its material's name, so it wears the library's material of that name, now or
/// once one is defined. An unnamed material, or a run with none, takes the engine's default.
fn apply_material(scene: &mut Scene, id: u32, asset: &ImportedAsset, sub: &str) {
    let runs = asset
        .sub_mesh(sub)
        .map(|s| &s.ranges[..])
        .unwrap_or_default();
    let name_of = |idx: usize| asset.materials.get(idx).map(|m| m.name.as_str());
    let keys: Vec<Option<&str>> = runs
        .iter()
        .map(|run| run.material.and_then(name_of).filter(|n| !n.is_empty()))
        .collect();
    if keys.is_empty() || keys.iter().any(Option::is_none) {
        crate::authoring::attach_default_material(scene, id);
    }
    if keys.iter().all(Option::is_none) {
        return;
    }
    let fallback = rusty_components::material::entity_material_key(id);
    let materials = keys
        .into_iter()
        .map(|k| k.map_or_else(|| fallback.clone(), str::to_string))
        .collect();
    scene
        .world
        .set_material(id, Some(MaterialComponent { materials }));
}

fn sync_collider(scene: &mut Scene, id: u32, path: &str, asset: &ImportedAsset, sub: &str) -> bool {
    let settings = rusty_asset::sidecar::load(std::path::Path::new(path)).unwrap_or_default();
    let Some(entry) = settings.colliders.get(sub) else {
        return false;
    };
    let mut collider =
        ColliderComponent::from_mesh_bounds(entry.kind.is_convex(), Vec3::ZERO, Vec3::ZERO);
    collider.collision_mesh =
        (entry.mesh.as_deref()).map(|name| collision::collision_mesh(path, asset, name));
    let own = asset.sub_mesh(sub).and_then(|s| s.bounds());
    if own.is_none() && collider.built_collision_mesh().is_none() {
        return false;
    }
    rehydrate::refit_collider(&mut collider, own);
    scene.world.set_collider(id, Some(collider))
}

/// Sub-objects named as another's collision mesh: a whole-model spawn skips them.
pub fn collision_sub_objects(path: &str) -> std::collections::BTreeSet<String> {
    let settings = rusty_asset::sidecar::load(std::path::Path::new(path)).unwrap_or_default();
    let named = settings.colliders.into_values().filter_map(|c| c.mesh);
    named.collect()
}

pub mod collision;
mod humanoid;

pub use humanoid::set_humanoid;

#[doc(hidden)]
pub mod humanoid_fixture;
#[cfg(test)]
mod humanoid_tests;
#[cfg(test)]
mod mesh_lods_tests;
#[cfg(test)]
mod multi_material_tests;
#[cfg(test)]
mod names_tests;
#[cfg(test)]
mod separator_tests;
#[cfg(test)]
mod tests;

pub fn set_lightmap_uv_settings(
    scene: &mut Scene,
    path: &str,
    settings: rusty_asset::LightmapUvSettings,
) -> Result<usize, String> {
    rusty_asset::sidecar::set_lightmap_uvs(std::path::Path::new(path), settings)
        .map_err(|e| e.to_string())?;
    Ok(reimports::reimport_model(scene, path, Rig::Keep))
}

/// Unchanged, it writes and re-imports nothing.
pub fn set_generate_mesh_lods(scene: &mut Scene, path: &str, on: bool) -> Result<usize, String> {
    let source = std::path::Path::new(path);
    let stored = rusty_asset::sidecar::load(source).map_err(|e| e.to_string())?;
    if stored.generate_mesh_lods == on {
        return Ok(0);
    }
    rusty_asset::sidecar::set_generate_mesh_lods(source, on).map_err(|e| e.to_string())?;
    Ok(reimports::reimport_model(scene, path, Rig::Keep))
}

/// A NaN or unchanged factor changes nothing: no write, no re-import.
pub fn set_model_scale_factor(scene: &mut Scene, path: &str, scale: f32) -> Result<usize, String> {
    let source = std::path::Path::new(path);
    let stored = rusty_asset::sidecar::load(source)
        .map_err(|e| e.to_string())?
        .scale;
    if rusty_asset::scale_factor::sanitize(scale, stored) == stored {
        return Ok(0);
    }
    rusty_asset::sidecar::set_scale(source, scale).map_err(|e| e.to_string())?;
    let refit = |scene: &mut Scene, skip: &_| {
        let before = crate::lod_instance::lod0_extents(scene);
        let ids = reimports::model_writes::reimport_noted_except(scene, path, Rig::Rebuild, skip);
        crate::lod_instance::rescale_groups_over(scene, &ids, &before);
        crate::break_instance::rescale_pieces(scene);
        ids.len() + skip.len()
    };
    // The write log's match, so a link spelling the model another way is found too.
    let model = rusty_core::fs::written::Stale::new(vec![path.to_string()]);
    Ok(crate::prefab::restamp::restamp_models(
        scene,
        |s| model.matches(s),
        refit,
    ))
}

#[cfg(test)]
mod prefab_scale_tests;
#[cfg(test)]
mod scale_tests;

#[cfg(test)]
mod lightmap_tests;
