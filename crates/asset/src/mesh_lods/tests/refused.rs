use super::shapes::{cube, row_of_boxes, sphere, Shape};
use super::{counts, levelled, levels};
use crate::mesh_lods::{apply, MeshLod, MeshLods};

#[test]
fn a_small_mesh_gets_no_level() {
    let small = |cuts| {
        levelled(
            Shape::default()
                .cube(glam::Vec3::ZERO, 1.0, cuts)
                .sub_mesh(),
        )
    };
    assert!(levels(&small(4)).is_empty(), "192 triangles");
    assert!(!levels(&small(5)).is_empty(), "300 triangles");
    assert!(levelled(Shape::default().sub_mesh()).lods.is_none());
}

#[test]
fn the_switch_off_leaves_the_gpus_order_alone() {
    let (mut off, on) = (sphere(), levelled(sphere()));
    apply(&mut off, false);
    assert!(levels(&off).is_empty() && !levels(&on).is_empty());
    assert_eq!(off.lods.unwrap().full, on.lods.unwrap().full);
}

#[test]
fn what_the_simplifier_cannot_read_gets_none() {
    let mut loose = cube();
    loose.indices.edit()[7] = u32::MAX;
    let mut nan = cube();
    nan.vertices.edit()[3].position[1] = f32::NAN;
    let mut cut = cube();
    cut.indices.edit().pop();
    for sub in [loose, nan, cut] {
        assert!(levelled(sub).lods.is_none());
    }
}

#[test]
fn odd_values_cost_no_level_and_give_finite_errors() {
    let mut shading = sphere();
    for v in shading.vertices.edit().iter_mut().step_by(3) {
        (v.normal, v.tex_coords) = ([f32::NAN; 3], [f32::INFINITY, 0.0]);
    }
    let shading = levelled(shading);
    let clean = levelled(sphere());
    assert_eq!(counts(&shading).len(), 5);
    for (odd, clean) in levels(&shading).iter().zip(levels(&clean)) {
        assert!(
            odd.error < clean.error * 3.0,
            "{} {}",
            odd.error,
            clean.error
        );
    }
    let mut flat = row_of_boxes();
    (flat.vertices.edit().iter_mut()).for_each(|v| v.position = [1.0; 3]);
    let mut huge = sphere();
    (huge.vertices.edit().iter_mut()).for_each(|v| v.position[0] *= 1.0e25);
    for sub in [shading, levelled(flat), levelled(huge)] {
        assert!(levels(&sub).iter().all(|l| l.error.is_finite()));
    }
}

#[test]
fn a_files_levels_that_could_not_be_drawn_do_not_fit() {
    let good = || MeshLod {
        indices: vec![0, 1, 2, 2, 1, 3],
        runs: vec![0..3, 3..6],
        error: 0.5,
    };
    let fits = |levels: Vec<MeshLod>, full: Vec<u32>| MeshLods { full, levels }.fits(9, 4, 2);
    assert!(fits(vec![good()], Vec::new()) && fits(Vec::new(), vec![3; 9]));
    assert!(!fits(vec![good()], vec![0; 6]), "a full list cut short");
    assert!(!fits(vec![good()], vec![4; 9]), "past the vertices");
    assert!(!fits(vec![good(); 8], Vec::new()), "too many levels");
    let changes: [fn(&mut MeshLod); 6] = [
        |l| l.indices[0] = 4,
        |l| l.runs[1].end = 9,
        |l| l.runs[1].end = 5,
        |l| l.runs.truncate(1),
        |l| l.error = f32::NAN,
        |l| l.error = -1.0,
    ];
    for change in changes {
        let mut bad = good();
        change(&mut bad);
        assert!(!fits(vec![bad.clone()], Vec::new()), "{bad:?}");
    }
    let finer = MeshLod {
        error: 0.1,
        ..good()
    };
    assert!(
        !fits(vec![good(), finer], Vec::new()),
        "an error that falls"
    );
}
