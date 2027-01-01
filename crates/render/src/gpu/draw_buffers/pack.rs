use super::{DRAW_GROUP_BUFFERS, IDENTITY_JOINT, UNIFORM_STRIDE};
use crate::gpu::ops::CountedDevice as _;
use crate::DrawUniform;

pub(crate) type JointMatrix = [f32; 16];

pub(crate) fn uniform_array_bytes(uniforms: &[DrawUniform]) -> Vec<u8> {
    let mut bytes = vec![0u8; uniforms.len() * UNIFORM_STRIDE];
    for (chunk, u) in bytes.chunks_mut(UNIFORM_STRIDE).zip(uniforms) {
        chunk[..std::mem::size_of::<DrawUniform>()].copy_from_slice(bytemuck::bytes_of(u));
    }
    bytes
}

pub(crate) fn joint_array_bytes(joints: &[JointMatrix]) -> Vec<u8> {
    let mut bytes = bytemuck::bytes_of(&IDENTITY_JOINT).to_vec();
    bytes.extend_from_slice(bytemuck::cast_slice(joints));
    bytes
}

/// `joint_array_bytes` puts the identity at element 0, so a run's `bone_base` is one past
/// its index in `joints`; 0 means none.
pub(crate) fn push_palette(joints: &mut Vec<JointMatrix>, palette: &[glam::Mat4]) -> u32 {
    if palette.is_empty() {
        return 0;
    }
    let base = joints.len() as u32 + 1;
    joints.extend(palette.iter().map(glam::Mat4::to_cols_array));
    base
}

pub(crate) fn draw_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    label: &str,
    buffers: [&wgpu::Buffer; DRAW_GROUP_BUFFERS],
) -> wgpu::BindGroup {
    // Binding 3 is `forward::shadow_caster`'s.
    let bindings = [0, 1, 2, 4, 5, 6, 7, 8, 9];
    let entries = std::array::from_fn::<_, DRAW_GROUP_BUFFERS, _>(|i| wgpu::BindGroupEntry {
        binding: bindings[i],
        resource: match i {
            0 => wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer: buffers[0],
                offset: 0,
                size: wgpu::BufferSize::new(std::mem::size_of::<DrawUniform>() as u64),
            }),
            _ => buffers[i].as_entire_binding(),
        },
    });
    device.counted_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout,
        entries: &entries,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{Mat4, Vec3};

    #[test]
    fn every_joint_of_a_large_skin_is_kept_past_64() {
        let rig: Vec<Mat4> = (0..100)
            .map(|j| Mat4::from_translation(Vec3::X * j as f32))
            .collect();
        let mut joints = Vec::new();
        assert_eq!(push_palette(&mut joints, &[]), 0, "non-skinned: identity");
        assert!(joints.is_empty(), "non-skinned draws allocate no palette");
        assert_eq!(push_palette(&mut joints, &rig), 1);
        assert_eq!(
            push_palette(&mut joints, &rig[..3]),
            101,
            "packed back to back"
        );
        assert_eq!(joints.len(), 103);
        assert_eq!(joints[99][12], 99.0, "joint 99 is posed, not identity");
    }
}
