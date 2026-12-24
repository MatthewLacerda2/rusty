//! A bake reads a Triplanar cutout where the renderer draws it: upright and unmirrored on
//! every face, by the mesh's normal.

use glam::Vec3;
use rusty_components::{MaterialAsset, RenderFace, UvMapping};

use super::input::BakeMesh;
use super::maps::AlphaMap;
use super::pane_tests::ceiling;
use super::skin::{CutTri, Cutout, Skin};
use rusty_asset::sidecar::WrapMode;

/// Whether the triangle facing `out` is solid at its image's top left and nowhere else.
fn top_left_only(out: Vec3, up: Vec3, face: RenderFace) -> [bool; 4] {
    let right = up.cross(out);
    let m = MaterialAsset {
        uv_mapping: UvMapping::Triplanar,
        render_face: face,
        world_size: 2.0,
        offset: [0.5, 0.5],
        alpha_cutoff: 0.5,
        ..MaterialAsset::default()
    };
    let map = AlphaMap::new((2, 2), WrapMode::Repeat, |x, y| {
        u8::from(x == 0 && y == 0) * 255
    });
    let mut mesh: BakeMesh = ceiling(1.0, 1.0, Vec3::ZERO);
    let corner = |x: f32, y: f32| out + right * x + up * y;
    mesh.positions = vec![corner(-1.0, -1.0), corner(3.0, -1.0), corner(-1.0, 3.0)];
    // A `Back` face's vertices reach the tracer turned and rewound.
    let turned = face == RenderFace::Back;
    mesh.normals = vec![if turned { -out } else { out }; 3];
    mesh.indices = if turned { vec![0, 2, 1] } else { vec![0, 1, 2] };
    mesh.runs.truncate(1);
    mesh.runs[0].end = 3;
    mesh.runs[0].skin = Skin::Cut(Cutout::of(&m, Some(std::sync::Arc::new(map))));
    let cut = CutTri::of(&mesh, 0).expect("a cutout");
    // Top left, top right, bottom left, bottom right of the face.
    [(-0.5, 0.5), (0.5, 0.5), (-0.5, -0.5), (0.5, -0.5)].map(|(x, y)| {
        let [a, b, c] = mesh.indices[..3] else {
            unreachable!()
        };
        let [a, b, c] = [a, b, c].map(|i| mesh.positions[i as usize]);
        let (e, f, d) = (b - a, c - a, corner(x, y) - a);
        let n = e.cross(f);
        let (u, v) = (d.cross(f).dot(n), e.cross(d).dot(n));
        !cut.open(u / n.length_squared(), v / n.length_squared())
    })
}

#[test]
fn a_triplanar_bake_reads_every_face_upright() {
    let faces = [
        (Vec3::Z, Vec3::Y),
        (Vec3::NEG_Z, Vec3::Y),
        (Vec3::X, Vec3::Y),
        (Vec3::NEG_X, Vec3::Y),
        (Vec3::Y, Vec3::NEG_Z),
        (Vec3::NEG_Y, Vec3::Z),
    ];
    for (out, up) in faces {
        let seen = top_left_only(out, up, RenderFace::Front);
        assert_eq!(seen, [true, false, false, false], "{out}");
        // A `Back` face lays the image as a `Front` one does, on the same mesh normal.
        let behind = top_left_only(out, up, RenderFace::Back);
        assert_eq!(behind, [true, false, false, false], "{out} Back");
    }
}
