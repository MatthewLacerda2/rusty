use glam::Vec3;

use super::{block, find, room, walled};
use crate::placement::Solid;

/// A box drawn as a mesh, facing out or in.
fn shell(min: [f32; 3], max: [f32; 3], out: bool) -> Solid {
    let mut solid = block(min, max);
    let middle = (Vec3::from(min) + Vec3::from(max)) * 0.5;
    let v = solid.vertices.clone();
    for t in &mut solid.triangles {
        let [a, b, c] = t.map(|i| v[i as usize]);
        if ((b - a).cross(c - a).dot(a - middle) > 0.0) != out {
            t.swap(1, 2);
        }
    }
    solid.convex = false;
    solid
}

#[test]
fn the_inside_of_a_closed_mesh_is_no_air_but_a_room_drawn_as_one_is() {
    let inside = Vec3::new(5.0, 2.0, 5.0);
    let mut all = room([0.0, 0.0, 0.0], [20.0, 8.0, 20.0]);
    all.push(shell([3.0, 0.5, 3.0], [7.0, 5.0, 7.0], true));
    let s = find(&all);
    assert_eq!(s.at(inside), None);
    assert_eq!(walled(&s).len(), 1);
    let s = find(&[shell([3.0, 0.5, 3.0], [7.0, 5.0, 7.0], false)]);
    assert!(s.at(inside).is_some_and(|k| !s.spaces[k].open));
    // A face missing: a sheet, with air on both its sides.
    let mut torn = shell([3.0, 0.5, 3.0], [7.0, 5.0, 7.0], true);
    torn.triangles.truncate(10);
    all.pop();
    all.push(torn);
    assert!(find(&all).at(inside).is_some());
}

#[test]
fn the_air_under_the_ground_and_far_from_any_surface_is_dropped() {
    let s = find(&[
        block([-20.0, 0.0, -20.0], [20.0, 1.0, 20.0]),
        // So the grid reaches under and over it.
        block([-20.0, -8.0, -20.0], [-19.0, 14.0, -19.0]),
    ]);
    assert_eq!(s.at(Vec3::new(10.0, -3.0, 10.0)), None, "under");
    assert_eq!(s.at(Vec3::new(10.0, 9.0, 10.0)), None, "far over");
    let over = s.at(Vec3::new(10.0, 3.0, 10.0)).expect("near the ground");
    assert!(s.spaces[over].open);
}

/// Bare ground this wide, walled 5 m high at the level's very edge.
fn yard(wide: f32) -> Vec<Solid> {
    let last = wide - 1.0;
    vec![
        block([0.0, -0.5, 0.0], [wide, 0.0, wide]),
        block([0.0, 0.0, 0.0], [wide, 5.0, 1.0]),
        block([0.0, 0.0, last], [wide, 5.0, wide]),
        block([0.0, 0.0, 0.0], [1.0, 5.0, wide]),
        block([last, 0.0, 0.0], [wide, 5.0, wide]),
    ]
}

#[test]
fn a_small_yard_is_a_space_and_a_wide_one_open_air_corners_too() {
    let small = walled(&find(&yard(14.0)));
    assert_eq!(small.len(), 1, "{small:?}");
    assert!((small[0].volume - 12.0 * 12.0 * 5.0).abs() < 60.0);
    assert_eq!(walled(&find(&yard(60.0))), [], "a corner is no space");
}

/// One mesh of several.
fn joined(parts: &[Solid]) -> Solid {
    let mut all = Solid {
        vertices: Vec::new(),
        triangles: Vec::new(),
        convex: false,
        collider: true,
    };
    for part in parts {
        let from = all.vertices.len() as u32;
        all.vertices.extend(&part.vertices);
        (all.triangles).extend(part.triangles.iter().map(|t| t.map(|i| i + from)));
    }
    all
}

#[test]
fn a_prop_in_a_room_of_its_own_mesh_is_solid_and_the_room_is_not() {
    let walls = shell([0.0, 0.0, 0.0], [20.0, 8.0, 20.0], false);
    let prop = shell([8.0, 0.5, 8.0], [12.0, 4.5, 12.0], true);
    let pillar = shell([14.5, -1.0, 14.5], [15.5, 9.0, 15.5], true);
    let outer = shell([-1.0, -1.0, -1.0], [21.0, 9.0, 21.0], true);
    let air = Vec3::new(4.0, 4.0, 15.0);
    for (what, parts) in [
        ("walls", vec![walls.clone(), prop.clone(), pillar.clone()]),
        ("thick walls", vec![prop, outer, pillar, walls]),
    ] {
        let s = find(&[joined(&parts)]);
        assert_eq!(s.at(Vec3::new(10.0, 2.5, 10.0)), None, "the prop, {what}");
        assert_eq!(s.at(Vec3::new(15.0, 4.0, 15.0)), None, "the pillar, {what}");
        assert!(s.at(air).is_some_and(|k| !s.spaces[k].open), "{what}");
    }
}
