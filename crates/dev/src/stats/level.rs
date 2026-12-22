//! A level change's frame, the first to draw a scene loaded over another in Play: what the
//! renderer spent on it by stage and what it made for the first time.

use crate::capture::RenderedFrame;
use rusty_core::frame_stats::DrawnFrame;

/// The counters that say what the frame made, not what it drew.
pub const MADE: [&str; 10] = [
    "asset_uploads",
    "bind_groups_created",
    "buffer_writes",
    "buffers_grown",
    "pipelines_built",
    "render_extracted",
    "render_upload_bytes",
    "shadow_draws",
    "submits",
    "textures_created",
];

pub(super) fn record(drawn: &mut DrawnFrame<'_>, frame: &RenderedFrame) {
    if !frame.level_change {
        return;
    }
    drawn.record("level_change_renderer_ms", frame.cpu_ms);
    for (stage, ms) in &frame.stages {
        drawn.record(&stage_row(stage), *ms);
    }
    let made = |name: &str| MADE.contains(&name);
    let counters = frame.counters.pairs().into_iter();
    for (name, n) in counters.filter(|(name, _)| made(name)) {
        drawn.record(&format!("level_change_{name}"), n as f64);
    }
    drawn.ends_as("level_change_wall_ms");
}

/// `solids.batch` is `level_change_solids_batch_ms`: a Lua field name.
fn stage_row(stage: &str) -> String {
    format!("level_change_{}_ms", stage.replace('.', "_"))
}

#[cfg(test)]
#[path = "level_tests.rs"]
mod level_tests;
