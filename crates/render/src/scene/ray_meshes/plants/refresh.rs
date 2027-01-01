use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::mpsc::{sync_channel, Receiver, TryRecvError};

use glam::Vec3;

use super::make::{self, Ask, Made, Source};
use super::{key, Job, Nursery, Plants, Ready};
use crate::scene::{RenderObject, RenderScene};
use rusty_components::MaterialAsset;
use rusty_lighting::plant::{tint, Tint};
use rusty_scene::rules::mesh::ray_color;
use rusty_scene::Scene;

impl Plants {
    /// Whether a shape or a colour changed.
    fn refresh(&mut self, scene: &Scene, nursery: &Nursery) -> bool {
        let mut changed = self.land();
        let library = Some(scene.materials.revision());
        self.stale |= std::mem::replace(&mut self.library, library) != library;
        while std::mem::take(&mut self.stale) {
            let (recoloured, tints) = self.recolour(scene);
            changed |= recoloured;
            if self.job.is_some() {
                break; // it lands, and this is asked again
            }
            let asked = self.ask(scene, tints);
            if asked.is_empty() {
                break;
            }
            let folder = nursery.folder.clone();
            let started = (!nursery.in_line).then(|| start(asked.clone(), folder.clone()));
            match started.flatten() {
                Some(made) => self.job = Some(Job { asked, made }),
                None => {
                    self.take(make::make(&asked, folder.as_deref()));
                    changed = true;
                }
            }
        }
        changed
    }

    fn land(&mut self) -> bool {
        let Some(job) = &self.job else { return false };
        let made = match job.made.try_recv() {
            Ok(made) => made,
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => {
                log::warn!("[Render] a plant's shape for rays could not be made: rays pass it");
                Made::nothing(&job.asked)
            }
        };
        self.job = None;
        self.take(made);
        true
    }

    fn take(&mut self, made: Made) {
        self.stale = true;
        for (shape, revision, grown) in made.shapes {
            let Some(kept) = self.shapes.get_mut(&shape) else {
                continue;
            };
            let ready = grown.and_then(|g| Ready::of(revision, g));
            kept.made = Some((revision, ready));
        }
        let tints = made.tints.into_iter();
        self.tints.extend(tints.map(|(t, mean)| (key(&t), mean)));
    }

    /// Every look's colour as the library stands, and the maps it takes that are not read yet.
    fn recolour(&mut self, scene: &Scene) -> (bool, Vec<Tint>) {
        let (mut used, mut missing) = (BTreeSet::new(), BTreeMap::new());
        let mut colors = Vec::new();
        for (&handle, look) in &self.looks {
            let runs = self.ready(look.plant.shape).map(|r| &r.runs);
            let (mut sum, mut area, mut whole) = (Vec3::ZERO, 0.0, true);
            for (run, worn) in look.plant.crown() {
                let asset = worn.and_then(|name| scene.materials.get(name));
                let default = MaterialAsset::default();
                let asset = asset.unwrap_or(&default);
                let map = Tint::of(asset);
                let mean = map.and_then(|t| {
                    let key = key(&t);
                    let mean = self.tints.get(&key).copied();
                    if mean.is_none() {
                        whole = false;
                        missing.insert(key.clone(), t);
                    }
                    used.insert(key);
                    mean.flatten()
                });
                if let Some((size, [white, painted])) = runs.and_then(|r| r.get(run)) {
                    let vertex = if asset.vertex_colors { painted } else { white };
                    sum += tint(asset, mean) * *vertex;
                    area += size;
                }
            }
            let known = whole && area > 0.0;
            let color = known.then(|| ray_color((sum / area).to_array(), [1.0; 3]));
            colors.push((handle, color));
        }
        self.tints.retain(|key, _| used.contains(key));
        let mut changed = false;
        for (handle, color) in colors {
            let look = self.looks.get_mut(&handle).expect("just walked");
            changed |= std::mem::replace(&mut look.color, color) != color;
        }
        (changed, missing.into_values().collect())
    }

    fn ask(&self, scene: &Scene, tints: Vec<Tint>) -> Ask {
        let due = self.shapes.iter().filter(|(_, k)| {
            let made = k.made.as_ref().map(|(revision, _)| *revision);
            made != Some(k.plant.revision)
        });
        let shapes = due.filter_map(|(&shape, kept)| {
            let plant = &kept.plant;
            let mesh = scene.world.mesh(plant.entity)?;
            let source = Source {
                vertices: mesh.vertices.clone(),
                indices: mesh.indices.clone(),
                runs: plant.runs.clone(),
                // A mesh a script redraws would leave a file a frame.
                keep: kept.made.is_none(),
            };
            (mesh.revision == plant.revision).then_some((shape, plant.revision, source))
        });
        Ask {
            shapes: shapes.collect(),
            tints,
        }
    }

    /// By the scene's groups as they stand.
    fn bar(&mut self, scene: &Scene, objects: &BTreeMap<u32, RenderObject>) -> bool {
        let mut barred = BTreeSet::new();
        for id in scene.world.ids_with_lod_group() {
            let Some(group) = scene.world.lod_group(id) else {
                continue;
            };
            let named =
                (group.renderers()).any(|r| objects.get(&r).is_some_and(|o| o.names_ray_mesh));
            let finest = group.levels.first().map_or(&[][..], |l| &l.renderers);
            let out = (group.renderers()).filter(|r| named || !finest.contains(r));
            let out = out.filter_map(|r| objects.get(&r));
            barred.extend(out.filter(|o| o.plant.is_some()).map(|o| o.slot));
        }
        std::mem::replace(&mut self.barred, barred.clone()) != barred
    }
}

/// `None` when no thread starts.
fn start(asked: Ask, folder: Option<PathBuf>) -> Option<Receiver<Made>> {
    let (tx, rx) = sync_channel(1);
    // lint: allow(device-thread) reads and writes files, and never calls the device
    let thread = std::thread::Builder::new().name("plant-shapes".into());
    let spawned = thread.spawn(move || {
        let _ = tx.send(make::make(&asked, folder.as_deref()));
        rusty_core::wake::frame();
    });
    spawned.ok().map(|_| rx)
}

impl RenderScene {
    /// From the first frame that traces rays.
    pub(crate) fn want_plants(&mut self, scene: &Scene, nursery: &Nursery) {
        if !std::mem::replace(&mut self.ray_meshes.plants.wanted, true) {
            self.refresh_plants(scene, nursery);
        }
    }

    pub(in crate::scene) fn refresh_plants(&mut self, scene: &Scene, nursery: &Nursery) {
        let plants = &mut self.ray_meshes.plants;
        if !plants.wanted {
            return;
        }
        let groups = self.inputs.iter().any(|i| !i.regrouped.is_empty());
        plants.relisted |= groups;
        let relisted = std::mem::take(&mut plants.relisted) && plants.bar(scene, &self.objects);
        if plants.refresh(scene, nursery) || relisted {
            self.rays.touch();
            self.rays.touch_moving();
        }
    }
}
