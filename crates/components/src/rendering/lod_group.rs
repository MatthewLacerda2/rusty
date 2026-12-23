//! Unity's `LODGroup`: `levels` finest first, each shown down to its **screen-relative height**,
//! the fraction of the viewport the group's `size` covers. Below the last threshold the group is
//! culled.
//!
//! Selection is **render-side only** (`render::lod`): the sim never reads the shown level.

use serde::{Deserialize, Serialize};

use crate::{EntityRefs, RefVisit};

rusty_core::named_enum! {
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub enum LodFadeMode {
        #[default]
        None = "None",
        CrossFade = "CrossFade",
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LodLevel {
    pub screen_height: f32,
    pub renderers: Vec<u32>,
    /// Unity's `fadeTransitionWidth`: the share of the level's range it fades out over.
    pub fade_width: f32,
}

impl Default for LodLevel {
    fn default() -> Self {
        Self {
            screen_height: 0.01,
            renderers: Vec::new(),
            fade_width: 0.1,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LodShown {
    /// `None`: culled.
    pub level: Option<usize>,
    pub fade: Option<LodFade>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LodFade {
    pub to: Option<usize>,
    /// The share left of the level fading out.
    pub left: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LodGroupComponent {
    pub levels: Vec<LodLevel>,
    /// Metres, before the entity's scale: the height whose on-screen fraction picks the level.
    pub size: f32,
    pub fade_mode: LodFadeMode,
}

impl Default for LodGroupComponent {
    fn default() -> Self {
        Self {
            levels: default_thresholds(2)
                .into_iter()
                .map(|screen_height| LodLevel {
                    screen_height,
                    ..LodLevel::default()
                })
                .collect(),
            size: 1.0,
            fade_mode: LodFadeMode::default(),
        }
    }
}

pub fn default_thresholds(count: usize) -> Vec<f32> {
    (0..count)
        .map(|i| match i + 1 == count {
            true => 0.01,
            false => 0.5f32.powi(i as i32 + 1),
        })
        .collect()
}

impl LodGroupComponent {
    /// `None` below the last level's threshold.
    pub fn level_at(&self, height: f32) -> Option<usize> {
        self.levels.iter().position(|l| height >= l.screen_height)
    }

    /// A threshold of 0 never culls, so never fades.
    pub fn shown_at(&self, height: f32) -> LodShown {
        let level = self.level_at(height);
        let fade = level.and_then(|i| self.fade_at(i, height));
        LodShown { level, fade }
    }

    fn fade_at(&self, i: usize, height: f32) -> Option<LodFade> {
        if self.fade_mode == LodFadeMode::None {
            return None;
        }
        let end = self.levels[i].screen_height;
        let top = i
            .checked_sub(1)
            .map_or(1.0, |f| self.levels[f].screen_height);
        let band = (top.min(1.0) - end) * self.levels[i].fade_width.clamp(0.0, 1.0);
        let left = (height - end) / band;
        // A NaN fades nothing.
        if !(end > 0.0 && band > 0.0 && left < 1.0) {
            return None;
        }
        let coarser = self.levels[i..].iter().position(|l| l.screen_height < end);
        Some(LodFade {
            to: coarser.map(|n| i + n),
            left,
        })
    }

    pub fn renderers(&self) -> impl Iterator<Item = u32> + '_ {
        self.levels.iter().flat_map(|l| l.renderers.iter().copied())
    }

    /// Whether `pointer` is `/levels/<n>/renderers/<m>`.
    pub fn is_ref_pointer(pointer: &str) -> bool {
        let parts: Vec<&str> = pointer.split('/').collect();
        let index = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
        matches!(parts.as_slice(), ["", "levels", n, "renderers", m] if index(n) && index(m))
    }
}

impl EntityRefs for LodGroupComponent {
    fn visit_refs(&mut self, visit: &mut RefVisit<'_>) {
        for (n, level) in self.levels.iter_mut().enumerate() {
            let mut kept = Vec::with_capacity(level.renderers.len());
            for (m, &r) in level.renderers.iter().enumerate() {
                let mut slot = Some(r);
                visit(&format!("/levels/{n}/renderers/{m}"), &mut slot);
                kept.extend(slot);
            }
            level.renderers = kept;
        }
    }

    fn each_ref(&self, visit: &mut dyn FnMut(&str, u32)) {
        for (n, level) in self.levels.iter().enumerate() {
            for (m, &r) in level.renderers.iter().enumerate() {
                visit(&format!("/levels/{n}/renderers/{m}"), r);
            }
        }
    }

    #[doc(hidden)]
    fn every_ref() -> Self {
        Self {
            levels: vec![LodLevel {
                renderers: vec![0],
                ..LodLevel::default()
            }],
            ..Self::default()
        }
    }
}

impl crate::FirstClass for LodGroupComponent {
    const NAME: &'static str = "LODGroup";
    const ALIASES: &'static [&'static str] = &["lod"];
}

#[cfg(test)]
mod tests {
    use super::*;

    fn group(thresholds: &[f32]) -> LodGroupComponent {
        LodGroupComponent {
            levels: thresholds
                .iter()
                .enumerate()
                .map(|(i, &screen_height)| LodLevel {
                    screen_height,
                    renderers: vec![i as u32 + 10],
                    fade_width: 0.5,
                })
                .collect(),
            ..Default::default()
        }
    }

    fn fading(thresholds: &[f32]) -> LodGroupComponent {
        LodGroupComponent {
            fade_mode: LodFadeMode::CrossFade,
            ..group(thresholds)
        }
    }

    #[test]
    fn a_level_fades_into_the_next_over_the_end_of_its_range() {
        let g = fading(&[0.5, 0.25]);
        assert_eq!(g.shown_at(0.8).fade, None, "above LOD0's band, 0.5 to 0.75");
        let at = |h| g.shown_at(h).fade.map(|f| (f.to, f.left));
        assert_eq!(at(0.625), Some((Some(1), 0.5)));
        assert_eq!(at(0.5), Some((Some(1), 0.0)), "gone where LOD1 takes over");
        assert_eq!(at(0.45), None, "LOD1 alone");
        assert_eq!(at(0.3125), Some((None, 0.5)), "the last fades to nothing");
        assert_eq!(g.shown_at(0.2), LodShown::default(), "culled");
        let off = group(&[0.5, 0.25]);
        assert_eq!(off.shown_at(0.625).fade, None, "off by default");
    }

    #[test]
    fn a_level_with_no_range_or_no_end_never_fades() {
        assert_eq!(fading(&[0.0]).shown_at(0.001).fade, None, "never culled");
        let twin = fading(&[0.5, 0.5, 0.1]);
        let to = twin.shown_at(0.6).fade.and_then(|f| f.to);
        assert_eq!(to, Some(2), "LOD1 is never shown, so LOD0 fades into LOD2");
        assert_eq!(fading(&[2.0]).shown_at(2.0).fade, None, "past the screen");
        let mut g = fading(&[0.5, 0.1]);
        for width in [0.0, -1.0, f32::NAN] {
            g.levels[0].fade_width = width;
            assert_eq!(g.shown_at(0.5).fade, None, "a width of {width}");
        }
        g.levels[0].fade_width = 9.0;
        assert_eq!(
            g.shown_at(0.75).fade.map(|f| f.left),
            Some(0.5),
            "held to 1"
        );
        assert_eq!(fading(&[]).shown_at(0.5), LodShown::default());
    }

    #[test]
    fn height_picks_the_first_level_it_reaches_and_culls_below_the_last() {
        let g = group(&[0.5, 0.2, 0.02]);
        assert_eq!(g.level_at(0.9), Some(0));
        assert_eq!(g.level_at(0.5), Some(0));
        assert_eq!(g.level_at(0.3), Some(1));
        assert_eq!(g.level_at(0.02), Some(2));
        assert_eq!(g.level_at(0.01), None);
        assert_eq!(LodGroupComponent::default().levels.len(), 2);
    }

    #[test]
    fn default_thresholds_halve_and_end_at_one_percent() {
        assert_eq!(default_thresholds(1), vec![0.01]);
        assert_eq!(default_thresholds(3), vec![0.5, 0.25, 0.01]);
    }

    #[test]
    fn remap_rewrites_and_drops_renderers() {
        let mut g = group(&[0.5, 0.1]);
        g.remap_refs(&|id| (id != 11).then_some(id + 100));
        assert_eq!(g.levels[0].renderers, vec![110]);
        assert!(g.levels[1].renderers.is_empty());
        assert_eq!(g.renderers().count(), 1);
    }

    #[test]
    fn ref_pointers_are_level_renderer_slots() {
        assert!(LodGroupComponent::is_ref_pointer("/levels/0/renderers/3"));
        assert!(!LodGroupComponent::is_ref_pointer(
            "/levels/0/screen_height"
        ));
        assert!(!LodGroupComponent::is_ref_pointer("/levels/x/renderers/0"));
        assert!(!LodGroupComponent::is_ref_pointer("/size"));
    }
}
