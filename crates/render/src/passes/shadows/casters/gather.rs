use super::buffer::CasterData;
use super::cull::Candidate;
use super::{caster_facing, CasterFrame, CasterKey, ShadowRenderer, Sweep};
use crate::gpu::draw_buffers::{push_palette, JointMatrix};
use crate::gpu::pipelines::surface::STANDARD;
use crate::lod::LodSelection;
use crate::passes::shadows::clips::{CasterClip, Clip};
use crate::scene::RenderObject;
use rusty_components::ShadowCasting;

/// The clip pipeline drops a fading caster's pixels; it binds a material and reads none here.
fn faded_clip(object: &RenderObject, fade: u8) -> Option<CasterClip> {
    let slot = object.slots.first().filter(|_| fade != 0)?;
    let clip = Clip {
        pipeline: STANDARD,
        material: slot.key.material,
        record: None,
    };
    Some(CasterClip { clip, cutout: None })
}

impl ShadowRenderer {
    pub(super) fn collect_casters<'a>(
        &self,
        frame: &CasterFrame,
        lod: &LodSelection,
        sweep: Sweep,
        objects: impl IntoIterator<Item = (u32, &'a RenderObject)>,
    ) -> (Vec<Candidate>, Vec<JointMatrix>) {
        let objects = objects.into_iter();
        let mut casters = Vec::with_capacity(objects.size_hint().0);
        let mut joints = Vec::new();
        for (id, object) in objects {
            let off = !object.cast.casts() || !object.active;
            if !object.resident || off || lod.hides(id) {
                continue;
            }
            let unbaked = frame
                .objects
                .unbaked
                .holds(id, object.casting.culls_small());
            if !sweep.takes(object.is_static && !object.moving && !unbaked) {
                continue;
            }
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
            let two_sided = object.cast == ShadowCasting::TwoSided;
            let fade = lod.fade(id);
            for (indices, (clip, face)) in object.shadow_runs.iter().cloned() {
                let clip = clip.or_else(|| faded_clip(object, fade));
                let mut caster = CasterData::new(world, bone_base);
                caster.lod_fade = fade.into();
                if let Some(cut) = clip.and_then(|c| c.cutout) {
                    caster = caster.cutout(cut);
                }
                casters.push(Candidate {
                    id,
                    key: CasterKey {
                        facing: caster_facing(world, two_sided, face),
                        clip: clip.map(|c| c.clip.by_class(frame.records)),
                        mesh: object.mesh,
                        indices: indices.into(),
                    },
                    caster,
                    bounds,
                    small,
                    outside_pvs: two_sided || object.outside_pvs(),
                });
            }
        }
        (casters, joints)
    }
}
