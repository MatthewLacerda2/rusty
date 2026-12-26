//! A test hook: who did each counted piece of work, and work planted in a frame, so a test
//! over the counts can name what made the extra one and be seen to fail.

use std::cell::{Cell, RefCell};
use std::panic::Location;

use super::ops::{remade, CountedQueue, KeptList};

/// One counted piece of work: the count, what it was called, and where it was asked.
#[derive(Clone, Debug)]
pub struct Site {
    pub count: &'static str,
    pub what: Option<String>,
    pub at: &'static Location<'static>,
}

/// Work made in every frame's counted span.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Planted {
    /// A kept list made again.
    List(KeptList),
    /// One `write_buffer`.
    Write,
}

thread_local! {
    static LOG: RefCell<Option<Vec<Site>>> = const { RefCell::new(None) };
    static PLANTED: Cell<Option<Planted>> = const { Cell::new(None) };
}

pub(super) fn note_site(count: &'static str, what: Option<&str>, at: &'static Location<'static>) {
    LOG.with_borrow_mut(|log| {
        if let Some(log) = log {
            let what = what.map(str::to_string);
            log.push(Site { count, what, at });
        }
    });
}

/// Runs `f`, returning the sites of everything counted on this thread while it ran.
pub fn sites_of<R>(f: impl FnOnce() -> R) -> (R, Vec<Site>) {
    let outer = LOG.replace(Some(Vec::new()));
    let out = f();
    (out, LOG.replace(outer).unwrap_or_default())
}

/// Plants `work` in every frame this thread renders from now on; `None` stops.
pub fn plant(work: Option<Planted>) {
    PLANTED.set(work);
}

pub(crate) fn run_planted(device: &wgpu::Device, queue: &wgpu::Queue) {
    match PLANTED.get() {
        None => {}
        Some(Planted::List(list)) => remade(list),
        Some(Planted::Write) => {
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Planted Write"),
                size: 4,
                usage: wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            queue.counted_write_buffer(&buffer, 0, &[0; 4]);
        }
    }
}
