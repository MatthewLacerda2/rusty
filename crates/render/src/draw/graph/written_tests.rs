use super::{watch, Object};
use crate::draw::graph::{Access, FrameResource};
use crate::gpu::ops::{CountedEncoder as _, CountedQueue as _};
use crate::test_gpu::headless_or_skip;

fn buffer(device: &wgpu::Device, usage: wgpu::BufferUsages) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Tagged"),
        size: 64,
        usage: usage | wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    })
}

fn panic_of(f: impl FnOnce()) -> Option<String> {
    let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).err()?;
    Some(caught.downcast_ref::<String>().cloned().unwrap_or_default())
}

const UPLOADS: Access = Access {
    reads: &[],
    writes: &[],
    uploads: &[FrameResource::CameraUniform],
};

#[test]
fn gpu_a_stage_writing_a_resource_it_does_not_declare_panics_naming_both() {
    if !cfg!(debug_assertions) {
        return;
    }
    let Some(r) = headless_or_skip(4, 4) else {
        return;
    };
    let tagged = buffer(&r.device, wgpu::BufferUsages::UNIFORM);
    let tags = || vec![(Object::Buffer(tagged.clone()), FrameResource::CameraUniform)];
    // Declared as an upload, so a copy into it (a write in the encoder's order) is refused.
    let message = panic_of(|| {
        let _watch = watch(("CAMERA_PASSES", "probe"), UPLOADS, tags);
        r.queue.counted_write_buffer(&tagged, 0, &[0; 16]);
        let scratch = buffer(&r.device, wgpu::BufferUsages::empty());
        let mut encoder = r.device.create_command_encoder(&Default::default());
        encoder.counted_copy_buffer_to_buffer((&scratch, 0), (&tagged, 0), Some(16));
    })
    .expect("a write the stage declares only as an upload");
    assert!(message.contains("`probe` wrote CameraUniform"), "{message}");
    assert!(message.contains("under `writes`"), "{message}");
}

#[test]
fn gpu_declared_and_untagged_writes_pass_and_nothing_is_watched_after_the_stage() {
    let Some(r) = headless_or_skip(4, 4) else {
        return;
    };
    let tagged = buffer(&r.device, wgpu::BufferUsages::UNIFORM);
    let scratch = buffer(&r.device, wgpu::BufferUsages::empty());
    let mut encoder = r.device.create_command_encoder(&Default::default());
    {
        let tags = || vec![(Object::Buffer(tagged.clone()), FrameResource::CameraUniform)];
        let _watch = watch(("CAMERA_PASSES", "probe"), UPLOADS, tags);
        r.queue.counted_write_buffer(&tagged, 0, &[0; 16]);
        // Its own scratch is no frame resource.
        encoder.counted_copy_buffer_to_buffer((&tagged, 0), (&scratch, 0), Some(16));
    }
    encoder.counted_copy_buffer_to_buffer((&scratch, 0), (&tagged, 0), Some(16));
    r.queue.counted_submit([encoder.finish()]);
}
