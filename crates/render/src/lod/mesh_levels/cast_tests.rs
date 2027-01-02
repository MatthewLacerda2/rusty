use super::tests::{mesh, seen, BOX};
use super::{CastLevels, KeptLevels, LevelEye};

const LOOK: (Option<super::Aabb>, super::Look) = (Some(BOX), (1.0, 0.0));

fn cast(eyes: &[(LevelEye, Option<&KeptLevels>)]) -> usize {
    CastLevels::new(eyes.iter().copied()).of((7, 3), &mesh(), LOOK)
}

#[test]
fn a_shadow_casts_the_finest_level_any_camera_takes() {
    let [near, far, off] =
        [(1.1, 1.0), (4.1, 1.0), (0.1, 0.0)].map(|(z, at)| (seen(1.0 + z, at), None));
    assert_eq!([cast(&[near]), cast(&[far])], [1, 3]);
    assert_eq!([cast(&[near, far]), cast(&[far, near])], [1, 1]);
    assert_eq!([cast(&[]), cast(&[off])], [0, 0]);
    let unbounded = CastLevels::new([far].into_iter());
    assert_eq!(unbounded.of((7, 3), &mesh(), (None, (1.0, 0.0))), 0);
}

#[test]
fn a_shadow_leans_to_the_level_its_camera_last_drew() {
    let mut kept = KeptLevels::default();
    kept.set(7, 3, 2);
    let eye = seen(1.0 + 1.9, 1.0);
    assert_eq!([cast(&[(eye, Some(&kept))]), cast(&[(eye, None)])], [2, 1]);
}

#[test]
fn runs_joined_for_a_shadow_join_at_each_level() {
    let m = mesh();
    let whole = |level| m.run(level, (0..1200).into()).range();
    assert_eq!(
        [0, 1, 2, 3].map(whole),
        [0..1200, 1200..1800, 1800..2100, 2100..2250]
    );
    assert_eq!(m.run(1, (300..1200).into()).range(), 300..1200, "no run's");
}
