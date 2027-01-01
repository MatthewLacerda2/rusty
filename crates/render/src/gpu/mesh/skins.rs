//! Every skinned mesh's joints and weights in one storage buffer, which a vertex stage reads by
//! `vertex_index` (`posed`, `forward/bindings.wgsl`): a skinned and a static mesh so draw with one
//! pipeline, and a static one fetches no joints.

use std::ops::Range;
use std::sync::{Arc, Mutex, PoisonError};

use crate::gpu::grow_buffer::ranges::Ranges;
use crate::gpu::grow_buffer::GrowBuffer;

const ROW_BYTES: u64 = 16;

pub(crate) struct SkinPool {
    rows: GrowBuffer,
    ledger: Arc<Mutex<Ranges>>,
}

/// A mesh's rows, which never move and are given back when it drops.
pub(crate) struct SkinLease {
    rows: Range<u32>,
    ledger: Arc<Mutex<Ranges>>,
}

impl SkinLease {
    /// `DrawUniforms::skin_base`.
    pub(crate) fn base(&self) -> u32 {
        self.rows.start
    }

    pub(crate) fn bytes(&self) -> u64 {
        ROW_BYTES * self.rows.len() as u64
    }
}

impl Drop for SkinLease {
    fn drop(&mut self) {
        let mut ledger = self.ledger.lock().unwrap_or_else(PoisonError::into_inner);
        ledger.free(self.rows.clone());
    }
}

impl SkinPool {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        use wgpu::BufferUsages as U;
        let mut ledger = Ranges::default();
        // Row 0 is no mesh's: a base of 0 says none.
        ledger.take(1, 1);
        Self {
            rows: GrowBuffer::new(device, "Mesh Skins", U::STORAGE | U::COPY_SRC),
            ledger: Arc::new(Mutex::new(ledger)),
        }
    }

    pub(crate) fn buffer(&self) -> &wgpu::Buffer {
        self.rows.buffer()
    }

    /// Bytes no mesh leases.
    pub(crate) fn spare(&self) -> u64 {
        let ledger = self.ledger.lock().unwrap_or_else(PoisonError::into_inner);
        self.rows.buffer().size() - ROW_BYTES * u64::from(ledger.used() - 1)
    }

    /// The lease, and whether the buffer was replaced. `None` past the device's limit.
    pub(crate) fn lease(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        rows: &[[u32; 4]],
    ) -> Option<(SkinLease, bool)> {
        let limits = device.limits();
        let limit = (limits.max_storage_buffer_binding_size).min(limits.max_buffer_size);
        // A grown buffer is a power of two, bound whole.
        let most = (limit / ROW_BYTES + 1).next_power_of_two() / 2;
        let most = u32::try_from(most).unwrap_or(1 << 31);
        let mut ledger = self.ledger.lock().unwrap_or_else(PoisonError::into_inner);
        let taken = ledger.take(u32::try_from(rows.len()).ok()?, most)?;
        let end = ledger.end;
        drop(ledger);
        let lease = SkinLease {
            rows: taken,
            ledger: Arc::clone(&self.ledger),
        };
        let grown = (self.rows).reserve_kept(device, queue, ROW_BYTES * u64::from(end));
        let at = ROW_BYTES * u64::from(lease.base());
        self.rows.write_at(queue, at, bytemuck::cast_slice(rows));
        Some((lease, grown.is_some()))
    }
}
