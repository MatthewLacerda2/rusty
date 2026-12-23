//! TAA's `Auto` reactivity, by object: marks the translucents that keep their history
//! ([`STILL`] in their instance).

use std::collections::BTreeSet;
use std::hash::{DefaultHasher, Hash, Hasher};

use glam::Mat4;

use super::draw::Bounds;
use super::RenderObject;
use crate::draw::batch::sort::TransparentOrder;
use crate::draw::batch::DrawItem;
use crate::gpu::pipelines::surface::STANDARD;
use crate::lod::STILL;
use crate::motion::still::{overlap, Sphere};
use crate::motion::MotionHistory;
use crate::Renderer;
use rusty_scene::Scene;

type Transparent = [(DrawItem, TransparentOrder)];

fn refracts(item: &DrawItem) -> bool {
    item.instance.proxy_volume & STILL != 0 && item.key.traits.uses_opaque
}

/// Those of the objects `disturbed` names by slot are still no more.
pub(crate) fn unsettle(transparent: &mut Transparent, disturbed: impl Fn(u32) -> bool) {
    for (item, _) in transparent {
        if refracts(item) && disturbed(item.instance.object) {
            item.instance.proxy_volume &= !STILL;
        }
    }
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
    /// Whether the object's translucents that can settle ([`super::SlotDraw::settles`]) look as
    /// they did last frame.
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

    /// A refracting translucent shows the opaque copy: one that something moving may show through
    /// is not still.
    pub(super) fn settle_refractions(
        &self,
        scene: &Scene,
        items: &[(u32, &RenderObject, Bounds)],
        history: &MotionHistory,
        transparent: &mut Transparent,
    ) {
        let glass: BTreeSet<u32> = transparent
            .iter()
            .filter(|(item, _)| refracts(item))
            .map(|(item, _)| item.instance.object)
            .collect();
        let Some(eye) = history.still.eye().filter(|_| !glass.is_empty()) else {
            return;
        };
        let movers: Vec<Sphere> = items
            .iter()
            .filter_map(|&(id, o, bounds)| {
                let step = moved(scene, (id, o), history)?;
                Some(Sphere::around(bounds).grown(step))
            })
            .collect();
        let shown = items.iter().filter(|(_, o, _)| glass.contains(&o.slot));
        let disturbed: BTreeSet<u32> = shown
            .filter(|&&(_, o, bounds)| {
                let glass = Sphere::around(bounds).grown(self.bend(o));
                movers.iter().any(|&mover| overlap(eye, glass, mover))
            })
            .map(|(_, o, _)| o.slot)
            .collect();
        unsettle(transparent, |object| disturbed.contains(&object));
    }

    /// How far aside a refracted ray leaves the slab: never past its thickness.
    fn bend(&self, object: &RenderObject) -> f32 {
        let records = self.retained.records.table();
        let slots = object.slots.iter().filter(|s| s.key.traits.uses_opaque);
        slots
            .map(|s| records.get(s.key.record).surface)
            .filter(|s| s.refraction_model != 0)
            .fold(0.0, |widest, s| widest.max(s.thickness))
    }
}
