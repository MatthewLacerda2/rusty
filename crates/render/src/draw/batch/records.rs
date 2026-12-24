use crate::DrawUniform;

use super::{DrawBatch, FrameDraws};

fn uniform(batch: &DrawBatch) -> DrawUniform {
    DrawUniform::new(glam::Mat4::IDENTITY, batch.key.bone_base, batch.key.record)
}

impl FrameDraws {
    /// Every batch's per-draw uniform, in `uniform_slot` order. The records they name
    /// are kept slots, so nothing about them is packed per camera.
    pub(crate) fn pack(&self) -> Vec<DrawUniform> {
        let grass = &self.opaque.grass;
        let clumps = grass.batches.iter().zip(&grass.shared);
        let clumps = clumps.map(|(batch, &(clump_shared, clump_thin))| DrawUniform {
            clumps: 1,
            clump_shared,
            clump_thin,
            ..uniform(batch)
        });
        self.batches().map(uniform).chain(clumps).collect()
    }
}
