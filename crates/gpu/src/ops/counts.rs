//! The counts themselves.

use super::bump;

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
    /// `KeptList`s made again on the CPU.
    pub lists_remade: u32,
    /// Copies that read or write a texture.
    pub texture_copies: u32,
    /// The texels those copies moved: a whole copy made for a small change shows here.
    pub texels_copied: u64,
}

impl OpCounts {
    pub fn pairs(&self) -> [(&'static str, u64); 11] {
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
            ("texture_copies", self.texture_copies.into()),
            ("texels_copied", self.texels_copied),
        ]
    }
}

/// One copy naming a texture, of `size` texels.
#[track_caller]
pub(super) fn texture_copy(size: wgpu::Extent3d) {
    bump("texture_copies", None, |n| n.texture_copies += 1);
    let texels = [size.width, size.height, size.depth_or_array_layers];
    let texels: u64 = texels.into_iter().map(u64::from).product();
    bump("texels_copied", None, |n| n.texels_copied += texels);
}
