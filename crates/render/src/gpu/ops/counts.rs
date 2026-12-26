//! The counts themselves.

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
