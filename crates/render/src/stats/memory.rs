#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GpuMemory {
    pub bytes: u64,
    pub source: &'static str,
    pub allocated: Option<u64>,
}

pub fn gpu_memory(device: &wgpu::Device) -> Option<GpuMemory> {
    // Caught up first, so what was dropped before the call is freed, not counted.
    let _ = device.poll(wgpu::PollType::wait_indefinitely());
    if let Some(report) = device.generate_allocator_report() {
        return Some(GpuMemory {
            bytes: report.total_reserved_bytes,
            source: "allocator report, reserved blocks",
            allocated: Some(report.total_allocated_bytes),
        });
    }
    None
}
