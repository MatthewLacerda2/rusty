//! The forces half of a GPU emitter's record: `ForceField`, field for field as the
//! `GpuForces` of `particles/forces.wgsl`. Change both together.

use rusty_components::ForceField;

#[repr(C)]
#[derive(Copy, Clone, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct GpuForces {
    pub(crate) to_sim: [f32; 16],
    pub(crate) from_sim: [f32; 16],
    /// Strength, frequency, scroll speed, octaves.
    pub(crate) noise: [f32; 4],
    /// xyz: the force over life; w: 1 when any force is on.
    pub(crate) force: [f32; 4],
    /// xyz: the vortex axis; w: its strength.
    pub(crate) axis: [f32; 4],
    /// xyz: the vortex center; w: its pull.
    pub(crate) center: [f32; 4],
    /// xyz: the attraction point; w: its strength.
    pub(crate) attract: [f32; 4],
    /// x: the attraction radius.
    pub(crate) reach: [f32; 4],
}

impl GpuForces {
    pub(crate) fn new(field: Option<&ForceField>) -> Self {
        let Some(f) = field else {
            return bytemuck::Zeroable::zeroed();
        };
        Self {
            to_sim: f.to_sim.to_cols_array(),
            from_sim: f.from_sim.to_cols_array(),
            noise: [
                f.noise_strength,
                f.noise_frequency,
                f.noise_scroll,
                f.noise_octaves as f32,
            ],
            force: f.force.extend(1.0).to_array(),
            axis: f.vortex_axis.extend(f.vortex_strength).to_array(),
            center: f.vortex_center.extend(f.vortex_pull).to_array(),
            attract: f.attract_point.extend(f.attract_strength).to_array(),
            reach: [f.attract_radius, 0.0, 0.0, 0.0],
        }
    }
}
