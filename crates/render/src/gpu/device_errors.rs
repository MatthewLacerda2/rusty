//! A GPU error and a lost device, logged by name. wgpu's handler panics with a bare
//! `wgpu error: …`; this one logs the kind first, then panics as wgpu's does. No device
//! is recreated: a GPU that fails ends the process, and the developer reopens it.

/// On every device the renderer makes.
pub(crate) fn watch(device: &wgpu::Device) {
    device.on_uncaptured_error(std::sync::Arc::new(|error: wgpu::Error| {
        log::error!("[GPU] {}", describe(&error));
        log::logger().flush();
        // wgpu's own words: the panic hook logs where it happened, a test's runner reports it.
        panic!("wgpu error: {error}");
    }));
    device.set_device_lost_callback(|reason, message| match lost(reason, &message) {
        Some(line) => {
            // `rusty_logging::CRASH_TARGET`, which render cannot name: the frame log keeps it.
            log::error!(target: "rusty_crash", "[GPU] {line}");
            log::logger().flush();
        }
        // The renderer dropped its own device: nothing was lost.
        None => log::debug!("[GPU] the device was destroyed"),
    });
}

pub(crate) fn describe(error: &wgpu::Error) -> String {
    let kind = match error {
        wgpu::Error::OutOfMemory { .. } => "the GPU ran out of memory",
        wgpu::Error::Validation { .. } => "a GPU validation error",
        wgpu::Error::Internal { .. } => "an internal GPU error",
    };
    format!("{kind} ended the process: {error}")
}

/// `None` for a device the renderer destroyed or dropped itself.
pub(crate) fn lost(reason: wgpu::DeviceLostReason, message: &str) -> Option<String> {
    match reason {
        wgpu::DeviceLostReason::Destroyed => None,
        wgpu::DeviceLostReason::Unknown => {
            let why = match message.trim() {
                "" => "no reason given",
                why => why,
            };
            Some(format!("the GPU device was lost ({why})"))
        }
    }
}

#[cfg(test)]
#[path = "device_errors_tests.rs"]
mod tests;
