//! What rays hit in place of a plant that names no ray mesh: its mesh's shape, in its leaves'
//! colour, made on a worker once something traces rays.

mod kept;
mod make;
mod plant;
mod refresh;

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::sync::Arc;

use glam::Vec3;

use super::{RayMesh, Shape};
use crate::gpu::textures::texture_written;
use crate::scene::{MeshHandle, RenderObject};
use make::{Ask, Grown, Made};
pub(crate) use plant::Plant;
use rusty_components::mesh::MeshRevision;
use rusty_core::fs::written::Stale;
use rusty_lighting::plant::Tint;
use rusty_scene::revision::Revision;

type TintKey = (String, Option<u32>);

fn key(tint: &Tint) -> TintKey {
    let map = tint.map.as_str().to_string();
    (map, tint.cutoff.map(f32::to_bits))
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Nursery {
    /// Headless: a capture is not by chance.
    pub in_line: bool,
    pub folder: Option<PathBuf>,
}

impl Nursery {
    /// With no folder they stay where they were.
    pub fn keep_by(&mut self, pipelines: Option<&PathBuf>) {
        if let Some(pipelines) = pipelines {
            self.folder = Some(pipelines.join("plants"));
        }
    }
}

struct Kept {
    users: usize,
    plant: Arc<Plant>,
    /// `None` of a mesh that is mostly no plant.
    made: Option<(MeshRevision, Option<Ready>)>,
}

struct Ready {
    shape: Shape,
    runs: Vec<(f32, [Vec3; 2])>,
}

struct Look {
    users: usize,
    plant: Arc<Plant>,
    /// Once its maps are read.
    color: Option<[f32; 3]>,
}

struct Job {
    asked: Ask,
    made: Receiver<Made>,
}

#[derive(Default)]
pub(crate) struct Plants {
    wanted: bool,
    shapes: BTreeMap<MeshHandle, Kept>,
    looks: BTreeMap<MeshHandle, Look>,
    tints: BTreeMap<TintKey, Option<Vec3>>,
    /// Slots in an `LODGroup`'s coarser levels, or in a group that names a ray mesh.
    barred: BTreeSet<u32>,
    relisted: bool,
    stale: bool,
    library: Option<Revision>,
    job: Option<Job>,
}

impl Plants {
    pub(super) fn count(&mut self, old: Option<&RenderObject>, new: Option<&RenderObject>) {
        for object in [old, new].into_iter().flatten() {
            self.relisted |= object.names_ray_mesh || object.plant.is_some();
        }
        if let Some(plant) = new.and_then(|o| o.plant.as_ref()) {
            let kept = self.shapes.entry(plant.shape).or_insert_with(|| Kept {
                users: 0,
                plant: plant.clone(),
                made: None,
            });
            self.stale |= kept.users == 0 || kept.plant.revision != plant.revision;
            (kept.users, kept.plant) = (kept.users + 1, plant.clone());
            let look = self.looks.entry(plant.look).or_insert_with(|| Look {
                users: 0,
                plant: plant.clone(),
                color: None,
            });
            self.stale |= look.users == 0;
            look.users += 1;
        }
        if let Some(plant) = old.and_then(|o| o.plant.as_ref()) {
            let kept = self.shapes.get_mut(&plant.shape).expect("counted with it");
            kept.users -= 1;
            if kept.users == 0 {
                self.shapes.remove(&plant.shape);
            }
            let look = self.looks.get_mut(&plant.look).expect("counted with it");
            look.users -= 1;
            if look.users == 0 {
                self.looks.remove(&plant.look);
            }
        }
    }

    fn ready(&self, shape: MeshHandle) -> Option<&Ready> {
        let kept = self.shapes.get(&shape)?;
        let (revision, made) = kept.made.as_ref()?;
        made.as_ref().filter(|_| *revision == kept.plant.revision)
    }

    pub(super) fn shape(&self, shape: MeshHandle) -> Option<&Shape> {
        self.ready(shape).map(|r| &r.shape)
    }

    pub(super) fn of(&self, object: &RenderObject) -> Option<RayMesh> {
        let plant = object.plant.as_ref()?;
        if self.barred.contains(&object.slot) {
            return None;
        }
        self.ready(plant.shape)?;
        let color = self.looks.get(&plant.look)?.color?;
        Some(RayMesh {
            mesh: plant.shape,
            color,
        })
    }

    pub(super) fn forget(&mut self, stale: &Stale) {
        self.drop_tints(|map, _| texture_written(stale, map));
    }

    pub(super) fn retry(&mut self) {
        self.drop_tints(|map, read| !read && std::path::Path::new(map).exists());
    }

    fn drop_tints(&mut self, gone: impl Fn(&str, bool) -> bool) {
        let before = self.tints.len();
        self.tints
            .retain(|(map, _), mean| !gone(map, mean.is_some()));
        let asked = |job: &Job| job.asked.tints.iter().any(|t| gone(t.map.as_str(), true));
        // What it read may be older than the file.
        let lost = self.job.as_ref().is_some_and(asked);
        if lost {
            self.job = None;
        }
        self.stale |= lost || self.tints.len() != before;
    }
}

impl Ready {
    fn of(revision: MeshRevision, grown: Grown) -> Option<Self> {
        Some(Self {
            shape: Shape::of(revision, &grown.geometry())?,
            runs: grown.runs,
        })
    }
}

#[cfg(test)]
mod gpu_tests;
#[cfg(test)]
mod tests;
