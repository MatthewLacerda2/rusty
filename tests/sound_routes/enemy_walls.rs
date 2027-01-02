//! What the wall between is made of, to a perceiver that hears by `"Paths"`.

use super::enemies::{level, set_door, shot};
use super::{play, step};

#[test]
fn a_shut_room_is_heard_through_glass_and_not_through_concrete() {
    let mut s = play(&level(), "enemy_glass");
    step(&mut s, 1);
    set_door(&s, false);
    let wall = |blocking: f32| {
        format!(
            "local _, wall = Physics.Raycast(4, 1.5, 5, 1, 0, 0, nil, nil, 2)
             Physics.SetPhysicsMaterial(wall, 0.5, 0, nil, nil, 0.1, {blocking})"
        )
    };
    assert_eq!(shot(&mut s), "nothing");
    s.eval(&wall(0.25)).unwrap();
    assert_eq!(
        shot(&mut s),
        "0 by no door",
        "half a metre: 8 m sound as 12"
    );
    s.eval(&wall(1.0)).unwrap();
    assert_eq!(shot(&mut s), "nothing");
}
