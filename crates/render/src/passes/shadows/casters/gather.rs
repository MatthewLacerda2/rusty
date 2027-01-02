use std::ops::Range;

use super::buffer::CasterData;
use super::cull::Candidate;
use super::{caster_facing, CasterFrame, CasterKey, Gather, ShadowRenderer};
use crate::draw::batch::IndexRun;
use crate::gpu::draw_buffers::{push_palette, JointMatrix};
use crate::lod::mesh_levels::look_of;
use crate::lod::LodSelection;
use crate::passes::shadows::clips::{dithered_clip, CasterClip};
use crate::scene::RenderObject;
use glam::{Mat4, Vec3};
use rusty_components::ShadowCasting;

fn faded_clip(object: &RenderObject, fade: u8) -> Option<CasterClip> {
    let slot = object.slots.first().filter(|_| fade != 0)?;
    Some(dithered_clip(slot.key.material))
}

/// What a sweep decides of an object it draws.
#[derive(Clone, Copy, Default)]
pub(super) struct Worn {
    pub fade: u8,
    /// Its joints in the sweep's palette, and its mesh's rows (`gpu::mesh::skins`).
    pub skin: [u32; 2],
    pub small: bool,
    /// Of its mesh's generated ones.
    pub level: usize,
}

pub(super) fn run_at(object: &RenderObject, level: usize, full: &Range<u32>) -> IndexRun {
    let full = full.clone().into();
    let levels = object.levels.as_ref();
    levels.map_or(full, |levels| levels.run(level, full))
}

impl CasterFrame<'_> {
    pub(super) fn level(
        &self,
        (id, object): (u32, &RenderObject),
        bounds: Option<(Vec3, Vec3)>,
        palette: &[Mat4],
    ) -> usize {
        let Some(levels) = &object.levels else {
            return 0;
        };
        let look = look_of(object, (palette, self.records.table()));
        self.levels.of((id, object.slot), levels, (bounds, look))
    }
}

/// A candidate for each of its shadow's draws.
pub(super) fn runs_of<'a>(
    frame: &'a CasterFrame,
    (id, object): (u32, &'a RenderObject),
    bounds: Option<(Vec3, Vec3)>,
    worn: Worn,
) -> impl Iterator<Item = Candidate> + 'a {
    let two_sided = object.cast == ShadowCasting::TwoSided;
    let runs = object.shadow_runs.iter().cloned();
    runs.map(move |(indices, (clip, face))| {
        let clip = clip.or_else(|| faded_clip(object, worn.fade));
        let mut caster = CasterData::new(object.world, worn.skin);
        caster.lod_fade = worn.fade.into();
        if let Some(cut) = clip.and_then(|c| c.cutout) {
            caster = caster.cutout(cut);
        }
        Candidate {
            id,
            key: CasterKey {
                facing: caster_facing(object.world, two_sided, face),
                clip: clip.map(|c| c.clip.by_class(frame.records)),
                mesh: object.mesh,
                indices: run_at(object, worn.level, &indices),
            },
            caster,
            bounds,
            small: worn.small,
            outside_pvs: two_sided || object.outside_pvs(),
        }
    })
}

impl ShadowRenderer {
    pub(super) fn collect_casters<'a>(
        &self,
        frame: &CasterFrame,
        gather: &Gather,
        objects: impl IntoIterator<Item = (u32, &'a RenderObject)>,
    ) -> (Vec<Candidate>, Vec<JointMatrix>) {
        let finest = LodSelection::finest(&frame.objects.lod_groups);
        let objects = objects.into_iter();
        let mut casters = Vec::with_capacity(objects.size_hint().0);
        let mut joints = Vec::new();
        for (id, object) in objects {
            if !object.throws_shadow() {
                continue;
            }
            let Some(fade) = gather.level_of(id, frame.objects.casts(id, object), &finest) else {
                continue;
            };
            let world = object.world;
            let mesh = object.palette.then(|| frame.scene.world.mesh(id)).flatten();
            let bounds = match (&mesh, frame.gpu_mesh(object.mesh)) {
                (Some(mesh), Some(gpu)) => gpu.world_bounds(mesh, world),
                _ => object.bounds,
            };
            let small = frame.culls_small(object, bounds);
            let palette = mesh.as_ref().map_or(&[][..], |m| m.active_palette());
            let bone_base = (!small).then(|| push_palette(&mut joints, palette));
            let gpu = frame.gpu_mesh(object.mesh).filter(|_| !palette.is_empty());
            let skin_base = gpu.map_or(0, crate::GpuMesh::skin_base);
            let worn = Worn {
                fade,
                skin: [bone_base.unwrap_or(0), skin_base],
                small,
                level: frame.level((id, object), bounds, palette),
            };
            casters.extend(runs_of(frame, (id, object), bounds, worn));
        }
        (casters, joints)
    }
}
