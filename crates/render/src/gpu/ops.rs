//! Counts are per thread: two renderers on one thread never nest frames, and a render inside
//! a frame goes through `Renderer::aside`.

pub(crate) use super::remade::{remade, remade_if, KeptList};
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
    /// [`KeptList`]s made again on the CPU.
    pub lists_remade: u32,
}

impl OpCounts {
    pub fn pairs(&self) -> [(&'static str, u64); 9] {
        [
            ("render_passes", self.render_passes.into()),
            ("compute_passes", self.compute_passes.into()),
            ("submits", self.submits.into()),
            ("bind_groups_created", self.bind_groups_created.into()),
            ("buffer_writes", self.buffer_writes.into()),
            ("textures_created", self.textures_created.into()),
            ("buffers_grown", self.buffers_grown.into()),
            ("pipelines_built", self.pipelines_built.into()),
            ("lists_remade", self.lists_remade.into()),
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
        lists_remade: 0,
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

/// Counts one, and in a test or dev build notes who asked, while [`sites`] is listening.
#[track_caller]
pub(super) fn bump(count: &'static str, what: Option<&str>, add: impl FnOnce(&mut OpCounts)) {
    COUNTS.with(|c| {
        let mut n = c.get();
        add(&mut n);
        c.set(n);
    });
    #[cfg(any(test, feature = "dev"))]
    super::sites::note_site(count, what, Location::caller());
    #[cfg(not(any(test, feature = "dev")))]
    let _ = (count, what);
}

#[track_caller]
pub(crate) fn buffer_grown() {
    bump("buffers_grown", None, |n| n.buffers_grown += 1);
}

#[track_caller]
pub(crate) fn pipeline_built() {
    bump("pipelines_built", None, |n| n.pipelines_built += 1);
}

pub(crate) trait CountedEncoder {
    #[track_caller]
    fn counted_render_pass<'e>(
        &'e mut self,
        desc: &wgpu::RenderPassDescriptor<'_>,
    ) -> wgpu::RenderPass<'e>;
    #[track_caller]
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
    #[track_caller]
    fn counted_render_pass<'e>(
        &'e mut self,
        desc: &wgpu::RenderPassDescriptor<'_>,
    ) -> wgpu::RenderPass<'e> {
        bump("render_passes", desc.label, |n| n.render_passes += 1);
        note_attachments(desc);
        self.begin_render_pass(desc)
    }

    #[track_caller]
    fn counted_compute_pass<'e>(
        &'e mut self,
        desc: &wgpu::ComputePassDescriptor<'_>,
    ) -> wgpu::ComputePass<'e> {
        bump("compute_passes", desc.label, |n| n.compute_passes += 1);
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
    #[track_caller]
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
    #[track_caller]
    fn counted_submit<I: IntoIterator<Item = wgpu::CommandBuffer>>(
        &self,
        buffers: I,
    ) -> wgpu::SubmissionIndex {
        bump("submits", None, |n| n.submits += 1);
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
        bump("buffer_writes", None, |n| n.buffer_writes += 1);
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
    #[track_caller]
    fn counted_bind_group(&self, desc: &wgpu::BindGroupDescriptor<'_>) -> wgpu::BindGroup;
    #[track_caller]
    fn counted_texture(&self, desc: &wgpu::TextureDescriptor<'_>) -> wgpu::Texture;
}

impl CountedDevice for wgpu::Device {
    #[track_caller]
    fn counted_bind_group(&self, desc: &wgpu::BindGroupDescriptor<'_>) -> wgpu::BindGroup {
        bump("bind_groups_created", desc.label, |n| {
            n.bind_groups_created += 1
        });
        self.create_bind_group(desc)
    }

    #[track_caller]
    fn counted_texture(&self, desc: &wgpu::TextureDescriptor<'_>) -> wgpu::Texture {
        bump("textures_created", desc.label, |n| n.textures_created += 1);
        self.create_texture(desc)
    }
}
