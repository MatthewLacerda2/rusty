use glam::{Vec2, Vec3};

use super::shapes::{cube, seamed_plane, sphere, Shape};
use super::{levelled, levels};
use crate::mesh_data::SubMesh;
use crate::mesh_lods::{deviation, source::Source};

/// A flat square metre whose normals lean by up to `lean`, in two waves across.
fn pane(lean: f32) -> SubMesh {
    let point = |p: Vec2| {
        let wave = (p.x * 2.0 * std::f32::consts::TAU).sin() * lean;
        let at = Vec3::new(p.x, 0.0, 1.0 - p.y);
        (at, Vec3::new(wave, 1.0, 0.0).normalize(), p)
    };
    Shape::default().grid((32, 32), point).sub_mesh()
}

fn turns(sub: SubMesh) -> Vec<f32> {
    let sub = levelled(sub);
    let turns: Vec<f32> = levels(&sub).iter().map(|l| l.turn).collect();
    assert!(turns.len() >= 4 && turns.is_sorted(), "{turns:?}");
    turns
}

#[test]
fn a_level_says_the_most_any_normal_turns_on_it() {
    let sub = pane(0.1);
    let source = Source::of(&sub).unwrap();
    // The pane as two triangles, whose corners all face straight up.
    let whole = [0, 32, 33 * 33 - 1, 0, 33 * 33 - 1, 33 * 32];
    let (error, turn) = deviation::of(&source, source.indices, &whole, (0.0, 0.0));
    let leant = Vec3::new(0.1, 1.0, 0.0).normalize().distance(Vec3::Y);
    assert!(
        error < 1e-5 && (turn - leant).abs() < 1e-4,
        "{turn} of {leant}"
    );
    assert_eq!(
        deviation::of(&source, source.indices, &whole, (0.5, 1.5)),
        (0.5, 1.5)
    );
}

#[test]
fn a_flat_pane_whose_normals_wave_turns_them_though_its_error_is_0() {
    let waved = turns(pane(0.1));
    assert!(waved[waved.len() - 1] > 0.005, "{waved:?}");
    assert!(turns(pane(0.0)).iter().all(|&t| t < 1e-3));
}

/// A hard edge's two faces lie as near to a vertex on it: its own counts.
#[test]
fn flat_faces_turn_nothing_and_a_sphere_a_little() {
    for sub in [cube(), seamed_plane()] {
        assert!(turns(sub).iter().all(|&t| t < 1e-3));
    }
    let round = turns(sphere());
    assert!(round[0] > 1e-4 && round[0] < 0.1, "{round:?}");
}
