//! The GPU tracer sees what the CPU's does of a Transparent emitter, a two-sided surface and a
//! light's own mesh, and each of them changes the light.

use glam::Vec3;

use super::compare::{gap, indirect_gap, Gap};
use super::cornell::{cornell, floor, settings, Lit, ALL};
use super::{GpuTracer, DIRECT_TOLERANCE, INDIRECT_TOLERANCE};
use rusty_lighting::lightmap::{traced_texels, BakeMesh, BakeScene, TexelLight};
use rusty_scene::lighting::settings::BakeSettings;

fn within(name: &str, g: Gap, (mean, worst): (f32, f32)) {
    eprintln!("{name}: {g:?}");
    let ok = g.mean <= mean && g.worst <= worst && g.dir <= worst;
    assert!(ok, "{name}: {g:?}");
}

/// `scene` on both tracers alike, and its indirect and direct light moved from `plain`'s by
/// more than the tolerance where `moves` says so. No texel is dropped as buried.
pub(super) fn alike(name: &str, plain: &BakeScene, scene: &BakeScene, moves: (bool, bool)) {
    let Some(r) = crate::test_gpu::headless_or_skip(8, 8) else {
        return;
    };
    let s = BakeSettings {
        backface_tolerance: 0.0,
        ..settings(23, 64, 3)
    };
    let wide: Vec<_> = floor().into_iter().map(|(m, p)| (m as u64, p)).collect();
    let (want, base) = (
        traced_texels(scene, &s, &wide),
        traced_texels(plain, &s, &wide),
    );
    let mut tracer = GpuTracer::new((&r.device, &r.queue), scene, &s).expect("fits");
    let got = tracer.traced(&floor());
    within(name, indirect_gap(&want, &got), INDIRECT_TOLERANCE);
    within(name, gap(&want, &got), DIRECT_TOLERANCE);
    let moved = (indirect_gap(&want, &base).mean, gap(&want, &base).mean);
    eprintln!("{name}: moved {moved:?}");
    assert!(
        !moves.0 || moved.0 > 1.5 * INDIRECT_TOLERANCE.0,
        "{moved:?}"
    );
    assert!(!moves.1 || moved.1 > 1.5 * DIRECT_TOLERANCE.0, "{moved:?}");
}

/// A 2.4 m square 1 m over the floor, facing down, or its back when `up`.
pub(super) fn sheet(up: bool) -> BakeMesh {
    let mut scene = cornell(ALL);
    let mut m = scene.meshes.swap_remove(1);
    for p in &mut m.positions {
        *p = Vec3::new(p.x * 0.6, 1.0, p.z * 0.6);
    }
    if up {
        m.indices.chunks_exact_mut(3).for_each(|t| t.swap(1, 2));
        m.normals.iter_mut().for_each(|n| *n = -*n);
    }
    m
}

pub(super) fn with(sheet: BakeMesh) -> BakeScene {
    let mut scene = cornell(ALL);
    scene.meshes.push(sheet);
    scene
}

#[test]
fn gpu_a_transparent_emitter_lights_the_floor_as_the_cpus() {
    for up in [false, true] {
        let mut pane = sheet(up);
        pane.runs[0].occludes = false;
        let dark = with(pane.clone());
        pane.runs[0].emissive = Vec3::new(1.0, 2.0, 4.0);
        pane.runs[0].two_sided = up;
        alike("glass", &dark, &with(pane), (true, false));
    }
}

/// No walls, so all the floor's indirect light is the sheet's.
#[test]
fn gpu_a_two_sided_sheet_bounces_and_emits_from_its_back_as_the_cpus() {
    for glow in [0.0, 2.0] {
        let [one, both] = [false, true].map(|two_sided| {
            let mut scene = cornell(Lit {
                sky: false,
                panel: false,
                ..ALL
            });
            scene.meshes.truncate(1);
            let mut back = sheet(true);
            (back.runs[0].emissive, back.runs[0].two_sided) = (Vec3::splat(glow), two_sided);
            scene.meshes.push(back);
            scene
        });
        alike("sheet", &one, &both, (true, false));
    }
}

/// The buried test reads the geometric back, so a closed `Both` prop still marks its inside.
#[test]
fn gpu_under_a_two_sided_sheets_back_is_buried_as_under_a_one_sided_ones() {
    let Some(r) = crate::test_gpu::headless_or_skip(8, 8) else {
        return;
    };
    let s = settings(23, 16, 1);
    let points = floor();
    let wide: Vec<_> = points.iter().map(|&(m, p)| (m as u64, p)).collect();
    let [one, both] = [false, true].map(|two_sided| {
        let mut back = sheet(true);
        back.runs[0].two_sided = two_sided;
        let scene = with(back);
        let mut tracer = GpuTracer::new((&r.device, &r.queue), &scene, &s).expect("fits");
        let valid = |l: Vec<_>| l.iter().map(|t: &TexelLight| t.valid).collect::<Vec<_>>();
        let (cpu, gpu) = (
            valid(traced_texels(&scene, &s, &wide)),
            valid(tracer.traced(&points)),
        );
        assert_eq!(cpu, gpu, "two-sided {two_sided}");
        gpu
    });
    assert!(one.contains(&true) && one.contains(&false), "some buried");
    assert_eq!(one, both);
}

#[test]
fn gpu_a_lamps_own_mesh_lets_its_light_through_as_the_cpus() {
    let mut bulb = sheet(false);
    bulb.positions.iter_mut().for_each(|p| p.y = 2.5);
    let shading = with(bulb.clone());
    bulb.lamp = Some(0);
    let own = with(bulb);
    alike("own lamp", &shading, &own, (false, true));
}
