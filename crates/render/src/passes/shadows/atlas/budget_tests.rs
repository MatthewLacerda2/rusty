use glam::Vec3;

use super::fit::AtlasSize;
use super::persist_tests::{light, step, SIDE};
use super::plan::{plan, AtlasPlan, MAX_TILE, MIN_TILE};
use super::slots::ShadowSlots;
use super::view::{Frame, Reach};
use crate::clusters::{shadow_requests, ClusterGrid, LocalLight, MAX_VISIBLE_LIGHTS};
use rusty_components::LightComponent;
use rusty_scene::{Camera, LightType};

const ASPECT: f32 = 16.0 / 9.0;
const OVER: usize = 16;

fn point(i: usize, color: Vec3, intensity: f32) -> LocalLight {
    let at = Vec3::new((i % 10) as f32 - 4.5, (i / 10) as f32 * 0.5 - 2.0, -8.0);
    let light = LightComponent {
        color,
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

fn lights() -> Vec<(LocalLight, bool)> {
    let kept = (0..MAX_VISIBLE_LIGHTS).map(|i| (point(i, Vec3::ONE, 1.0), i != 0));
    let dark = Vec3::splat(0.01);
    let over =
        (MAX_VISIBLE_LIGHTS..MAX_VISIBLE_LIGHTS + OVER).map(|i| (point(i, dark, 20.0), true));
    kept.chain(over).collect()
}

fn plan_for(camera: &Camera, lights: &[(LocalLight, bool)]) -> AtlasPlan {
    plan(&Frame {
        lights,
        ids: &[],
        view_proj: camera.build_view_projection(ASPECT),
        eye: camera.position,
        size: AtlasSize::of_side(SIDE),
        reach: Reach::ENDLESS,
    })
}

fn owners(p: &AtlasPlan) -> Vec<usize> {
    p.shadows.iter().map(|s| s.0).collect()
}

#[test]
fn lights_the_camera_drops_get_no_tiles() {
    let camera = Camera::new(Vec3::ZERO, -90.0, 0.0);
    let all = lights();
    let unbudgeted = owners(&plan_for(&camera, &all));
    assert!(
        unbudgeted.iter().any(|&i| i >= MAX_VISIBLE_LIGHTS),
        "the dropped lights must outrank the kept ones by atlas importance: {unbudgeted:?}"
    );
    let requests = shadow_requests(&ClusterGrid::new(&camera, ASPECT), &all);
    let p = plan_for(&camera, &requests);
    let got = owners(&p);
    assert!(!got.is_empty());
    assert!(got.iter().all(|&i| i < MAX_VISIBLE_LIGHTS), "{got:?}");
    assert!(
        !got.contains(&0),
        "a kept light that casts no shadow stays unshadowed"
    );
    assert!(p.dropped > 0, "the atlas fills up with kept lights alone");
    let shaded_casters = MAX_VISIBLE_LIGHTS as u32 - 1;
    assert_eq!(
        p.shadows.len() as u32 + p.dropped,
        shaded_casters,
        "every shaded caster is tiled or counted dropped; unshaded ones are neither"
    );
}

#[test]
fn requests_keep_the_lights_and_their_order() {
    let camera = Camera::new(Vec3::ZERO, -90.0, 0.0);
    let all = lights();
    let requests = shadow_requests(&ClusterGrid::new(&camera, ASPECT), &all);
    assert_eq!(requests.len(), all.len());
    for (i, ((got, wants), (light, asks))) in requests.iter().zip(&all).enumerate() {
        assert_eq!(got.position, light.position, "light {i}");
        assert_eq!(*wants, *asks && i < MAX_VISIBLE_LIGHTS, "light {i}");
    }
}

/// 16 bright spots, then 34 point lights, each wanting the largest tile from `Vec3::ZERO`.
pub(super) fn hall() -> Vec<LocalLight> {
    let lamp = |i: usize| {
        let at = Vec3::new((i % 10) as f32 * 0.2 - 0.9, (i / 10) as f32 * 0.2, -2.0);
        let (kind, power) = match i {
            0..16 => (LightType::Spotlight, 100.0),
            _ => (LightType::Point, 2.0),
        };
        light(kind, at, power - i as f32 * 0.01)
    };
    (0..50).map(lamp).collect()
}

#[test]
fn bright_spots_leave_every_point_light_its_shadow() {
    let (lights, ids) = (hall(), Vec::from_iter(0..50));
    let mut slots = ShadowSlots::default();
    let first = step(&mut slots, &lights, &ids, Vec3::ZERO);
    assert_eq!((first.dropped, first.shadows.len()), (0, 50));
    let size = |s: &(usize, u32)| first.tiles[s.1 as usize].size;
    let sizes: Vec<u32> = first.shadows.iter().map(size).collect();
    assert_eq!(sizes[0], MAX_TILE, "room left goes to the most important");
    assert!(sizes.is_sorted_by(|a, b| a >= b), "{sizes:?}");
    assert!(sizes[16..].iter().all(|&s| s == MIN_TILE), "{sizes:?}");
    for frame in 0..50 {
        let plan = step(&mut slots, &lights, &ids, Vec3::ZERO);
        assert_eq!(plan.tiles, first.tiles, "still, frame {frame}");
    }
}
