use super::super::record::target;
use super::pass::{RayPasses, RAY_FORMAT};
use crate::gpu::bind_entry as entry;
use crate::gpu::ops::CountedDevice as _;
use crate::postfx::HDR_FORMAT;

/// *Mixed*'s per-view targets: the march's hits before the merge, at full size, and the
/// rays', at `divisor` of it. Its clone shares the textures.
#[derive(Clone)]
pub(crate) struct RayTargets {
    pub(super) size: (u32, u32),
    pub(super) divisor: u32,
    pub(crate) march: [crate::gpu::memory::TargetView; 2],
    pub(super) march_group: wgpu::BindGroup,
    pub(super) rays: crate::gpu::memory::TargetView,
    pub(super) merge_group: wgpu::BindGroup,
    /// In `march_group`'s place while the surface cache lights the hits, on a frame's clone.
    pub(super) cached: Option<wgpu::BindGroup>,
}

/// `size` over `divisor`, rounded up so every pixel has a texel.
pub(crate) fn ray_size((w, h): (u32, u32), divisor: u32) -> (u32, u32) {
    let d = divisor.max(1);
    (w.div_ceil(d), h.div_ceil(d))
}

impl RayTargets {
    pub(crate) fn new(
        device: &wgpu::Device,
        (passes, march_layout): (&RayPasses, &wgpu::BindGroupLayout),
        size: (u32, u32),
        divisor: u32,
    ) -> Self {
        let march =
            ["SSR March Hits", "SSR March Spread"].map(|l| target(device, l, size, HDR_FORMAT));
        let view = |v| wgpu::BindingResource::TextureView(v);
        let march_group = device.counted_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("SSR March Bind Group"),
            layout: march_layout,
            entries: &[entry(0, view(&march[0])), entry(1, view(&march[1]))],
        });
        let rays = target(device, "SSR Rays", ray_size(size, divisor), RAY_FORMAT);
        let merge_group = device.counted_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("SSR Rays Merge Bind Group"),
            layout: &passes.merged,
            entries: &[entry(9, view(&rays))],
        });
        Self {
            size,
            divisor,
            march,
            march_group,
            rays,
            merge_group,
            cached: None,
        }
    }

    pub(crate) fn texels(&self) -> u64 {
        let (w, h) = ray_size(self.size, self.divisor);
        u64::from(w) * u64::from(h)
    }

    pub(crate) fn fits(&self, size: (u32, u32), divisor: u32) -> bool {
        self.size == size && self.divisor == divisor
    }
}
