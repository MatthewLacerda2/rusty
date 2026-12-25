//! Dim sources put out beside a small glow.

use super::*;

/// The glow gives most of the light and none of the panels', which go out together.
#[test]
fn gpu_dim_panels_put_out_start_no_patch_over_where_a_small_glow_lights_most() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut scene = closed(0.0, Vec3::new(6.0, 3.0, 6.0), BLACK);
    let mut glow = |name, at: [f32; 3], size: [f32; 3], bright: f32| {
        ssil::block(&mut scene, name, (at.into(), size.into()), BLACK);
        scene.materials.get_mut(name).unwrap().emissive = [bright; 3];
    };
    glow("cube", [0.0, 1.5, 0.0], [0.2; 3], 400.0);
    glow("brighter", [-2.95, 1.5, 0.0], [0.1, 2.5, 5.0], 0.10);
    glow("dimmer", [2.95, 1.5, 0.0], [0.1, 2.5, 5.0], 0.03);
    let cam = Camera::new(Vec3::new(2.5, 1.5, 2.5), -135.0, -10.0);
    let mut view = ssil::view(&r);
    frames(&mut r, &mut view, &scene, &cam, 3 * SETTLED);
    let lit = |p: &&Patch| p.blended > 2 * SETTLED && p.glowed > 0.0;
    let was = slots(&r, &view);
    let count = was.iter().filter(lit).count();
    let share = was
        .iter()
        .filter(lit)
        .map(|p| p.glowed / p.irradiance().element_sum())
        .sum::<f32>()
        / count as f32;
    for name in ["brighter", "dimmer"] {
        scene.materials.get_mut(name).unwrap().emissive = [0.0; 3];
    }
    let mut least = vec![f32::MAX; was.len()];
    for _ in 0..8 {
        frames(&mut r, &mut view, &scene, &cam, 1);
        for (least, p) in least.iter_mut().zip(slots(&r, &view)) {
            *least = least.min(p.variance[3]);
        }
    }
    let over = was
        .iter()
        .zip(&least)
        .filter(|(p, l)| lit(p) && **l < 6.0)
        .count();
    eprintln!("[surface cache] a glow gives {share} of {count} patches' light; {over} start over");
    assert!(count > 100 && share > 0.9, "{share} of {count}");
    assert_eq!(over, 0, "of {count} patches");
}
