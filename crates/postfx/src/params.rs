use glam::Mat4;

use super::PostParams;
use rusty_components::{CameraComponent, PostProcessingComponent};
use rusty_core::settings::graphics_options::GraphicsOption;
use rusty_core::settings::GraphicsSettings;

#[derive(Clone, Copy, Default)]
pub struct PostSource<'a> {
    pub camera: Option<&'a CameraComponent>,
    pub volume: Option<&'a PostProcessingComponent>,
}

#[derive(Clone, Copy)]
pub struct Gate {
    pub option: Option<GraphicsOption>,
}

impl Gate {
    pub const NONE: Gate = Gate { option: None };

    pub const fn option(option: GraphicsOption) -> Gate {
        Gate {
            option: Some(option),
        }
    }
}

/// The one place that decides it: every gated pass asks here.
pub fn effect_runs(graphics: GraphicsSettings, gate: Gate, on: bool) -> bool {
    on && gate.option.is_none_or(|o| graphics.options.allows(o))
}

/// `time` is the frame's game clock, `CaptureMode::shader_time`.
pub fn frame_params(time: f32, view_proj: Mat4, camera_pos: [f32; 3]) -> PostParams {
    PostParams {
        view_proj: view_proj.to_cols_array(),
        inv_view_proj: view_proj.inverse().to_cols_array(),
        camera_pos: [camera_pos[0], camera_pos[1], camera_pos[2], time],
    }
}

#[cfg(test)]
#[path = "params_tests.rs"]
mod tests;
