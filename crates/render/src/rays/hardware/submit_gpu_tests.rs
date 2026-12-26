//! What a submit that traces costs wgpu (`vendor/wgpu-core/PATCH.md`).

use glam::Vec3;
use rusty_test_support::heap::{asked, Counted};

use super::gpu_tests::{eyes, renderer};
use super::Path;
use crate::gpu::ops::{CountedEncoder as _, CountedQueue as _};
use crate::rays::probe::trace_tops;
use crate::rays::GROUP;
use crate::Renderer;
use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::Scene;

#[global_allocator]
static HEAP: Counted = Counted;

/// Of one mesh.
fn boxes(count: usize) -> Scene {
    let mut scene = Scene::new();
    scene.skybox_path = String::new();
    for i in 0..count {
        let at = Vec3::new((i % 50) as f32, 0.0, (i / 50) as f32) * 2.0;
        let id = create_entity(&mut scene, "Solid", Some(Primitive::Box));
        scene.world.set_static(id, true);
        if let Some(mut t) = scene.world.transform_mut(id) {
            t.position = at;
        }
    }
    scene
}

/// The heap a submit takes when a pass binds `scene`'s tops.
fn submit(r: &mut Renderer, scene: &Scene) -> usize {
    r.extract_scene(scene);
    trace_tops(r, scene, &eyes(1), true);
    let retained = r.retained.scene(scene.id()).expect("extracted");
    assert_eq!(retained.rays.path(), Some(Path::Hardware));
    let tops = retained.rays.moving_bind_group().expect("traced").clone();
    let module = r.device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: None,
        source: wgpu::ShaderSource::Wgsl("@compute @workgroup_size(1) fn main() {}".into()),
    });
    let mut groups = vec![None; GROUP as usize + 1];
    groups[GROUP as usize] = Some(r.retained.ray_support.layout(&r.device, Path::Hardware));
    let layout = wgpu::PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &groups,
        immediate_size: 0,
    };
    let layout = r.device.create_pipeline_layout(&layout);
    let pipeline = wgpu::ComputePipelineDescriptor {
        label: None,
        layout: Some(&layout),
        module: &module,
        entry_point: None,
        compilation_options: Default::default(),
        cache: None,
    };
    let pipeline = r.device.create_compute_pipeline(&pipeline);
    let once = || {
        let mut encoder = r.device.create_command_encoder(&Default::default());
        let mut pass = encoder.counted_compute_pass(&Default::default());
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(GROUP, &tops, &[]);
        pass.dispatch_workgroups(1, 1, 1);
        drop(pass);
        let commands = encoder.finish();
        let bytes = asked(|| {
            r.queue.counted_submit(std::iter::once(commands));
        });
        r.device.poll(wgpu::PollType::wait_indefinitely()).ok();
        bytes
    };
    // The first fills wgpu's own pools.
    once();
    once()
}

#[test]
fn gpu_a_submit_that_traces_costs_by_the_meshes_not_the_instances() {
    let Some(mut r) = renderer() else {
        return;
    };
    let [few, many] = [2, 2000].map(|count| submit(&mut r, &boxes(count)));
    assert!(few > 0, "the heap is counted");
    // wgpu lists a pass's structures at each submit, 16 bytes each: stock wgpu-core 30 lists
    // one an instance, 32 KB here.
    assert!(
        many < few + 4096,
        "{few} bytes with 2 instances, {many} with 2000: is `vendor/wgpu-core` still patched?"
    );
}
