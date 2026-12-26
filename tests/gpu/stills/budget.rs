//! A scene's budget and how a frame's counts are held to it, both ways.

use rusty::render::test_gpu::Site;
use rusty::render::OpCounts;
use std::collections::BTreeMap;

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
}

impl Budget {
    fn pairs(&self) -> [(&'static str, u32); 7] {
        [
            ("render_passes", self.render_passes),
            ("compute_passes", self.compute_passes),
            ("buffer_writes", self.buffer_writes),
            ("bind_groups_created", self.bind_groups_created),
            ("textures_created", self.textures_created),
            ("buffers_grown", self.buffers_grown),
            ("lists_remade", self.lists_remade),
        ]
    }

    /// `Err`: every count of the frame that is over or under its budget, and who did it.
    pub fn hold(&self, scene: &str, frame: &OpCounts, sites: &[Site]) -> Result<(), String> {
        let counted: BTreeMap<_, _> = frame.pairs().into_iter().collect();
        let mut wrong = String::new();
        for (count, budget) in self.pairs() {
            let got = counted[count];
            if got > u64::from(budget) {
                wrong += &format!(
                    "still scene `{scene}`: {count} is {got} a frame, over its budget of \
                     {budget}. Do the work only when what it reads changes, or raise the budget \
                     in tests/gpu/stills/budgets.rs with the reason on its line.\n{}",
                    who(count, sites)
                );
            } else if got < u64::from(budget) {
                wrong += &format!(
                    "still scene `{scene}`: {count} is {got} a frame, under its budget of \
                     {budget}. Lower it to {got} in tests/gpu/stills/budgets.rs, so the work \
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
    for site in sites.iter().filter(|s| s.count == count) {
        let what = site.what.as_deref().map(|w| format!(" `{w}`"));
        let at = format!("{}:{}", site.at.file(), site.at.line());
        *times.entry(at + &what.unwrap_or_default()).or_default() += 1;
    }
    let lines = times.iter().map(|(at, n)| format!("    {n} x {at}\n"));
    lines.collect()
}
