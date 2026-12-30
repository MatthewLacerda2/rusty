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

fn list(words: &[u32], p: Vec3) -> Vec<u32> {
    list_of(words, p, LAMPS)
}

/// Words of `Cells` before its runtime array.
const HEAD: usize = 4 * LEVELS + 4;
/// `lamps.wgsl`'s.
const LAMPS: usize = 0;
const GLOWS: usize = 1;

/// As `list_at` reads it.
fn list_of(words: &[u32], p: Vec3, kind: usize) -> Vec<u32> {
    let inside = |cell: IVec3| cell.min_element() >= 0 && cell.max_element() < ACROSS;
    let cells = (0..LEVELS).map(|l| (l, (p / size(CELL, l)).floor().as_ivec3() + ACROSS / 2));
    let (level, cell) = cells.into_iter().find(|c| inside(c.1)).expect("listed");
    let at = ((cell.z * ACROSS + cell.y) * ACROSS + cell.x) as usize;
    let at = at + level * (ACROSS * ACROSS * ACROSS) as usize;
    let at = words[4 * LEVELS + 1] as usize + 2 * at + kind;
    let lists = &words[HEAD..];
    lists[lists[at] as usize..lists[at + 1] as usize].to_vec()
}

const CORNERS: [IVec3; LEVELS] = [IVec3::splat(-ACROSS / 2); LEVELS];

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
    let words = cells(&lamps, CORNERS, CELL);
    assert_eq!(list(&words, Vec3::splat(1.0)), [0, 1]);
    assert_eq!(list(&words, Vec3::new(9.0, 1.0, 1.0)), [0, 1]);
    // Within the box about its range, not the range.
    assert!(list(&words, Vec3::splat(-1.0)).is_empty());
    let none = cells(&[], CORNERS, CELL);
    assert!(list(&none, Vec3::splat(63.0)).is_empty());
}

#[test]
fn a_far_lamp_is_listed_by_the_wider_cells_as_far_as_the_patches_reach() {
    let words = cells(&[lamp(Vec3::new(100.0, 4.0, 4.0), 5.0, 1.0)], CORNERS, CELL);
    assert_eq!(list(&words, Vec3::new(98.0, 1.0, 1.0)), [0]);
    assert!(list(&words, Vec3::new(127.0, 1.0, 1.0)).is_empty());
    assert!(list(&words, Vec3::new(-98.0, 1.0, 1.0)).is_empty());
}

/// So what a hit reads has an end, whatever a room holds.
#[test]
fn a_cell_of_a_hundred_lamps_and_glows_lists_the_brightest_of_each_apart() {
    let lamps: Vec<_> = (0..200)
        .map(|i| {
            let mut lamp = lamp(Vec3::splat(4.0), 3.0, 1.0 + (i / 2) as f32);
            lamp.radius = (i % 2) as f32;
            lamp
        })
        .collect();
    let words = cells(&lamps, CORNERS, CELL);
    for kind in [LAMPS, GLOWS] {
        let listed = list_of(&words, Vec3::splat(4.0), kind);
        assert_eq!(listed.len(), LISTED);
        assert!(listed.iter().all(|&i| i >= 200 - 2 * LISTED as u32));
        assert!(listed.iter().all(|&i| i as usize % 2 == kind), "{kind}");
    }
}

#[test]
fn a_walk_reads_a_lamps_range_and_a_glows_radius_beside_its_place() {
    let glow = Lamp {
        radius: 0.5,
        ..lamp(Vec3::new(4.0, 5.0, 6.0), 7.0, 1.0)
    };
    let words = cells(&[lamp(Vec3::ONE, 3.0, 1.0), glow], CORNERS, CELL);
    let spheres: Vec<f32> = words[HEAD..HEAD + 8]
        .iter()
        .map(|&w| f32::from_bits(w))
        .collect();
    assert_eq!(spheres, [1.0, 1.0, 1.0, 3.0, 4.0, 5.0, 6.0, 0.5]);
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
    let listed = list_of(&cells(&glows, CORNERS, CELL), Vec3::splat(4.0), GLOWS);
    assert_eq!((listed.len(), listed[0]), (LISTED, 40));
}

#[test]
fn a_lamp_of_no_place_or_no_end_lists_without_harm() {
    let lamps = [
        lamp(Vec3::splat(f32::NAN), 3.0, 1.0),
        lamp(Vec3::ZERO, f32::INFINITY, 1.0),
        lamp(Vec3::splat(1e30), 3.0, 1.0),
    ];
    let words = cells(&lamps, CORNERS, CELL);
    let listed = list(&words, Vec3::splat(-60.0));
    assert!(listed.iter().all(|&i| i == 1), "{listed:?}");
}

#[test]
fn patches_that_reach_farther_find_the_lamps_out_there() {
    let far = |reach| {
        let cell = fitted(reach);
        let words = |lamps: &[Lamp]| cells(lamps, CORNERS, cell);
        let found = words(&[lamp(Vec3::new(300.0, 4.0, 4.0), 5.0, 1.0)]);
        assert_eq!(f32::from_bits(found[4 * LEVELS]), cell);
        let lists = |w: &[u32]| w.len() - w[4 * LEVELS + 1] as usize;
        lists(&found) > lists(&words(&[]))
    };
    assert_eq!([16.0, 128.0, 512.0].map(fitted), [CELL, CELL, 4.0 * CELL]);
    assert!(far(512.0) && !far(128.0));
}
