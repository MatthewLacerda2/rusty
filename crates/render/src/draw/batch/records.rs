use super::{DrawBatch, FrameDraws};
use crate::DrawUniform;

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
            clumps: DrawUniform::CLUMPS,
            clump_shared,
            clump_thin,
            ..uniform(batch)
        });
        let solids = self.batches().map(|b| self.of_emitter(b));
        let debris = self.debris.iter().map(|b| self.of_emitter(b));
        solids.chain(clumps).chain(debris).collect()
    }

    fn of_emitter(&self, batch: &DrawBatch) -> DrawUniform {
        let drawn = batch.key.emitter.and_then(|key| self.emitters.get(&key));
        match drawn {
            None => uniform(batch),
            Some(drawn) => DrawUniform {
                clumps: DrawUniform::PARTICLES,
                clump_shared: self.instances[batch.instances.start as usize],
                clump_thin: bytemuck::cast(drawn.turn.to_array()),
                ..uniform(batch)
            },
        }
    }
}
