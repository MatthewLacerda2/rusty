//! Which material each slot of a model takes.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use rusty_asset::MaterialData;
use rusty_components::material::entity_material_key;
use rusty_core::paths::relativize;
use rusty_scene::{MaterialAsset, Scene};

use super::faces::{standing, strip};
use super::file::{Faces, Look, Row, Style};
use super::key::{self, is_style_key};
use super::recipe::{make, Made, Part};
use crate::asset_instance::material_key;
use crate::authoring::material::measure::{Model, Shape};
use crate::authoring::material_asset_from_import;

pub(super) enum Choice {
    Wear(Box<Made>),
    White(String),
    /// Back to the model's own material.
    Own(String, Box<MaterialAsset>),
}

impl Choice {
    pub fn key(&self) -> &str {
        match self {
            Choice::Wear(made) => &made.key,
            Choice::White(key) | Choice::Own(key, _) => key,
        }
    }
}

#[derive(Default)]
pub(super) struct Found {
    /// `(entity, slot, material)`.
    pub slots: Vec<(u32, usize, Choice)>,
    pub kept: usize,
    pub missing: BTreeSet<String>,
    pub notes: BTreeSet<String>,
}

pub(super) fn choose(scene: &Scene, id: u32, style: &Style, root: &Path) -> Result<Found, String> {
    let mut found = Found::default();
    let ids: Vec<u32> = scene.world.self_and_descendants(id).collect();
    let finest = finest(scene, &ids);
    let mut models = 0;
    for &id in &ids {
        let Some(model) = Model::of(scene, id) else {
            continue;
        };
        models += 1;
        let surface = |m: &MaterialData| {
            let named = || style.names.get(&m.name).cloned();
            m.surface.clone().or_else(named)
        };
        let told = model.materials.iter().any(|m| surface(m).is_some());
        if !told {
            let what =
                "no material names a surface and the style lists none by name, so it is left alone";
            found.notes.insert(format!("{}: {what}", model.path));
        }
        let mut shape = None;
        let listed = crate::authoring::material::keys(&scene.world, id);
        for (slot, now) in listed.iter().enumerate().take(model.told.len()) {
            if by_hand(scene, now, &model, slot) {
                found.kept += 1;
                continue;
            }
            let material = model.told[slot].1.as_ref();
            let look = match material.and_then(surface) {
                Some(surface) => (style.surfaces.get(&surface), Some(surface)),
                None => (None, None),
            };
            let choice = match look {
                (Some(Look::Graph(row)), Some(surface)) => {
                    let shape = shape.get_or_insert_with(|| Shape::of(scene, id));
                    let Some(shape) = shape.as_ref() else {
                        continue;
                    };
                    let fine = finest.get(&id).map_or(&[][..], Vec::as_slice);
                    let width = finest_width(scene, fine, &model, slot)
                        .or_else(|| width(shape, &model, slot));
                    // Faces of no area draw nothing.
                    let Some(width) = width else {
                        continue;
                    };
                    let at = Place {
                        shape,
                        model: &model,
                        slot,
                        surface: &surface,
                        row,
                    };
                    notes(&at, &mut found.notes);
                    let run = shape.indices(slot);
                    let part = Part {
                        width,
                        strip: (row.fit)
                            .then(|| strip(&shape.positions, &shape.uvs, run))
                            .flatten(),
                        pick: key::pick(&relativize(&model.path, root), &surface, style.seed),
                    };
                    let made = make(style, &surface, row, &part);
                    Choice::Wear(Box::new(made.map_err(|e| format!("{}: {e}", at.name()))?))
                }
                (None, surface) if told => {
                    let name = material.map_or("<none>", |m| m.name.as_str());
                    found.notes.insert(match &surface {
                        Some(s) => format!(
                            "{}: no surface {s:?} in the style, so material {name:?} is white",
                            model.path
                        ),
                        None => format!(
                            "{}: material {name:?} names no surface, so it is white",
                            model.path
                        ),
                    });
                    let key = key::missing(&style.name, surface.as_deref());
                    found.missing.extend(surface);
                    Choice::White(key)
                }
                // Kept, or nothing known of the model: only what another style set goes back.
                _ if is_style_key(now) => own(id, &model, slot),
                _ => continue,
            };
            found.slots.push((id, slot, choice));
        }
    }
    if models == 0 {
        let what = format!("entity {id} and its children hold no model read from a file");
        found.notes.insert(what);
    }
    Ok(found)
}

fn own(id: u32, model: &Model, slot: usize) -> Choice {
    match &model.told[slot] {
        (Some(index), Some(data)) => Choice::Own(
            material_key(&model.path, data, *index),
            Box::new(material_asset_from_import(data)),
        ),
        _ => Choice::Own(entity_material_key(id), Box::default()),
    }
}

fn by_hand(scene: &Scene, now: &str, model: &Model, slot: usize) -> bool {
    if is_style_key(now) {
        return false;
    }
    let mut imported = (model.materials.iter().enumerate())
        .map(|(i, data)| (i, material_key(&model.path, data, i)));
    if let Some((_, first)) = imported.find(|(_, key)| key == now) {
        // Another of the model's materials, not this slot's.
        let mine = &model.told[slot];
        let mine = mine.0.zip(mine.1.as_ref());
        return mine.is_none_or(|(i, data)| material_key(&model.path, data, i) != first);
    }
    // A material the file had before a re-import, or the default the model shares.
    if now
        .strip_prefix(&model.path)
        .is_some_and(|k| k.starts_with("::"))
    {
        return false;
    }
    let default = (now.strip_prefix("entity_"))
        .and_then(|k| k.strip_suffix("_material"))
        .is_some_and(|id| id.parse::<u32>().is_ok());
    let asset = scene.materials.get(now);
    !(default && asset.is_none_or(|a| *a == MaterialAsset::default()))
}

/// `part_m` where the file gives it, grown as the object is.
fn width(shape: &Shape, model: &Model, slot: usize) -> Option<f32> {
    let size = shape.size(slot)?;
    let told = model.told[slot].1.as_ref().and_then(|m| m.part_m);
    Some(told.map_or(size.w50, |m| m * shape.scale))
}

/// Coarser LODs' renderers, each with the finest level's: decimation merges parts, and a wall
/// must not change its texture as it goes away.
fn finest(scene: &Scene, ids: &[u32]) -> BTreeMap<u32, Vec<u32>> {
    let mut finest = BTreeMap::new();
    for &id in ids {
        let Some(group) = scene.world.lod_group(id) else {
            continue;
        };
        let mut levels = group.levels.iter().map(|l| &l.renderers);
        let Some(first) = levels.next() else {
            continue;
        };
        for renderer in levels.flatten().filter(|r| !first.contains(r)) {
            finest.insert(*renderer, first.clone());
        }
    }
    finest
}

fn finest_width(scene: &Scene, finest: &[u32], model: &Model, slot: usize) -> Option<f32> {
    let index = model.told[slot].0?;
    finest.iter().find_map(|&id| {
        let fine = Model::of(scene, id).filter(|m| m.path == model.path)?;
        let run = fine.told.iter().position(|(i, _)| *i == Some(index))?;
        width(&Shape::of(scene, id)?, &fine, run)
    })
}

struct Place<'a> {
    shape: &'a Shape,
    model: &'a Model,
    slot: usize,
    surface: &'a str,
    row: &'a Row,
}

impl Place<'_> {
    fn name(&self) -> String {
        let material = self.model.told[self.slot].1.as_ref();
        let name = material.map_or("<none>", |m| m.name.as_str());
        format!("{}: material {name:?} ({})", self.model.path, self.surface)
    }
}

/// What the mesh says against the row.
fn notes(at: &Place, notes: &mut BTreeSet<String>) {
    let run = at.shape.indices(at.slot);
    let Some(stands) = standing(&at.shape.positions, &at.shape.uvs, run) else {
        return;
    };
    let wrong = match at.row.faces {
        Faces::Floor if stands.upright > 0.5 => {
            Some("mostly upright, and the style's row is for a floor")
        }
        Faces::Wall if stands.upright < 0.5 => {
            Some("mostly flat, and the style's row is for a wall")
        }
        _ => None,
    };
    if let Some(wrong) = wrong {
        notes.insert(format!("{} is {wrong}", at.name()));
    }
    if (stands.uv_per_m - 1.0).abs() > 0.02 {
        notes.insert(format!(
            "{}: 1 m of it is {:.2} UV units, not 1, so its texture is not at its real size",
            at.name(),
            stands.uv_per_m
        ));
    }
}
