//! The scene's lightmap inputs, kept from the World's change logs: an edit frame re-hashes
//! only what changed. Interior mutability: readers hold `&Scene`.

use std::cell::RefCell;
use std::collections::BTreeMap;

use super::compare::{diff, judge, report, Diff};
use super::prints::{geometry, light_print, mesh_print, scene_inputs};
use super::{BakedInputs, OutOfDate, Print, SceneInputs};
use crate::identity::SceneId;
use crate::revision::Revision;
use crate::Scene;
use rusty_components::{LightComponent, MaterialComponent, MeshComponent, MeshRevision};
use rusty_ecs::changes::{Activity, Changes, Cursor, StaticSet, WorldPose};
use rusty_ecs::World;

#[derive(Default)]
pub struct Watch(RefCell<State>);

#[derive(Default)]
struct State {
    seen: Option<Seen>,
    /// Revision → (geometry hash, last sweep read).
    geometry: BTreeMap<MeshRevision, (u64, u64)>,
    sweep: u64,
    meshes: BTreeMap<u32, Print>,
    lights: BTreeMap<u32, Print>,
    diffs: [Diff; 2],
    report: OutOfDate,
    said: Option<String>,
}

struct Seen {
    scene: SceneId,
    lightmaps: Revision,
    materials: Revision,
    recorded: BakedInputs,
    now: Option<SceneInputs>,
    adds: bool,
    cursors: Cursors,
}

struct Cursors {
    pose: Cursor<WorldPose>,
    activity: Cursor<Activity>,
    statics: Cursor<StaticSet>,
    mesh: Cursor<MeshComponent>,
    light: Cursor<LightComponent>,
    material: Cursor<MaterialComponent>,
}

impl Cursors {
    fn open(world: &World) -> Self {
        Self {
            pose: world.change_cursor(),
            activity: world.change_cursor(),
            statics: world.change_cursor(),
            mesh: world.change_cursor(),
            light: world.change_cursor(),
            material: world.change_cursor(),
        }
    }

    /// `None`: re-read all.
    fn read(&mut self, world: &World) -> Option<Vec<u32>> {
        let all = [
            world.changes(&mut self.pose),
            world.changes(&mut self.activity),
            world.changes(&mut self.statics),
            world.changes(&mut self.mesh),
            world.changes(&mut self.light),
            world.changes(&mut self.material),
        ];
        let mut ids = Vec::new();
        for changes in all {
            match changes {
                Changes::Rebuild => return None,
                Changes::Ids(more) => ids.extend(more),
            }
        }
        ids.sort_unstable();
        ids.dedup();
        Some(ids)
    }
}

impl Scene {
    pub fn lighting_out_of_date(&self) -> OutOfDate {
        self.lighting_watch.0.borrow_mut().follow(self);
        self.lighting_watch.0.borrow().report.clone()
    }

    /// Says each new out-of-date answer once, and again after a load.
    pub fn watch_lighting(&self, path: Option<&str>) {
        let mut state = self.lighting_watch.0.borrow_mut();
        state.follow(self);
        let line = state.report.line(&scene_label(self, path));
        if line.is_some() && line != state.said {
            log::warn!("[Lighting] {}", line.as_deref().unwrap_or_default());
        }
        state.said = line;
    }
}

impl State {
    fn follow(&mut self, scene: &Scene) {
        let recorded = &scene.lightmaps.saved().inputs;
        if recorded.scene.is_none() {
            (self.seen, self.said, self.report) = (None, None, OutOfDate::default());
            self.meshes.clear();
            self.lights.clear();
            return;
        }
        let now = Some(scene_inputs(scene, &scene.lighting_settings.lightmaps));
        let adds = !scene.loaded.several();
        let read = match &mut self.seen {
            Some(seen)
                if seen.scene == scene.id() && seen.materials == scene.materials.revision() =>
            {
                seen.cursors.read(&scene.world)
            }
            _ => None,
        };
        let ids = match read {
            Some(ids) => ids,
            None => {
                self.rebuild(scene);
                Vec::new()
            }
        };
        self.reread(scene, &ids);
        let seen = self.seen.as_mut().expect("rebuild opens it");
        let mut whole = seen.now.is_none();
        if seen.lightmaps != scene.lightmaps.revision() {
            seen.lightmaps = scene.lightmaps.revision();
            if seen.recorded != *recorded {
                seen.recorded = recorded.clone();
                self.said = None;
                whole = true;
            }
        }
        whole |= seen.adds != adds;
        let dirty = whole || !ids.is_empty() || seen.now != now;
        (seen.now, seen.adds) = (now, adds);
        let (was, [meshes, lights]) = (&seen.recorded, &mut self.diffs);
        if whole {
            *meshes = diff(&was.meshes, &self.meshes, adds);
            *lights = diff(&was.lights, &self.lights, adds);
        }
        for &id in ids.iter().filter(|_| !whole) {
            mark(
                meshes,
                judge(was.meshes.get(&id), self.meshes.get(&id), adds),
                id,
            );
            mark(
                lights,
                judge(was.lights.get(&id), self.lights.get(&id), adds),
                id,
            );
        }
        if !dirty {
            return;
        }
        let name = |id: u32| match scene.world.name(id) {
            Some(n) if !n.is_empty() => n.to_string(),
            _ => format!("#{id}"),
        };
        let (Some(baked), Some(now)) = (&was.scene, &seen.now) else {
            return;
        };
        self.report = report((baked, now), [meshes, lights], &name);
    }

    /// Opens the cursors and re-reads every entity; `follow` then judges them all.
    fn rebuild(&mut self, scene: &Scene) {
        let fresh_scene = self.seen.as_ref().is_none_or(|s| s.scene != scene.id());
        if fresh_scene {
            self.said = None;
        }
        self.seen = Some(Seen {
            scene: scene.id(),
            lightmaps: scene.lightmaps.revision(),
            materials: scene.materials.revision(),
            recorded: scene.lightmaps.saved().inputs.clone(),
            now: None,
            adds: false,
            cursors: Cursors::open(&scene.world),
        });
        self.meshes.clear();
        self.lights.clear();
        self.reread(scene, scene.world.ids());
        let last = self.sweep;
        self.geometry.retain(|_, (_, used)| *used == last);
        self.sweep += 1;
    }

    fn reread(&mut self, scene: &Scene, ids: &[u32]) {
        let (cache, sweep) = (RefCell::new(&mut self.geometry), self.sweep);
        let geometry = |mesh: &MeshComponent| {
            let mut cache = cache.borrow_mut();
            let entry = cache
                .entry(mesh.revision)
                .or_insert_with(|| (geometry(mesh), sweep));
            entry.1 = sweep;
            entry.0
        };
        for &id in ids {
            match mesh_print(scene, id, &geometry) {
                Some(p) => drop(self.meshes.insert(id, p)),
                None => drop(self.meshes.remove(&id)),
            }
            match light_print(scene, id) {
                Some(p) => drop(self.lights.insert(id, p)),
                None => drop(self.lights.remove(&id)),
            }
        }
    }
}

fn mark(diff: &mut Diff, what: Option<&'static str>, id: u32) {
    match what {
        Some(what) => drop(diff.insert(id, what)),
        None => drop(diff.remove(&id)),
    }
}

fn scene_label(scene: &Scene, open: Option<&str>) -> String {
    let active = scene.active_handle().and_then(|h| scene.loaded.path_of(h));
    let path = active.or(open);
    let name = path.and_then(|p| std::path::Path::new(p).file_name());
    name.map_or_else(|| "the scene".into(), |n| n.to_string_lossy().into_owned())
}
