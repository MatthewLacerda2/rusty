//! A scene load's GPU warm-up: what a prepared scene draws with, one whole resource a step, while
//! the old scene still draws.

mod decode;
mod first_use;
mod plan;

use std::sync::Arc;

use crate::debug_meshes::{stale_uploads, UploadCandidate};
use crate::gpu::pipelines::surface::Compiling;
use crate::gpu::textures::TextureKind;
use crate::scene::{ray_mesh_id, RayShape};
use crate::stats::Uploads;
use crate::{MeshId, Renderer};
use plan::Item;
use rusty_asset::MapRef;
use rusty_scene::serialize::SceneData;

pub struct Warming {
    items: Vec<Item>,
    next: usize,
    /// The first item may take many frames, and what a load starts is started once.
    started: bool,
    decoding: Option<decode::Decoding>,
    compiling: Option<Compiling>,
    pub uploads: Uploads,
    token: Arc<()>,
}

impl std::fmt::Debug for Warming {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Warming")
            .field("items", &self.items)
            .field("next", &self.next)
            .field("uploads", &self.uploads)
            .finish()
    }
}

impl Warming {
    pub fn plan(data: &SceneData) -> Self {
        Self {
            items: plan::items(data),
            next: 0,
            started: false,
            decoding: None,
            compiling: None,
            uploads: Uploads::default(),
            token: Arc::new(()),
        }
    }

    pub fn progress(&self) -> f32 {
        match self.items.len() {
            0 => 1.0,
            n => self.next as f32 / n as f32,
        }
    }

    pub fn is_done(&self) -> bool {
        self.next >= self.items.len()
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

impl Renderer {
    /// Makes the next resource; returns whether it did: `false` when done, or while the next is
    /// still read on a worker (retry next frame).
    pub fn warm_step(&mut self, data: &SceneData, warming: &mut Warming) -> bool {
        if warming.is_done() {
            return false;
        }
        if !std::mem::replace(&mut warming.started, true) {
            self.retained.ray_meshes.clear(); // an earlier load's, never taken
            self.retained.spare_targets.clear();
            if self.holds_ray_shade() {
                plan::joins_traced(&mut warming.items, data);
            }
            let shaders = plan::shaders(&warming.items);
            warming.compiling = self.surface_shaders.compile_ahead(&self.device, shaders);
        }
        let frame = std::mem::take(&mut self.uploads);
        let pages = std::mem::take(&mut self.lightmaps.uploads);
        let made = self.make(data, warming);
        warming
            .uploads
            .add_all(std::mem::replace(&mut self.uploads, frame));
        warming
            .uploads
            .add_all(std::mem::replace(&mut self.lightmaps.uploads, pages));
        warming.next += usize::from(made);
        made
    }

    fn make(&mut self, data: &SceneData, warming: &mut Warming) -> bool {
        let index = warming.next;
        match &warming.items[index] {
            Item::Mesh(entity) => {
                let mesh = data.entities[*entity].mesh.as_ref().expect("planned");
                let id = MeshId::from_mesh(mesh);
                let resident = |id: &MeshId| self.gpu_meshes.get(id).map(|g| g.revision);
                let candidate = UploadCandidate {
                    id: id.clone(),
                    revision: mesh.revision,
                    entity: 0,
                    has_geometry: true,
                };
                if !stale_uploads([candidate], resident).is_empty() {
                    self.upload_geometry(id.clone(), mesh.revision, mesh);
                }
                self.retained.residency.warmed(&warming.token, id);
                true
            }
            Item::Texture(map, kind) => {
                let (map, kind) = (map.clone(), *kind);
                self.retained.residency.warmed_map(&warming.token, &map);
                self.warm_texture(warming, index, &map, kind)
            }
            Item::RayMesh(entity) => {
                let mesh = data.entities[*entity].mesh.as_ref().expect("planned");
                let key = (MeshId::from_mesh(mesh), mesh.revision);
                if let Some(tree) = crate::rays::prebuild(mesh) {
                    self.retained.ray_meshes.insert(key, tree);
                }
                true
            }
            Item::RayShape(spec) => {
                if let Some(shape) = RayShape::read(&data.meshes, spec) {
                    let key = (ray_mesh_id(spec), shape.revision);
                    self.retained.ray_meshes.insert(key, shape.tree());
                }
                true
            }
            Item::Lightmaps => {
                let set = &data.lightmaps;
                let lists = [&set.pages[..], &set.directions[..], &set.masks[..]];
                (self.retained.residency).warmed_lightmaps(&warming.token, lists);
                (self.lightmaps).warm(&self.device, (&self.queue, &self.staging), lists)
            }
            item => self.first_use(data, item, warming.compiling.as_mut()),
        }
    }

    fn warm_texture(
        &mut self,
        warming: &mut Warming,
        index: usize,
        map: &MapRef,
        kind: TextureKind,
    ) -> bool {
        if self.texture_settled(map, kind) {
            self.load_texture_as(map, kind);
            return true;
        }
        let features = self.device.features();
        let decoding = match &mut warming.decoding {
            Some(decoding) => decoding,
            none => none.insert(decode::Decoding::start(
                self.unsettled(&warming.items[index..], index),
                features,
            )),
        };
        match decoding.take(index, map) {
            decode::Taken::Ready(decoded) => self.install_decoded(map, kind, decoded),
            decode::Taken::Waiting => return false,
            decode::Taken::Lost => drop(self.load_texture_as(map, kind)),
        }
        true
    }

    fn unsettled(&self, items: &[Item], from: usize) -> Vec<decode::Job> {
        let textures = items.iter().enumerate().filter_map(|(i, item)| match item {
            Item::Texture(map, kind) => Some((from + i, map.clone(), *kind)),
            _ => None,
        });
        textures
            .filter(|(_, map, kind)| !self.texture_settled(map, *kind))
            .collect()
    }
}

#[cfg(test)]
#[path = "plan_tests.rs"]
mod plan_tests;

#[cfg(test)]
mod room_gpu_tests;
