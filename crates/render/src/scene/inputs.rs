//! Every input a retained object holds, by how:
//! - the ECS, by cursor: mesh, material slots, LOD groups, light, `WorldPose`, `Activity`, `Layer`,
//!   `StaticSet`, a `GrassRenderer`'s presence;
//! - the `Scene`, by revision: each probe set (re-sampled in reach), material library,
//!   lightmaps by entry (shader overrides compared whole);
//! - the renderer, by value each frame (`RendererInputs`) or `Retained::touch` at the write.
//!   Render textures keep their own revision: a `touch` would rebuild on every view switch;
//! - between ticks, the drawn pose (`DrawPoses::repose`);
//! - per camera, on purpose (`draw`): LOD, mask, frustum, motion history, probe pick, the
//!   skinned palette (`World::set_pose_palette` stamps no change).

use std::collections::{BTreeMap, BTreeSet};

use super::records::{library_diff, params_moved, rekeys};
use super::{ObjectTable, RenderScene};
use crate::draw::detail::place_hash;
use crate::gpu::uniforms::{pack_detail_shift, DETAIL_MASK};
use crate::lod::LodDirty;
use rusty_components::{
    GrassRendererComponent, LightComponent, LodGroupComponent, MaterialAsset, MaterialComponent,
    MeshComponent,
};
use rusty_ecs::{Activity, Changes, Cursor, Layer, StaticSet, World, WorldPose};
use rusty_scene::lighting::lightmap_set::{LightmapEntry, LightmapSet};
use rusty_scene::lighting::probe::change::{FieldChange, SetStamp};
use rusty_scene::revision::{Revision, Revisioned};
use rusty_scene::shader_overrides::ShaderOverrides;
use rusty_scene::Scene;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct RendererInputs {
    pub revision: u64,
    pub lightmaps_layout: u64,
    pub static_only: bool,
    pub density_view: bool,
}

pub(super) enum Dirty {
    Rebuild,
    Some {
        whole: BTreeSet<u32>,
        posed: BTreeSet<u32>,
    },
}

#[derive(Default)]
pub(super) struct LibraryEdits {
    pub rekeyed: BTreeSet<String>,
    pub rewritten: BTreeMap<String, bool>,
}

pub(super) struct Inputs {
    mesh: Cursor<MeshComponent>,
    material: Cursor<MaterialComponent>,
    light: Cursor<LightComponent>,
    pose: Cursor<WorldPose>,
    activity: Cursor<Activity>,
    layer: Cursor<Layer>,
    statics: Cursor<StaticSet>,
    lod_groups: Cursor<LodGroupComponent>,
    grounds: Grounds,
    library: Kept<Library>,
    overrides: ShaderOverrides,
    lightmaps: Baked,
    probes: Vec<SetStamp<Revision>>,
    pub probe_change: Option<FieldChange>,
    renderer: RendererInputs,
    density: Option<(u32, u32)>,
    pub uploads_seen: u64,
    pub render_textures_seen: u64,
    pub regroup: bool,
    lod: LodDirty,
    pub regrouped: BTreeSet<u32>,
}

impl Inputs {
    pub fn library(&self) -> &Library {
        &self.library.copy
    }

    pub fn take_lod(&mut self) -> LodDirty {
        std::mem::replace(&mut self.lod, LodDirty::Ids(BTreeSet::new()))
    }

    pub fn open(scene: &Scene, renderer: RendererInputs) -> Self {
        let w = &scene.world;
        Self {
            mesh: w.change_cursor(),
            material: w.change_cursor(),
            light: w.change_cursor(),
            pose: w.change_cursor(),
            activity: w.change_cursor(),
            layer: w.change_cursor(),
            statics: w.change_cursor(),
            lod_groups: w.change_cursor(),
            grounds: Grounds::of(w),
            library: Kept::of(&scene.materials),
            overrides: scene.shader_overrides.clone(),
            lightmaps: Baked::of(&scene.lightmaps),
            probes: probe_stamps(scene),
            probe_change: None,
            renderer,
            density: density_key(scene, renderer.density_view),
            uploads_seen: 0,
            render_textures_seen: 0,
            regroup: true,
            lod: LodDirty::Rebuild,
            regrouped: BTreeSet::new(),
        }
    }

    pub fn read(&mut self, scene: &Scene, renderer: RendererInputs) -> (Dirty, LibraryEdits) {
        let w = &scene.world;
        let mut whole = BTreeSet::new();
        let mut rebuild = false;
        let mut take = |changes: Changes, into: &mut BTreeSet<u32>| match changes {
            Changes::Rebuild => rebuild = true,
            Changes::Ids(ids) => into.extend(ids),
        };
        let meshes = w.changes(&mut self.mesh);
        let groups = w.changes(&mut self.lod_groups);
        self.regroup = !(meshes.is_empty() && groups.is_empty());
        let relisted = !groups.is_empty();
        take(meshes, &mut whole);
        self.regrouped.clear();
        take(groups, &mut self.regrouped);
        take(w.changes(&mut self.material), &mut whole);
        take(w.changes(&mut self.light), &mut whole);
        take(w.changes(&mut self.activity), &mut whole);
        take(w.changes(&mut self.layer), &mut whole);
        take(w.changes(&mut self.statics), &mut whole);
        take(self.grounds.moved(w), &mut whole);
        let mut posed = BTreeSet::new();
        take(w.changes(&mut self.pose), &mut posed);
        rebuild |= std::mem::replace(&mut self.renderer, renderer) != renderer;
        let density = density_key(scene, renderer.density_view);
        rebuild |= std::mem::replace(&mut self.density, density) != density;
        let library = self.library.edited(&scene.materials);
        match self.lightmaps.moved(&scene.lightmaps) {
            Some(ids) => whole.extend(ids),
            None => rebuild = true,
        }
        let seen = self.probes.iter().map(|s| (s.handle, s.key));
        if !seen.eq(scene.with_probe_field(|f| f.revisions())) {
            let now = probe_stamps(scene);
            self.probe_change = FieldChange::between(&self.probes, &now);
            self.probes = now;
        }
        if self.overrides != scene.shader_overrides {
            whole.extend(override_diff(&self.overrides, &scene.shader_overrides));
            self.overrides.clone_from(&scene.shader_overrides);
        }
        self.lod = match rebuild || relisted {
            true => LodDirty::Rebuild,
            false => LodDirty::Ids(&whole | &posed),
        };
        if rebuild {
            self.regroup = true;
            return (Dirty::Rebuild, library);
        }
        posed.retain(|id| !whole.contains(id));
        (Dirty::Some { whole, posed }, library)
    }
}

impl RenderScene {
    pub(super) fn shifted_anew(&self, scene: &Scene, held: &ObjectTable) -> Vec<u32> {
        let groups = self.inputs.iter().flat_map(|i| &i.regrouped);
        let below = groups.flat_map(|&g| scene.world.self_and_descendants(g));
        let moved = below.filter(|id| {
            let now = || pack_detail_shift(place_hash(scene, *id));
            let object = self.objects.get(id);
            object.is_some_and(|o| held.get(o.slot).in_bake & DETAIL_MASK != now())
        });
        moved.collect()
    }
}

struct Grounds {
    cursor: Cursor<GrassRendererComponent>,
    held: BTreeSet<u32>,
}

impl Grounds {
    fn of(w: &World) -> Self {
        Self {
            cursor: w.change_cursor(),
            held: w.ids_with_grass_renderer().into_iter().collect(),
        }
    }

    fn moved(&mut self, w: &World) -> Changes {
        let Changes::Ids(mut ids) = w.changes(&mut self.cursor) else {
            *self = Self::of(w);
            return Changes::Rebuild;
        };
        ids.retain(|&id| match w.has_grass_renderer(id) {
            true => self.held.insert(id),
            false => self.held.remove(&id),
        });
        Changes::Ids(ids)
    }
}

fn density_key(scene: &Scene, density_view: bool) -> Option<(u32, u32)> {
    density_view.then(|| {
        let bake = scene.lighting_settings.lightmaps.sanitized();
        (bake.texels_per_unit.to_bits(), bake.page())
    })
}

fn probe_stamps(scene: &Scene) -> Vec<SetStamp<Revision>> {
    let sets = scene.probe_sets().into_iter();
    sets.map(|(h, v)| SetStamp::of(h, v.revision(), v))
        .collect()
}

struct Kept<T> {
    copy: T,
    seen: Revision,
}

impl<T: Clone> Kept<T> {
    fn of(now: &Revisioned<T>) -> Self {
        Self {
            copy: (**now).clone(),
            seen: now.revision(),
        }
    }
}

struct Baked {
    entries: BTreeMap<u32, LightmapEntry>,
    /// A bake, channels.
    has: (bool, bool),
    seen: Revision,
}

impl Baked {
    fn of(now: &Revisioned<LightmapSet>) -> Self {
        Self {
            entries: now.entries().map(|e| (e.entity, e.clone())).collect(),
            has: (now.holds_bake(), !now.channels.is_empty()),
            seen: now.revision(),
        }
    }

    /// `None`: all.
    fn moved(&mut self, now: &Revisioned<LightmapSet>) -> Option<Vec<u32>> {
        if self.seen == now.revision() {
            return Some(Vec::new());
        }
        let old = std::mem::replace(self, Self::of(now));
        let gone = old.entries.keys().filter(|id| now.get(**id).is_none());
        let new = now
            .entries()
            .filter(|e| old.entries.get(&e.entity) != Some(e));
        let ids = gone.copied().chain(new.map(|e| e.entity)).collect();
        (old.has == self.has).then_some(ids)
    }
}

pub(super) type Library = BTreeMap<String, MaterialAsset>;

impl Kept<Library> {
    fn edited(&mut self, now: &Revisioned<Library>) -> LibraryEdits {
        let mut edits = LibraryEdits::default();
        if std::mem::replace(&mut self.seen, now.revision()) == now.revision() {
            return edits;
        }
        for name in library_diff(&self.copy, now) {
            match (self.copy.get(&name), now.get(&name)) {
                (Some(old), Some(new)) if !rekeys(old, new) => {
                    edits.rewritten.insert(name.clone(), params_moved(old, new));
                }
                _ => drop(edits.rekeyed.insert(name.clone())),
            }
            match now.get(&name) {
                Some(asset) => self.copy.insert(name, asset.clone()),
                None => self.copy.remove(&name),
            };
        }
        edits
    }
}

fn override_diff(old: &ShaderOverrides, new: &ShaderOverrides) -> BTreeSet<u32> {
    let ids = old.entities().chain(new.entities());
    ids.filter(|&id| old.of(id) != new.of(id)).collect()
}
