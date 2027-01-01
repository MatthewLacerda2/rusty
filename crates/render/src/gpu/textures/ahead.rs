//! A window's next sky, read on a thread and uploaded a slice a frame while the old one is drawn.

use std::sync::mpsc::{channel, Receiver, TryRecvError};

use image::DynamicImage;

use super::{blank, decode, deep, described, finish_image, texture_written, write_rows};
use super::{Decoded, MipSettings, TextureKind, DATA_FORMAT};
use crate::Renderer;
use rusty_asset::texture_import::{is_linear, Texels};
use rusty_asset::MapRef;
use rusty_core::fs::written::{written_since, Stale};

const KIND: TextureKind = TextureKind::Colour;
/// In bytes: about a millisecond's copy.
const SLICE: usize = 4 << 20;

enum Read {
    /// Its texture was already resident.
    Held,
    Blocks(Decoded),
    Image(Pixels),
}

/// `from` keeps no texels of its own.
struct Pixels {
    from: Decoded,
    size: (u32, u32),
    bytes: Vec<u8>,
    deep: bool,
}

struct Upload {
    pixels: Pixels,
    texture: wgpu::Texture,
    rows: u32,
}

pub(crate) struct SkyLoad {
    map: MapRef,
    /// The write log's place when the read began.
    since: u64,
    answer: Receiver<Option<Read>>,
    upload: Option<Upload>,
}

impl Pixels {
    fn of(from: Decoded, image: DynamicImage) -> Self {
        let size = (image.width(), image.height());
        let deep = deep::linear_texels(&from.import, &image);
        Self {
            from,
            size,
            deep: deep.is_some(),
            bytes: deep.unwrap_or_else(|| image.into_rgba8().into_raw()),
        }
    }
}

fn read(map: &MapRef, held: bool, features: wgpu::Features) -> Option<Read> {
    if !rusty_scene::read_sky(map.as_str()) {
        return None;
    }
    if held {
        return Some(Read::Held);
    }
    let mut decoded = decode(map, KIND, features)?;
    let hollow = Texels::Image(DynamicImage::new_rgba8(0, 0));
    Some(
        match std::mem::replace(&mut decoded.loaded.texels, hollow) {
            Texels::Image(image) => Read::Image(Pixels::of(decoded, image)),
            blocks @ Texels::Blocks(_) => {
                decoded.loaded.texels = blocks;
                Read::Blocks(decoded)
            }
        },
    )
}

impl SkyLoad {
    fn start(map: MapRef, held: bool, features: wgpu::Features) -> Self {
        let (tx, answer) = channel();
        let of = map.clone();
        let run = move || {
            // An abandoned load has nobody to tell.
            let _ = tx.send(read(&of, held, features));
            rusty_core::wake::frame();
        };
        // lint: allow(device-thread) reads files, and never calls the device
        let thread = std::thread::Builder::new().name("sky-read".into());
        if let Err(e) = thread.spawn(run) {
            log::warn!("[Render] no thread to read a sky ({e}); reading in the frame");
        }
        Self {
            map,
            since: written_since(u64::MAX).0,
            answer,
            upload: None,
        }
    }

    fn rewritten(&self) -> bool {
        let (_, paths) = written_since(self.since);
        !paths.is_empty() && texture_written(&Stale::new(paths), self.map.as_str())
    }
}

impl Renderer {
    /// Called every frame until it answers: whether the sky at `path` can be drawn. `None`: still
    /// coming.
    pub fn load_sky_ahead(&mut self, path: &str) -> Option<bool> {
        if path.is_empty() {
            return Some(true);
        }
        let current = self.sky_load.take().filter(|l| l.map.as_str() == path);
        let current = current.filter(|l| !l.rewritten());
        let mut load = current.unwrap_or_else(|| {
            let map = MapRef::from(path);
            let held = self.gpu_textures.contains_key(&map);
            SkyLoad::start(map, held, self.device.features())
        });
        let answer = self.step_sky_load(&mut load);
        if answer.is_none() {
            self.sky_load = Some(load);
        }
        answer
    }

    pub fn forget_sky_load(&mut self) {
        self.sky_load = None;
    }

    fn step_sky_load(&mut self, load: &mut SkyLoad) -> Option<bool> {
        if load.upload.is_none() {
            match load.answer.try_recv() {
                Ok(None) => return Some(false),
                Ok(Some(Read::Held)) => return Some(true),
                Ok(Some(Read::Blocks(decoded))) => {
                    self.install_decoded(&load.map, KIND, Some(decoded));
                    return Some(true);
                }
                Ok(Some(Read::Image(pixels))) => {
                    let texture = self.blank_sky(load.map.as_str(), &pixels);
                    load.upload = Some(Upload {
                        pixels,
                        texture,
                        rows: 0,
                    });
                }
                Err(TryRecvError::Empty) => return None,
                // No thread: the frame that draws it loads it.
                Err(TryRecvError::Disconnected) => {
                    return Some(rusty_scene::read_sky(load.map.as_str()))
                }
            }
        }
        let upload = load.upload.as_mut().expect("made above");
        if !self.upload_slice(upload) {
            return None;
        }
        let Upload {
            pixels, texture, ..
        } = load.upload.take().expect("whole");
        let data_format = match pixels.deep {
            true => deep::DEEP_FORMAT,
            false => DATA_FORMAT,
        };
        let path = load.map.as_str();
        let made = finish_image(
            self.uploader(),
            &self.texture_layout,
            (path, (texture, data_format)),
            (&pixels.from.import, KIND),
        );
        self.install(&load.map, KIND, described(made, KIND, &pixels.from).into());
        Some(true)
    }

    fn blank_sky(&self, path: &str, pixels: &Pixels) -> wgpu::Texture {
        let (import, (w, h)) = (&pixels.from.import, pixels.size);
        let levels = MipSettings::for_map(import, KIND).levels(w, h);
        match pixels.deep {
            true => deep::blank(&self.device, path, (w, h), levels),
            false => blank(&self.device, path, (w, h), (levels, !is_linear(import))),
        }
    }

    /// Whether that was the last.
    fn upload_slice(&self, upload: &mut Upload) -> bool {
        let (width, height) = upload.pixels.size;
        let texel = if upload.pixels.deep { 8 } else { 4 };
        let row = (width * texel) as usize;
        let rows = ((SLICE / row).max(1) as u32).min(height - upload.rows);
        let from = upload.rows as usize * row;
        let bytes = &upload.pixels.bytes[from..from + rows as usize * row];
        let writes = (&self.queue, &self.staging);
        write_rows(writes, &upload.texture, (bytes, texel), (upload.rows, rows));
        upload.rows += rows;
        upload.rows == height
    }
}

#[cfg(test)]
#[path = "ahead_gpu_tests.rs"]
mod gpu_tests;
