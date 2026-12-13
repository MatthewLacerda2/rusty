pub(crate) mod cube_sample;
pub(crate) mod cubemap;
pub(crate) mod cubemap_capture;
mod faces;
pub(crate) mod ktx2_encode;
pub mod probe;
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "reached from tests until a probe's Realtime mode drives it (#2740)"
    )
)]
pub(crate) mod realtime;
pub mod reflection_bake;
pub(crate) mod reflection_prefilter;
pub(crate) mod reflection_probes;
pub(crate) mod sky_cube;
pub(crate) mod skybox;
pub(crate) mod upload;

#[cfg(test)]
mod tap_tests;
