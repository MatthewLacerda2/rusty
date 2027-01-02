use super::tests::{held, mesh, seen, BOX};
use super::{CastLevels, KeptLevels, LevelEye};

const LOOK: (Option<super::Aabb>, super::Look) = (Some(BOX), (1.0, 0.0));

fn cast(eyes: &[(LevelEye, Option<&KeptLevels>)]) -> usize {
    CastLevels::new(eyes.iter().copied()).of((7, 3), &held(-1, 1.0), LOOK)
}

#[test]
fn a_shadow_casts_the_finest_level_any_camera_takes() {
    let [near, far, off] =
        [(1.1, 1.0), (4.1, 1.0), (0.1, 0.0)].map(|(z, at)| (seen(1.0 + z, at), None));
    assert_eq!([cast(&[near]), cast(&[far])], [1, 3]);
    assert_eq!([cast(&[near, far]), cast(&[far, near])], [1, 1]);
    assert_eq!([cast(&[]), cast(&[off])], [0, 0]);
    let unbounded = CastLevels::new([far].into_iter());
    assert_eq!(unbounded.of((7, 3), &held(-1, 1.0), (None, (1.0, 0.0))), 0);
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

#[test]
fn an_object_is_held_to_its_level_and_biased() {
    let level = |metres: f32, threshold, (force, bias)| {
        seen(1.0 + metres, threshold).level(&held(force, bias), LOOK, 0)
    };
    assert_eq!(
        [0, 1, 3, 9].map(|f| level(2.1, 1.0, (f, 1.0))),
        [0, 1, 3, 3]
    );
    assert_eq!(
        level(-0.5, 0.0, (2, 1.0)),
        2,
        "threshold off, inside its bounds"
    );
    let biased = [0.0, 0.4, 0.9, 1.0, 2.0].map(|bias| level(2.1, 1.0, (-1, bias)));
    assert_eq!(biased, [0, 0, 1, 2, 3]);
    let eye = seen(3.1, 1.0);
    let shadow = CastLevels::new([(eye, None)].into_iter());
    assert_eq!(
        shadow.of((7, 3), &held(3, 1.0), (None, (1.0, 0.0))),
        3,
        "no bounds"
    );
    assert_eq!(
        CastLevels::default().of((7, 3), &held(3, 1.0), LOOK),
        0,
        "a capture"
    );
}
