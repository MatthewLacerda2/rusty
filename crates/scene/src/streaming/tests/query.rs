use glam::Vec3;

use super::*;

#[test]
fn a_stacked_deck_and_street_are_told_apart_by_height() {
    let street = piece(
        "street.scene",
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(100.0, 10.0, 100.0),
    );
    let deck = piece(
        "deck.scene",
        Vec3::new(0.0, 10.0, 0.0),
        Vec3::new(100.0, 20.0, 100.0),
    );
    let m = manifest(vec![street, deck]);
    assert_eq!(
        m.pieces_within(Vec3::new(50.0, 5.0, 50.0), 0.0)
            .into_iter()
            .collect::<Vec<_>>(),
        [0]
    );
    assert_eq!(
        m.pieces_within(Vec3::new(50.0, 15.0, 50.0), 0.0)
            .into_iter()
            .collect::<Vec<_>>(),
        [1]
    );
    assert_eq!(
        m.pieces_within(Vec3::new(50.0, 15.0, 50.0), 5.0).len(),
        2,
        "5 m reaches the street below"
    );
    assert_eq!(m.pieces_within(Vec3::new(50.0, 30.0, 50.0), 9.9).len(), 0);
}

#[test]
fn distance_is_to_the_box_not_its_centre_and_a_bad_range_selects_nothing() {
    let m = manifest(vec![piece("a.scene", FLAT.0, FLAT.1)]);
    assert_eq!(
        m.pieces_within(Vec3::new(13.0, 14.0, 5.0), 5.0).len(),
        1,
        "3-4-5 from the corner"
    );
    assert!(m.pieces_within(Vec3::new(13.0, 14.0, 5.0), 4.9).is_empty());
    assert!(m.pieces_within(Vec3::splat(5.0), f32::NAN).is_empty());
    assert!(m.pieces_within(Vec3::splat(5.0), -1.0).is_empty());
}
