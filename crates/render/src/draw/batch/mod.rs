pub(crate) mod nearest_first;
mod opaque;
mod records;
pub(crate) mod sort;
mod traits;

pub(crate) use opaque::OpaqueBatches;
pub(crate) use sort::OpaqueOrder;
pub(crate) use traits::RecordTraits;

use std::ops::Range;

use crate::gpu::pipelines::Facing;
use crate::grass::GrassDraws;
use crate::scene::{MaterialRecords, MeshHandle, StaticRuns};
use crate::InstanceData;

/// What two solids must share to be drawn by one instanced call. Field order is the derived `Ord`
/// the opaque sort uses: keep the mesh before the material.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct BatchKey {
    pub pipeline: usize,
    pub facing: Facing,
    pub mesh: MeshHandle,
    pub indices: IndexRun,
    pub material: usize,
    pub record: u32,
    pub traits: RecordTraits,
    pub bone_base: u32,
    pub depth_only: bool,
    /// Carries a `GrassRenderer`: apart from its look-alikes, to be drawn after the grass.
    pub ground: bool,
}

impl BatchKey {
    pub(crate) fn in_prepass(&self) -> bool {
        self.traits.lit
    }
}

pub(crate) struct DrawItem {
    pub key: BatchKey,
    pub instance: InstanceData,
    pub depth: f32,
    pub outline: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct OutlineDraw {
    pub mesh: MeshHandle,
    pub facing: Facing,
    pub material: usize,
    pub indices: Range<u32>,
    pub uniform_slot: u32,
    pub instance: u32,
}

impl OutlineDraw {
    fn of(batch: &DrawBatch, instance: u32) -> Self {
        Self {
            mesh: batch.key.mesh,
            facing: batch.key.facing,
            material: batch.key.material,
            indices: batch.key.indices.range(),
            uniform_slot: batch.uniform_slot,
            instance,
        }
    }
}

#[derive(Clone)]
pub(crate) struct DrawBatch {
    pub key: BatchKey,
    pub uniform_slot: u32,
    pub instances: Range<u32>,
}

#[derive(Default)]
pub(crate) struct FrameDraws {
    pub instances: Vec<InstanceData>,
    pub opaque: OpaqueBatches,
    pub transparent: Vec<DrawBatch>,
    pub outline: Vec<OutlineDraw>,
}

impl FrameDraws {
    pub(crate) fn build(
        (mut statics, mut opaque, mut transparent): (StaticRuns, Vec<DrawItem>, Vec<DrawItem>),
        records: &MaterialRecords,
        (instancing, order): (bool, OpaqueOrder),
    ) -> Self {
        for item in opaque.iter_mut().chain(&mut transparent) {
            item.key.record = records.rep(item.key.record);
        }
        for run in &mut statics.runs {
            run.key.record = records.rep(run.key.record);
        }
        let mut out = Self::default();
        let batches = match instancing {
            true => out.push_opaque(
                sort::front_to_back((statics.runs, opaque), order),
                &statics.instances,
            ),
            false => {
                debug_assert!(statics.runs.is_empty(), "a kept run is instanced");
                // Stable: the given order holds inside a rank.
                opaque.sort_by_key(|item| order.rank(&item.key));
                out.push_runs(opaque, false, 0)
            }
        };
        out.opaque = OpaqueBatches::new(batches, order);
        let base = out.opaque.len() as u32;
        out.transparent = out.push_runs(transparent, instancing, base);
        out
    }

    /// Its uniforms go after every other batch's.
    pub(crate) fn hold_grass(&mut self, mut grass: GrassDraws) {
        let after = self.batches().count() as u32;
        for (slot, batch) in (after..).zip(&mut grass.batches) {
            batch.uniform_slot = slot;
        }
        self.opaque.grass = grass;
    }

    /// A batch per run: its kept instances, then its items.
    fn push_opaque(&mut self, runs: Vec<sort::Run>, kept: &[InstanceData]) -> Vec<DrawBatch> {
        let mut batches = Vec::with_capacity(runs.len());
        for (slot, run) in (0..).zip(runs) {
            let first = self.instances.len() as u32;
            for at in run.statics {
                self.instances.extend_from_slice(&kept[at]);
            }
            let items = self.instances.len() as u32;
            let batch = DrawBatch {
                key: run.key,
                uniform_slot: slot,
                instances: first..items + run.items.len() as u32,
            };
            for (index, item) in (items..).zip(run.items) {
                if item.outline {
                    self.outline.push(OutlineDraw::of(&batch, index));
                }
                self.instances.push(item.instance);
            }
            batches.push(batch);
        }
        batches
    }

    fn push_runs(&mut self, items: Vec<DrawItem>, merge: bool, slot_base: u32) -> Vec<DrawBatch> {
        let mut batches: Vec<DrawBatch> = Vec::new();
        for item in items {
            let index = self.instances.len() as u32;
            match batches.last_mut() {
                Some(run) if merge && run.key == item.key => run.instances.end = index + 1,
                _ => batches.push(DrawBatch {
                    key: item.key,
                    uniform_slot: slot_base + batches.len() as u32,
                    instances: index..index + 1,
                }),
            }
            if item.outline {
                let run = batches.last().expect("the item joined or opened a run");
                self.outline.push(OutlineDraw::of(run, index));
            }
            self.instances.push(item.instance);
        }
        batches
    }

    pub(crate) fn batches(&self) -> impl Iterator<Item = &DrawBatch> {
        self.opaque.iter().chain(&self.transparent)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct IndexRun {
    pub start: u32,
    pub end: u32,
}

impl IndexRun {
    pub(crate) fn range(self) -> Range<u32> {
        self.start..self.end
    }

    pub(crate) fn len(self) -> u32 {
        self.end - self.start
    }
}

impl From<Range<u32>> for IndexRun {
    fn from(r: Range<u32>) -> Self {
        Self {
            start: r.start,
            end: r.end,
        }
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod instancing_tests;

#[cfg(test)]
mod outline_tests;

#[cfg(test)]
mod order_tests;

#[cfg(test)]
mod primed_order_tests;
