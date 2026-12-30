//! Each structure of a mesh copied into the size it needs. A round's meshes are traced in their
//! first until all are copied; then the tops that place them are built again, once.

use super::{checked, Structures, Worn};
use crate::gpu::ops::CountedQueue as _;
use std::collections::{BTreeMap, BTreeSet};

/// A frame copies, or frees, until either.
pub(super) const COPIES: usize = 8;
const TRIS: u32 = 1 << 16;

type Device<'a> = (&'a wgpu::Device, &'a wgpu::Queue);

pub(in crate::rays) type Blases = BTreeMap<Worn, Held>;

pub(in crate::rays) struct Held {
    pub tris: u32,
    pub blas: Structure,
    pub stage: Stage,
}

/// Freed once the GPU is done with it: wgpu destroys one at once, and a frame in flight holds
/// only its top.
pub(in crate::rays) struct Structure {
    blas: wgpu::Blas,
    queue: wgpu::Queue,
}

impl Structure {
    pub fn new(blas: wgpu::Blas, queue: &wgpu::Queue) -> Self {
        let queue = queue.clone();
        Self { blas, queue }
    }
}

impl std::ops::Deref for Structure {
    type Target = wgpu::Blas;

    fn deref(&self) -> &wgpu::Blas {
        &self.blas
    }
}

impl Drop for Structure {
    fn drop(&mut self) {
        let blas = self.blas.clone();
        self.queue.on_submitted_work_done(move || drop(blas));
    }
}

pub(in crate::rays) enum Stage {
    /// Waits for the next round.
    Built,
    Asked,
    Copied(Structure),
    /// Its first structure.
    Spent(Structure),
    Done,
}

impl Held {
    fn turn(&mut self) -> bool {
        let (stage, turned) = match std::mem::replace(&mut self.stage, Stage::Done) {
            Stage::Copied(small) => {
                let first = std::mem::replace(&mut self.blas, small);
                (Stage::Spent(first), true)
            }
            other => (other, false),
        };
        self.stage = stage;
        turned
    }
}

impl Structures {
    pub(in crate::rays) fn compact(&mut self, gpu: Device) -> Result<(), String> {
        let blases = &mut self.blases;
        let any = |is: fn(&Stage) -> bool| blases.values().any(|h| is(&h.stage));
        if any(|s| matches!(s, Stage::Asked)) {
            copy(gpu, blases);
            return Ok(());
        }
        if any(|s| matches!(s, Stage::Copied(_))) {
            let turned = blases
                .iter_mut()
                .filter_map(|(worn, h)| h.turn().then(|| worn.clone()));
            let turned = turned.collect();
            return self.name_again(gpu, turned);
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

    /// Only in the tops that place one `turned`.
    fn name_again(
        &mut self,
        (device, queue): Device,
        turned: BTreeSet<Worn>,
    ) -> Result<(), String> {
        let mut stale = Vec::new();
        for (top, worn) in self.tops.iter_mut().zip(&self.worn) {
            if !worn.iter().any(|w| turned.contains(w)) {
                continue;
            }
            let room = top.get().len();
            let slots = top.get_mut_slice(0..room).ok_or("a top lost its room")?;
            for (slot, worn) in slots.iter_mut().zip(worn) {
                let held = turned.get(worn).and_then(|w| self.blases.get(w));
                if let Some((instance, held)) = slot.as_mut().zip(held) {
                    instance.set_blas(&held.blas);
                }
            }
            stale.push(&*top);
        }
        if stale.is_empty() {
            return Ok(());
        }
        checked(device, || {
            let mut encoder = device.create_command_encoder(&Default::default());
            encoder.build_acceleration_structures(&[], stale);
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
        let small = |h: &&mut Held| Structure::new(queue.compact_blas(&h.blas), queue);
        let copies: Vec<_> = ready.iter().map(small).collect();
        // On its own: wgpu puts no barrier between a copy and a top built in its submission.
        queue.counted_submit(std::iter::empty());
        copies
    });
    // Else its first stays.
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
