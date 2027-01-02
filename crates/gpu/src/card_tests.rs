use super::{largest, vk, CardMemory};

const MB: u64 = 1 << 20;

fn heaps(sizes: &[(u64, bool)]) -> vk::PhysicalDeviceMemoryProperties {
    let mut out = vk::PhysicalDeviceMemoryProperties {
        memory_heap_count: sizes.len() as u32,
        ..Default::default()
    };
    for (heap, &(size, local)) in out.memory_heaps.iter_mut().zip(sizes) {
        heap.size = size;
        if local {
            heap.flags = vk::MemoryHeapFlags::DEVICE_LOCAL;
        }
    }
    out
}

fn budget(rows: &[(u64, u64)]) -> vk::PhysicalDeviceMemoryBudgetPropertiesEXT<'static> {
    let mut out = vk::PhysicalDeviceMemoryBudgetPropertiesEXT::default();
    for (i, &(budget, usage)) in rows.iter().enumerate() {
        (out.heap_budget[i], out.heap_usage[i]) = (budget, usage);
    }
    out
}

#[test]
fn the_largest_device_local_heap_counts_and_its_budget_less_its_usage_is_free() {
    // System memory, then the card's, then the small window the CPU maps.
    let h = heaps(&[(32_000 * MB, false), (6_000 * MB, true), (256 * MB, true)]);
    let b = budget(&[(30_000 * MB, 0), (5_000 * MB, 1_200 * MB), (256 * MB, 0)]);
    let card = |free, used| {
        Some(CardMemory {
            total: 6_000 * MB,
            free,
            used,
        })
    };
    assert_eq!(
        largest(&h, Some(&b)),
        card(Some(3_800 * MB), Some(1_200 * MB))
    );
    assert_eq!(largest(&h, None), card(None, None), "no extension");
    let over = budget(&[(0, 0), (1_000 * MB, 1_200 * MB)]);
    assert_eq!(largest(&h, Some(&over)), card(Some(0), Some(1_200 * MB)));
    assert_eq!(
        largest(&h, Some(&budget(&[]))),
        card(None, None),
        "unwritten"
    );
    assert_eq!(largest(&heaps(&[(MB, false)]), None), None);
}
