//! How far the GPU tracer may land from the CPU's, measured as `tests` prints it.

/// GPU against CPU direct light, `(mean, worst)` texel over the peak luminance: two CPU seeds
/// differ by (0.0072, 0.092) at 64 samples (`tests`); lavapipe.
pub const DIRECT_TOLERANCE: (f32, f32) = (0.01, 0.15);

/// GPU against CPU indirect light, the same measure: two CPU seeds of the Cornell box differ by
/// (0.076, 0.31), direction 0.35, at 64 paths of 3 bounces (`tests`); lavapipe.
pub const INDIRECT_TOLERANCE: (f32, f32) = (0.11, 0.5);
