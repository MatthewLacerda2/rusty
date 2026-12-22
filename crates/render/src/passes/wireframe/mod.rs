//! The lines of `"Wireframe"` and `"ShadedWireframe"` (`docs/api/Camera.md`), drawn over the
//! camera's finished image only in those modes; the forward shader is `"Shaded"`'s.
//!
//! An ID pass (`wireframe/ids.wgsl`) writes each pixel's nearest instance and triangle
//! (`@builtin(primitive_index)`); `lines.wgsl` draws a pixel whose ID sorts after a neighbour's.
//! Each camera of a stack records its IDs in its turn and the last draws the lines once; the
//! pass culls by facing as the forward pass does. Barycentrics were the other way, but
//! lavapipe lacks `SHADER_BARYCENTRICS`; without [`FEATURE`], no lines.

mod run;
mod setup;
mod targets;

pub(crate) use run::Turn;
pub(crate) use setup::WireframePasses;
pub(crate) use targets::WireframeTargets;

/// The ID pass's `@builtin(primitive_index)`.
pub(crate) const FEATURE: wgpu::Features = wgpu::Features::PRIMITIVE_INDEX;

// lint: allow(gpu-default-only) only the warm-up reads it, and both suites count its list
pub(crate) const WARMED: bool = cfg!(feature = "dev");

/// Instance (plus one, so zero is nothing) and triangle.
const ID_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rg32Uint;
