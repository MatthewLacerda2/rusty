use rusty_components::ColliderComponent;

use crate::{Changes, World};

fn box_collider() -> ColliderComponent {
    ColliderComponent::from_mesh_bounds(false, glam::Vec3::ZERO, glam::Vec3::ONE)
}

#[test]
fn an_adopted_world_reads_as_replaced_and_its_next_edits_as_edits() {
    let mut live = World::new();
    let mut staged = World::new();
    for w in [&mut live, &mut staged] {
        let wall = w.spawn("wall".into());
        w.set_static(wall, true);
        w.set_collider(wall, Some(box_collider()));
    }
    staged.spawn("lamp".into());
    let mut colliders = live.change_cursor::<ColliderComponent>();
    let mut geometry = live.static_geometry();
    geometry.changed(&live);
    live.changes(&mut colliders);
    let (writes, statics) = (live.writes(), live.static_revision());

    let left = live.adopt(staged);
    assert_eq!((left.len(), live.len()), (1, 2));
    assert_eq!(live.find_by_name("lamp"), Some(2));
    assert_eq!(
        live.spawn("next".into()),
        3,
        "ids go on past the staged ones"
    );
    assert!(live.writes() != writes && live.static_revision() != statics);
    assert!(geometry.changed(&live));
    assert_eq!(live.changes(&mut colliders), Changes::Rebuild);

    live.set_collider(2, Some(box_collider()));
    assert_eq!(live.changes(&mut colliders), Changes::Ids(vec![2]));
}

#[test]
fn a_tick_s_counts_go_on_into_an_adopted_world_until_the_next_tick_starts() {
    let mut live = World::new();
    live.count_tick_work(|w| w.poses_sampled += 2);
    live.adopt(World::new());
    assert_eq!(
        live.tick_work().poses_sampled,
        2,
        "a load mid-tick keeps them"
    );
    live.start_tick_work();
    assert_eq!(live.tick_work(), Default::default());
}
