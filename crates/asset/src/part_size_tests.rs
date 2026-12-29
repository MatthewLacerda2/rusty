//! Part widths of shapes of known size, and what curved and thin parts read as.

use super::{measure, PartSize};
use glam::Vec3;

type Mesh = (Vec<Vec3>, Vec<u32>);

fn quad(mesh: &mut Mesh, c: [Vec3; 4]) {
    let base = mesh.0.len() as u32;
    mesh.0.extend(c);
    mesh.1.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
}

/// A box of `size`, each face with its own corners, wound outward.
fn cuboid(size: Vec3) -> Mesh {
    let mut mesh = Mesh::default();
    let h = size * 0.5;
    for axis in 0..3 {
        for side in [-1.0f32, 1.0] {
            let mut n = Vec3::ZERO;
            n[axis] = side;
            let mut u = Vec3::ZERO;
            u[(axis + 1) % 3] = side;
            let v = n.cross(u);
            let at = |a: f32, b: f32| (n + u * a + v * b) * h;
            quad(
                &mut mesh,
                [at(-1.0, -1.0), at(1.0, -1.0), at(1.0, 1.0), at(-1.0, 1.0)],
            );
        }
    }
    mesh
}

fn read(mesh: &Mesh) -> PartSize {
    measure(&mesh.0, &mesh.1).unwrap()
}

fn near(got: f32, want: f32) -> bool {
    (got - want).abs() <= want * 0.05
}

#[test]
fn long_boxes_read_their_width_within_five_percent() {
    for width in [0.06, 0.2, 1.0] {
        let got = read(&cuboid(Vec3::new(width, width, width * 50.0)));
        assert!(
            near(got.w10, width) && near(got.w50, width),
            "{width}: {got:?}"
        );
    }
    let slab = read(&cuboid(Vec3::new(60.0, 0.1, 3.0)));
    assert!(
        near(slab.w50, 2.857),
        "a 60 x 3 face is 2ab / (2a + 2b): {slab:?}"
    );
}

#[test]
fn a_square_face_reads_half_its_side_and_a_box_a_sixth_up() {
    let got = read(&cuboid(Vec3::splat(2.0)));
    assert!(near(got.w10, 1.0) && near(got.w50, 1.0), "{got:?}");
    assert!(near(got.up, 1.0 / 6.0), "{got:?}");
}

#[test]
fn the_tenth_percentile_is_the_narrow_part_and_the_median_the_broad_one() {
    let mut mesh = cuboid(Vec3::new(20.0, 0.1, 10.0));
    let (bar, at) = (cuboid(Vec3::new(0.3, 0.3, 40.0)), Vec3::Y * 3.0);
    let base = mesh.0.len() as u32;
    mesh.0.extend(bar.0.iter().map(|&p| p + at));
    mesh.1.extend(bar.1.iter().map(|&i| base + i));
    let got = read(&mesh);
    assert!(near(got.w10, 0.3), "{got:?}");
    assert!(near(got.w50, 6.667), "{got:?}");
}

#[test]
fn the_order_of_the_faces_changes_nothing() {
    let mut mesh = cuboid(Vec3::new(0.37, 1.13, 2.71));
    let was = read(&mesh);
    let mut faces: Vec<[u32; 3]> = mesh.1.chunks_exact(3).map(|t| [t[1], t[2], t[0]]).collect();
    faces.reverse();
    faces.swap(1, 7);
    mesh.1 = faces.concat();
    assert_eq!(read(&mesh), was);
}

#[test]
fn a_pipe_reads_its_length_not_its_thickness() {
    let mut mesh = Mesh::default();
    let ring = |i: u32, y: f32| {
        let a = i as f32 / 32.0 * std::f32::consts::TAU;
        Vec3::new(a.cos() * 0.05, y, -a.sin() * 0.05)
    };
    for i in 0..32 {
        let j = (i + 1) % 32;
        quad(
            &mut mesh,
            [ring(i, 0.0), ring(j, 0.0), ring(j, 3.0), ring(i, 3.0)],
        );
    }
    let got = read(&mesh);
    assert!(
        near(got.w50, 3.0),
        "one part, its two rims the outline: {got:?}"
    );
}

#[test]
fn bars_read_thin_and_a_sheet_drawn_as_ironwork_reads_the_sheet() {
    let bar = read(&cuboid(Vec3::new(0.02, 1.1, 0.02)));
    assert!(near(bar.w50, 0.02), "{bar:?}");
    let mut sheet = Mesh::default();
    let p = |x: f32, y: f32| Vec3::new(x, y, 0.0);
    quad(
        &mut sheet,
        [p(0.0, 0.0), p(3.0, 0.0), p(3.0, 1.1), p(0.0, 1.1)],
    );
    assert!(near(read(&sheet).w50, 0.805), "{:?}", read(&sheet));
}

#[test]
fn no_area_measures_nothing() {
    let line = [Vec3::ZERO, Vec3::X, Vec3::X * 2.0];
    assert_eq!(measure(&line, &[0, 1, 2]), None);
    assert_eq!(measure(&line, &[]), None);
    assert_eq!(measure(&[Vec3::ZERO, Vec3::X, Vec3::NAN], &[0, 1, 2]), None);
    assert_eq!(measure(&line, &[0, 1, 9]), None);
    let huge = [Vec3::ZERO, Vec3::X * 1e30, Vec3::Y * 1e30];
    assert_eq!(measure(&huge, &[0, 1, 2]), None);
}
