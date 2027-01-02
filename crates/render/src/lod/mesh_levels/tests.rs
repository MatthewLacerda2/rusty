use glam::Vec3;

use super::{KeptLevels, LevelEye, LevelPick, MeshLevels, ObjectLevels, ViewLevels};
use rusty_asset::mesh_lods::{MeshLod, MeshLods};
use rusty_components::Projection;
use rusty_scene::{Camera, Scene};

pub(super) const BOX: (Vec3, Vec3) = (Vec3::splat(-1.0), Vec3::ONE);

fn lod(count: u32, runs: &[std::ops::Range<u32>], error: f32) -> MeshLod {
    MeshLod {
        indices: vec![0; count as usize],
        runs: runs.to_vec(),
        error,
        turn: error,
    }
}

/// Errors of 1, 2 and 4 cm, two runs, the last level with nothing of the second.
pub(super) fn mesh() -> MeshLevels {
    let levels = vec![
        lod(600, &[0..300, 300..600], 0.01),
        lod(300, &[0..150, 150..300], 0.02),
        lod(150, &[0..150, 150..150], 0.04),
    ];
    MeshLevels::of(
        &MeshLods { levels },
        [0..900, 900..1200].into_iter(),
        (1200, 0.0),
    )
}

/// [`mesh`], on an object held to `force` and biased.
pub(super) fn held(force: i32, bias: f32) -> ObjectLevels {
    let mut said = rusty_components::MeshComponent::new("Asset", Vec::new(), Vec::new());
    (said.force_mesh_lod, said.mesh_lod_bias) = (force, bias);
    ObjectLevels::of(mesh().into(), &said)
}

/// 100 pixels a metre at 1 m.
pub(super) fn seen(z: f32, threshold: f32) -> LevelEye {
    let mut cam = Camera::new(Vec3::Z * z, -90.0, 0.0);
    cam.fov = 90.0;
    LevelEye::new(&cam, 200, threshold)
}

#[test]
fn a_level_is_a_range_past_the_full_mesh() {
    let m = mesh();
    let runs = |level| {
        [0..900, 900..1200].map(|full: std::ops::Range<u32>| m.run(level, full.into()).range())
    };
    assert_eq!(runs(0), [0..900, 900..1200]);
    assert_eq!(runs(1), [1200..1500, 1500..1800]);
    assert_eq!(runs(2), [1800..1950, 1950..2100]);
    assert_eq!(runs(3), [2100..2250, 2250..2250]);
    assert_eq!(
        m.run(2, (0..30).into()).range(),
        0..30,
        "no run of the import's"
    );
}

#[test]
fn the_coarsest_level_within_the_threshold_is_drawn() {
    let m = mesh();
    // From the box's near face: a centimetre is a pixel at 1 m.
    let at = |metres: f32, threshold| seen(1.0 + metres, threshold).pick(&m, (BOX, (1.0, 0.0)), 0);
    assert_eq!(
        [0.9, 1.1, 1.9, 2.1, 3.9, 4.1, 900.0].map(|d| at(d, 1.0)),
        [0, 1, 1, 2, 2, 3, 3]
    );
    assert_eq!([at(1.1, 2.0), at(1.1, 4.0), at(900.0, 0.0)], [2, 3, 0]);
    assert_eq!(
        seen(0.5, 64.0).pick(&m, (BOX, (1.0, 0.0)), 3),
        0,
        "inside its bounds"
    );
    assert_eq!(
        seen(5.1, 1.0).pick(&m, (BOX, (2.0, 0.0)), 0),
        2,
        "scaled by two"
    );
}

#[test]
fn no_number_draws_the_full_mesh() {
    let m = mesh();
    let odd = (Vec3::NAN, Vec3::NAN);
    assert_eq!(seen(50.0, 1.0).pick(&m, (odd, (1.0, 0.0)), 3), 0);
    assert_eq!(seen(f32::NAN, 1.0).pick(&m, (BOX, (1.0, 0.0)), 3), 0);
    assert_eq!(seen(50.0, 1.0).pick(&m, (BOX, (f32::NAN, 0.0)), 3), 0);
}

#[test]
fn without_perspective_the_cameras_height_decides() {
    let m = mesh();
    let pick = |z: f32, size| {
        let mut cam = Camera::new(Vec3::Z * z, -90.0, 0.0);
        cam.projection = Projection::Orthographic { size };
        LevelEye::new(&cam, 200, 1.0).pick(&m, (BOX, (1.0, 0.0)), 0)
    };
    assert_eq!([pick(3.0, 0.9), pick(3.0, 1.1), pick(3.0, 2.1)], [0, 1, 2]);
    assert_eq!(pick(300.0, 1.1), 1, "at any distance");
}

#[test]
fn a_coarser_level_is_left_only_past_a_quarter_more() {
    let m = mesh();
    let pick = |metres: f32, last| seen(1.0 + metres, 1.0).pick(&m, (BOX, (1.0, 0.0)), last);
    assert_eq!([pick(1.9, 2), pick(1.61, 2), pick(1.59, 2)], [2, 2, 1]);
    assert_eq!(pick(0.3, 3), 0, "a jump leaves every level it must");
    assert_eq!(pick(1.9, 0), 1, "the slack takes none early");
}

#[test]
fn a_flat_meshs_level_counts_its_edges() {
    let levels = vec![lod(300, &vec![0..300; 1], 0.0)];
    let flat = MeshLevels::of(&MeshLods { levels }, std::iter::once(0..900), (900, 10.0));
    // A hundred triangles over 10 m: edges of a metre, 5 cm of error.
    let at = |metres: f32| seen(1.0 + metres, 1.0).pick(&flat, (BOX, (1.0, 0.0)), 0);
    assert_eq!([at(4.9), at(5.1)], [0, 1]);
}

#[test]
fn a_level_is_kept_by_camera_and_object() {
    let m = held(-1, 1.0);
    let scene = Scene::new();
    let [main, map] = [(scene.id(), Some(1), 0), (scene.id(), Some(2), 1)];
    let mut view = ViewLevels::default();
    let mut frame = |camera, metres: f32, (id, slot)| {
        let mut pick = LevelPick::new(seen(1.0 + metres, 1.0), (camera, view.take(camera)));
        let level = pick.of((id, slot), &m, (Some(BOX), (1.0, 0.0)));
        view.keep(pick);
        view.begin();
        level
    };
    assert_eq!(frame(main, 2.1, (7, 3)), 2);
    assert_eq!(frame(main, 1.9, (7, 3)), 2, "held");
    assert_eq!(frame(main, 1.9, (8, 3)), 1, "its slot handed on");
    assert_eq!(frame(main, 2.1, (7, 3)), 2);
    assert_eq!(frame(map, 1.9, (7, 3)), 1, "another camera's own");
    assert_eq!(frame(main, 1.9, (7, 3)), 1, "not drawn last frame: dropped");
}

#[test]
fn a_full_mesh_keeps_nothing() {
    let mut kept = KeptLevels::default();
    kept.set(1, 50_000, 0);
    assert!(kept.of.is_empty());
    kept.set(1, 5, 2);
    assert_eq!((kept.get(1, 5), kept.get(1, 4), kept.get(1, 90)), (2, 0, 0));
}

/// Levels that turn 1, 2 and 4 hundredths.
#[test]
fn a_mirror_counts_what_its_normals_turn_at_any_distance() {
    let m = mesh();
    let at = |metres: f32, threshold, gloss| {
        seen(1.0 + metres, threshold).pick(&m, (BOX, (1.0, gloss)), 0)
    };
    // A hundredth moves what it shows by two pixels.
    assert_eq!(
        [
            at(900.0, 1.9, 1.0),
            at(900.0, 2.1, 1.0),
            at(900.0, 4.1, 1.0)
        ],
        [0, 1, 2]
    );
    assert_eq!([at(900.0, 1.0, 0.4), at(900.0, 1.0, 0.0)], [1, 3]);
    assert_eq!(at(2.1, 1.0, 0.1), 2, "near, its shape decides");
    let worn = |roughness| {
        let asset = rusty_components::MaterialAsset {
            roughness,
            ..Default::default()
        };
        crate::scene::Variant::Lit.record(Some(&asset))
    };
    let of = |records: &[crate::MaterialData]| super::gloss(records.iter());
    assert_eq!(
        [of(&[worn(0.0)]), of(&[worn(0.2)]), of(&[worn(0.9)])],
        [1.0, 0.0, 0.0]
    );
    assert_eq!(of(&[worn(0.9), worn(0.1)]), 0.5, "its smoothest slot");
}
