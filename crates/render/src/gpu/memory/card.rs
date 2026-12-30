//! The card's video memory, as Vulkan reports it (`VK_EXT_memory_budget`): the one place that
//! asks, for the renderer while it runs and for a bake before it starts.

use ash::vk;
use rusty_core::frame_stats::CardMemory;

/// The largest device-local heap, in bytes, as a bake reads it.
#[cfg(feature = "dev")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Vram {
    pub total: u64,
    /// What this process can still take beside every other; `None` where the driver keeps it.
    pub free: Option<u64>,
}

#[cfg(feature = "dev")]
pub(crate) fn read(adapter: &wgpu::Adapter) -> Option<Vram> {
    // SAFETY: the guard lives through this function, which only reads the adapter's memory
    // properties and destroys nothing.
    let hal = unsafe { adapter.as_hal::<wgpu::hal::api::Vulkan>() }?;
    let instance = hal.shared_instance().raw_instance();
    let budgeted = hal
        .physical_device_capabilities()
        .supports_extension(ash::ext::memory_budget::NAME);
    let card = query(instance, hal.raw_physical_device(), budgeted)?;
    Some(Vram {
        total: card.total,
        free: card.free,
    })
}

/// The card a renderer runs on.
pub(crate) fn of_device(device: &wgpu::Device) -> Option<CardMemory> {
    // SAFETY: the guard lives through this function, which only reads the card's memory
    // properties and destroys nothing.
    let hal = unsafe { device.as_hal::<wgpu::hal::api::Vulkan>() }?;
    let instance = hal.shared_instance().raw_instance();
    let budgeted = hal
        .enabled_device_extensions()
        .contains(&ash::ext::memory_budget::NAME);
    query(instance, hal.raw_physical_device(), budgeted)
}

fn query(
    instance: &ash::Instance,
    device: vk::PhysicalDevice,
    budgeted: bool,
) -> Option<CardMemory> {
    if !budgeted {
        // SAFETY: `device` belongs to `instance`, both alive under the caller's guard.
        let heaps = unsafe { instance.get_physical_device_memory_properties(device) };
        return largest(&heaps, None);
    }
    let mut budget = vk::PhysicalDeviceMemoryBudgetPropertiesEXT::default();
    let mut heaps = vk::PhysicalDeviceMemoryProperties2::default().push_next(&mut budget);
    // SAFETY: as above; the extension's struct is chained only where the card has it.
    unsafe { instance.get_physical_device_memory_properties2(device, &mut heaps) };
    let heaps = heaps.memory_properties;
    largest(&heaps, Some(&budget))
}

fn largest(
    heaps: &vk::PhysicalDeviceMemoryProperties,
    budget: Option<&vk::PhysicalDeviceMemoryBudgetPropertiesEXT>,
) -> Option<CardMemory> {
    let local = |h: &vk::MemoryHeap| h.flags.contains(vk::MemoryHeapFlags::DEVICE_LOCAL);
    let (i, heap) = (heaps.memory_heaps_as_slice().iter().enumerate())
        .filter(|(_, h)| local(h))
        .max_by_key(|(_, h)| h.size)?;
    // A budget of 0 is a driver that left it unwritten.
    let budget = budget.filter(|b| b.heap_budget[i] > 0);
    let free = budget.map(|b| {
        let free = b.heap_budget[i].saturating_sub(b.heap_usage[i]);
        free.min(heap.size)
    });
    Some(CardMemory {
        total: heap.size,
        free,
        used: budget.map(|b| b.heap_usage[i]),
    })
}

#[cfg(test)]
#[path = "card_tests.rs"]
mod tests;
