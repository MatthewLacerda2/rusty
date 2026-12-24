use std::collections::BTreeMap;
use std::sync::mpsc::{channel, Receiver, TryRecvError};

use super::build::Built;
use super::upkeep::rewrote;
use super::{SurfacePipelines, SurfaceShaders};
use rusty_core::fs::written::{written_since, Stale};

/// Surface shaders compiled on a worker, for a load to install before a frame draws them.
pub(crate) struct Compiling {
    rx: Receiver<(String, Result<Built, String>)>,
    done: BTreeMap<String, Result<Built, String>>,
    since: u64,
}

impl SurfaceShaders {
    /// `None` when each is built already.
    pub(crate) fn compile_ahead(
        &self,
        device: &wgpu::Device,
        names: impl Iterator<Item = String>,
    ) -> Option<Compiling> {
        let names: Vec<String> = names.filter(|name| !self.is_built(name)).collect();
        if names.is_empty() {
            return None;
        }
        let since = written_since(u64::MAX).0;
        let (tx, rx) = channel();
        let (builder, device, warm) = (self.builder.clone(), device.clone(), self.warm);
        let compile = move || {
            for name in names {
                let built = builder.build(&device, &name);
                if let Some((pipelines, ..)) = built.as_ref().ok().filter(|_| warm) {
                    SurfacePipelines::facing_lazies(pipelines).for_each(|p| _ = p.get());
                }
                if tx.send((name, built)).is_err() {
                    return;
                }
            }
        };
        let thread = std::thread::Builder::new().name("shader-compile".into());
        if let Err(e) = thread.spawn(compile) {
            log::warn!("[Load] no shader thread could start ({e}); compiling in the frame");
        }
        Some(Compiling {
            rx,
            done: BTreeMap::new(),
            since,
        })
    }

    /// Whether `name` is settled: installed, or left to its first draw (no worker had it, or
    /// its file was written since).
    pub(crate) fn install_ahead(&mut self, compiling: &mut Compiling, name: &str) -> bool {
        let ended = loop {
            match compiling.rx.try_recv() {
                Ok((name, built)) => drop(compiling.done.insert(name, built)),
                Err(e) => break e == TryRecvError::Disconnected,
            }
        };
        let Some(built) = compiling.done.remove(name) else {
            return ended;
        };
        let written = Stale::new(written_since(compiling.since).1);
        let i = self.slot_of(name);
        if self.slots[i].stale && !rewrote(&self.builder.dirs, name, &written) {
            self.install(i, built);
        }
        true
    }

    pub(crate) fn is_built(&self, name: &str) -> bool {
        (self.index.get(name)).is_some_and(|&i| !self.slots[i].stale)
    }
}
