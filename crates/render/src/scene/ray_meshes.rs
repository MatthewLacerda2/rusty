//! The shapes rays hit in place of a mesh (`MeshComponent::ray_mesh`), never uploaded as a
//! mesh, so no pass can draw one.

mod plants;

use std::collections::BTreeMap;
use std::path::Path;

use super::handles::{MeshHandle, MeshHandles};
use super::{RenderObject, Retained};
use crate::debug_meshes::has_geometry;
use crate::rays::{face, MeshTree};
use crate::MeshId;
use rusty_components::mesh::MeshRevision;
use rusty_core::fs::written::Stale;
use rusty_scene::mesh_library::{Geometry, MeshLibrary};
use rusty_scene::serialize::asset_ref_file;

pub(crate) use plants::Nursery;
pub(super) use plants::Plant;
use plants::Plants;

const KIND: &str = "RayMesh|";

pub(crate) fn mesh_id(spec: &str) -> MeshId {
    MeshId(format!("{KIND}{spec}"))
}

/// What an object names, loaded or not.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RayMesh {
    pub mesh: MeshHandle,
    pub color: [f32; 3],
}

impl RayMesh {
    /// Its front only: a ray from a leaf inside the shape leaves it. Square roots, for a dark
    /// leaf's sake.
    pub(crate) fn face(&self) -> u32 {
        let byte = |c: f32| (c.clamp(0.0, 1.0).sqrt() * 255.0).round() as u32;
        let [r, g, b] = self.color.map(byte);
        face::FRONT | face::STANDS_IN | (r | g << 8 | b << 16) << face::COLOR_SHIFT
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Source {
    #[default]
    Unread,
    Library(MeshRevision),
    File {
        existed: bool,
    },
}

#[derive(Default)]
struct Kept {
    users: usize,
    source: Source,
    shape: Option<Shape>,
}

pub(crate) struct Shape {
    pub revision: MeshRevision,
    geometry: Geometry,
}

impl Shape {
    pub(super) fn of(revision: MeshRevision, geometry: &Geometry) -> Option<Self> {
        has_geometry(&geometry.0, &geometry.1).then(|| Self {
            revision,
            geometry: geometry.clone(),
        })
    }

    /// `None` for one with no triangles.
    pub(crate) fn read(library: &MeshLibrary, spec: &str) -> Option<Self> {
        if let Some(entry) = library.get(spec) {
            return Self::of(entry.revision, entry.geometry());
        }
        let mesh = crate::passes::particles::mesh_for_spec(spec);
        Self::of(
            mesh.revision,
            &(mesh.vertices.clone(), mesh.indices.clone()),
        )
    }

    /// One run: every triangle has the entity's one colour.
    pub(crate) fn tree(&self) -> MeshTree {
        let (vertices, indices) = &self.geometry;
        MeshTree::build(vertices, indices, std::iter::once(0..indices.len() as u32))
    }
}

/// One scene's, each while an object names it.
#[derive(Default)]
pub(crate) struct RayMeshes {
    kept: BTreeMap<MeshHandle, Kept>,
    pub(super) plants: Plants,
}

impl RayMeshes {
    pub(super) fn count(&mut self, old: Option<&RenderObject>, new: Option<&RenderObject>) {
        self.plants.count(old, new);
        let named = |o: Option<&RenderObject>| o.and_then(|o| Some(o.ray_mesh?.mesh));
        let (old, new) = (named(old), named(new));
        if let Some(mesh) = new {
            self.kept.entry(mesh).or_default().users += 1;
        }
        if let Some(mesh) = old {
            let kept = self.kept.get_mut(&mesh).expect("counted with it");
            kept.users -= 1;
            if kept.users == 0 {
                self.kept.remove(&mesh);
            }
        }
    }

    /// Reads what is new, edited or written again; whether a shape changed.
    pub(super) fn refresh(&mut self, library: &MeshLibrary, handles: &MeshHandles) -> bool {
        let mut changed = false;
        for (&mesh, kept) in &mut self.kept {
            let spec = handles.id(mesh).0.strip_prefix(KIND);
            let spec = spec.expect("interned by `mesh_id`");
            let source = match library.get(spec) {
                Some(entry) => Source::Library(entry.revision),
                None => match kept.source {
                    Source::File { .. } => continue,
                    _ => Source::File {
                        existed: file_exists(spec),
                    },
                },
            };
            if source == kept.source {
                continue;
            }
            kept.source = source;
            let shape = Shape::read(library, spec);
            let revision = |s: &Option<Shape>| s.as_ref().map(|s| s.revision);
            changed |= revision(&shape) != revision(&kept.shape);
            kept.shape = shape;
        }
        changed
    }

    pub(crate) fn of(&self, object: &RenderObject) -> Option<RayMesh> {
        let named = object.ray_mesh.filter(|r| self.shape(r.mesh).is_some());
        named.or_else(|| self.plants.of(object))
    }

    pub(crate) fn shape(&self, mesh: MeshHandle) -> Option<&Shape> {
        match self.kept.get(&mesh) {
            Some(kept) => kept.shape.as_ref(),
            None => self.plants.shape(mesh),
        }
    }

    fn forget(&mut self, stale: &Stale, handles: &MeshHandles) {
        self.reread(handles, |file, _| stale.matches(file));
        self.plants.forget(stale);
    }

    fn retry(&mut self, handles: &MeshHandles) {
        self.reread(handles, |file, existed| {
            !existed && Path::new(file).exists()
        });
        self.plants.retry();
    }

    fn reread(&mut self, handles: &MeshHandles, due: impl Fn(&str, bool) -> bool) {
        for (&mesh, kept) in &mut self.kept {
            let Source::File { existed } = kept.source else {
                continue;
            };
            let spec = handles.id(mesh).0.strip_prefix(KIND);
            let file = spec.and_then(asset_ref_file);
            if file.is_some_and(|file| due(&file, existed)) {
                kept.source = Source::Unread;
            }
        }
    }
}

fn file_exists(spec: &str) -> bool {
    asset_ref_file(spec).is_some_and(|file| Path::new(&file).exists())
}

impl Retained {
    /// Those of the files `stale` names, or without it those whose file appeared.
    pub(crate) fn reread_ray_meshes(&mut self, stale: Option<&Stale>) {
        for (_, rs) in &mut self.scenes {
            match stale {
                Some(stale) => rs.ray_meshes.forget(stale, &self.meshes),
                None => rs.ray_meshes.retry(&self.meshes),
            }
        }
    }
}

#[cfg(test)]
#[path = "ray_meshes_tests.rs"]
mod tests;
