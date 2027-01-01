use glam::Vec3;

use crate::capture::CubemapCapture;
use crate::faces::CubemapFace;
use crate::probe::bake::project_cubemap;

#[test]
fn project_red_face_is_red_and_directional() {
    let res = 8;
    let mut faces: [Vec<Vec3>; 6] = std::array::from_fn(|_| vec![Vec3::ZERO; (res * res) as usize]);
    faces[CubemapFace::PosX as usize] = vec![Vec3::X; (res * res) as usize];
    let capture = CubemapCapture {
        resolution: res,
        faces,
    };
    let sh = project_cubemap(&capture);
    let lit = sh.eval(Vec3::X);
    let dark = sh.eval(Vec3::NEG_X);
    assert!(lit.x > 0.0, "expected red irradiance, got {lit}");
    assert!(
        lit.y < 1.0e-4 && lit.z < 1.0e-4,
        "expected pure red, got {lit}"
    );
    assert!(lit.x > dark.x, "expected directional: {lit} vs {dark}");
}
