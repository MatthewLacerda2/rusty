//! Motion warping's windows: a span of a clip whose root motion lands on a script's target.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WarpWindow {
    /// The target's name (`Animator.SetWarpTarget`).
    pub name: String,
    /// Clip seconds, as event times are.
    pub start: f32,
    pub end: f32,
}

pub(super) fn check_warps(label: &str, warps: &[WarpWindow], problems: &mut Vec<String>) {
    let mut seen = BTreeSet::new();
    for (i, warp) in warps.iter().enumerate() {
        let at = format!("{label}.warps[{i}]");
        if warp.name.is_empty() {
            problems.push(format!("{at}.name: empty"));
        } else if !seen.insert(warp.name.as_str()) {
            problems.push(format!(
                "{at}.name: duplicate window '{}'; a clip warps to one target once",
                warp.name
            ));
        }
        let finite = |t: f32| t.is_finite() && t >= 0.0;
        if !finite(warp.start) || !finite(warp.end) {
            problems.push(format!("{at}: a negative or non-finite start or end"));
        } else if warp.end < warp.start {
            problems.push(format!("{at}: end before start"));
        } else if warp.end == warp.start {
            problems.push(format!("{at}: end equals start, an empty window"));
        }
    }
}
