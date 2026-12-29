use crate::ibl::reflection_probes::slots::LAYERS as PROBE_LAYERS;
use crate::rays::hardware as rays;

/// Taken only where the adapter has them: each needs a path without it.
pub(crate) const OPTIONAL: wgpu::Features = crate::gpu::textures::compressed::FEATURE
    .union(crate::passes::hiz::FEATURE)
    .union(crate::passes::wireframe::FEATURE)
    .union(rays::FEATURE)
    .union(EARLY_DEPTH)
    .union(crate::gpu::pipelines::cache::FEATURE);

const EARLY_DEPTH: wgpu::Features = wgpu::Features::SHADER_EARLY_DEPTH_TEST;

// lint: allow(gpu-default-only) only the window's device takes it; every GPU test renders headless, which never does
pub(crate) const WINDOW: wgpu::Features = match cfg!(feature = "dev") {
    true => OPTIONAL.union(wgpu::Features::TIMESTAMP_QUERY),
    false => OPTIONAL,
};

/// The 25 sampled textures the forward fragment stage binds. Asked exactly, so an
/// unfit adapter fails at device creation, not at a pipeline.
pub(crate) const SAMPLED_TEXTURES_PER_STAGE: u32 = 25;

/// Lavapipe reports 124,976.
pub(crate) const SAMPLERS_PER_STAGE: u32 = 32;

/// Twice wgpu's default; lavapipe reports 48.
pub(crate) const STORAGE_BUFFERS_PER_STAGE: u32 = 16;

/// SSIL's gather writes 40.
pub(crate) const COLOUR_BYTES_PER_SAMPLE: u32 = 40;

/// Host blocks are half. Larger leaves more spare, smaller makes more.
const MEMORY_BLOCK_BYTES: std::ops::Range<u64> = (32 << 20)..(128 << 20);

/// `wanted` where had, and the floors.
pub(crate) fn descriptor(
    adapter: &wgpu::Adapter,
    wanted: wgpu::Features,
    label: Option<&'static str>,
) -> wgpu::DeviceDescriptor<'static> {
    let mut features = adapter.features() & wanted;
    if adapter
        .limits()
        .max_acceleration_structures_per_shader_stage
        < rays::BOUND
    {
        features.remove(rays::FEATURE);
    }
    let experimental_features = match features.contains(rays::FEATURE) {
        // SAFETY: the token accepts that wgpu's ray queries may hold bugs of their own.
        true => unsafe { wgpu::ExperimentalFeatures::enabled() },
        false => wgpu::ExperimentalFeatures::disabled(),
    };
    wgpu::DeviceDescriptor {
        required_features: features,
        required_limits: device_limits(features, &adapter.limits()),
        experimental_features,
        memory_hints: wgpu::MemoryHints::Manual {
            suballocated_device_memory_block_size: MEMORY_BLOCK_BYTES,
        },
        label,
        ..Default::default()
    }
}

fn device_limits(features: wgpu::Features, adapter: &wgpu::Limits) -> wgpu::Limits {
    let mut defaults = wgpu::Limits::default();
    if features.contains(rays::FEATURE) {
        defaults = defaults.using_minimum_supported_acceleration_structure_values();
        defaults.max_acceleration_structures_per_shader_stage = rays::BOUND;
    }
    wgpu::Limits {
        max_sampled_textures_per_shader_stage: defaults
            .max_sampled_textures_per_shader_stage
            .max(SAMPLED_TEXTURES_PER_STAGE),
        max_samplers_per_shader_stage: defaults
            .max_samplers_per_shader_stage
            .max(SAMPLERS_PER_STAGE),
        max_storage_buffers_per_shader_stage: defaults
            .max_storage_buffers_per_shader_stage
            .max(STORAGE_BUFFERS_PER_STAGE),
        max_color_attachment_bytes_per_sample: defaults
            .max_color_attachment_bytes_per_sample
            .max(COLOUR_BYTES_PER_SAMPLE),
        max_texture_array_layers: adapter.max_texture_array_layers.min(PROBE_LAYERS),
        ..defaults
    }
}

/// A lightmap bake's: storage buffers as large as the adapter takes, since a level's
/// triangles pass wgpu's default 128 MiB.
#[cfg(feature = "dev")]
pub(crate) fn bake_limits(adapter: &wgpu::Limits) -> wgpu::Limits {
    wgpu::Limits {
        max_storage_buffer_binding_size: adapter.max_storage_buffer_binding_size,
        max_buffer_size: adapter.max_buffer_size,
        ..device_limits(wgpu::Features::empty(), adapter)
    }
}

/// The largest storage buffer `limits` allow, bound whole.
pub(crate) fn storage_buffer(limits: &wgpu::Limits) -> u64 {
    (limits.max_storage_buffer_binding_size).min(limits.max_buffer_size)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gpu::bind_layouts as layouts;

    #[test]
    fn the_device_asks_for_the_engines_floors_and_nothing_else_moves() {
        let adapter = wgpu::Limits {
            max_texture_array_layers: 2048,
            ..wgpu::Limits::default()
        };
        let limits = device_limits(wgpu::Features::empty(), &adapter);
        let raised = wgpu::Limits {
            max_sampled_textures_per_shader_stage: 25,
            max_samplers_per_shader_stage: 32,
            max_storage_buffers_per_shader_stage: 16,
            max_color_attachment_bytes_per_sample: 40,
            max_texture_array_layers: 1548,
            ..wgpu::Limits::default()
        };
        assert_eq!(limits, raised);
        let traced = device_limits(rays::FEATURE, &adapter);
        assert_eq!(traced.max_acceleration_structures_per_shader_stage, 2);
        assert!(traced.max_tlas_instance_count > 50_000);
        let buffers = wgpu::Limits {
            max_storage_buffers_per_shader_stage: traced.max_storage_buffers_per_shader_stage,
            max_samplers_per_shader_stage: traced.max_samplers_per_shader_stage,
            ..limits.clone()
        };
        assert_eq!(buffers, limits, "ray queries move no other floor");
    }

    #[test]
    fn the_device_asks_for_no_more_array_layers_than_the_adapter_has() {
        for layers in [128, 256, 1000] {
            let adapter = wgpu::Limits {
                max_texture_array_layers: layers,
                ..wgpu::Limits::default()
            };
            let asked = device_limits(wgpu::Features::empty(), &adapter);
            assert_eq!(asked.max_texture_array_layers, layers);
        }
    }

    #[cfg(feature = "dev")]
    #[test]
    fn a_bakes_device_takes_the_adapters_buffers_and_the_engines_other_floors() {
        let adapter = wgpu::Limits {
            max_storage_buffer_binding_size: 4 << 30,
            max_buffer_size: 3 << 30,
            max_bind_groups: 8,
            ..wgpu::Limits::default()
        };
        let limits = bake_limits(&adapter);
        assert_eq!(limits.max_storage_buffer_binding_size, 4 << 30);
        assert_eq!(storage_buffer(&limits), 3 << 30, "the lesser of the two");
        let engine = wgpu::Limits {
            max_storage_buffer_binding_size: 4 << 30,
            max_buffer_size: 3 << 30,
            ..device_limits(wgpu::Features::empty(), &adapter)
        };
        assert_eq!(limits, engine);
    }

    #[test]
    fn the_forward_fragment_stage_fits_the_floors_the_device_asks_for() {
        let groups = [
            layouts::camera_lighting_entries(),
            layouts::entity_bones_entries(),
            layouts::material_entries(),
            layouts::shadow_entries(),
        ];
        let fragment = groups.iter().flatten();
        let fragment = fragment.filter(|e| e.visibility.contains(wgpu::ShaderStages::FRAGMENT));
        let (mut samplers, mut textures, mut storage) = (0, 0, 0);
        for entry in fragment {
            match entry.ty {
                wgpu::BindingType::Sampler(_) => samplers += 1,
                wgpu::BindingType::Texture { .. } => textures += 1,
                wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { .. },
                    ..
                } => storage += 1,
                _ => {}
            }
        }
        let fits = [
            ("samplers", samplers, SAMPLERS_PER_STAGE),
            ("sampled textures", textures, SAMPLED_TEXTURES_PER_STAGE),
            ("storage buffers", storage, STORAGE_BUFFERS_PER_STAGE),
        ];
        for (what, used, asked) in fits {
            assert!(
                used <= asked,
                "the forward fragment stage binds {used} {what}; the device asks for {asked} \
                 (raise the floor in `setup::limits`, if every adapter kept allows it)"
            );
        }
        // The budget render's CLAUDE.md states.
        assert_eq!(
            (samplers, textures, storage),
            (16, 25, 8),
            "the counts the docs state"
        );
    }
}
