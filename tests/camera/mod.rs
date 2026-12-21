//! Integration coverage for the `Camera` namespace: the main view's one pose
//! (`main_view`) and its same-frame readers (`same_frame`), the per-entity
//! lens and stacking functions (`stack_api`), render-texture targets
//! (`target_api`), the background colour (`background`), history cuts
//! (`reset_history`), the FOV axis and its conversions (`fov_axis`), and the roll (`roll`).

mod background;
mod fov_axis;
mod main_view;
mod reset_history;
mod roll;
mod same_frame;
mod stack_api;
mod target_api;
