//! Which material each slot of a model takes.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use rusty_asset::MaterialData;
use rusty_core::paths::relativize;
use rusty_scene::{MaterialAsset, Scene};

use super::faces::{standing, strip};
use super::file::{Faces, Look, Row, Style};
use super::key::{self, is_style_key};
use super::own::{by_hand, own};
use super::recipe::{make, Made, Part};
use crate::authoring::material::measure::{Model, Shape};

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
        let on = Wearer {
            scene,
            style,
            root,
            id,
            fine: finest.get(&id).map_or(&[], Vec::as_slice),
            told: model.materials.iter().any(|m| surface(style, m).is_some()),
            model,
        };
        if !on.told {
            let what =
                "no material names a surface and the style lists none by name, so it is left alone";
            found.notes.insert(format!("{}: {what}", on.model.path));
        }
        on.slots(&mut found)?;
    }
    if models == 0 {
        let what = format!("entity {id} and its children hold no model read from a file");
        found.notes.insert(what);
    }
    Ok(found)
}

fn surface(style: &Style, material: &MaterialData) -> Option<String> {
    let named = || style.names.get(&material.name).cloned();
    material.surface.clone().or_else(named)
}

struct Wearer<'a> {
    scene: &'a Scene,
    style: &'a Style,
    root: &'a Path,
    id: u32,
    model: Model,
    /// The finest LOD's renderers, on a coarser one.
    fine: &'a [u32],
    /// A material of the file has a surface.
    told: bool,
}

impl Wearer<'_> {
    fn slots(&self, found: &mut Found) -> Result<(), String> {
        let mut shape = None;
        let listed = crate::authoring::material::keys(&self.scene.world, self.id);
        for (slot, now) in listed.iter().enumerate().take(self.model.told.len()) {
            if by_hand(self.scene, now, &self.model, slot) {
                found.kept += 1;
                continue;
            }
            let material = self.model.told[slot].1.as_ref();
            let surface = material.and_then(|m| surface(self.style, m));
            let look = surface.as_ref().and_then(|s| self.style.surfaces.get(s));
            let choice = match (look, surface) {
                (Some(Look::Graph(row)), Some(surface)) => {
                    let shape = shape.get_or_insert_with(|| Shape::of(self.scene, self.id));
                    let made = shape
                        .as_ref()
                        .map(|s| self.wear(s, slot, &surface, row, found));
                    made.transpose()?.flatten()
                }
                (None, surface) if self.told => Some(self.white(material, surface, found)),
                // Kept, or nothing known of the model: only what another style set goes back.
                _ => is_style_key(now).then(|| own(self.id, &self.model, slot)),
            };
            found.slots.extend(choice.map(|c| (self.id, slot, c)));
        }
        Ok(())
    }

    /// `None` where the faces have no area: they draw nothing.
    fn wear(
        &self,
        shape: &Shape,
        slot: usize,
        surface: &str,
        row: &Row,
        found: &mut Found,
    ) -> Result<Option<Choice>, String> {
        let model = &self.model;
        let lay = |shape: &Shape, slot| {
            let run = shape.indices(slot);
            let strip = || strip(&shape.positions, &shape.uvs, run);
            row.fit.then(strip).flatten()
        };
        let near = finest_part(self.scene, self.fine, model, slot);
        let near = near.map(|(shape, slot, width)| (width, lay(&shape, slot)));
        let here = || Some((width(shape, model, slot)?, lay(shape, slot)));
        let Some((width, strip)) = near.or_else(here) else {
            return Ok(None);
        };
        let at = Place {
            shape,
            model,
            slot,
            surface,
            row,
        };
        notes(&at, &mut found.notes);
        let part = Part {
            width,
            strip,
            pick: key::pick(
                &relativize(&model.path, self.root),
                surface,
                self.style.seed,
            ),
        };
        let made = make(self.style, surface, row, &part);
        let made = made.map_err(|e| format!("{}: {e}", at.name()))?;
        Ok(Some(Choice::Wear(Box::new(made))))
    }

    fn white(
        &self,
        material: Option<&MaterialData>,
        surface: Option<String>,
        found: &mut Found,
    ) -> Choice {
        let path = &self.model.path;
        let name = material.map_or("<none>", |m| m.name.as_str());
        found.notes.insert(match &surface {
            Some(s) => {
                format!("{path}: no surface {s:?} in the style, so material {name:?} is white")
            }
            None => format!("{path}: material {name:?} names no surface, so it is white"),
        });
        let key = key::missing(&self.style.name, surface.as_deref());
        found.missing.extend(surface);
        Choice::White(key)
    }
}

/// `part_m` where the file gives it, grown as the object is.
fn width(shape: &Shape, model: &Model, slot: usize) -> Option<f32> {
    let size = shape.size(slot)?;
    let told = model.told[slot].1.as_ref().and_then(|m| m.part_m);
    Some(told.map_or(size.w50, |m| m * shape.scale))
}

/// Coarser LODs' renderers, each with the finest level's: a wall or a walk must not change its
/// look as it goes away.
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

fn finest_part(
    scene: &Scene,
    finest: &[u32],
    model: &Model,
    slot: usize,
) -> Option<(Shape, usize, f32)> {
    let index = model.told[slot].0?;
    finest.iter().find_map(|&id| {
        let fine = Model::of(scene, id).filter(|m| m.path == model.path)?;
        let run = fine.told.iter().position(|(i, _)| *i == Some(index))?;
        let shape = Shape::of(scene, id)?;
        let width = width(&shape, &fine, run)?;
        Some((shape, run, width))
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
