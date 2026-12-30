//! `Material.ApplyStyle`: a style file says how each surface looks, the model says which surface
//! each material is, and the mesh says how large its parts are.

mod bake;
mod class;
mod faces;
mod file;
mod key;
mod recipe;
mod rows;
mod slot;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use rusty_core::project::ContentRoots;
use rusty_scene::{MaterialAsset, Scene};

pub use key::is_style_key;
pub(super) use key::maps_of;

use recipe::Made;
use slot::Choice;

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
    let mut assets: BTreeMap<String, MaterialAsset> = BTreeMap::new();
    let mut made: BTreeMap<&str, &Made> = BTreeMap::new();
    for (_, _, choice) in &found.slots {
        match choice {
            Choice::Wear(m) => {
                made.insert(&m.key, m);
            }
            Choice::White(key) => {
                assets.insert(key.clone(), MaterialAsset::default());
            }
            Choice::Own(key, asset) => {
                assets.insert(key.clone(), (**asset).clone());
            }
        }
    }
    let mut ready = Vec::new();
    for m in made.values() {
        ready.push((*m, bake::check(m, &scene.materials, root, dir)?));
    }
    let owed: BTreeSet<&str> = (ready.iter().filter(|(_, r)| !r.baked))
        .map(|(m, _)| m.maps.as_str())
        .collect();
    let sets: BTreeSet<&str> = ready.iter().map(|(m, _)| m.maps.as_str()).collect();
    applied.reused = sets.len() - owed.len();
    let count = owed.len();
    for (m, mut r) in ready {
        if !r.baked && !applied.baked.contains(&m.maps) {
            let at = applied.baked.len() + 1;
            log::info!("[Material] baking {} ({at} of {count})", m.maps);
            bake::bake(&mut r, &m.maps, root, dir)?;
            applied.baked.push(m.maps.clone());
        } else if !r.baked {
            // Its set was baked a moment ago, under another start of the joints.
            r = bake::check(m, &scene.materials, root, dir)?;
        }
        assets.insert(m.key.clone(), r.asset);
    }
    wear(scene, &found.slots, assets, &mut applied)?;
    Ok(applied)
}

fn wear(
    scene: &mut Scene,
    slots: &[(u32, usize, Choice)],
    assets: BTreeMap<String, MaterialAsset>,
    applied: &mut Applied,
) -> Result<(), String> {
    let own: BTreeSet<&str> = (slots.iter())
        .filter_map(|(_, _, c)| match c {
            Choice::Own(key, _) => Some(key.as_str()),
            _ => None,
        })
        .collect();
    for (key, asset) in assets {
        let held = scene.materials.get(&key);
        // The model's own material may have been changed since: it is the user's.
        if held.is_none() || (held != Some(&asset) && !own.contains(key.as_str())) {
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
        super::set_slot(&mut scene.world, &scene.materials, *id, *slot, key)?;
        left.extend(was.filter(|k| is_style_key(k)));
    }
    let left: Vec<String> = left.into_iter().collect();
    super::drop_unused(scene, &left);
    Ok(())
}

#[cfg(test)]
mod tests;
