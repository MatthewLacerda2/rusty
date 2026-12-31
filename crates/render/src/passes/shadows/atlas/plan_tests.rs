use glam::{Vec3, Vec4};

use super::fit::AtlasSize;
use super::fit::Want;
use super::persist_tests::SIDE;
use super::plan::{plan, AtlasPlan, MAX_TILE, MIN_TILE};
use super::view::{Frame, Reach};
use super::CaptureTiles;
use crate::clusters::LocalLight;
use rusty_components::LightComponent;
use rusty_scene::{Camera, LightType};

fn camera() -> Camera {
    Camera::new(Vec3::ZERO, -90.0, 0.0)
}

fn light(kind: LightType, at: Vec3, intensity: f32) -> LocalLight {
    let light = LightComponent {
        light_type: kind,
        intensity,
        range: 4.0,
        inner_cone: 20.0,
        outer_cone: 30.0,
        cast_shadows: true,
        mode: rusty_components::LightMode::Mixed,
        ..rusty_scene::create::default_light()
    };
    LocalLight::new(at, Vec3::NEG_Z, &light).expect("a local light")
}

fn plan_for(lights: &[(LocalLight, bool)]) -> AtlasPlan {
    plan(&Frame {
        lights,
        ids: &[],
        view_proj: camera().build_view_projection(16.0 / 9.0),
        eye: Vec3::ZERO,
        size: AtlasSize::of_side(SIDE),
        reach: Reach::ENDLESS,
    })
}

#[test]
fn only_casting_lights_in_view_get_tiles() {
    let ahead = Vec3::new(0.0, 0.0, -6.0);
    let behind = Vec3::new(0.0, 0.0, 30.0);
    let lights = [
        (light(LightType::Spotlight, ahead, 1.0), true),
        (light(LightType::Point, ahead, 1.0), true),
        (light(LightType::Point, ahead, 1.0), false),
        (light(LightType::Point, behind, 1.0), true),
    ];
    let p = plan_for(&lights);
    let owners: Vec<usize> = p.shadows.iter().map(|s| s.0).collect();
    assert_eq!(owners.len(), 2, "{owners:?}");
    assert!(owners.contains(&0) && owners.contains(&1));
    assert_eq!(p.tiles.len(), 1 + 6, "a spotlight's tile and a point's six");
    assert_eq!(p.dropped, 0, "out of view or not casting is not dropped");
}

#[test]
fn every_casting_lamp_in_reach_wants_its_tiles_in_view_or_not() {
    let at = |z| light(LightType::Point, Vec3::new(0.0, 0.0, z), 1.0);
    let spot = light(LightType::Spotlight, Vec3::new(0.0, 0.0, -3.0), 1.0);
    let lights = [
        (spot, true),
        (at(3.0), true),
        (at(-3.0), false),
        (at(-16.0), true),
        (at(-60.0), true),
    ];
    let reach = Reach::of(50.0);
    let frame = Frame {
        lights: &lights,
        ids: &[0, 1, 2, 3, 4],
        view_proj: camera().build_view_projection(16.0 / 9.0),
        eye: Vec3::ZERO,
        size: AtlasSize::LEAST,
        reach,
    };
    let wanted = Want::of(&frame, None, &CaptureTiles::default());
    // The near spot and the point behind at the largest size, the far point at the smallest.
    let cells = |size: u32| u64::from(size / MIN_TILE).pow(2);
    let now = 7 * cells(MAX_TILE) + 6 * cells(MIN_TILE);
    assert_eq!(wanted, Want { now, kept: now });
}

#[test]
fn tiles_stay_inside_the_atlas_and_never_overlap() {
    let lights: Vec<_> = (0..12)
        .map(|i| {
            (
                light(LightType::Point, Vec3::new(i as f32 - 6.0, 0.0, -8.0), 1.0),
                true,
            )
        })
        .collect();
    let p = plan_for(&lights);
    assert!(!p.tiles.is_empty());
    let rect = |t: &super::Tile| (t.origin[0], t.origin[1], t.size);
    for (i, a) in p.tiles.iter().enumerate() {
        let (x, y, s) = rect(a);
        assert!(s.is_power_of_two() && (MIN_TILE..=MAX_TILE).contains(&s));
        assert!(x + s <= SIDE && y + s <= SIDE, "tile {i} spills out");
        for b in &p.tiles[i + 1..] {
            let (bx, by, bs) = rect(b);
            let apart = x + s <= bx || bx + bs <= x || y + s <= by || by + bs <= y;
            assert!(apart, "tiles {:?} and {:?} overlap", rect(a), rect(b));
        }
    }
    assert!(p.texels() <= u64::from(SIDE).pow(2));
}

#[test]
fn the_least_important_lights_are_dropped_and_counted() {
    let lights: Vec<_> = (0..60)
        .map(|i| {
            let at = Vec3::new((i % 10) as f32 - 5.0, (i / 10) as f32 - 3.0, -40.0);
            (light(LightType::Point, at, 1.0 + i as f32), true)
        })
        .collect();
    let p = plan_for(&lights);
    assert!(p.dropped > 0, "{} shadowed", p.shadows.len());
    assert_eq!(p.shadows.len() as u32 + p.dropped, 60);
    let kept_min = p.shadows.iter().map(|s| s.0).min().unwrap();
    assert_eq!(kept_min, p.dropped as usize, "the dimmest were dropped");
}

#[test]
fn a_near_light_gets_a_bigger_tile_than_a_far_one() {
    let near = (
        light(LightType::Spotlight, Vec3::new(0.0, 0.0, -2.0), 1.0),
        true,
    );
    let far = (
        light(LightType::Spotlight, Vec3::new(0.0, 0.0, -60.0), 1.0),
        true,
    );
    let p = plan_for(&[far, near]);
    let size_of = |owner| {
        let (_, tile) = p.shadows.iter().find(|s| s.0 == owner).unwrap();
        p.tiles[*tile as usize].size
    };
    assert_eq!(size_of(1), MAX_TILE);
    assert_eq!(size_of(0), MIN_TILE);
}

#[test]
fn a_point_lights_faces_each_see_their_own_axis() {
    let at = Vec3::new(1.0, 2.0, -5.0);
    let p = plan_for(&[(light(LightType::Point, at, 1.0), true)]);
    let axes = [
        Vec3::X,
        Vec3::NEG_X,
        Vec3::Y,
        Vec3::NEG_Y,
        Vec3::Z,
        Vec3::NEG_Z,
    ];
    for (face, axis) in axes.iter().enumerate() {
        let clip = p.tiles[face].view_proj * (at + *axis * 2.0).extend(1.0);
        let ndc = clip / clip.w;
        let centred = ndc.truncate().truncate().length() < 1e-4;
        assert!(
            centred && ndc.z > 0.0 && ndc.z < 1.0,
            "face {face}: {ndc:?}"
        );
    }
    let spot = light(LightType::Spotlight, at, 1.0);
    let p = plan_for(&[(spot, true)]);
    let clip = p.tiles[0].view_proj * Vec4::from((at + Vec3::NEG_Z, 1.0));
    assert!((clip / clip.w).truncate().truncate().length() < 1e-4);
}
