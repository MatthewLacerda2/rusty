//! Whether a place has probes about it, and how close they stand.

use super::*;

/// From a coarse cube's middle to its corner.
const COARSE: f32 = SPACING * 1.7321;

#[test]
fn an_object_lifted_to_a_halls_ceiling_is_near_a_probe_all_the_way() {
    let mut scene = Scene::new();
    hall(&mut scene, [30.0, 24.0, 30.0], 0.5);
    let placed = place(&scene);
    for up in 0..48 {
        let at = Vec3::new(15.3, 0.25 + up as f32 * 0.5, 14.8);
        let far = placed.nearest(at);
        assert!(far <= COARSE, "{far} m off at {at}");
    }
}

#[test]
fn an_object_lifted_beside_a_tower_is_near_a_probe_all_the_way() {
    let mut scene = Scene::new();
    add(&mut scene, [-30.0, -0.5, -30.0], [30.0, 0.0, 30.0]);
    add(&mut scene, [-18.0, 0.0, -10.0], [-6.0, 30.0, 10.0]);
    add(&mut scene, [6.0, 0.0, -10.0], [18.0, 30.0, 10.0]);
    let placed = place(&scene);
    for up in 0..29 {
        for (x, most) in [(-4.7, COARSE * 0.5 + 0.5), (19.3, COARSE)] {
            let at = Vec3::new(x, 0.7 + up as f32, 0.3);
            let far = placed.nearest(at);
            assert!(far <= most, "{far} m off at {at}");
        }
    }
}

#[test]
fn probes_thin_out_from_the_walls_actors_pass_to_the_middle_of_the_air() {
    let mut scene = Scene::new();
    hall(&mut scene, [32.0, 24.0, 32.0], 0.5);
    let placed = place(&scene);
    let by_wall = placed.within([0.0, 0.0, 8.5], [3.0, 4.0, 24.5]) as f32 / 128.0;

    let floor = placed.within([8.0, 0.0, 8.0], [24.0, 4.0, 24.0]) as f32 / 1024.0;
    let middle = placed.within([8.0, 8.0, 8.0], [24.0, 16.0, 24.0]) as f32 / 2048.0;
    assert_eq!(
        [by_wall, floor, middle],
        [1.0, 8.0, 64.0].map(|v| 1.0 / (v * 8.0))
    );
}

#[test]
fn no_cube_touches_one_a_quarter_its_side() {
    let mut scene = Scene::new();
    // Under the open air, whose cubes are the coarsest: those by the crate end at 8 m.
    add(&mut scene, [0.0, 0.0, 0.0], [60.0, 5.0, 60.0]);
    add(&mut scene, [18.0, 5.0, 18.0], [19.0, 8.0, 19.0]);
    let layout = layout(&scene);
    let spaces = layout.spaces.as_ref().expect("open air");
    let lattice = Lattice::of(2.0);
    let stood = survey(&scene, None, 0.5).map(|f| stood_in(&f.grid, spaces, lattice));
    let air = spaces.cubes(lattice.origin, 2.0);
    let cubes = share(&layout, spaces, &air, (stood.as_ref(), lattice));
    let ends = |c: &Cube| (c.at << c.size, (c.at + IVec3::ONE) << c.size);
    let touch = |a: &Cube, b: &Cube| {
        let ((a0, a1), (b0, b1)) = (ends(a), ends(b));
        a0.cmple(b1).all() && b0.cmple(a1).all()
    };
    let of = |size: u32| cubes.iter().filter(move |c| c.size == size);
    assert!((0..3).all(|size| of(size).next().is_some()), "every size");
    for coarse in of(2) {
        let fine = of(0).find(|f| touch(coarse, f));
        assert_eq!(fine, None, "touches {coarse:?}");
    }
}

#[test]
fn each_storey_and_a_walkway_have_their_own() {
    let mut scene = Scene::new();
    hall(&mut scene, [20.0, 12.0, 20.0], 0.5);
    add(&mut scene, [0.0, 2.6, 9.0], [20.0, 3.0, 11.0]);
    add(&mut scene, [0.0, 6.0, 0.0], [20.0, 6.3, 20.0]);
    let placed = place(&scene);
    for up in [0.5, 1.6, 3.1, 4.6, 6.4, 7.9, 11.5] {
        let at = Vec3::new(10.2, up, 10.1);
        let far = placed.nearest(at);
        assert!(far <= SPACING * 1.2, "{far} m off at {at}");
    }
}

#[test]
fn a_thin_wall_wherever_it_stands_has_a_probe_as_near_on_either_side() {
    let near_by = |x: f32| {
        let mut scene = Scene::new();
        add(&mut scene, [-7.0, -0.5, -4.0], [7.0, 0.0, 4.0]);
        add(&mut scene, [x - 0.1, 0.0, -2.0], [x + 0.1, 4.0, 2.0]);
        let placed = place(&scene);
        for (side, z) in [(-0.11, 0.0), (0.11, 0.0), (-0.11, 0.9), (0.11, 0.9)] {
            let at = Vec3::new(x + side, 1.0, z);
            let past = placed.probes.iter().filter(|&&p| !placed.sees(at, p));
            let past = past.map(|p| p.distance(at)).fold(f32::MAX, f32::min);
            let own = placed.nearest(at);
            assert!(own <= past + 0.02, "{own} m to {past} past it, at {at}");
        }
    };
    // Across a cube of the finest.
    (0..5).for_each(|k| near_by(k as f32 * 0.4));
}
