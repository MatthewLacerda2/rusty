//! A tile being built beside the ticks: when it lands, and what a change does to it.

use super::*;

/// Ticks from a tile's start to its landing.
const LANDS_AFTER: u32 = 16;

fn step_to_the_join(city: &City, pieces: usize) {
    while city.loaded().len() < pieces {
        city.step(1);
    }
}

#[test]
fn a_tile_lands_a_fixed_number_of_ticks_after_it_starts_and_the_next_a_tick_later() {
    let city = street("stream_nav_lands");
    stand(&city, 10.0);
    step_to_the_join(&city, 1);
    // One tick reads the piece, the next starts the first tile.
    let builds = || with_nav(&city, NavigationGraph::polygon_revision);
    let start = builds();
    let since = |ticks| {
        city.step(ticks);
        builds() - start
    };
    assert_eq!(since(2 + LANDS_AFTER - 1), 0, "none sooner");
    let each: Vec<u64> = (0..4).map(|_| since(1)).collect();
    assert_eq!(each, [1, 2, 3, 4]);
}

#[test]
fn a_change_the_links_of_a_tile_being_built_read_rebuilds_it_too() {
    let city = street_with("stream_nav_links", 2.0, |scene| {
        scene.nav_settings.jump_distance = 5.0;
        let kerb = add_box(
            scene,
            Vec3::new(57.0, 0.0, 12.0),
            Vec3::new(62.0, 3.0, 20.0),
        );
        scene.world.set_name(kerb, "Kerb".into());
    });
    stand(&city, 10.0);
    settle(&city);
    stand(&city, PIECE - 5.0);
    step_to_the_join(&city, 2);
    city.step(4);
    city.lua("Scene.DestroyEntity(Scene.FindEntityByName('Kerb'))");
    city.step(2);
    let across = with_nav(&city, |nav| nav.polygon_tiles().any(|(key, _)| key.0 == 2));
    assert!(
        across,
        "the tile past the gap, whose jumps land where the kerb stood"
    );
    settle(&city);
    assert!(with_nav(&city, |nav| nav.offmesh_links().count()) > 0);
    assert!(matches_a_full_bake(&city));
}

#[test]
fn a_change_a_script_makes_in_a_piece_lands_on_its_own_tick() {
    let city = street("stream_nav_script");
    stand(&city, 10.0);
    settle(&city);
    city.lua("Scene.DestroyEntity(Scene.FindEntityByName('Wall0_40_40'))");
    city.lua("Scene.DestroyEntity(Scene.FindEntityByName('Wall0_8_8'))");
    city.step(2);
    assert!(matches_a_full_bake(&city), "both tiles at once");
}

#[test]
fn a_change_in_a_tile_being_built_takes_it_over() {
    let city = street("stream_nav_over");
    stand(&city, 10.0);
    while city.loaded().is_empty() {
        city.step(1);
    }
    // The next tick reads the piece, the one after starts the source's tile and, at its tail,
    // takes the wall out of it.
    city.step(1);
    let before = with_nav(&city, |nav| nav.bake_generation);
    city.lua("Scene.DestroyEntity(Scene.FindEntityByName('Wall0_8_8'))");
    city.step(2);
    let told = with_nav(&city, |nav| {
        let (x, z) = nav.world_to_grid(Vec3::new(28.0, 0.0, 28.0));
        let changed = nav.changes_since(before).unwrap();
        changed.iter().any(|r| r.contains(x, z))
    });
    assert!(told, "the piece's floor came with the wall's change");
    assert!(with_nav(&city, tiles).len() < 4, "the rest still wait");
    settle(&city);
    assert!(matches_a_full_bake(&city));
}

#[test]
fn an_origin_shift_keeps_the_tiles_that_wait() {
    let city = street("stream_nav_shift");
    stand(&city, 10.0);
    while with_nav(&city, NavigationGraph::polygon_count) == 0 {
        city.step(1);
    }
    assert!(with_nav(&city, tiles).len() < 4, "the rest still wait");
    {
        let world = city.harness.world.borrow();
        let (mut scene, mut nav) = (world.scene().borrow_mut(), world.nav().borrow_mut());
        nav.sync_changes(&mut scene);
        let by = scene.shift_origin(IVec3::new(1, 0, 0));
        nav.shift_origin(&mut scene, by);
    }
    settle(&city);
    assert!(matches_a_full_bake(&city));
}
