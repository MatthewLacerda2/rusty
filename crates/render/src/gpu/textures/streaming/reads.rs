//! Upgrades' and restores' reads off the frame; one the file turns down gives up.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::mpsc::{channel, Receiver, Sender};

use crate::gpu::textures::{decode_skipping, Decoded, TextureKind};
use rusty_asset::MapRef;

use super::shrink::Copies;
use super::Mips;
use crate::GpuTexture;

/// So a camera cut never re-makes every texture in one frame.
const UPGRADES_PER_FRAME: usize = 2;

/// Reads in flight at once: a camera cut queues only what the next frames install.
pub(super) const IN_FLIGHT: usize = 4;

pub(super) type Job = (MapRef, TextureKind, u32);
pub(super) type Done = (MapRef, u32, Option<Decoded>);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StreamCounts {
    pub reads: u64,
    pub rereads: u64,
    pub bytes: u64,
    pub levels: u64,
    pub shrinks: u64,
    pub in_flight: u64,
}

/// The upload a read was asked for, dropped if re-made; Weak, so its address never recurs.
pub(super) type Asked = std::rc::Weak<crate::GpuTexture>;

pub(super) struct Reads {
    jobs: Option<Sender<Job>>,
    done: Receiver<Done>,
    back: Sender<Done>,
    features: wgpu::Features,
    /// Each map's one read in flight: what it leaves out, of which upload.
    pending: BTreeMap<MapRef, (u32, Asked)>,
    /// Asked, not yet taken: what [`IN_FLIGHT`] caps.
    pub in_flight: usize,
    /// Asked and taken.
    pub moves: u64,
    pub counts: StreamCounts,
    grown: BTreeSet<MapRef>,
}

impl Reads {
    pub(super) fn new(features: wgpu::Features) -> Self {
        let (back, done) = channel();
        let (tx, rx) = channel::<Job>();
        let to = back.clone();
        let read = move || {
            for (map, kind, skip) in rx {
                let decoded = decode_skipping(&map, kind, features, skip);
                if to.send((map, skip, decoded)).is_err() {
                    return;
                }
            }
        };
        // lint: allow(device-thread) reads files, and never calls the device
        let thread = std::thread::Builder::new().name("mip-stream".into());
        let jobs = match thread.spawn(read) {
            Ok(_) => Some(tx),
            Err(e) => {
                log::warn!(
                    "[Render] no mip streaming thread could start ({e}); reading in the frame"
                );
                None
            }
        };
        Self {
            jobs,
            done,
            back,
            features,
            pending: BTreeMap::new(),
            in_flight: 0,
            moves: 0,
            counts: StreamCounts::default(),
            grown: BTreeSet::new(),
        }
    }

    /// One read per map: a nearer target waits for the one in flight.
    pub(super) fn ask(&mut self, map: &MapRef, kind: TextureKind, (skip, of): (u32, Asked)) {
        if self.in_flight >= IN_FLIGHT || self.pending.contains_key(map) {
            return;
        }
        self.in_flight += 1;
        self.moves += 1;
        self.pending.insert(map.clone(), (skip, of));
        let job = (map.clone(), kind, skip);
        if let Some(Err(_)) = self.jobs.as_ref().map(|tx| tx.send(job.clone())) {
            self.jobs = None;
        }
        if self.jobs.is_none() {
            let decoded = decode_skipping(&job.0, kind, self.features, skip);
            let _ = self.back.send((job.0, skip, decoded));
        }
    }

    pub(super) fn coming(&self, map: &MapRef, now: &std::rc::Rc<GpuTexture>) -> Option<u32> {
        let (skip, of) = self.pending.get(map)?;
        of.ptr_eq(&std::rc::Rc::downgrade(now)).then_some(*skip)
    }

    pub(super) fn take(&mut self) -> Option<(Done, Option<Asked>)> {
        let done = self.done.try_recv().ok()?;
        self.in_flight -= 1;
        self.moves += 1;
        self.counts.reads += 1;
        let asked = self.pending.remove(&done.0).map(|(_, of)| of);
        Some((done, asked))
    }

    pub(super) fn installed(&mut self, map: &MapRef, bytes: u64, levels: u32) {
        self.counts.rereads += u64::from(!self.grown.insert(map.clone()));
        self.counts.bytes += bytes;
        self.counts.levels += u64::from(levels);
    }
}

impl crate::Renderer {
    pub(super) fn ask_read(&mut self, map: &MapRef, skip: u32) {
        let Some(tex) = self.gpu_textures.get(map) else {
            return;
        };
        if self.gave_up_on(map, tex) {
            return;
        }
        let Some(kind) = tex.mips.map(|m| m.kind) else {
            return;
        };
        let of = std::rc::Rc::downgrade(tex);
        let features = self.device.features();
        let reads = self
            .streaming
            .reads
            .get_or_insert_with(|| Reads::new(features));
        reads.ask(map, kind, (skip, of));
    }

    pub(super) fn install_reads(&mut self, copies: &mut Copies) {
        for _ in 0..UPGRADES_PER_FRAME {
            let Some((done, of)) = self.streaming.reads.as_mut().and_then(|r| r.take()) else {
                return;
            };
            let current = self.gpu_textures.get(&done.0);
            if current
                .zip(of)
                .is_some_and(|(now, of)| of.ptr_eq(&std::rc::Rc::downgrade(now)))
            {
                self.install_read(copies, done);
            }
        }
    }

    fn install_read(&mut self, copies: &mut Copies, (map, skip, decoded): Done) {
        let Some(mips) = self.gpu_textures.get(&map).and_then(|t| t.mips) else {
            return;
        };
        if skip >= mips.dropped {
            return;
        }
        let Some(decoded) = decoded else {
            return self.give_up(&map, "it could not be read");
        };
        let bytes = decoded.texel_bytes();
        let read = self.upload_texture(&map, mips.kind, &decoded);
        let levels = read.texture.mip_level_count();
        let current = &self.gpu_textures[&map];
        if levels > mips.full || read.texture.format() != current.texture.format() {
            return self.give_up(&map, "its file no longer matches the upload");
        }
        // Else asked again every frame.
        if mips.full - levels > skip {
            return self.give_up(&map, "its file left out more levels than were asked for");
        }
        let content = std::rc::Rc::clone(&current.content);
        let kept = Mips {
            dropped: mips.full - levels,
            ..mips
        };
        let read = GpuTexture {
            mips: Some(kept),
            content,
            ..read
        };
        self.uploads
            .add(crate::gpu::textures::compressed::gpu_bytes(&read.texture));
        let made = match skip > kept.dropped {
            true => self.shrunk(copies, &read, skip - kept.dropped),
            false => read,
        };
        if let Some(reads) = self.streaming.reads.as_mut() {
            reads.installed(&map, bytes, mips.dropped - skip.max(kept.dropped));
        }
        self.replace_texture(&map, made);
    }

    fn give_up(&mut self, map: &MapRef, why: &str) {
        let Some(tex) = self.gpu_textures.get(map) else {
            return;
        };
        log::warn!(
            "[Render] {} stays at its streamed-down size: {why}",
            map.as_str()
        );
        let of = std::rc::Rc::downgrade(tex);
        self.streaming.given_up.insert(map.clone(), of);
        self.streaming.list.uploads = None;
    }
}

#[cfg(test)]
impl crate::Renderer {
    pub(crate) fn stream_in_line(&mut self) {
        let mut reads = Reads::new(self.device.features());
        reads.jobs = None;
        self.streaming.reads = Some(reads);
    }

    pub(super) fn hold_reads(&mut self) -> Receiver<Job> {
        let (tx, held) = channel();
        let mut reads = Reads::new(self.device.features());
        reads.jobs = Some(tx);
        self.streaming.reads = Some(reads);
        held
    }

    pub(crate) fn stream_down(&mut self, map: &MapRef, by: u32) {
        let mut copies = Copies::default();
        self.drop_levels(&mut copies, map, by);
        copies.send(&self.queue);
    }

    pub(crate) fn stream_up(&mut self, map: &MapRef, skip: u32) {
        self.ask_read(map, skip);
    }
}
