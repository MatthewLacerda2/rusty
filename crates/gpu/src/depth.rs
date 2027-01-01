//! How a view's depth is compared and cleared: reversed (`rusty_scene::camera::depth`), so the
//! nearer surface has the greater depth. A pass into a view target names these, never a compare
//! or clear of its own (`depth-direction`); shadow maps keep ordinary depth.

use rusty_scene::camera::depth::FAR;

/// Nearer than what the target holds.
pub const NEARER: wgpu::CompareFunction = wgpu::CompareFunction::Greater;
/// Nearer or level: a pass over depth already drawn, and the sky on the far plane.
pub const NEARER_OR_EQUAL: wgpu::CompareFunction = wgpu::CompareFunction::GreaterEqual;
/// The far plane: no surface drawn.
pub const CLEAR: wgpu::LoadOp<f32> = wgpu::LoadOp::Clear(FAR);

#[cfg(test)]
#[path = "depth_tests.rs"]
mod tests;
