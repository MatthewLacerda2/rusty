use glam::{DVec3, Vec3};

use super::glow::Glow;

const LOW: DVec3 = DVec3::new(0.999, 0.02, 0.0);

#[test]
fn a_city_glows_in_step_with_its_pollution_and_most_at_the_horizon() {
    let glow = |pollution| Glow::new(0.0, pollution, Vec3::splat(0.3), 1.0);
    let [none, half, whole] = [0.0, 0.5, 1.0].map(|p| glow(p).radiance(DVec3::Y, 1.0));
    assert!(
        none.y > 0.0 && none.y < 0.01 * whole.y,
        "the air's own: {none}"
    );
    let step = (half - none) / (whole - none);
    assert!((step - 0.5).abs().max_element() < 1e-3, "{step}");
    assert!(whole.x > whole.z, "warm: {whole}");
    assert!(glow(1.0).radiance(LOW, 1.0).x > 3.0 * whole.x);
}

#[test]
fn the_ground_shows_the_glow_in_its_own_colour() {
    let ground = Vec3::new(0.8, 0.4, 0.0);
    let glow = Glow::new(0.0, 1.0, ground, 1.0);
    let (seen, sky) = (
        glow.radiance(DVec3::NEG_Y, 1.0),
        glow.radiance(DVec3::Y, 1.0),
    );
    let lit = seen / sky;
    assert_eq!(seen.z, 0.0);
    assert!(
        (lit.x / lit.y - 2.0).abs() < 1e-3 && lit.x > ground.x,
        "{lit}"
    );
}
