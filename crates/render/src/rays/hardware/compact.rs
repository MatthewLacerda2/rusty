//! Each mesh's structure copied into the size it needs, once the GPU has said it. A round's
//! meshes are traced in their first until all are copied; then the tops are built again, once.

use super::{checked, MeshRevision, Structures};
use crate::gpu::ops::CountedQueue as _;
use crate::rays::top::Roots;
use crate::scene::MeshHandle;
use std::collections::BTreeMap;

/// A frame copies, or frees, until it reaches either, so a level's round is no hitch.
pub(super) const COPIES: usize = 8;
const TRIS: u32 = 1 << 16;

type Device<'a> = (&'a wgpu::Device, &'a wgpu::Queue);

pub(in crate::rays) type Blases = BTreeMap<MeshHandle, Held>;

pub(in crate::rays) struct Held {
    pub revision: MeshRevision,
    pub tris: u32,
    pub blas: wgpu::Blas,
    pub stage: Stage,
}

pub(in crate::rays) enum Stage {
    /// Waits for the round in hand to end.
    Built,
    /// For its size.
    Asked,
    /// Not traced yet.
    Copied(wgpu::Blas),
    /// Its first structure, traced no more.
    Spent(wgpu::Blas),
    Done,
}

impl Held {
    fn turn(&mut self) {
        self.stage = match std::mem::replace(&mut self.stage, Stage::Done) {
            Stage::Copied(small) => Stage::Spent(std::mem::replace(&mut self.blas, small)),
            other => other,
        };
    }
}

impl Structures {
    pub(in crate::rays) fn compact(&mut self, gpu: Device, roots: &Roots) -> Result<(), String> {
        let blases = &mut self.blases;
        let any = |is: fn(&Stage) -> bool| blases.values().any(|h| is(&h.stage));
        if any(|s| matches!(s, Stage::Asked)) {
            copy(gpu, blases);
            return Ok(());
        }
        if any(|s| matches!(s, Stage::Copied(_))) {
            blases.values_mut().for_each(Held::turn);
            return self.name_again(gpu, roots);
        }
        if any(|s| matches!(s, Stage::Spent(_))) {
            let spent = |h: &&mut Held| matches!(h.stage, Stage::Spent(_));
            for held in a_share(blases, spent) {
                if let Stage::Spent(first) = std::mem::replace(&mut held.stage, Stage::Done) {
                    drop(first);
                }
            }
            return Ok(());
        }
        for held in blases.values_mut() {
            if matches!(held.stage, Stage::Built) {
                held.blas.prepare_compaction_async(|_| ());
                held.stage = Stage::Asked;
            }
        }
        Ok(())
    }

    fn name_again(&mut self, (device, queue): Device, roots: &Roots) -> Result<(), String> {
        let meshes = roots.iter().filter_map(|(mesh, root)| {
            let held = self.blases.get(mesh)?;
            Some(((*root)?.tri, &held.blas))
        });
        let by_tri: BTreeMap<u32, &wgpu::Blas> = meshes.collect();
        for top in &mut self.tops {
            let room = top.get().len();
            let slots = top.get_mut_slice(0..room).ok_or("a top lost its room")?;
            for instance in slots.iter_mut().flatten() {
                let blas = by_tri.get(&instance.custom_data);
                instance.set_blas(blas.ok_or("a placed mesh has no structure")?);
            }
        }
        checked(device, || {
            let mut encoder = device.create_command_encoder(&Default::default());
            encoder.build_acceleration_structures(&[], &self.tops);
            queue.counted_submit(std::iter::once(encoder.finish()));
        })
    }
}

fn share(tris: impl Iterator<Item = u32>) -> usize {
    let mut before = 0u32;
    let within = |t: &u32| {
        let within = before < TRIS;
        before = before.saturating_add(*t);
        within
    };
    tris.take(COPIES).take_while(within).count()
}

fn a_share(blases: &mut Blases, ready: impl Fn(&&mut Held) -> bool) -> Vec<&mut Held> {
    let mut ready: Vec<&mut Held> = blases.values_mut().filter(ready).collect();
    ready.truncate(share(ready.iter().map(|h| h.tris)));
    ready
}

fn copy((device, queue): Device, blases: &mut Blases) {
    let ready = |h: &&mut Held| matches!(h.stage, Stage::Asked) && h.blas.ready_for_compaction();
    let mut ready = a_share(blases, ready);
    if ready.is_empty() {
        return;
    }
    let copies = checked(device, || {
        let copies: Vec<_> = ready.iter().map(|h| queue.compact_blas(&h.blas)).collect();
        // On its own: wgpu puts no barrier between a copy and a top built in its submission.
        queue.counted_submit(std::iter::empty());
        copies
    });
    // One that cannot be copied stays in its first.
    let mut copies = copies.unwrap_or_default().into_iter();
    for held in &mut ready {
        held.stage = copies.next().map_or(Stage::Done, Stage::Copied);
    }
}

#[cfg(test)]
#[path = "compact_gpu_tests.rs"]
mod compact_gpu_tests;
#[cfg(test)]
#[path = "round_gpu_tests.rs"]
mod round_gpu_tests;
