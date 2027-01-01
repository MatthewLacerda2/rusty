//! What the renderer hands the image-based lighting, [`rusty_ibl`]: the probes to place, their
//! cubes' faces rendered, the panoramas loaded; and the tests that need a whole renderer.

pub(crate) use rusty_ibl::*;

/// Borrows the renderer's fields one by one, so its probes and its sky stay free.
macro_rules! ibl_gpu {
    ($r:expr) => {
        rusty_ibl::IblGpu {
            device: &$r.device,
            writes: (&$r.queue, &$r.staging),
            timer: &$r.gpu_timer,
            prefilter: &$r.probe_prefilter,
        }
    };
}

pub(crate) mod cubemap_capture;
mod placed;
pub(crate) mod realtime;
pub(crate) mod reflection_bake;
pub(crate) mod sky_cube;

#[cfg(test)]
#[path = "reflection_probes/bytes_tests.rs"]
mod bytes_tests;
#[cfg(test)]
pub(crate) mod fixture;
#[cfg(test)]
#[path = "probe/hdr_finite_tests.rs"]
mod hdr_finite_tests;
#[cfg(test)]
mod rebaked_gpu_tests;
