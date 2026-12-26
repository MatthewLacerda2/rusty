use std::mem::{offset_of, size_of};

use super::*;
use crate::gpu::uniform_layout_tests::{assert_members, wgsl_struct_in};
use rusty_components::LightComponent;
use rusty_scene::create::default_light;

fn lamp(at: Vec3, range: f32, intensity: f32) -> Lamp {
    let light = LightComponent {
        light_type: rusty_scene::LightType::Point,
        range,
        intensity,
        ..default_light()
    };
    Lamp {
        light: LocalLight::new(at, Vec3::NEG_Z, &light).unwrap(),
        id: 1,
        casts: 1,
        radius: 0.0,
        spare: 0,
    }
}

/// As `list_at` reads it.
fn list(words: &[u32], corner: IVec3, p: Vec3) -> Vec<u32> {
    let cell = (p / CELL).floor().as_ivec3() - corner;
    let at = ((cell.z * ACROSS + cell.y) * ACROSS + cell.x) as usize;
    let lists = &words[5..];
    lists[lists[at] as usize..lists[at + 1] as usize].to_vec()
}

const CORNER: IVec3 = IVec3::splat(-ACROSS / 2);

#[test]
fn a_lamp_matches_the_shaders() {
    let probe = "#import surface_cache::lamps::{lamps, Lamp}\n\
        @fragment fn fs_main() -> @location(0) vec4<f32> { return vec4<f32>(lamps[0].radius); }\n";
    let pairs = [
        ("light", offset_of!(Lamp, light)),
        ("id", offset_of!(Lamp, id)),
        ("casts", offset_of!(Lamp, casts)),
        ("radius", offset_of!(Lamp, radius)),
        ("spare", offset_of!(Lamp, spare)),
    ];
    let found = wgsl_struct_in(probe, "Lamp");
    assert_members(found, "Lamp", &pairs, size_of::<Lamp>());
}

#[test]
fn a_cell_lists_the_lamps_that_reach_it_and_no_other() {
    let lamps = [
        lamp(Vec3::new(4.0, 4.0, 4.0), 5.0, 1.0),
        lamp(Vec3::new(7.0, 4.0, 4.0), 3.0, 1.0),
        lamp(Vec3::new(500.0, 4.0, 4.0), 3.0, 1.0),
    ];
    let words = cells(&lamps, CORNER);
    assert_eq!(list(&words, CORNER, Vec3::splat(1.0)), [0, 1]);
    assert_eq!(list(&words, CORNER, Vec3::new(9.0, 1.0, 1.0)), [0, 1]);
    // Within the box about its range, not the range.
    assert!(list(&words, CORNER, Vec3::splat(-1.0)).is_empty());
    let none = cells(&[], CORNER);
    assert!(list(&none, CORNER, Vec3::splat(63.0)).is_empty());
}

/// So what a hit reads has an end, whatever a room holds.
#[test]
fn a_cell_of_a_hundred_lamps_and_glows_lists_the_brightest_of_each() {
    let lamps: Vec<_> = (0..200)
        .map(|i| {
            let mut lamp = lamp(Vec3::splat(4.0), 3.0, 1.0 + (i / 2) as f32);
            lamp.radius = (i % 2) as f32;
            lamp
        })
        .collect();
    let listed = list(&cells(&lamps, CORNER), CORNER, Vec3::splat(4.0));
    assert_eq!(listed.len(), 2 * LISTED);
    assert!(listed.iter().all(|&i| i >= 200 - 2 * LISTED as u32));
}

/// Forty of radius 0.02 against a sign's 0.9, of half their glow.
#[test]
fn a_cell_ranks_its_glows_by_size_too() {
    let glows: Vec<_> = (0..41)
        .map(|i| {
            let (radius, bright) = if i == 40 { (0.9, 5.0) } else { (0.02, 10.0) };
            Lamp {
                radius,
                ..lamp(Vec3::splat(4.0), 3.0, bright)
            }
        })
        .collect();
    let listed = list(&cells(&glows, CORNER), CORNER, Vec3::splat(4.0));
    assert_eq!((listed.len(), listed[0]), (LISTED, 40));
}

#[test]
fn a_lamp_of_no_place_or_no_end_lists_without_harm() {
    let lamps = [
        lamp(Vec3::splat(f32::NAN), 3.0, 1.0),
        lamp(Vec3::ZERO, f32::INFINITY, 1.0),
        lamp(Vec3::splat(1e30), 3.0, 1.0),
    ];
    let words = cells(&lamps, CORNER);
    let listed = list(&words, CORNER, Vec3::splat(-60.0));
    assert!(listed.iter().all(|&i| i == 1), "{listed:?}");
}
