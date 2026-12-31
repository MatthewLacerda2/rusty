//! `Material.ApplyStyle`: a style file says how each surface looks, the model says which surface
//! each material is, and the mesh says how large its parts are.

mod bake;
mod class;
mod faces;
mod file;
mod key;
mod marks;
mod own;
mod recipe;
mod rows;
mod slot;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use rusty_asset::MapRef;
use rusty_components::DetailLayer;
use rusty_core::project::ContentRoots;
use rusty_scene::{MaterialAsset, Scene};

pub use key::is_style_key;
pub(super) use key::maps_of;

use file::Style;
use marks::Marks;
use recipe::Made;
use slot::Choice;

use super::MaterialLibrary;

/// What one call did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Applied {
    /// Slots wearing the style, white ones included.
    pub slots: usize,
    /// Slots set by hand.
    pub kept: usize,
    /// Map sets baked, by name.
    pub baked: Vec<String>,
    /// Map sets found already baked.
    pub reused: usize,
    /// Surfaces the style lacks.
    pub missing: BTreeSet<String>,
}

/// Every map is baked before a slot moves, so an error leaves the scene as it was.
pub fn apply_style(
    scene: &mut Scene,
    id: u32,
    path: &str,
    root: &Path,
    dir: &Path,
) -> Result<Applied, String> {
    if !scene.world.contains(id) {
        return Err(format!("no entity {id}"));
    }
    let style = file::read(path, &ContentRoots::new(root))?;
    let found = slot::choose(scene, id, &style, root)?;
    for note in &found.notes {
        log::warn!("[Material] style {:?}: {note}", style.name);
    }
    let mut applied = Applied {
        kept: found.kept,
        missing: found.missing,
        ..Applied::default()
    };
    let (mut assets, made) = sorted(&found.slots);
    let mut ready = Vec::new();
    for m in made.values() {
        ready.push((*m, bake::check(m, &scene.materials, root, dir)?));
    }
    let owed: BTreeSet<&str> = (ready.iter().filter(|(_, r)| !r.baked))
        .map(|(m, _)| m.maps.as_str())
        .collect();
    let sets: BTreeSet<&str> = ready.iter().map(|(m, _)| m.maps.as_str()).collect();
    applied.reused = sets.len() - owed.len();
    let layers = bake_marks(&style, &made, (root, dir), &mut applied)?;
    for (m, mut r) in ready {
        if !r.baked && !applied.baked.contains(&m.maps) {
            bake::bake(&mut r, &m.maps, root, dir)?;
            applied.baked.push(m.maps.clone());
        } else if !r.baked {
            // Its set was baked a moment ago, under another start of the joints.
            r = bake::check(m, &scene.materials, root, dir)?;
        }
        marks::dress(
            &mut r.asset,
            layers.get(m.key.as_str()).cloned(),
            &style,
            dir,
        );
        assets.insert(m.key.clone(), r.asset);
    }
    wear(scene, &found.slots, assets, &mut applied)?;
    Ok(applied)
}

type Sorted<'a> = (BTreeMap<String, MaterialAsset>, BTreeMap<&'a str, &'a Made>);

fn sorted(slots: &[(u32, usize, Choice)]) -> Sorted<'_> {
    let (mut assets, mut made) = Sorted::default();
    for (id, _, choice) in slots {
        match choice {
            Choice::Wear(m) => {
                made.insert(m.key.as_str(), &**m);
            }
            Choice::White(key) => {
                assets.insert(key.clone(), MaterialAsset::default());
            }
            Choice::Own(key) if *key == super::entity_material_key(*id) => {
                assets.insert(key.clone(), MaterialAsset::default());
            }
            Choice::Own(_) => {}
        }
    }
    (assets, made)
}

/// Layers by material key.
fn bake_marks<'a>(
    style: &Style,
    made: &BTreeMap<&'a str, &'a Made>,
    (root, dir): (&Path, &Path),
    applied: &mut Applied,
) -> Result<BTreeMap<&'a str, DetailLayer>, String> {
    let mut maps: BTreeMap<Marks, Option<MapRef>> = BTreeMap::new();
    let mut layers = BTreeMap::new();
    for (key, m) in made {
        let Some((family, layer)) = &m.marks else {
            continue;
        };
        if !maps.contains_key(family) {
            let set = marks::set(style, *family)?;
            let mut ready = bake::check(&set, &MaterialLibrary::new(), root, dir)?;
            match ready.baked {
                true => applied.reused += 1,
                false => {
                    bake::bake(&mut ready, &set.maps, root, dir)?;
                    applied.baked.push(set.maps);
                }
            }
            maps.insert(*family, ready.asset.detail.and_then(|d| d.map));
        }
        let map = maps[family].clone();
        layers.insert(
            *key,
            DetailLayer {
                map,
                ..layer.clone()
            },
        );
    }
    Ok(layers)
}

fn wear(
    scene: &mut Scene,
    slots: &[(u32, usize, Choice)],
    assets: BTreeMap<String, MaterialAsset>,
    applied: &mut Applied,
) -> Result<(), String> {
    // The model's own and white ones may have been changed since.
    let theirs: BTreeSet<&str> = (slots.iter())
        .filter_map(|(_, _, c)| match c {
            Choice::Own(key) | Choice::White(key) => Some(key.as_str()),
            Choice::Wear(_) => None,
        })
        .collect();
    for (key, asset) in assets {
        let held = scene.materials.get(&key);
        if held.is_none() || (held != Some(&asset) && !theirs.contains(key.as_str())) {
            scene.materials.insert(key, asset);
        }
    }
    let mut left: BTreeSet<String> = BTreeSet::new();
    for (id, slot, choice) in slots {
        let key = choice.key();
        applied.slots += usize::from(!matches!(choice, Choice::Own(..)));
        let was = super::keys(&scene.world, *id).get(*slot).cloned();
        if was.as_deref() == Some(key) {
            continue;
        }
        match choice {
            Choice::Own(..) => super::slots::name_slot(&mut scene.world, *id, *slot, key),
            _ => super::set_slot(&mut scene.world, &scene.materials, *id, *slot, key)?,
        }
        left.extend(was.filter(|k| is_style_key(k)));
    }
    let left: Vec<String> = left.into_iter().collect();
    super::drop_unused(scene, &left);
    Ok(())
}

#[cfg(test)]
mod tests;
