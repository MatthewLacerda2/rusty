use super::buffer::CasterData;
use super::cull::Candidate;
use super::{caster_facing, CasterFrame, CasterKey, Gather, ShadowRenderer};
use crate::gpu::draw_buffers::{push_palette, JointMatrix};
use crate::lod::LodSelection;
use crate::passes::shadows::clips::{dithered_clip, CasterClip};
use crate::scene::RenderObject;
use glam::Vec3;
use rusty_components::ShadowCasting;

fn faded_clip(object: &RenderObject, fade: u8) -> Option<CasterClip> {
    let slot = object.slots.first().filter(|_| fade != 0)?;
    Some(dithered_clip(slot.key.material))
}

/// What a sweep decides of an object it draws.
#[derive(Clone, Copy, Default)]
pub(super) struct Worn {
    pub fade: u8,
    pub bone_base: u32,
    pub small: bool,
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
        let mut caster = CasterData::new(object.world, worn.bone_base);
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
                indices: indices.into(),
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
            let bone_base = bone_base.unwrap_or(0);
            let worn = Worn {
                fade,
                bone_base,
                small,
            };
            casters.extend(runs_of(frame, (id, object), bounds, worn));
        }
        (casters, joints)
    }
}
