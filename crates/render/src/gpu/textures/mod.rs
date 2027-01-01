//! The renderer's textures: kept by path, reloaded when a file changes, streamed by what is seen.
//! One texture's upload is [`rusty_gpu::textures`].

mod ahead;
pub(crate) use ahead::SkyLoad;
pub(crate) mod deep;
pub(crate) mod freshness;
mod load;
mod panorama;
pub(crate) mod streaming;
mod uncached;

pub(crate) use freshness::texture_written;
pub(crate) use rusty_gpu::textures::*;

#[cfg(test)]
mod compressed_gpu_tests;
#[cfg(test)]
mod data_map_tests;
#[cfg(test)]
mod freshness_tests;
#[cfg(test)]
mod hdr_gpu_tests;
#[cfg(test)]
mod mips_gpu_tests;
#[cfg(test)]
mod normal_variance_gpu_tests;
#[cfg(test)]
mod panorama_tests;
#[cfg(test)]
mod uncached_gpu_tests;
