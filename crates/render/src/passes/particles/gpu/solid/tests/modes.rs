//! The passes beside the forward one: each view mode shows a `Gpu` box as it does a `Cpu` one.

use glam::{Quat, Vec3};

use super::{boxes, rig, RES};
use crate::readback::read_texture_rgba8;
use rusty_components::particle::{EmitterFrame, ParticleSimulation};
use rusty_scene::view_mode::ViewMode;

fn picture(simulation: ParticleSimulation, glass: bool, mode: &str) -> Option<Vec<u8>> {
    let mut rig = rig(boxes(simulation))?;
    if glass {
        rig.glass();
    }
    let turned = Quat::from_rotation_y(0.6) * Quat::from_rotation_x(0.4);
    rig.edit(|e| {
        e.simulation_space = rusty_components::particle::SimulationSpace::Local;
        e.size = rusty_core::curve::Range::constant(3.0);
    });
    rig.emit(EmitterFrame::new(Vec3::ZERO, turned, Vec3::ONE), 1);
    let mode = ViewMode::parse(mode).expect("a mode");
    rig.scene.cameras.view_modes.set(None, mode);
    rig.render();
    let target = rig.view.color_target().expect("a target");
    let (device, queue) = (&rig.r.device, &rig.r.queue);
    Some(read_texture_rgba8(device, queue, target, RES, RES))
}

#[test]
fn gpu_each_view_mode_shows_a_mesh_as_its_cpu_twin() {
    for mode in ["Overdraw", "Wireframe", "Normals", "MipLevel"] {
        for glass in [false, true] {
            let of = |simulation| picture(simulation, glass, mode);
            let Some(cpu) = of(ParticleSimulation::Cpu) else {
                return;
            };
            let gpu = of(ParticleSimulation::Gpu).expect("the same adapter");
            let shown = cpu.chunks(4).filter(|p| p[..] != cpu[..4]).count();
            assert!(shown > 50, "{mode}, glass {glass}: {shown} pixels show");
            let off = cpu.iter().zip(&gpu).filter(|(a, b)| a.abs_diff(**b) > 8);
            // Lavapipe: none.
            let off = off.count();
            assert!(off < 60, "{mode}, glass {glass}: {off} bytes apart");
        }
    }
}
