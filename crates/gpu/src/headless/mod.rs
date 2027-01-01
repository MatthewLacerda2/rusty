//! A device with no window: which adapter it is made on, and how many may live at once.

pub mod budget;
mod gpu_rule;

/// The one backend rusty renders on, windowed and headless: Linux on Vulkan. GL would hold
/// the device's floors (`render::setup::limits`) down for everyone, and its EGL display is
/// process-wide.
pub const BACKENDS: wgpu::Backends = wgpu::Backends::VULKAN;

pub const OFFSCREEN_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

pub const REQUIRE_GPU_ENV: &str = "RUSTY_REQUIRE_GPU";

pub fn gpu_required() -> bool {
    std::env::var(REQUIRE_GPU_ENV).as_deref() == Ok("1")
}

pub const ADAPTER_ENV: &str = "WGPU_ADAPTER_NAME";

pub fn wanted_adapter() -> Option<String> {
    let name = std::env::var(ADAPTER_ENV).ok()?.trim().to_lowercase();
    (!name.is_empty()).then_some(name)
}

fn is_wanted(name: &str, wanted: &str) -> bool {
    name.to_lowercase().contains(wanted)
}

/// One for the process, never dropped: NVIDIA's Linux driver lists no adapter after about 19
/// instances made and freed.
fn instance() -> &'static wgpu::Instance {
    static INSTANCE: std::sync::OnceLock<wgpu::Instance> = std::sync::OnceLock::new();
    INSTANCE.get_or_init(|| {
        wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: BACKENDS,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        })
    })
}

/// The adapter every headless device is made on.
pub async fn adapter() -> Option<wgpu::Adapter> {
    let instance = instance();
    if let Some(wanted) = wanted_adapter() {
        let adapters = instance.enumerate_adapters(BACKENDS).await;
        let found = (adapters.into_iter()).find(|a| is_wanted(&a.get_info().name, &wanted));
        if found.is_none() {
            log::warn!("[Render] no adapter matches {ADAPTER_ENV}={wanted}");
        }
        return found;
    }
    let options = |power_preference, force_fallback_adapter| wgpu::RequestAdapterOptions {
        power_preference,
        compatible_surface: None,
        force_fallback_adapter,
        apply_limit_buckets: false,
    };
    let high = options(wgpu::PowerPreference::HighPerformance, false);
    match instance.request_adapter(&high).await {
        Ok(a) => Some(a),
        Err(_) => (instance)
            .request_adapter(&options(wgpu::PowerPreference::LowPower, true))
            .await
            .ok(),
    }
}

#[cfg(test)]
mod tests {
    use super::{is_wanted, BACKENDS};

    #[test]
    fn an_adapter_is_picked_by_any_part_of_its_name_in_any_case() {
        let lavapipe = "llvmpipe (LLVM 20.1.8, 256 bits)";
        assert!(is_wanted(lavapipe, "llvmpipe"));
        assert!(is_wanted("NVIDIA GeForce RTX 2060", "rtx 2060"));
        assert!(!is_wanted(lavapipe, "nvidia"));
    }

    #[test]
    fn every_renderer_brings_up_vulkan_alone() {
        assert_eq!(BACKENDS, wgpu::Backends::VULKAN);
    }
}
