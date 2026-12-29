//! The scene's lightmap inputs, kept from the World's change logs: an edit frame re-hashes
//! only what changed. Interior mutability: a holder reads it through `&self`.

use std::cell::RefCell;
use std::collections::BTreeMap;

use super::compare::{diff, judge, report, Diff};
use super::parts::Part;
use super::prints::{light_print, mesh_print, scene_inputs};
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
    /// A mesh's part → (its hash, last sweep read).
    parts: BTreeMap<(MeshRevision, Part), (u64, u64)>,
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
    /// The active scene's recorded settings.
    baked: Option<SceneInputs>,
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

impl Watch {
    pub fn out_of_date(&self, scene: &Scene) -> OutOfDate {
        self.0.borrow_mut().follow(scene);
        self.0.borrow().report.clone()
    }

    /// Says each new out-of-date answer once, and again after a load.
    pub fn say(&self, scene: &Scene, path: Option<&str>) {
        let mut state = self.0.borrow_mut();
        state.follow(scene);
        let line = state.report.line(&scene_label(scene, path));
        if line.is_some() && line != state.said {
            log::warn!("[Lighting] {}", line.as_deref().unwrap_or_default());
        }
        state.said = line;
    }
}

impl Scene {
    /// Re-hashes all: a caller asking every frame keeps a `Watch`.
    pub fn lighting_out_of_date(&self) -> OutOfDate {
        Watch::default().out_of_date(self)
    }
}

impl State {
    fn follow(&mut self, scene: &Scene) {
        let recorded = &scene.lightmaps.saved().inputs;
        if !scene.lightmaps.has_record() {
            (self.seen, self.said, self.report) = (None, None, OutOfDate::default());
            self.meshes.clear();
            self.lights.clear();
            return;
        }
        let now = Some(scene_inputs(scene, &scene.lighting_settings.lightmaps));
        let baked = scene.lightmaps.baked_scene(scene.active_handle());
        let adds = !scene.loaded.several();
        let ids = self.changed(scene);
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
        let dirty = whole || !ids.is_empty() || seen.now != now || seen.baked != baked;
        (seen.now, seen.adds, seen.baked) = (now, adds, baked);
        let (was, adds) = (&seen.recorded, seen.adds);
        judge_all(
            (was, &self.meshes, &self.lights),
            &mut self.diffs,
            (whole, &ids),
            adds,
        );
        if !dirty {
            return;
        }
        let name = |id: u32| match scene.world.name(id) {
            Some(n) if !n.is_empty() => n.to_string(),
            _ => format!("#{id}"),
        };
        let Some(now) = &seen.now else {
            return;
        };
        let [meshes, lights] = &self.diffs;
        self.report = report((seen.baked.as_ref(), now), [meshes, lights], &name);
    }

    /// Re-reads what changed since the last look; a rebuild re-reads all, returning none.
    fn changed(&mut self, scene: &Scene) -> Vec<u32> {
        let read = match &mut self.seen {
            Some(seen)
                if seen.scene == scene.id() && seen.materials == scene.materials.revision() =>
            {
                seen.cursors.read(&scene.world)
            }
            _ => None,
        };
        let Some(ids) = read else {
            self.rebuild(scene);
            return Vec::new();
        };
        self.reread(scene, &ids);
        ids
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
            baked: None,
            now: None,
            adds: false,
            cursors: Cursors::open(&scene.world),
        });
        self.meshes.clear();
        self.lights.clear();
        self.reread(scene, scene.world.ids());
        let last = self.sweep;
        self.parts.retain(|_, (_, used)| *used == last);
        self.sweep += 1;
    }

    fn reread(&mut self, scene: &Scene, ids: &[u32]) {
        let (cache, sweep) = (RefCell::new(&mut self.parts), self.sweep);
        let hash = |part: Part, mesh: &MeshComponent| {
            let mut cache = cache.borrow_mut();
            let entry = cache
                .entry((mesh.revision, part))
                .or_insert_with(|| (part.hash(mesh), sweep));
            entry.1 = sweep;
            entry.0
        };
        for &id in ids {
            match mesh_print(scene, id, &hash) {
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

type Prints = BTreeMap<u32, Print>;

/// All again when `whole`, else only `ids`.
fn judge_all(
    (was, meshes_now, lights_now): (&BakedInputs, &Prints, &Prints),
    [meshes, lights]: &mut [Diff; 2],
    (whole, ids): (bool, &[u32]),
    adds: bool,
) {
    if whole {
        *meshes = diff(&was.meshes, meshes_now, adds);
        *lights = diff(&was.lights, lights_now, adds);
        return;
    }
    for &id in ids {
        mark(
            meshes,
            judge(was.meshes.get(&id), meshes_now.get(&id), adds),
            id,
        );
        mark(
            lights,
            judge(was.lights.get(&id), lights_now.get(&id), adds),
            id,
        );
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
