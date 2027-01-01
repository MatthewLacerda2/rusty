//! A field made of two classes has a mark per part, `field.part`, held to its own class.

use std::sync::OnceLock;

use glam::Vec3;

use super::Class;
use crate::create::{create_entity, Primitive};
use crate::decal::DecalSpec;
#[cfg(feature = "dev")]
use crate::lighting::bake_status::{BakeAsk, BakeStatus, QueueSpot};
use crate::lighting::lightmap_set::LightmapEntry;
use crate::lighting::reflection_probe::ReflectionProbe;
use crate::{Scene, SceneId};

pub struct Mark {
    pub name: &'static str,
    pub part: Option<Class>,
    pub set: fn(&mut Scene, u32),
    pub is_set: fn(&Scene, u32) -> bool,
}

impl Mark {
    pub fn field(&self) -> &'static str {
        self.name.split('.').next().unwrap_or(self.name)
    }
}

/// One box (the base entity) and a probe of each kind, so a mark can change a probe and not
/// the count.
pub fn base() -> (Scene, u32) {
    let mut scene = Scene::new();
    let base = create_entity(&mut scene, "Base", Some(Primitive::Box));
    scene.probes.add_probe(Vec3::ZERO);
    let reflection = ReflectionProbe::new(Vec3::ZERO, Vec3::ONE);
    scene.reflection_probes.probes.push(reflection);
    (scene, base)
}

fn mark_id() -> SceneId {
    static ID: OnceLock<SceneId> = OnceLock::new();
    *ID.get_or_init(SceneId::next)
}

macro_rules! marks {
    ($($name:literal $(as $part:ident)? => |$s:ident, $b:pat_param| $set:expr, $is:expr;)*) => {
        &[$(Mark {
            name: $name,
            part: [$(Some(Class::$part),)? None][0],
            set: |$s, $b| { $set; },
            is_set: |$s, $b| $is,
        }),*]
    };
}

pub const MARKS: &[Mark] = marks! {
    "id" => |s, _| s.restore_id(mark_id()), s.id() == mark_id();
    "world" => |s, _| s.add_entity("Marked".into()), s.find_entity_by_name("Marked").is_some();
    "selected_entity_id" => |s, b| s.selected_entity_id = Some(b), s.selected_entity_id == Some(b);
    "skybox_path" => |s, _| s.skybox_path = "marked.ktx2".into(), s.skybox_path == "marked.ktx2";
    "skybox" => |s, _| s.skybox.rotation = 90.0, s.skybox.rotation == 90.0;
    "ambient_color" => |s, _| s.ambient_color = Vec3::new(0.1, 0.2, 0.3),
        s.ambient_color == Vec3::new(0.1, 0.2, 0.3);
    "ambient_intensity" => |s, _| s.ambient_intensity = 1.25, s.ambient_intensity == 1.25;
    "ambient" => |s, _| s.ambient.equator = Vec3::new(0.3, 0.2, 0.1),
        s.ambient.equator == Vec3::new(0.3, 0.2, 0.1);
    "nav_settings" => |s, _| s.nav_settings.agent_radius = 0.75, s.nav_settings.agent_radius == 0.75;
    "fog" => |s, _| s.fog.density = 0.0125, s.fog.density == 0.0125;
    "sky" => |s, _| s.sky.cloud_coverage = 0.375, s.sky.cloud_coverage == 0.375;
    "layers" => |s, _| s.layers.set_name(9, "Marked"), s.layers.name(9) == "Marked";
    "collision_matrix" => |s, _| s.collision_matrix.set_collision(9, 10, false),
        !s.collision_matrix.can_collide(9, 10);
    "materials" => |s, _| s.materials.insert("Marked".into(), Default::default()),
        s.materials.contains_key("Marked");
    "meshes" => |s, _| s.meshes.insert("Marked".into(), Default::default()),
        s.meshes.contains_key("Marked");
    "decals" => |s, b| s.spawn_decal(Vec3::ZERO, Vec3::Y, DecalSpec {
            owner: Some(b),
            ..Default::default()
        }),
        s.decals.iter().any(|d| d.owner.is_some_and(|o| o.entity == b));
    "probes" => |s, _| s.probes.move_probe(0, Vec3::new(1.5, 0.0, 0.0)),
        s.probes.probes().first().is_some_and(|p| p.position.x == 1.5);
    "probes.sh" as BakeOutput => |s, _| s.probes.probes_mut()[0].sh.coeffs[0] = [0.5; 3],
        s.probes.probes().first().is_some_and(|p| p.sh.coeffs[0] == [0.5; 3]);
    "probes.occlusion" as BakeOutput
        => |s, _| s.probes.probes_mut()[0].occlusion = glam::Vec4::new(0.0, 1.0, 1.0, 1.0),
        s.probes.probes().first().is_some_and(|p| p.occlusion.x == 0.0);
    "reflection_probes" => |s, _| s.reflection_probes.probes[0].importance = 3,
        s.reflection_probes.probes.first().is_some_and(|p| p.importance == 3);
    "reflection_probes.cubemap" as BakeOutput
        => |s, _| s.reflection_probes.probes[0].cubemap_path = "marked.ktx2".into(),
        s.reflection_probes.probes.first().is_some_and(|p| p.cubemap_path == "marked.ktx2");
    "lightmaps" => |s, b| s.lightmaps.insert(LightmapEntry {
            entity: b,
            page: 0,
            scale_offset: [1.0, 1.0, 0.0, 0.0],
        }),
        s.lightmaps.get(b).is_some();
    "occlusion" => |s, _| *s.occlusion = Some(std::sync::Arc::new(marked_occlusion())),
        s.occlusion.as_ref().is_some_and(|d| d.grid.cell == 7.0);
    "navmesh" => |s, _| s.navmesh.bytes = Some(std::sync::Arc::from(vec![7u8])),
        s.navmesh.bytes.as_deref() == Some(&[7u8][..]);
    "sound_paths" => |s, _| s.sound_paths = Some(Default::default()), s.sound_paths.is_some();
    "lighting_settings" => |s, _| s.lighting_settings.reflections.budget_mb = 77,
        s.lighting_settings.reflections.budget_mb == 77;
    "room_reverb" => |s, _| s.room_reverb = false, !s.room_reverb;
    "sound_propagation" => |s, _| s.sound_propagation = Some(Default::default()),
        s.sound_propagation.is_some();
    "pending_destroy" => |s, b| s.pending_destroy.push(b), s.pending_destroy.contains(&b);
    "playing" => |s, _| s.playing = true, s.is_playing();
    "loads" => |s, _| s.loads.request("marked.scene".into()), s.loads.has_pending();
    "loaded" => |s, b| {
            s.loaded.tag(b, 7);
            s.loaded.persistent.insert(b);
        },
        s.loaded.tag_of(b).is_some() || s.loaded.persistent.contains(&b);
    "shader_overrides" => |s, b| s.shader_overrides.set(b, "marked".into(), vec![1.0]),
        s.shader_overrides.has(b);
    "ragdolls" => |s, b| s.ragdolls.track(b, Default::default()), s.ragdolls.animated(b).is_some();
    "debug_lines" => |s, _| s.debug_lines.push(Vec3::ZERO, Vec3::X, [1.0; 4], 7),
        s.debug_lines.lines().len() == 1;
    "cameras" => |s, b| s.cameras.cuts.cut(Some(b)), s.cameras.cuts.of(Some(b)) == 1;
    "sky_fade" => |s, _| s.begin_sky_fade("marked.hdr", 1.0), s.sky_fades();
    "shader_time" => |s, _| s.shader_time = 7.5, s.shader_time == 7.5;
    "ui_time" => |s, _| s.ui_time = 7.5, s.ui_time == 7.5;
    "inspected_reflection_probe" => |s, _| s.inspected_reflection_probe = Some(7),
        s.inspected_reflection_probe == Some(7);
    "mesh_reads" => |s, _| {
            s.mesh_reads.at = u64::MAX - 1;
            s.mesh_reads.reimported.insert("marked.glb".into(), 7);
        },
        s.mesh_reads.at == u64::MAX - 1 && s.mesh_reads.reimported.contains_key("marked.glb");
    "disk_text" => |s, _| s.record_disk_text("marked.scene", "marked".into()),
        s.is_disk_text("marked.scene", "marked");
    "disk_text.bakes" as DiskRecord => |s, _| s.disk_text.bakes.loaded(std::path::Path::new("marked.occlusion"), None, None),
        s.disk_text.bakes.has(std::path::Path::new("marked.occlusion"));
    "edits" => |s, b| {
            s.begin_edits();
            if let Some(mut t) = s.world.transform_mut(b) {
                t.position.y = 2.0;
            }
            s.commit_edits()
        },
        s.edit_landed() && s.world.contains(b);
};

#[cfg(feature = "dev")]
pub const DEV_MARKS: &[Mark] = marks! {
    "screen_exposure" => |s, _| s.screen_exposure = Some(7.5), s.screen_exposure == Some(7.5);
    "lighting_bake_requested" => |s, _| s.lighting_bake_requested = Some(BakeAsk::default()),
        s.lighting_bake_requested.is_some();
    "lighting_bake_status" => |s, _| s.lighting_bake_status = BakeStatus::Done("x".into()),
        s.lighting_bake_status == BakeStatus::Done("x".into());
    "lighting_queue" => |s, _| s.lighting_queue.spot = Some(QueueSpot { index: 1, total: 2, scene: "x".into() }),
        s.lighting_queue.spot.as_ref().is_some_and(|q| q.scene == "x");
};

pub fn all() -> Vec<&'static Mark> {
    let marks = MARKS.iter();
    #[cfg(feature = "dev")]
    let marks = marks.chain(DEV_MARKS);
    marks.collect()
}

fn marked_occlusion() -> crate::lighting::occlusion::OcclusionData {
    let grid = crate::lighting::occlusion::Grid {
        origin: Vec3::ZERO,
        cell: 7.0,
        dims: glam::UVec3::ONE,
    };
    crate::lighting::occlusion::OcclusionData::new(grid, Vec::new(), Vec::new(), vec![0])
        .expect("one cell, no object")
}
