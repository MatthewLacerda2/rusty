//! An adapter's video memory, as Vulkan reports it (`VK_EXT_memory_budget`).

use ash::vk;

/// The largest device-local heap, in bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Vram {
    pub total: u64,
    /// What this process can still take beside every other; `None` where the driver keeps it.
    pub free: Option<u64>,
}

pub fn read(adapter: &wgpu::Adapter) -> Option<Vram> {
    // SAFETY: the guard lives through this function, which only reads the adapter's memory
    // properties and destroys nothing.
    let hal = unsafe { adapter.as_hal::<wgpu::hal::api::Vulkan>() }?;
    let instance = hal.shared_instance().raw_instance();
    let device = hal.raw_physical_device();
    let budgeted = hal
        .physical_device_capabilities()
        .supports_extension(ash::ext::memory_budget::NAME);
    if !budgeted {
        // SAFETY: `device` belongs to `instance`, both alive under the guard.
        let heaps = unsafe { instance.get_physical_device_memory_properties(device) };
        return largest(&heaps, None);
    }
    let mut budget = vk::PhysicalDeviceMemoryBudgetPropertiesEXT::default();
    let mut heaps = vk::PhysicalDeviceMemoryProperties2::default().push_next(&mut budget);
    // SAFETY: as above; the extension's struct is chained only where the adapter has it.
    unsafe { instance.get_physical_device_memory_properties2(device, &mut heaps) };
    let heaps = heaps.memory_properties;
    largest(&heaps, Some(&budget))
}

fn largest(
    heaps: &vk::PhysicalDeviceMemoryProperties,
    budget: Option<&vk::PhysicalDeviceMemoryBudgetPropertiesEXT>,
) -> Option<Vram> {
    let local = |h: &vk::MemoryHeap| h.flags.contains(vk::MemoryHeapFlags::DEVICE_LOCAL);
    let (i, heap) = (heaps.memory_heaps_as_slice().iter().enumerate())
        .filter(|(_, h)| local(h))
        .max_by_key(|(_, h)| h.size)?;
    // A budget of 0 is a driver that left it unwritten.
    let free = budget.filter(|b| b.heap_budget[i] > 0).map(|b| {
        let free = b.heap_budget[i].saturating_sub(b.heap_usage[i]);
        free.min(heap.size)
    });
    Some(Vram {
        total: heap.size,
        free,
    })
}

#[cfg(test)]
#[path = "vram_tests.rs"]
mod tests;
