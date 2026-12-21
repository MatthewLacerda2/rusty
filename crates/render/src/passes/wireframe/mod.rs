//! The lines of `"Wireframe"` and `"ShadedWireframe"` (`docs/api/Camera.md`), drawn over the
//! camera's finished image only in those modes; the forward shader is `"Shaded"`'s.
//!
//! An ID pass (`wireframe/ids.wgsl`) writes each pixel's nearest instance and triangle
//! (`@builtin(primitive_index)`) and `lines.wgsl` draws a pixel whose ID sorts after a
//! neighbour's: one pixel wide anywhere, hidden triangles have none, and skinning, instances
//! and LOD follow because vertices are placed as the forward pass places them. Barycentrics
//! were the other way, but lavapipe lacks `SHADER_BARYCENTRICS`; without [`FEATURE`], no lines.

mod run;
mod setup;
mod targets;

pub(crate) use setup::WireframePasses;
pub(crate) use targets::WireframeTargets;

/// The ID pass's `@builtin(primitive_index)`.
pub(crate) const FEATURE: wgpu::Features = wgpu::Features::PRIMITIVE_INDEX;

/// Instance (plus one, so zero is nothing) and triangle.
const ID_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rg32Uint;
