//! What an atlas texel shows.

use rusty_asset::lightmap_page::bc6h_texels;
use rusty_asset::texture_import::bc7_srgb_texels;
use rusty_components::MaterialAsset;
use rusty_scene::create::{create_entity, default_light};

use super::looks::{near, share};
use super::*;

pub(super) const RED: [f32; 3] = [0.8, 0.05, 0.05];
pub(super) const GREEN: [f32; 3] = [0.05, 0.6, 0.05];

pub(super) fn two_boxes() -> Scene {
    let mut scene = Scene::new();
    coloured(&mut scene, Vec3::ZERO, Vec3::splat(4.0), RED);
    let (min, max) = (Vec3::new(8.0, 0.0, 0.0), Vec3::new(12.0, 4.0, 4.0));
    coloured(&mut scene, min, max, GREEN);
    scene
}

#[test]
fn two_boxes_bake_to_their_own_colours_whatever_the_light() {
    let mut scene = two_boxes();
    let dark = bake(&read(&scene), 1.0);
    for (x, colour) in [(2.0, RED), (10.0, GREEN)] {
        for y in [0.1, 2.0, 3.9] {
            near(dark.at(Vec3::new(x, y, 4.0), Vec3::Z)[0], colour);
        }
        near(dark.at(Vec3::new(x, 4.0, 2.0), Vec3::Y)[0], colour);
    }
    assert_eq!(dark.atlas.emission, None);
    let sun = create_entity(&mut scene, "Sun", None);
    scene.world.set_light(sun, Some(default_light()));
    assert!(bake(&read(&scene), 1.0).atlas == dark.atlas);
}

#[test]
fn no_level_reads_the_background() {
    let mut scene = Scene::new();
    let id = coloured(&mut scene, Vec3::ZERO, Vec3::splat(4.0), RED);
    let mut material = scene.materials[&format!("m{id}")].clone();
    material.emissive = [3.0, 2.0, 1.0];
    paint(&mut scene, id, material);
    let atlas = bake(&read(&scene), 1.0).atlas;
    let emission = atlas.emission.expect("it glows");
    assert_eq!((atlas.base.len(), emission.len()), (6, 6));
    for (l, (base, emission)) in atlas.base.iter().zip(&emission).enumerate() {
        let edge = atlas.edge >> l;
        for texel in bc7_srgb_texels(edge, base) {
            near(texel, RED);
        }
        for texel in bc6h_texels(edge, emission) {
            near(texel, [3.0, 2.0, 1.0]);
        }
    }
}

/// A texel is 0.2 m here, the lamp's face 0.05 m.
#[test]
fn a_lamp_glows_above_one_and_a_small_one_by_its_share() {
    let glow = MaterialAsset {
        emissive: [40.0, 20.0, 10.0],
        ..Default::default()
    };
    for (size, least) in [(2.0, 38.0), (0.05, 1.0)] {
        let mut scene = two_boxes();
        let at = Vec3::new(1.0, 1.0, 4.0);
        let lamp = block(&mut scene, "Lamp", at, at + Vec3::new(size, size, 0.01));
        paint(&mut scene, lamp, glow.clone());
        let looks = bake(&read(&scene), 0.7);
        let emission = looks.atlas.emission.expect("it glows");
        let texels = bc6h_texels(looks.atlas.edge, &emission[0]);
        let peak = texels.iter().fold(0.0f32, |m, t| m.max(t.x));
        assert!(peak >= least && peak <= 41.0, "{size}: {peak}");
    }
}

#[test]
fn a_box_around_two_shows_each_where_it_stands() {
    let mut scene = two_boxes();
    let (min, max) = (Vec3::new(4.0, 0.0, 0.0), Vec3::new(8.0, 1.0, 4.0));
    coloured(&mut scene, min, max, [0.1, 0.1, 0.9]);
    let looks = bake(&read(&scene), 0.0);
    assert_eq!(triangles(&looks.geometry), 12);
    for (x, colour) in [(2.0, RED), (6.0, [0.1, 0.1, 0.9]), (10.0, GREEN)] {
        let roof = looks.at(Vec3::new(x, 4.0, 2.0), Vec3::Y);
        near(roof[0], colour);
        near(looks.at(Vec3::new(x, 0.5, 4.0), Vec3::Z)[0], colour);
    }
    // Over the low one there is nothing behind the front: the nearest wall.
    near(looks.at(Vec3::new(4.8, 3.0, 4.0), Vec3::Z)[0], RED);
    near(looks.at(Vec3::new(7.2, 3.0, 4.0), Vec3::Z)[0], GREEN);
}

#[test]
fn the_same_piece_gives_the_same_atlas_on_any_thread_count() {
    let piece = read(&street(6));
    let settings = share(0.02);
    let g = geometry(&piece, &settings).expect("a stand-in");
    let on = |threads| atlas(&piece, &g, &settings, threads, &BakeProgress::default());
    let one = on(1);
    assert!(one.is_some() && on(3) == one && on(8) == one);
    let cancelled = BakeProgress::default();
    cancelled.cancel();
    assert_eq!(atlas(&piece, &g, &settings, 2, &cancelled), None);
}
