//! The skies drawn under the scene's own while it comes in. Runtime state, never saved.

use glam::Vec3;

use super::SkyboxSettings;
use crate::{LightType, Scene, SkySettings};

/// At once: past it the faintest goes.
pub const MOST_SKIES: usize = 4;

#[derive(Clone, Debug, PartialEq)]
pub struct Sky {
    pub path: String,
    pub look: SkyboxSettings,
    pub procedural: SkySettings,
    pub ambient: Vec3,
}

impl Sky {
    fn draws_as(&self, other: &Self) -> bool {
        self.path == other.path
            && match self.path.is_empty() {
                true => self.procedural == other.procedural && self.ambient == other.ambient,
                false => self.look == other.look,
            }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SkyFade {
    /// Drawn in place of the scene's own until its image is read.
    held: Option<Sky>,
    /// The seconds asked for.
    waiting: Option<f32>,
    /// Their weights sum to 1.
    under: Vec<(Sky, f32)>,
    elapsed: f32,
    seconds: f32,
}

impl SkyFade {
    fn active(&self) -> bool {
        self.held.is_some() || !self.under.is_empty()
    }

    fn progress(&self) -> f32 {
        match self.under.is_empty() {
            true => 1.0,
            false => (self.elapsed / self.seconds).clamp(0.0, 1.0),
        }
    }
}

impl Scene {
    pub fn sky_fades(&self) -> bool {
        self.sky_fade.active()
    }

    /// The one coming in last; the weights sum to 1.
    pub fn drawn_skies(&self) -> Vec<(Sky, f32)> {
        let fade = &self.sky_fade;
        let t = fade.progress();
        let under = fade.under.iter();
        let mut skies: Vec<_> = under.map(|(sky, w)| (sky.clone(), w * (1.0 - t))).collect();
        skies.push((fade.held.clone().unwrap_or_else(|| self.own_sky()), t));
        skies
    }

    fn own_sky(&self) -> Sky {
        Sky {
            path: self.skybox_path.clone(),
            look: self.skybox,
            procedural: self.sky,
            ambient: self.sky_tint(),
        }
    }

    fn sky_tint(&self) -> Vec3 {
        let ids = self.world.ids_with_light().into_iter();
        let active = ids.filter(|&id| self.world.is_active_in_hierarchy(id));
        let lights = active.filter_map(|id| self.world.light(id));
        let ambient = lights.filter(|l| l.light_type == LightType::Ambient);
        ambient.last().map_or(self.ambient_color, |l| l.color)
    }

    /// The path already set changes nothing, unless its read failed.
    pub fn begin_sky_fade(&mut self, path: &str, seconds: f32) {
        let failed = self.sky_fade.held.is_some() && self.sky_fade.waiting.is_none();
        if path == self.skybox_path && !failed {
            return;
        }
        if self.sky_fade.held.is_none() {
            self.sky_fade.held = Some(self.own_sky());
        }
        self.sky_fade.waiting = Some(seconds);
        self.skybox_path = path.to_string();
    }

    /// What the host reads, then answers with `sky_loaded`.
    pub fn coming_sky(&self) -> Option<&str> {
        self.sky_fade.waiting.map(|_| self.skybox_path.as_str())
    }

    pub fn sky_loaded(&mut self, read: bool) {
        let Some(seconds) = self.sky_fade.waiting.take() else {
            return;
        };
        if !read {
            log::warn!(
                "[Lighting] SetSkybox: {:?} could not be read as an image: the old sky stays",
                self.skybox_path
            );
            return;
        }
        let under = settled(self.drawn_skies());
        self.sky_fade = SkyFade {
            under,
            seconds,
            ..SkyFade::default()
        };
    }

    pub fn tick_sky_fade(&mut self, dt: f32) {
        let fade = &mut self.sky_fade;
        if fade.under.is_empty() {
            return;
        }
        fade.elapsed += dt;
        if fade.elapsed >= fade.seconds {
            fade.under.clear();
        }
    }

    pub fn end_sky_fade(&mut self) {
        self.sky_fade = SkyFade::default();
    }
}

fn settled(drawn: Vec<(Sky, f32)>) -> Vec<(Sky, f32)> {
    let mut skies: Vec<(Sky, f32)> = Vec::new();
    for (sky, weight) in drawn.into_iter().filter(|(_, w)| *w > 0.0) {
        match skies.iter_mut().find(|(s, _)| s.draws_as(&sky)) {
            Some((_, w)) => *w += weight,
            None => skies.push((sky, weight)),
        }
    }
    while skies.len() >= MOST_SKIES {
        let faintest = (0..skies.len()).min_by(|&a, &b| skies[a].1.total_cmp(&skies[b].1));
        skies.remove(faintest.expect("not empty"));
    }
    let sum: f32 = skies.iter().map(|(_, w)| w).sum();
    skies.iter_mut().for_each(|(_, w)| *w /= sum);
    skies
}

#[cfg(test)]
#[path = "fade_tests.rs"]
mod tests;
