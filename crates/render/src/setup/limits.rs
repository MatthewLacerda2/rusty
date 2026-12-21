/// Features a device takes only where its adapter has them, so each needs a path without it.
pub(crate) const OPTIONAL: wgpu::Features = crate::gpu::textures::compressed::FEATURE
    .union(crate::passes::hiz::FEATURE)
    .union(crate::passes::wireframe::FEATURE);

// lint: allow(gpu-default-only) only the window's device takes it; every GPU test renders headless, which never does
pub(crate) const WINDOW: wgpu::Features = match cfg!(feature = "dev") {
    true => OPTIONAL.union(wgpu::Features::TIMESTAMP_QUERY),
    false => OPTIONAL,
};

/// The 25 sampled textures the forward fragment stage binds. Asked exactly, so an
/// unfit adapter fails at device creation, not at a pipeline.
pub(crate) const SAMPLED_TEXTURES_PER_STAGE: u32 = 25;

/// Samplers per stage: twice wgpu's default (Metal's cap); lavapipe reports 124,976.
pub(crate) const SAMPLERS_PER_STAGE: u32 = 32;

/// Storage buffers per stage: twice wgpu's default; lavapipe reports 48.
pub(crate) const STORAGE_BUFFERS_PER_STAGE: u32 = 16;

pub(crate) fn device_limits() -> wgpu::Limits {
    let defaults = wgpu::Limits::default();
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
        ..defaults
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gpu::bind_layouts as layouts;

    #[test]
    fn the_device_asks_for_the_engines_floors_and_nothing_else_moves() {
        let limits = device_limits();
        let raised = wgpu::Limits {
            max_sampled_textures_per_shader_stage: 25,
            max_samplers_per_shader_stage: 32,
            max_storage_buffers_per_shader_stage: 16,
            ..wgpu::Limits::default()
        };
        assert_eq!(limits, raised);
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
