use std::ops::Range;
use std::sync::Arc;

use crate::scene::MeshHandle;
use crate::{MeshId, Renderer};
use rusty_components::mesh::{clip_runs, material_runs, MeshRevision};
use rusty_components::{MaterialAsset, MeshComponent, RenderMode};
use rusty_scene::Scene;

/// What a run of a mesh is of a plant.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Part {
    /// Cut out, and bending or letting light through.
    Leaf,
    /// Solid, and bending.
    Bends,
    /// Neither, as a pot is.
    Still,
    /// Glass.
    Clear,
}

impl Part {
    fn of(material: Option<&MaterialAsset>, sways: bool) -> Self {
        let mode = material.map_or(RenderMode::Opaque, |m| m.render_mode);
        let lets_through = material.is_some_and(|m| m.transmission > 0.0);
        match mode {
            RenderMode::Cutout if sways || lets_through => Self::Leaf,
            _ if material.is_some_and(MaterialAsset::is_transparent) => Self::Clear,
            _ if sways => Self::Bends,
            _ => Self::Still,
        }
    }

    pub(super) fn is_plant(self) -> bool {
        matches!(self, Self::Leaf | Self::Bends)
    }

    fn letter(self) -> char {
        match self {
            Self::Leaf => 'l',
            Self::Bends => 'b',
            Self::Still => 's',
            Self::Clear => 'c',
        }
    }
}

/// What the crown is made of: the leaves, or with none what bends.
pub(super) fn crown(runs: &[(Part, Range<u32>)]) -> Part {
    match runs.iter().any(|(part, _)| *part == Part::Leaf) {
        true => Part::Leaf,
        false => Part::Bends,
    }
}

/// An object that bends in the wind or has leaves, and names no ray mesh.
#[derive(Debug)]
pub(crate) struct Plant {
    /// Its mesh, and which of its runs are what.
    pub shape: MeshHandle,
    /// That and its materials.
    pub look: MeshHandle,
    pub revision: MeshRevision,
    /// One that draws the mesh.
    pub entity: u32,
    pub runs: Vec<(Part, Range<u32>)>,
    materials: Vec<Option<String>>,
}

impl PartialEq for Plant {
    fn eq(&self, other: &Self) -> bool {
        (self.look, self.revision) == (other.look, other.revision)
    }
}

impl Plant {
    /// The runs its colour comes from, each with its material.
    pub(super) fn crown(&self) -> impl Iterator<Item = (usize, Option<&String>)> {
        let crown = crown(&self.runs);
        let runs = self.runs.iter().zip(&self.materials).enumerate();
        let taken = runs.filter(move |(_, ((part, _), _))| *part == crown);
        taken.map(|(at, (_, worn))| (at, worn.as_ref()))
    }
}

impl Renderer {
    /// `None` for what is no plant, or names a ray mesh. Its shaders are built.
    pub(in crate::scene) fn plant_of(
        &mut self,
        scene: &Scene,
        id: u32,
        mesh: &MeshComponent,
    ) -> Option<Arc<Plant>> {
        if mesh.ray_mesh.is_some() || mesh.is_skinned() || !mesh.active_palette().is_empty() {
            return None;
        }
        let worn = scene.world.material(id)?;
        let parts = (0..worn.materials.len()).map(|slot| {
            let material = scene.material_entry_at(id, slot).map(|(_, m)| m);
            let shader = material.and_then(|m| Some((m, m.shader.as_deref()?)));
            let sways = shader.is_some_and(|(m, name)| {
                let layout = self.surface_shaders.built_params(name);
                layout.is_some_and(|l| l.lean(&m.shader_params).is_some())
            });
            Part::of(material, sways)
        });
        let parts: Vec<Part> = parts.collect();
        if !parts.iter().any(|p| p.is_plant()) {
            return None;
        }
        let runs = clip_runs(mesh.index_ranges(), mesh.indices.len() as u32);
        let runs = material_runs(runs, Some(parts.len())).into_iter();
        let letters: String = parts.iter().map(|p| p.letter()).collect();
        let shape = format!("Plant|{letters}|{}", MeshId::from_mesh(mesh).0);
        let look = format!("{shape}|{:?}", worn.materials);
        let meshes = &mut self.retained.meshes;
        Some(Arc::new(Plant {
            shape: meshes.intern(&MeshId(shape)),
            look: meshes.intern(&MeshId(look)),
            revision: mesh.revision,
            entity: id,
            runs: runs.map(|(slot, run)| (parts[slot], run)).collect(),
            materials: worn.materials.iter().cloned().map(Some).collect(),
        }))
    }
}
