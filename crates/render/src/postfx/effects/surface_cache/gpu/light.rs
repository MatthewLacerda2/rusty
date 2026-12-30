//! What a patch keeps: the light its rays bring.

use super::*;
use crate::rays::Path;
use rusty_scene::AmbientMode;

/// The floor within a metre of the wall's lit face, and of its back.
pub(super) const LIT: (Vec3, Vec3) = (Vec3::new(-2.0, -0.1, -5.8), Vec3::new(2.0, 0.1, -4.8));
const BEHIND: (Vec3, Vec3) = (Vec3::new(-2.0, -0.1, -7.2), Vec3::new(2.0, 0.1, -6.2));

fn settled(r: &mut Renderer, scene: &Scene) -> Vec<Patch> {
    let mut view = ssil::view(r);
    frames(r, &mut view, scene, &above(), SETTLED);
    patches(r, &view)
}

#[test]
fn gpu_a_sunlit_red_wall_reddens_the_floor_before_it_and_not_the_floor_behind() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut means = Vec::new();
    for path in [Path::Shader, Path::Hardware] {
        if !r.trace_through(path) {
            continue;
        }
        // The sunlit floor lights the wall's back, and that the floor behind.
        let mut all = Vec::new();
        one_bounce(|| all = settled(&mut r, &walled().0));
        let hardware = u32::from(path == Path::Hardware);
        assert_eq!(r.frame_counters.ray_tree_hardware, hardware);
        let ((lit, n), (behind, m)) = (mean(&all, LIT), mean(&all, BEHIND));
        eprintln!("[surface cache] {path:?}: before {lit} of {n}, behind {behind} of {m}");
        assert!(n >= 8 && m >= 8, "{n} and {m} patches");
        assert!(lit.x > 0.05, "lit by the wall: {lit}");
        assert!(lit.x > 5.0 * lit.y.max(lit.z), "red: {lit}");
        assert!(behind.max_element() < 0.01 * lit.x, "behind: {behind}");
        means.push(lit);
    }
    if let [walk, hardware] = means[..] {
        let off = (walk - hardware).abs().max_element();
        assert!(off < 0.02 * walk.x, "{walk} and {hardware}");
    }
}

/// No occluder, so a patch keeps what the ambient alone gives the surface.
#[test]
fn gpu_a_miss_reads_the_sky_as_the_ambient_it_stands_in_for() {
    let Some(mut r) = renderer() else {
        return;
    };
    for mode in AmbientMode::ALL {
        let mut scene = floor();
        scene.ambient.mode = mode;
        scene.ambient.sky = Vec3::new(0.2, 0.4, 0.8);
        scene.ambient_color = Vec3::new(0.4, 0.3, 0.2);
        let all = settled(&mut r, &scene);
        let everywhere = (Vec3::splat(-100.0), Vec3::splat(100.0));
        let (got, n) = mean(&all, everywhere);
        let want = scene.drawn_ambient().radiance().at(Vec3::Y);
        eprintln!("[surface cache] {mode:?}: {got} of {n}, the ambient {want}");
        assert!(n > 50, "{n} patches");
        // The L1 cut of a sky that is brighter at one height reads up to a tenth off.
        let off = (got - want).abs().max_element();
        assert!(off < 0.12 * want.max_element(), "{mode:?}: {got}, {want}");
    }
}

#[test]
fn gpu_an_emissive_wall_lights_the_floor_with_no_light_and_a_light_put_out_fades() {
    let Some(mut r) = renderer() else {
        return;
    };
    let (mut scene, sun) = walled();
    let mut view = ssil::view(&r);
    frames(&mut r, &mut view, &scene, &above(), SETTLED);
    let before = mean(&patches(&r, &view), LIT).0;
    scene.world.set_light(sun, None);
    frames(&mut r, &mut view, &scene, &above(), 30);
    let after = mean(&patches(&r, &view), LIT).0;
    eprintln!("[surface cache] put out: {before} to {after} in 30 frames");
    assert!(after.x < 0.06 * before.x, "half a second on: {after}");
    assert!(after.x > 0.0, "blended, not dropped");
    scene.materials.get_mut("wall").unwrap().emissive = [0.0, 2.0, 0.0];
    frames(&mut r, &mut view, &scene, &above(), SETTLED);
    let glow = mean(&patches(&r, &view), LIT).0;
    assert!(glow.y > 0.1 && glow.x < 0.01, "the wall's own glow: {glow}");
}

#[test]
fn gpu_an_emissive_map_above_one_lights_the_floor_at_its_value() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut glow = |emissive: f32, map: Option<String>| {
        let (mut scene, sun) = walled();
        scene.world.set_light(sun, None);
        let wall = scene.materials.get_mut("wall").unwrap();
        (wall.emissive, wall.emissive_map) = ([emissive; 3], map.map(Into::into));
        mean(&settled(&mut r, &scene), LIT).0.y
    };
    let hdr = crate::test_gpu::hdr_map();
    let [plain, mapped] = [(2.0, None), (0.04, Some(hdr))].map(|(e, map)| glow(e, map));
    let near = (mapped / plain - 1.0).abs() < 0.02;
    assert!(plain > 0.1 && near, "50 × 0.04 is 2: {mapped}, {plain}");
}

#[test]
fn gpu_the_same_frames_keep_the_same_light() {
    let Some(mut r) = renderer() else {
        return;
    };
    let scene = walled().0;
    let [a, b] = [0, 1].map(|_| {
        let mut view = ssil::view(&r);
        frames(&mut r, &mut view, &scene, &above(), 12);
        slots(&r, &view)
    });
    assert!(a.iter().any(|p| p.irradiance().x > 0.0));
    assert!(a == b, "a run repeats to the bit");
}

#[test]
fn gpu_an_origin_shift_keeps_every_patch_and_its_light() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut scene = walled().0;
    let mut view = ssil::view(&r);
    frames(&mut r, &mut view, &scene, &above(), SETTLED);
    let before = patches(&r, &view);
    let by = scene.shift_origin(glam::IVec3::new(1, 0, -1));
    assert!(by.length() > 100.0);
    let mut cam = above();
    cam.position += by;
    frames(&mut r, &mut view, &scene, &cam, 64);
    let after = patches(&r, &view);
    let found = after.iter().filter(|p| p.seen > SETTLED).count();
    assert!(found * 50 > after.len() * 49, "{found} seen since");
    let grown = after.len() - before.len();
    assert!(
        grown * 50 < before.len(),
        "{} to {}",
        before.len(),
        after.len()
    );
    let sum = |all: &[Patch]| all.iter().map(Patch::irradiance).sum::<Vec3>().x;
    let (was, now) = (sum(&before), sum(&after));
    assert!((now - was).abs() < 0.03 * was, "{was} to {now}");
}
