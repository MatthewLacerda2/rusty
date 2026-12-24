use glam::Vec3;

use super::passes::SurfaceCachePasses;
use super::screen::Screen;
use super::uniform::{grid, CacheUniform};
use super::{CAPACITY, CELLS};
use crate::gpu::bind_entry as entry;
use crate::gpu::kept::Kept;
use crate::gpu::ops::CountedDevice as _;
use crate::motion::HistoryKey;
use crate::passes::hiz::counters::Counter;

/// Mirrors `Patch` in `surface_cache/cache.wgsl`.
#[repr(C)]
#[derive(Copy, Clone, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct Patch {
    pub position: [f32; 3],
    pub seen: u32,
    pub normal: [f32; 3],
    pub blended: u32,
    pub cell: [i32; 3],
    pub side: u32,
    pub light: [[f32; 4]; 3],
    pub recent: [[f32; 4]; 3],
    pub variance: [f32; 4],
    pub watched: [u32; 4],
    pub brought: [f32; 4],
    pub carried: [f32; 4],
    pub dimmer: [u32; 4],
}

const PATCH_BYTES: u64 = std::mem::size_of::<Patch>() as u64;
/// `place.wgsl`'s `Candidate`.
const CANDIDATE_BYTES: u64 = 32;
/// `place.wgsl`'s `Counts`: four words and an age class each of 256.
const COUNTS_BYTES: u64 = 4 * (4 + 256);
/// `hiz/scan.wgsl`'s `CHUNK`.
pub(super) const CHUNK: u32 = 256;
/// A cell has six sides.
const ENTRIES: u64 = (CELLS * CELLS * CELLS * 6) as u64;

/// What a depth target's size and view decide.
pub(super) struct Sized {
    pub frame: wgpu::BindGroup,
    pub place: wgpu::BindGroup,
    pub screen: Screen,
    bytes: u64,
}

/// One view's cache, kept while the effect runs there.
pub(crate) struct SurfaceCache {
    pub(super) capacity: u32,
    pub(super) uniform: wgpu::Buffer,
    entries: wgpu::Buffer,
    pub(super) patches: wgpu::Buffer,
    pub(super) claims: wgpu::Buffer,
    given: wgpu::Buffer,
    pub(super) counts: wgpu::Buffer,
    pub(super) light: wgpu::BindGroup,
    pub(super) shown: wgpu::BindGroup,
    pub(super) sized: Kept<wgpu::TextureView, Sized>,
    pub(super) counter: Counter,
    key: HistoryKey,
    pub(super) origin: Vec3,
    pub(super) frame: u32,
    /// Set as a frame begins, taken by the base camera's opaque stage.
    pub(super) due: bool,
    pub(super) lit: bool,
    pub(super) intensity: f32,
}

#[cfg(test)]
thread_local! {
    /// A smaller pool than [`CAPACITY`], for a test to fill.
    pub(super) static POOL: std::cell::Cell<u32> = const { std::cell::Cell::new(CAPACITY) };
}

fn capacity() -> u32 {
    #[cfg(test)]
    return POOL.get();
    #[cfg(not(test))]
    CAPACITY
}

fn buffer(device: &wgpu::Device, label: &str, size: u64) -> wgpu::Buffer {
    use wgpu::BufferUsages as U;
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size,
        usage: U::STORAGE | U::COPY_DST | U::COPY_SRC,
        mapped_at_creation: false,
    })
}

fn group(
    device: &wgpu::Device,
    label: &str,
    layout: &wgpu::BindGroupLayout,
    buffers: &[&wgpu::Buffer],
) -> wgpu::BindGroup {
    let entries: Vec<_> = (0..)
        .zip(buffers)
        .map(|(at, b)| entry(at, b.as_entire_binding()))
        .collect();
    device.counted_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout,
        entries: &entries,
    })
}

impl SurfaceCache {
    pub(super) fn new(device: &wgpu::Device, passes: &SurfaceCachePasses, key: HistoryKey) -> Self {
        let capacity = capacity();
        let entries = buffer(device, "Surface Cache Entries", ENTRIES * 4);
        let patches = buffer(
            device,
            "Surface Cache Patches",
            u64::from(capacity) * PATCH_BYTES,
        );
        let light = group(device, "Surface Cache Light", &passes.light, &[&patches]);
        let shown = [&entries, &patches];
        let shown = group(device, "Surface Cache View", &passes.shown, &shown);
        Self {
            capacity,
            uniform: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Surface Cache Uniform"),
                size: std::mem::size_of::<CacheUniform>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            entries,
            patches,
            claims: buffer(device, "Surface Cache Claims", ENTRIES * 4),
            given: buffer(device, "Surface Cache Given", u64::from(capacity) * 4),
            counts: buffer(device, "Surface Cache Counts", COUNTS_BYTES),
            light,
            shown,
            sized: Kept::default(),
            counter: Counter::default(),
            key,
            origin: Vec3::ZERO,
            frame: 0,
            due: false,
            lit: false,
            intensity: 1.0,
        }
    }

    /// Whether it goes on under `key`. A camera's cut moves no surface, so only another scene
    /// or Play and Stop start it over; a floating-origin shift moves it with the world.
    pub(super) fn follows(&mut self, key: HistoryKey) -> bool {
        if (key.scene, key.playing) != (self.key.scene, self.key.playing) {
            return false;
        }
        self.origin += key.moved_since(&self.key);
        self.key = key;
        true
    }

    pub(super) fn fit(
        &mut self,
        device: &wgpu::Device,
        passes: &SurfaceCachePasses,
        depth: &wgpu::TextureView,
        size: (u32, u32),
    ) {
        let [across, down] = grid(size);
        let candidates = across * down;
        let (uniform, entries, patches) = (&self.uniform, &self.entries, &self.patches);
        let (claims, given, counts) = (&self.claims, &self.given, &self.counts);
        let chunks = candidates.div_ceil(CHUNK) + self.capacity.div_ceil(CHUNK);
        self.sized.get(depth.clone(), || {
            let asked = u64::from(candidates) * CANDIDATE_BYTES;
            let asked = buffer(device, "Surface Cache Candidates", asked);
            let chunks = buffer(device, "Surface Cache Chunks", u64::from(chunks) * 8);
            let all = [entries, patches, claims, &asked, &chunks, given, counts];
            let frame = device.counted_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Surface Cache Frame"),
                layout: &passes.frame,
                entries: &[
                    entry(0, uniform.as_entire_binding()),
                    entry(1, wgpu::BindingResource::TextureView(depth)),
                ],
            });
            let screen = Screen::new(device, &passes.screen, size);
            Sized {
                frame,
                place: group(device, "Surface Cache Place", &passes.place, &all),
                bytes: asked.size() + chunks.size() + screen.bytes(),
                screen,
            }
        });
    }

    /// Of all it holds.
    pub(super) fn bytes(&self) -> u64 {
        let own = [
            &self.uniform,
            &self.entries,
            &self.patches,
            &self.claims,
            &self.given,
            &self.counts,
        ];
        let sized = self.sized.value().map_or(0, |s| s.bytes);
        own.iter().map(|b| b.size()).sum::<u64>() + sized
    }

    pub(crate) fn read(&self) -> Option<&wgpu::TextureView> {
        let sized = self.sized.value().filter(|_| self.lit);
        sized.map(|s| &s.screen.read)
    }

    pub(crate) fn due(&self) -> bool {
        self.due
    }
}
