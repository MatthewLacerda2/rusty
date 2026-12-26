//! The files' reads. A window reads on a thread, so a slow disk is no stand-in yet; a headless
//! renderer reads in the frame, so what it draws never depends on a read's timing.

use std::path::Path;
use std::sync::mpsc::{sync_channel, Receiver, TryRecvError};
use std::sync::Arc;

use rusty_scene::streaming::{StandIn, StandInFile};

/// Read and not yet installed at most: what a world of hundreds may hold in memory.
const AHEAD: usize = 8;

/// A file's place in the list, and what it read as.
pub(super) type Read = (usize, Result<StandIn, String>);

pub(super) enum Reads {
    /// The next to read, in the frame.
    InLine(usize),
    Thread(Receiver<Read>),
    Done,
}

fn read(files: &[StandInFile], at: usize) -> Read {
    (at, StandIn::load(Path::new(&files[at].path)))
}

impl Reads {
    pub(super) fn start(files: &Arc<[StandInFile]>, in_line: bool) -> Self {
        if in_line {
            return Self::InLine(0);
        }
        let (outbox, inbox) = sync_channel(AHEAD);
        let list = Arc::clone(files);
        // lint: allow(device-thread) reads files, and never calls the device
        let spawned = std::thread::Builder::new()
            .name("stand-in-read".into())
            .spawn(move || {
                for at in 0..list.len() {
                    // The world closed: nobody waits for the rest.
                    if outbox.send(read(&list, at)).is_err() {
                        return;
                    }
                    rusty_core::wake::frame();
                }
            });
        match spawned {
            Ok(_) => Self::Thread(inbox),
            Err(e) => {
                log::warn!("[Render] no thread to read the stand-ins ({e}); reading in the frame");
                Self::InLine(0)
            }
        }
    }

    /// `None`: nothing now, or no more.
    pub(super) fn take(&mut self, files: &[StandInFile]) -> Option<Read> {
        match self {
            Self::InLine(next) if *next < files.len() => {
                *next += 1;
                Some(read(files, *next - 1))
            }
            Self::Thread(inbox) => match inbox.try_recv() {
                Ok(done) => Some(done),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => {
                    *self = Self::Done;
                    None
                }
            },
            Self::InLine(_) | Self::Done => None,
        }
    }
}
