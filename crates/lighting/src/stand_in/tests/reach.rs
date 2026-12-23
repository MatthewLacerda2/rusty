//! Texels whose surface is not straight behind them.

use rusty_asset::texture_import::bc7_srgb_texels;

use super::looks::{near, Looks};
use super::texels::{two_boxes, GREEN, RED};
use super::*;

/// A simplified mesh cuts under a ridge: the ridge shows, not the floor further in.
#[test]
fn a_surface_just_outside_the_stand_in_shows() {
    let mut scene = two_boxes();
    let settings = StandInSettings {
        triangle_share: 1.0,
        ..Default::default()
    };
    let mut geometry = geometry(&read(&scene), &settings).expect("a stand-in");
    let floor = |y: f32| (Vec3::new(0.0, y, 0.0), Vec3::new(4.0, y, 4.0));
    let (min, max) = floor(5.0);
    coloured(&mut scene, min, max, [0.1, 0.1, 0.9]);
    for v in &mut geometry.vertices {
        v.position.y = if v.position.y > 2.0 { 4.7 } else { 0.0 };
    }
    let atlas = atlas(
        &read(&scene),
        &geometry,
        &settings,
        4,
        &BakeProgress::default(),
    );
    let looks = Looks {
        atlas: atlas.expect("never cancelled"),
        geometry,
    };
    near(
        looks.at(Vec3::new(2.0, 4.7, 2.0), Vec3::Y)[0],
        [0.1, 0.1, 0.9],
    );
    near(looks.at(Vec3::new(10.0, 4.7, 2.0), Vec3::Y)[0], GREEN);
}

#[test]
fn boxes_far_from_the_world_s_centre_keep_their_colours() {
    let far = Vec3::new(16_000.0, 0.0, -16_000.0);
    let mut scene = Scene::new();
    coloured(&mut scene, far, far + 4.0, RED);
    let looks = bake(&read(&scene), 1.0);
    for texel in bc7_srgb_texels(looks.atlas.edge, &looks.atlas.base[0]) {
        near(texel, RED);
    }
}
