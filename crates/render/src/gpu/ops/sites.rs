//! A test hook: who did each counted piece of work, and work planted in a frame, so a test
//! over the counts can name what made the extra one and be seen to fail.

use std::cell::{Cell, RefCell};
use std::panic::Location;

use super::{remade, CountedEncoder, CountedQueue, KeptList};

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
    /// A whole texture of [`PLANTED_SIDE`] a side, copied.
    Copy,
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
        Some(Planted::Copy) => copy_whole_texture(device, queue),
    }
}

const PLANTED_SIDE: u32 = 4;

fn copy_whole_texture(device: &wgpu::Device, queue: &wgpu::Queue) {
    let size = wgpu::Extent3d {
        width: PLANTED_SIDE,
        height: PLANTED_SIDE,
        depth_or_array_layers: 1,
    };
    let [from, to] = ["Planted Copy From", "Planted Copy To"].map(|label| {
        // lint: allow(gpu-ops) planted work moves the copy counts alone
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        })
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.counted_copy_texture_to_texture(from.as_image_copy(), to.as_image_copy(), size);
    queue.counted_submit([encoder.finish()]);
}
