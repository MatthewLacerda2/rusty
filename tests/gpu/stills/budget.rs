//! A scene's budget and how a frame's counts are held to it, both ways.

use rusty::render::test_gpu::Site;
use rusty::render::RenderCounters;
use std::collections::BTreeMap;

/// How far, in percent, `surface_cache_rays` may stray from its line either way: read back
/// from the GPU, it drifts between frames and adapters.
const RAYS_BAND_PERCENT: u64 = 5;

/// The counts a budget holds. `submits` and `pipelines_built` are not work a still scene's
/// inputs decide.
#[derive(Clone, Copy)]
pub struct Budget {
    pub render_passes: u32,
    pub compute_passes: u32,
    pub buffer_writes: u32,
    pub bind_groups_created: u32,
    pub textures_created: u32,
    pub buffers_grown: u32,
    pub lists_remade: u32,
    pub texture_copies: u32,
    pub texels_copied: u64,
    pub surface_cache_rays: u64,
}

impl Budget {
    fn pairs(&self) -> [(&'static str, u64); 10] {
        [
            ("render_passes", self.render_passes.into()),
            ("compute_passes", self.compute_passes.into()),
            ("buffer_writes", self.buffer_writes.into()),
            ("bind_groups_created", self.bind_groups_created.into()),
            ("textures_created", self.textures_created.into()),
            ("buffers_grown", self.buffers_grown.into()),
            ("lists_remade", self.lists_remade.into()),
            ("texture_copies", self.texture_copies.into()),
            ("texels_copied", self.texels_copied),
            ("surface_cache_rays", self.surface_cache_rays),
        ]
    }

    /// `Err`: every count of the frame that is over or under its budget, and who did it.
    pub fn hold(&self, scene: &str, frame: &RenderCounters, sites: &[Site]) -> Result<(), String> {
        let mut counted: BTreeMap<_, _> = frame.ops.pairs().into_iter().collect();
        counted.insert("surface_cache_rays", frame.surface_cache_rays);
        let mut wrong = String::new();
        for (count, budget) in self.pairs() {
            let got = counted[count];
            let (slack, band) = match count {
                "surface_cache_rays" => (
                    budget * RAYS_BAND_PERCENT / 100,
                    format!(" (held within {RAYS_BAND_PERCENT}% of it, either way)"),
                ),
                _ => (0, String::new()),
            };
            if got > budget + slack {
                wrong += &format!(
                    "still scene `{scene}`: {count} is {got} a frame, over its budget of \
                     {budget}{band}. Do the work only when what it reads changes, or raise the budget \
                     in tests/gpu/stills/budgets.rs with the reason on its line.\n{}",
                    who(count, sites)
                );
            } else if got < budget - slack {
                wrong += &format!(
                    "still scene `{scene}`: {count} is {got} a frame, under its budget of \
                     {budget}{band}. Lower it to {got} in tests/gpu/stills/budgets.rs, so the work \
                     cannot creep back.\n{}",
                    who(count, sites)
                );
            }
        }
        match wrong.is_empty() {
            true => Ok(()),
            false => Err(wrong),
        }
    }
}

/// The frame's sites of `count`, each with how often it ran.
fn who(count: &str, sites: &[Site]) -> String {
    let mut times: BTreeMap<String, u32> = BTreeMap::new();
    // Traced on the GPU: the pass that dispatched them sent them.
    let rays = count == "surface_cache_rays";
    let asked = |s: &&Site| match rays {
        true => s
            .what
            .as_deref()
            .is_some_and(|w| w.starts_with("Surface Cache")),
        false => s.count == count,
    };
    for site in sites.iter().filter(asked) {
        let what = site.what.as_deref().map(|w| format!(" `{w}`"));
        let at = format!("{}:{}", site.at.file(), site.at.line());
        *times.entry(at + &what.unwrap_or_default()).or_default() += 1;
    }
    let lines = times.iter().map(|(at, n)| format!("    {n} x {at}\n"));
    lines.collect()
}
