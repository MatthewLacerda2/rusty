//! The `Graphics` scripting namespace: its per-camera post-FX knobs (`api`), which
//! camera they edit (`main_camera`), the colour grade (`grading`), the lens effects
//! (`lens`), the lens flare (`lens_flare`), the depth of field (`depth_of_field`), the exposure
//! (`exposure`), the player graphics options (`options`), the quality presets (`quality`, and with
//! `project.rusty`, `quality_project`), the render scale (`render_scale`) and the texture
//! budget (`texture_budget`).

mod api;
mod depth_of_field;
mod exposure;
mod grading;
mod lens;
mod lens_flare;
mod main_camera;
mod options;
mod quality;
mod quality_project;
mod render_scale;
mod texture_budget;
