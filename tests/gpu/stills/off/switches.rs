//! A lighting switch that is off counts what a scene without the thing it switches counts.

use rusty::render::{OpCounts, RenderSwitch, RenderSwitches};

use super::features::neutral;
use super::{allow, counted, scene, Lights, H, LIT, W};

/// The writes a frame still makes for a switch that is off: held at today's, only to fall.
fn still_written(switch: RenderSwitch) -> u32 {
    match switch {
        // The four cascade matrices, which `run_shadow_passes` writes with the shadows off.
        RenderSwitch::Shadows => 4,
        // The lamps' own upload: they stay bound, with every cluster's range empty.
        RenderSwitch::ClusteredLights => 1,
        _ => 0,
    }
}

#[test]
fn gpu_a_lighting_switch_that_is_off_costs_what_its_absence_does() {
    let Some(mut r) = rusty::render::test_gpu::headless_or_skip(W, H) else {
        return;
    };
    allow(&mut r, None);
    for switch in RenderSwitch::ALL {
        let (volume, camera) = neutral();
        let (mut with, mut without) = (volume.clone(), volume);
        let (mut lit, mut absent) = (LIT, LIT);
        match switch {
            // A live sun always casts, so a scene with no shadows has none.
            RenderSwitch::Shadows => {
                absent = Lights {
                    sun: false,
                    lamp: Some(false),
                }
            }
            // The switch keeps shadow tiles: this lamp casts none.
            RenderSwitch::ClusteredLights => (lit.lamp, absent.lamp) = (Some(false), None),
            RenderSwitch::Ssao => with.ssao.active = true,
            RenderSwitch::Ssil => with.ssil.active = true,
            RenderSwitch::Lightmaps
            | RenderSwitch::ReflectionProbes
            | RenderSwitch::HardwareRays => continue, // need a bake or rays
        }
        without.ssao.active = false;
        // New scenes, each after one like it.
        let present = || scene(with.clone(), camera.clone(), lit);
        let absent = || scene(without.clone(), camera.clone(), absent);
        counted(&mut r, &absent());
        let never = counted(&mut r, &absent());
        let mut switches = RenderSwitches::ON;
        switches.set(switch, false);
        r.set_switches(switches);
        counted(&mut r, &present());
        let off = counted(&mut r, &present());
        r.set_switches(RenderSwitches::ON);
        let name = switch.name();
        let made = |f: &OpCounts| (f.render_passes, f.compute_passes, f.textures_created);
        assert_eq!(made(&off[0]), made(&never[0]), "`{name}` off, first frame");
        let off: Vec<OpCounts> = (off[1..].iter())
            .map(|f| OpCounts {
                buffer_writes: f.buffer_writes - still_written(switch),
                ..*f
            })
            .collect();
        assert_eq!(off, never[1..], "`{name}` off is not free: off, then never");
    }
}
