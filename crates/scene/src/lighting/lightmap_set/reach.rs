//! Where a `Mixed` light's shadowmask channel reaches: a bake colours it, a load checks it.

use std::collections::BTreeSet;

use glam::Vec3;

use rusty_components::{LightMode, LightType};

use crate::Scene;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Reach {
    Everywhere,
    Sphere(Vec3, f32),
}

impl Reach {
    pub fn overlaps(self, other: Reach) -> bool {
        match (self, other) {
            (Reach::Sphere(a, ra), Reach::Sphere(b, rb)) => a.distance(b) < ra + rb,
            _ => true,
        }
    }
}

/// Directional: everywhere; a shadowed point or spot: its range's sphere.
pub fn masked_lights(scene: &Scene) -> Vec<(u32, Reach)> {
    let world = &scene.world;
    let mut out = Vec::new();
    for id in world.ids_with_light() {
        let Some(light) = world.light(id) else {
            continue;
        };
        let lit = light.intensity > 0.0 && light.intensity.is_finite();
        if !world.is_active_in_hierarchy(id) || !lit || light.effective_mode() != LightMode::Mixed {
            continue;
        }
        let reach = match light.light_type {
            LightType::Directional => Reach::Everywhere,
            LightType::Point | LightType::Spotlight if light.cast_shadows => {
                let range = light.range.max(0.0);
                if !range.is_finite() || range == 0.0 {
                    continue;
                }
                Reach::Sphere(world.world_position(id), range)
            }
            _ => continue,
        };
        out.push((id, reach));
    }
    out
}

impl Scene {
    /// `(later, earlier)`: a light of `later` on the channel of an overlapping earlier one.
    pub fn mask_clashes(&self, later: &BTreeSet<u32>) -> Vec<(u32, u32)> {
        let set = &self.lightmaps;
        let lights = masked_lights(self);
        let channel = |id: u32| set.mask_channel(id);
        let (new, old): (Vec<_>, Vec<_>) = lights
            .into_iter()
            .filter(|(id, _)| channel(*id).is_some())
            .partition(|(id, _)| later.contains(id));
        let clash = |(id, reach): &(u32, Reach)| {
            let same = old.iter().filter(|(o, _)| channel(*o) == channel(*id));
            let mut hit = same.filter(|(_, r)| r.overlaps(*reach));
            hit.next().map(|(o, _)| (*id, *o))
        };
        new.iter().filter_map(clash).collect()
    }

    /// The later light loses only its channel: it draws live, its static shadows cast in
    /// real time, so nothing goes dark; a joint bake gives it a channel again. Only this run
    /// loses it: its scene's file keeps the channel its bake gave it.
    pub fn settle_mask_clashes(&mut self, later: &BTreeSet<u32>) -> Vec<(u32, u32)> {
        let clashes = self.mask_clashes(later);
        for &(id, _) in &clashes {
            if let Some(channel) = self.lightmaps.channels.remove(&id) {
                self.lightmaps.clashed.insert(id, channel);
            }
        }
        clashes
    }
}
