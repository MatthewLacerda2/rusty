//! TAA's `Auto` reactivity, by object: marks the translucents that keep their history
//! ([`STILL`] in their instance).

use std::collections::BTreeSet;
use std::hash::{DefaultHasher, Hash, Hasher};

use glam::Mat4;

use super::Bounds;
use crate::draw::batch::sort::TransparentOrder;
use crate::draw::batch::DrawItem;
use crate::draw::solid_key::shows_behind;
use crate::draw::uniforms::REFRACTION_SPHERE;
use crate::gpu::pipelines::surface::STANDARD;
use crate::lod::STILL;
use crate::motion::still::{overlap, Sphere};
use crate::motion::MotionHistory;
use crate::scene::{RenderObject, RenderScene};
use crate::Renderer;
use rusty_scene::Scene;

type Transparent = [(DrawItem, TransparentOrder)];

fn is_still(item: &DrawItem) -> bool {
    item.instance.proxy_volume & STILL != 0
}

fn refracts(item: &DrawItem) -> bool {
    is_still(item) && item.key.traits.uses_opaque
}

/// The march reads what is on screen, wherever the surface lies.
fn reflects(item: &DrawItem, traces: bool) -> bool {
    is_still(item) && traces && item.key.traits.receive_ssr
}

fn unsettle(transparent: &mut Transparent, disturbed: impl Fn(&DrawItem) -> bool) {
    for (item, _) in transparent {
        if is_still(item) && disturbed(item) {
            item.instance.proxy_volume &= !STILL;
        }
    }
}

/// `debris`: a solid mesh particle flies, with no bounds known here.
pub(crate) fn settle_debris(
    history: Option<&mut MotionHistory>,
    transparent: &mut Transparent,
    debris: bool,
) {
    let Some(MotionHistory { still, .. }) = history else {
        return;
    };
    if debris {
        let traces = still.traces;
        unsettle(transparent, |item| refracts(item) || reflects(item, traces));
    }
    still.stir(debris || transparent.iter().any(|(item, _)| !is_still(item)));
}

fn moved(scene: &Scene, (id, o): (u32, &RenderObject), history: &MotionHistory) -> Option<f32> {
    if o.slots.iter().all(|s| s.transparent) {
        return None;
    }
    let Some(last) = history.pose(id) else {
        return Some(0.0);
    };
    let mesh = o.palette.then(|| scene.world.mesh(id)).flatten();
    let palette: &[Mat4] = mesh.as_ref().map_or(&[], |m| m.active_palette());
    let still = !o.moving && last.model == o.world && last.palette == palette;
    let step = (o.world.w_axis - last.model.w_axis).truncate();
    (!still).then(|| step.length())
}

impl Renderer {
    /// Whether the object's translucents that can settle look as they did last frame.
    pub(super) fn keeps_look(
        &self,
        scene: &Scene,
        (id, object, palette): (u32, &RenderObject, &[Mat4]),
        history: Option<&mut MotionHistory>,
    ) -> bool {
        let Some(history) = history.filter(|h| h.still.eye().is_some()) else {
            return false;
        };
        if !object.slots.iter().any(|s| s.settles) {
            return false;
        }
        history
            .still
            .keeps(id, self.look(scene, id, object, palette))
    }

    fn look(&self, scene: &Scene, id: u32, object: &RenderObject, palette: &[Mat4]) -> u64 {
        let mut hash = DefaultHasher::new();
        for pose in std::iter::once(&object.world).chain(palette) {
            hash.write(bytemuck::bytes_of(&pose.to_cols_array()));
        }
        self.retained
            .meshes
            .uploaded_at(object.mesh)
            .hash(&mut hash);
        let records = self.retained.records.table();
        for slot in object.slots.iter().filter(|s| s.settles) {
            (slot.key.pipeline, slot.key.material).hash(&mut hash);
            hash.write(bytemuck::bytes_of(records.get(slot.key.record)));
        }
        if object.slots.iter().any(|s| s.key.pipeline != STANDARD) {
            let own = scene.shader_overrides.of(id);
            let shared = scene.material_assets_of(id).map(|m| &m.shader_params);
            for (name, values) in shared.chain(own).flatten() {
                name.hash(&mut hash);
                hash.write(bytemuck::cast_slice(values));
            }
        }
        hash.finish()
    }

    /// One that shows the opaque copy, where something moving may show in it, is not still.
    pub(super) fn settle_shown(
        &self,
        scene: &Scene,
        (rs, items): (&RenderScene, &[(u32, &RenderObject, Bounds)]),
        history: &mut MotionHistory,
        transparent: &mut Transparent,
    ) {
        let rays_moved = history.still.rays_moved(rs.rays.moving_generation());
        let shows = |(item, _): &(DrawItem, _)| item.key.traits.uses_opaque;
        history.still.shows(transparent.iter().any(shows));
        let Some(eye) = history.still.eye() else {
            return;
        };
        let traces = history.still.traces;
        if history.still.lower_stirred() {
            unsettle(transparent, refracts);
        }
        let glass: BTreeSet<u32> = transparent
            .iter()
            .filter(|(item, _)| refracts(item))
            .map(|(item, _)| item.instance.object)
            .collect();
        let mirrors = transparent.iter().any(|(item, _)| reflects(item, traces));
        if glass.is_empty() && !mirrors && !history.still.watched() {
            return;
        }
        let movers: Vec<Sphere> = items
            .iter()
            .filter_map(|&(id, o, bounds)| {
                let step = moved(scene, (id, o), history)?;
                Some(Sphere::around(bounds).grown(step))
            })
            .collect();
        history.still.stir(!movers.is_empty());
        // A reflection has no depth of its own for TAA to see it uncovered by.
        let gone = || history.lost(|id| rs.objects.get(&id).is_some_and(|o| o.shown));
        let gone = (mirrors || !glass.is_empty()) && gone();
        if gone {
            unsettle(transparent, refracts);
        }
        if rays_moved {
            unsettle(transparent, |item| {
                is_still(item) && item.key.traits.traces_refraction
            });
        }
        if mirrors && (rays_moved || !movers.is_empty() || gone) {
            unsettle(transparent, |item| reflects(item, traces));
        }
        let shown = items.iter().filter(|(_, o, _)| glass.contains(&o.slot));
        let disturbed: BTreeSet<u32> = shown
            .filter(|&&(_, o, bounds)| {
                let glass = Sphere::around(bounds).grown(self.bend(o));
                movers.iter().any(|&mover| overlap(eye, glass, mover))
            })
            .map(|(_, o, _)| o.slot)
            .collect();
        unsettle(transparent, |item| {
            refracts(item) && disturbed.contains(&item.instance.object)
        });
    }

    /// How far aside a refracted ray leaves the surface: a slab's never past its thickness, a
    /// sphere's anywhere.
    fn bend(&self, object: &RenderObject) -> f32 {
        let records = self.retained.records.table();
        let slots = object.slots.iter().filter(|s| s.key.traits.uses_opaque);
        let reach = slots.map(|slot| {
            if shows_behind(&self.surface_shaders, slot.key.pipeline) {
                return f32::INFINITY;
            }
            let surface = records.get(slot.key.record).surface;
            match surface.refraction_model {
                0 => 0.0,
                model if model >= REFRACTION_SPHERE => f32::INFINITY,
                _ => surface.thickness,
            }
        });
        reach.fold(0.0, f32::max)
    }
}
