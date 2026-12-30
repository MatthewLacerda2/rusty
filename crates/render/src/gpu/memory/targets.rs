//! The frame's targets, counted as they are made and dropped: whoever holds one holds its bytes.

use std::ops::Deref;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::Arc;

use crate::gpu::textures::compressed::gpu_bytes;

thread_local! {
    /// Per thread, as `gpu::ops` counts: a thread draws with one renderer.
    static HELD: Arc<AtomicU64> = Arc::default();
}

/// Of every target this thread made that is still held.
pub(crate) fn held() -> u64 {
    HELD.with(|h| h.load(Relaxed))
}

struct Bytes {
    bytes: u64,
    of: Arc<AtomicU64>,
}

impl Bytes {
    fn new(bytes: u64) -> Arc<Self> {
        let of = HELD.with(Arc::clone);
        of.fetch_add(bytes, Relaxed);
        Arc::new(Self { bytes, of })
    }
}

impl Drop for Bytes {
    fn drop(&mut self) {
        self.of.fetch_sub(self.bytes, Relaxed);
    }
}

/// A clone shares the texture and its count.
#[derive(Clone)]
pub struct TargetTexture {
    texture: wgpu::Texture,
    held: Option<Arc<Bytes>>,
}

impl TargetTexture {
    pub(crate) fn new(texture: wgpu::Texture) -> Self {
        let held = Some(Bytes::new(gpu_bytes(&texture)));
        Self { texture, held }
    }

    pub(crate) fn uncounted(self) -> Self {
        Self { held: None, ..self }
    }

    /// The whole texture's view, which holds its bytes too.
    pub(crate) fn into_view(self) -> TargetView {
        TargetView {
            view: self.texture.create_view(&Default::default()),
            _held: self.held,
        }
    }
}

impl Deref for TargetTexture {
    type Target = wgpu::Texture;

    fn deref(&self) -> &wgpu::Texture {
        &self.texture
    }
}

#[derive(Clone)]
pub(crate) struct TargetView {
    view: wgpu::TextureView,
    _held: Option<Arc<Bytes>>,
}

impl Deref for TargetView {
    type Target = wgpu::TextureView;

    fn deref(&self) -> &wgpu::TextureView {
        &self.view
    }
}
