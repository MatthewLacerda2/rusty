use super::pass::{MAX_KEPT, UNORM_FORMAT};
use super::{Previous, SsilUniform};
use crate::motion::HistoryKey;
use crate::postfx::{PfxTarget, PostFx, HDR_FORMAT};

#[derive(Clone, Copy, Debug)]
pub(super) struct History {
    pub key: HistoryKey,
    pub camera: Previous,
}

pub(crate) struct SsilTargets {
    key: (u32, u32, u32),
    pub(super) source: PfxTarget,
    pub(super) raw: PfxTarget,
    pub(super) blurred: PfxTarget,
    pub(super) results: [PfxTarget; 2],
    pub(super) normals: [PfxTarget; 2],
    /// `None` at full resolution without the cache: the forward pass reads the result itself.
    pub(super) full: Option<PfxTarget>,
    /// Above one bounce (`fit_bounces`): what each source texel passes on.
    pub(super) response: Option<PfxTarget>,
    /// A pair per order but the last, ping-ponged by `current`.
    pub(super) orders: Vec<[PfxTarget; 2]>,
    /// Beside the surface cache: the result less what a patch there averages.
    pub(super) level: Option<PfxTarget>,
    pub(super) uniform: wgpu::Buffer,
    pub(super) current: usize,
    pub(super) index: u32,
    pub(super) history: Option<History>,
}

impl SsilTargets {
    pub(super) fn matches(&self, (width, height): (u32, u32), divisor: u32) -> bool {
        self.key == (width, height, divisor)
    }

    pub(super) fn new(device: &wgpu::Device, (width, height): (u32, u32), divisor: u32) -> Self {
        let (w, h) = (width.div_ceil(divisor), height.div_ceil(divisor));
        let make = |label| PostFx::target(device, w, h, label, HDR_FORMAT);
        Self {
            key: (width, height, divisor),
            source: make("SSIL Source"),
            raw: make("SSIL Gather"),
            blurred: make("SSIL Blurred"),
            results: [make("SSIL Result A"), make("SSIL Result B")],
            normals: [
                PostFx::target(device, w, h, "SSIL Normals A", UNORM_FORMAT),
                PostFx::target(device, w, h, "SSIL Normals B", UNORM_FORMAT),
            ],
            full: None,
            response: None,
            orders: Vec::new(),
            level: None,
            uniform: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("SSIL Uniform"),
                size: std::mem::size_of::<SsilUniform>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            current: 0,
            index: 0,
            history: None,
        }
    }

    /// Keeps the orders it holds, and a new one starts black: a changed count never flashes.
    pub(super) fn fit_bounces(&mut self, device: &wgpu::Device, bounces: u32) {
        let kept = bounces as usize - 1;
        let (w, h) = self.raw_size();
        let order = |label| PostFx::target(device, w, h, label, HDR_FORMAT);
        let pair = || [order("SSIL Order A"), order("SSIL Order B")];
        self.orders.resize_with(kept, pair);
        if kept == 0 {
            self.response = None;
        } else if self.response.is_none() {
            let make = || PostFx::target(device, w, h, "SSIL Response", UNORM_FORMAT);
            self.response = Some(make());
        }
    }

    pub(super) fn fit_level(&mut self, device: &wgpu::Device, beside: bool) {
        let (width, height, divisor) = self.key;
        let (w, h) = self.raw_size();
        let make = |label, w, h| PostFx::target(device, w, h, label, HDR_FORMAT);
        self.level =
            beside.then(|| (self.level.take()).unwrap_or_else(|| make("SSIL Level", w, h)));
        self.full = (beside || divisor > 1)
            .then(|| (self.full.take()).unwrap_or_else(|| make("SSIL Full", width, height)));
    }

    /// Last frame's orders, `none` where the count keeps fewer.
    pub(super) fn last_orders<'a>(
        &'a self,
        none: &'a wgpu::TextureView,
    ) -> [&'a wgpu::TextureView; MAX_KEPT] {
        let last = 1 - self.current;
        std::array::from_fn(|k| self.orders.get(k).map_or(none, |o| &o[last].view))
    }

    pub(super) fn raw_size(&self) -> (u32, u32) {
        let size = self.raw.texture.size();
        (size.width, size.height)
    }

    pub(crate) fn result(&self) -> &wgpu::TextureView {
        let current = &self.results[self.current].view;
        self.full.as_ref().map_or(current, |t| &t.view)
    }
}

#[cfg(test)]
impl PostFx {
    pub(crate) fn holds_ssil(&self) -> bool {
        self.targets.get::<SsilTargets>().is_some()
    }

    pub(crate) fn poison_ssil_source(&self, queue: &wgpu::Queue) {
        let t = self.targets.get::<SsilTargets>().expect("ran");
        let size = t.source.texture.size();
        let nan = 0x7E00u16.to_le_bytes(); // a half-float NaN
        let bytes: Vec<u8> = nan.iter().copied().cycle().take(8 * 8 * 4 * 2).collect();
        let mut at = t.source.texture.as_image_copy();
        at.origin = wgpu::Origin3d {
            x: size.width / 2 - 4,
            y: size.height / 2 - 4,
            z: 0,
        };
        let layout = wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(8 * 8),
            rows_per_image: None,
        };
        let block = wgpu::Extent3d {
            width: 8,
            height: 8,
            depth_or_array_layers: 1,
        };
        queue.write_texture(at, &bytes, layout, block);
    }

    /// Decoded as stored (a NaN stays one).
    pub(crate) fn ssil_result(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> Vec<glam::Vec3> {
        let t = self.targets.get::<SsilTargets>().expect("ran");
        decode(
            device,
            queue,
            t.full.as_ref().unwrap_or(&t.results[t.current]),
        )
    }

    pub(crate) fn ssil_orders(&self) -> usize {
        self.targets.get::<SsilTargets>().expect("ran").orders.len()
    }

    pub(crate) fn ssil_accumulate(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> (Vec<glam::Vec3>, Vec<glam::Vec3>, u32) {
        let t = self.targets.get::<SsilTargets>().expect("ran");
        let blurred = decode(device, queue, &t.blurred);
        let result = decode(device, queue, &t.results[t.current]);
        (blurred, result, t.raw_size().0)
    }
}

#[cfg(test)]
fn decode(device: &wgpu::Device, queue: &wgpu::Queue, target: &PfxTarget) -> Vec<glam::Vec3> {
    let size = target.texture.size();
    let read = crate::readback::read_texture_bytes;
    let bytes = read(device, queue, &target.texture, (size.width, size.height), 8);
    let half = |b: &[u8]| rusty_core::color::f16_to_f32(u16::from_le_bytes([b[0], b[1]]));
    (bytes.chunks_exact(8))
        .map(|t| glam::Vec3::new(half(&t[..2]), half(&t[2..4]), half(&t[4..6])))
        .collect()
}
