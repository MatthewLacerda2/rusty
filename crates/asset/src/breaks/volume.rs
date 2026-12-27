use glam::DVec3;

use crate::SubMesh;

/// The volume a closed mesh encloses, by its triangles' signed tetrahedra. An open mesh gives a
/// number with no meaning, and one with no triangle gives 0.
pub fn volume(sub: &SubMesh) -> f32 {
    let at = |i: u32| {
        let v = sub.vertices.get(i as usize);
        v.map(|v| DVec3::from(glam::Vec3::from_array(v.position)))
    };
    let Some(origin) = sub.indices.first().and_then(|&i| at(i)) else {
        return 0.0;
    };
    let six: f64 = sub
        .indices
        .chunks_exact(3)
        .filter_map(|t| {
            let [a, b, c] = [at(t[0])?, at(t[1])?, at(t[2])?].map(|p| p - origin);
            Some(a.dot(b.cross(c)))
        })
        .sum();
    (six.abs() / 6.0) as f32
}
