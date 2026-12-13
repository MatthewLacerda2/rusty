//! `World::writes` counts what an edit window weighs: each funnel write, a spawn and a despawn,
//! but not a Transform written back unmoved nor a derived column.

use super::World;

#[test]
fn a_write_a_spawn_and_a_despawn_each_count() {
    let mut world = World::new();
    let at = world.writes();
    let id = world.spawn("A".into());
    assert!(world.writes() > at, "a spawn");
    let at = world.writes();
    world.set_name(id, "B".into());
    assert!(world.writes() > at, "a rename");
    let at = world.writes();
    world.despawn(id);
    assert!(world.writes() > at, "a despawn");
}

#[test]
fn an_unmoved_transform_and_a_derived_column_count_nothing() {
    let mut world = World::new();
    let id = world.spawn("A".into());
    let at = world.writes();
    let position = world.transform(id).expect("live").position;
    world.transform_mut(id).expect("live").position = position;
    world.set_pose_palette(id, &[]);
    assert_eq!(world.writes(), at);
    world.transform_mut(id).expect("live").position.x += 1.0;
    assert!(world.writes() > at, "a moved Transform");
}
