use super::{DrawBatch, FrameDraws};
use crate::scene::MeshHandle;
use crate::DrawUniform;

fn uniform(batch: &DrawBatch, skin_of: &impl Fn(MeshHandle) -> u32) -> DrawUniform {
    let (bone_base, mesh) = (batch.key.bone_base, batch.key.mesh);
    DrawUniform {
        skin_base: if bone_base == 0 { 0 } else { skin_of(mesh) },
        ..DrawUniform::new(glam::Mat4::IDENTITY, bone_base, batch.key.record)
    }
}

impl FrameDraws {
    /// Every batch's per-draw uniform, in `uniform_slot` order. The records they name
    /// are kept slots, so nothing about them is packed per camera. `skin_of` is a mesh's
    /// `GpuMesh::skin_base`.
    pub(crate) fn pack(&self, skin_of: impl Fn(MeshHandle) -> u32) -> Vec<DrawUniform> {
        let grass = &self.opaque.grass;
        let clumps = grass.batches.iter().zip(&grass.shared);
        let clumps = clumps.map(|(batch, &(clump_shared, clump_thin))| DrawUniform {
            clumps: DrawUniform::CLUMPS,
            clump_shared,
            clump_thin,
            ..uniform(batch, &skin_of)
        });
        let solids = self.batches().map(|b| self.of_emitter(b, &skin_of));
        let debris = self.debris.iter().map(|b| self.of_emitter(b, &skin_of));
        solids.chain(clumps).chain(debris).collect()
    }

    fn of_emitter(&self, batch: &DrawBatch, skin_of: &impl Fn(MeshHandle) -> u32) -> DrawUniform {
        let drawn = batch.key.emitter.and_then(|key| self.emitters.get(&key));
        match drawn {
            None => uniform(batch, skin_of),
            Some(drawn) => DrawUniform {
                clumps: DrawUniform::PARTICLES,
                clump_shared: self.instances[batch.instances.start as usize],
                clump_thin: bytemuck::cast(drawn.turn.to_array()),
                ..uniform(batch, skin_of)
            },
        }
    }
}
