use super::holders::{held, ray_structure_bytes};

#[derive(Clone, Debug, PartialEq)]
pub struct GpuMemory {
    pub bytes: u64,
    pub source: &'static str,
    pub allocated: Option<u64>,
    /// `allocated` by what holds it: rows that add up to it.
    pub held: Vec<(&'static str, u64)>,
    /// The labels holding the most, with their bytes.
    pub largest: Vec<(String, u64)>,
}

pub fn gpu_memory(device: &wgpu::Device) -> Option<GpuMemory> {
    // Caught up first, so what was dropped before the call is freed, not counted.
    let _ = device.poll(wgpu::PollType::wait_indefinitely());
    if let Some(report) = device.generate_allocator_report() {
        let allocations = report.allocations.iter();
        let (held, largest) = held(allocations.map(|a| (a.name.as_str(), a.size)));
        return Some(GpuMemory {
            bytes: report.total_reserved_bytes,
            source: "allocator report, reserved blocks",
            allocated: Some(report.total_allocated_bytes),
            held,
            largest,
        });
    }
    None
}

/// The hardware's, whose size only the allocator says. It lists every allocation: never each frame.
pub(crate) fn ray_structures(device: &wgpu::Device) -> u64 {
    let report = device.generate_allocator_report();
    let allocations = report.iter().flat_map(|r| &r.allocations);
    ray_structure_bytes(allocations.map(|a| (a.name.as_str(), a.size)))
}

/// On glibc, a freed block of 128 KiB or more goes back to the system; elsewhere a no-op.
/// glibc otherwise raises that threshold to the largest block freed (up to 32 MiB) and
/// keeps later ones in its heap: each streaming read's whole decode would stay resident.
pub fn return_large_frees() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        // glibc's `malloc.h`.
        const M_MMAP_THRESHOLD: std::ffi::c_int = -3;
        unsafe extern "C" {
            fn mallopt(param: std::ffi::c_int, value: std::ffi::c_int) -> std::ffi::c_int;
        }
        // SAFETY: `mallopt` only sets a malloc tunable; any value is accepted or
        // refused (returning 0), never undefined.
        unsafe { mallopt(M_MMAP_THRESHOLD, 128 << 10) };
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn gpu_a_small_scene_shares_blocks_of_at_most_32_mib() {
        let Some(mut r) = crate::test_gpu::headless_or_skip(64, 64) else {
            return;
        };
        let mut view = crate::RenderView::offscreen(&r.device, crate::OFFSCREEN_FORMAT, 64, 64);
        let camera = rusty_scene::Camera::new(glam::Vec3::ZERO, -90.0, 0.0);
        let out = view.color_target_view().unwrap();
        r.render(&mut view, &rusty_scene::Scene::new(), &camera, &out, false);
        let memory = super::gpu_memory(&r.device).expect("Vulkan reports");
        eprintln!("reserved {}, used {:?}", memory.bytes, memory.allocated);
        let report = r.device.generate_allocator_report().expect("as above");
        let shared = report.blocks.iter().filter(|b| b.allocations.len() > 1);
        let largest = shared.map(|b| b.size).max().expect("a shared block");
        assert!(largest <= 32 << 20, "a block of {} MiB", largest >> 20);
    }
}
