use super::{describe, lost};

fn validation(description: &str) -> wgpu::Error {
    wgpu::Error::Validation {
        source: description.to_string().into(),
        description: description.to_string(),
    }
}

#[test]
fn each_kind_of_gpu_error_is_named() {
    let said = describe(&validation("Buffer size 3 is not a multiple of 4"));
    assert!(
        said.starts_with("a GPU validation error ended the process"),
        "{said}"
    );
    assert!(said.contains("Buffer size 3"), "{said}");
    let oom = wgpu::Error::OutOfMemory {
        source: "no room".to_string().into(),
    };
    assert!(describe(&oom).starts_with("the GPU ran out of memory"));
}

#[test]
fn a_lost_device_names_its_reason_and_a_destroyed_one_says_nothing() {
    let line = lost(wgpu::DeviceLostReason::Unknown, "driver reset");
    assert_eq!(
        line.as_deref(),
        Some("the GPU device was lost (driver reset)")
    );
    let bare = lost(wgpu::DeviceLostReason::Unknown, " ");
    assert_eq!(
        bare.as_deref(),
        Some("the GPU device was lost (no reason given)")
    );
    assert_eq!(lost(wgpu::DeviceLostReason::Destroyed, ""), None);
}

#[test]
fn gpu_a_forced_validation_error_reaches_the_log_by_name() {
    let Some(renderer) = crate::test_gpu::headless_or_skip(4, 4) else {
        return;
    };
    let device = renderer.device.clone();
    let mut caught = None;
    let said = rusty_test_support::logs::during(|| {
        // AssertUnwindSafe: the device is only dropped after the panic.
        caught = Some(std::panic::catch_unwind(std::panic::AssertUnwindSafe(
            || {
                // A mapped buffer's size must be a multiple of 4.
                device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("forced validation error"),
                    size: 3,
                    usage: wgpu::BufferUsages::MAP_WRITE,
                    mapped_at_creation: true,
                })
            },
        )));
    });
    assert!(
        caught.is_some_and(|c| c.is_err()),
        "the error still ends the run"
    );
    let named = said
        .iter()
        .find(|l| l.contains("a GPU validation error ended the process"));
    assert!(
        named.is_some_and(|l| l.contains("forced validation error")),
        "{said:?}"
    );
}
