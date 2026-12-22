//! Counts are per thread: two renderers on one thread never nest frames, and a render inside
//! a frame goes through `Renderer::aside`.

pub use super::staging::STAGING_BUDGET;
pub(crate) use super::staging::{Staging, Writes};
use crate::draw::graph::written::{note, note_attachments, How, Target};
use std::cell::Cell;
use std::panic::Location;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OpCounts {
    pub render_passes: u32,
    pub compute_passes: u32,
    pub submits: u32,
    pub bind_groups_created: u32,
    pub buffer_writes: u32,
    pub textures_created: u32,
    pub buffers_grown: u32,
    /// A surface shader compiled counts one.
    pub pipelines_built: u32,
}

impl OpCounts {
    pub fn pairs(&self) -> [(&'static str, u64); 8] {
        [
            ("render_passes", self.render_passes.into()),
            ("compute_passes", self.compute_passes.into()),
            ("submits", self.submits.into()),
            ("bind_groups_created", self.bind_groups_created.into()),
            ("buffer_writes", self.buffer_writes.into()),
            ("textures_created", self.textures_created.into()),
            ("buffers_grown", self.buffers_grown.into()),
            ("pipelines_built", self.pipelines_built.into()),
        ]
    }
}

thread_local! {
    static COUNTS: Cell<OpCounts> = const { Cell::new(OpCounts {
        render_passes: 0,
        compute_passes: 0,
        submits: 0,
        bind_groups_created: 0,
        buffer_writes: 0,
        textures_created: 0,
        buffers_grown: 0,
        pipelines_built: 0,
    }) };
}

thread_local! {
    /// Counted submits on this thread, never reset: GPU timer pairs tagged with one count share
    /// a command buffer (`timing::times::Pair::submit`).
    static SUBMITS: Cell<u64> = const { Cell::new(0) };
}

pub(crate) fn submit_seq() -> u64 {
    SUBMITS.with(Cell::get)
}

pub(crate) fn take() -> OpCounts {
    COUNTS.with(|c| c.take())
}

pub(crate) fn kept<R>(f: impl FnOnce() -> R) -> R {
    let outer = take();
    let out = f();
    COUNTS.with(|c| c.set(outer));
    out
}

fn bump(add: impl FnOnce(&mut OpCounts)) {
    COUNTS.with(|c| {
        let mut n = c.get();
        add(&mut n);
        c.set(n);
    });
}

pub(crate) fn buffer_grown() {
    bump(|n| n.buffers_grown += 1);
}

pub(crate) fn pipeline_built() {
    bump(|n| n.pipelines_built += 1);
}

pub(crate) trait CountedEncoder {
    fn counted_render_pass<'e>(
        &'e mut self,
        desc: &wgpu::RenderPassDescriptor<'_>,
    ) -> wgpu::RenderPass<'e>;
    fn counted_compute_pass<'e>(
        &'e mut self,
        desc: &wgpu::ComputePassDescriptor<'_>,
    ) -> wgpu::ComputePass<'e>;
    fn counted_copy_buffer_to_buffer(
        &mut self,
        from: (&wgpu::Buffer, wgpu::BufferAddress),
        to: (&wgpu::Buffer, wgpu::BufferAddress),
        size: impl Into<Option<wgpu::BufferAddress>>,
    );
    fn counted_copy_texture_to_texture(
        &mut self,
        from: wgpu::TexelCopyTextureInfo<'_>,
        to: wgpu::TexelCopyTextureInfo<'_>,
        size: wgpu::Extent3d,
    );
    fn counted_copy_texture_to_buffer(
        &mut self,
        from: wgpu::TexelCopyTextureInfo<'_>,
        to: wgpu::TexelCopyBufferInfo<'_>,
        size: wgpu::Extent3d,
    );
    fn counted_copy_buffer_to_texture(
        &mut self,
        from: wgpu::TexelCopyBufferInfo<'_>,
        to: wgpu::TexelCopyTextureInfo<'_>,
        size: wgpu::Extent3d,
    );
    fn counted_clear_buffer(
        &mut self,
        buffer: &wgpu::Buffer,
        offset: wgpu::BufferAddress,
        size: Option<wgpu::BufferAddress>,
    );
}

impl CountedEncoder for wgpu::CommandEncoder {
    fn counted_render_pass<'e>(
        &'e mut self,
        desc: &wgpu::RenderPassDescriptor<'_>,
    ) -> wgpu::RenderPass<'e> {
        bump(|n| n.render_passes += 1);
        note_attachments(desc);
        self.begin_render_pass(desc)
    }

    fn counted_compute_pass<'e>(
        &'e mut self,
        desc: &wgpu::ComputePassDescriptor<'_>,
    ) -> wgpu::ComputePass<'e> {
        bump(|n| n.compute_passes += 1);
        self.begin_compute_pass(desc)
    }

    fn counted_copy_buffer_to_buffer(
        &mut self,
        (from, from_at): (&wgpu::Buffer, wgpu::BufferAddress),
        (to, to_at): (&wgpu::Buffer, wgpu::BufferAddress),
        size: impl Into<Option<wgpu::BufferAddress>>,
    ) {
        note(Target::Buffer(to), How::Write);
        self.copy_buffer_to_buffer(from, from_at, to, to_at, size);
    }

    fn counted_copy_texture_to_texture(
        &mut self,
        from: wgpu::TexelCopyTextureInfo<'_>,
        to: wgpu::TexelCopyTextureInfo<'_>,
        size: wgpu::Extent3d,
    ) {
        note(Target::Texture(to.texture), How::Write);
        self.copy_texture_to_texture(from, to, size);
    }

    fn counted_copy_texture_to_buffer(
        &mut self,
        from: wgpu::TexelCopyTextureInfo<'_>,
        to: wgpu::TexelCopyBufferInfo<'_>,
        size: wgpu::Extent3d,
    ) {
        note(Target::Buffer(to.buffer), How::Write);
        self.copy_texture_to_buffer(from, to, size);
    }

    fn counted_copy_buffer_to_texture(
        &mut self,
        from: wgpu::TexelCopyBufferInfo<'_>,
        to: wgpu::TexelCopyTextureInfo<'_>,
        size: wgpu::Extent3d,
    ) {
        note(Target::Texture(to.texture), How::Write);
        self.copy_buffer_to_texture(from, to, size);
    }

    fn counted_clear_buffer(
        &mut self,
        buffer: &wgpu::Buffer,
        offset: wgpu::BufferAddress,
        size: Option<wgpu::BufferAddress>,
    ) {
        note(Target::Buffer(buffer), How::Write);
        self.clear_buffer(buffer, offset, size);
    }
}

pub(crate) trait CountedQueue {
    fn counted_submit<I: IntoIterator<Item = wgpu::CommandBuffer>>(
        &self,
        buffers: I,
    ) -> wgpu::SubmissionIndex;
    #[track_caller]
    fn counted_write_buffer(&self, buffer: &wgpu::Buffer, offset: wgpu::BufferAddress, data: &[u8]);
    /// `staging` must be the renderer's for this queue, or its budget bounds nothing.
    fn counted_write_texture(
        &self,
        staging: &Staging,
        to: wgpu::TexelCopyTextureInfo<'_>,
        data: &[u8],
        layout: wgpu::TexelCopyBufferLayout,
        size: wgpu::Extent3d,
    );
}

impl CountedQueue for wgpu::Queue {
    fn counted_submit<I: IntoIterator<Item = wgpu::CommandBuffer>>(
        &self,
        buffers: I,
    ) -> wgpu::SubmissionIndex {
        bump(|n| n.submits += 1);
        SUBMITS.with(|s| s.set(s.get() + 1));
        self.submit(buffers)
    }

    #[track_caller]
    fn counted_write_buffer(
        &self,
        buffer: &wgpu::Buffer,
        offset: wgpu::BufferAddress,
        data: &[u8],
    ) {
        bump(|n| n.buffer_writes += 1);
        note(Target::Buffer(buffer), How::Upload);
        super::commands::check_write(
            buffer,
            offset..offset + data.len() as u64,
            Location::caller(),
        );
        self.write_buffer(buffer, offset, data);
    }

    fn counted_write_texture(
        &self,
        staging: &Staging,
        to: wgpu::TexelCopyTextureInfo<'_>,
        data: &[u8],
        layout: wgpu::TexelCopyBufferLayout,
        size: wgpu::Extent3d,
    ) {
        let staged = staging.make_room(self);
        note(Target::Texture(to.texture), How::Upload);
        self.write_texture(to, data, layout, size);
        staging.staged(staged + data.len() as u64);
    }
}

pub(crate) trait CountedDevice {
    fn counted_bind_group(&self, desc: &wgpu::BindGroupDescriptor<'_>) -> wgpu::BindGroup;
    fn counted_texture(&self, desc: &wgpu::TextureDescriptor<'_>) -> wgpu::Texture;
}

impl CountedDevice for wgpu::Device {
    fn counted_bind_group(&self, desc: &wgpu::BindGroupDescriptor<'_>) -> wgpu::BindGroup {
        bump(|n| n.bind_groups_created += 1);
        self.create_bind_group(desc)
    }

    fn counted_texture(&self, desc: &wgpu::TextureDescriptor<'_>) -> wgpu::Texture {
        bump(|n| n.textures_created += 1);
        self.create_texture(desc)
    }
}
