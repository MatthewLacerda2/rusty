use glam::{Mat4, Vec2, Vec3};

use super::shapes::Shape;
use super::{levelled, levels};
use crate::mesh_data::SkinData;

/// A straight arm along x, two metres long, whose elbow bends over its middle fifth.
#[test]
fn a_straight_arm_keeps_the_loops_its_elbow_bends_at() {
    let tube = |p: Vec2| {
        let turn = if p.x == 1.0 {
            0.0
        } else {
            p.x * std::f32::consts::TAU
        };
        let n = Vec3::new(0.0, turn.cos(), turn.sin());
        (n * 0.1 + Vec3::X * p.y * 2.0, n, p)
    };
    let mut sub = Shape::default().grid((16, 40), tube).sub_mesh();
    for v in sub.vertices.edit() {
        let bent = ((v.position[0] - 0.8) / 0.4).clamp(0.0, 1.0);
        *v = v.with_skin([0, 1, 0, 0], [1.0 - bent, bent, 0.0, 0.0]);
    }
    sub.skin = Some(SkinData {
        bind_global: vec![Mat4::IDENTITY, Mat4::from_translation(Vec3::X)],
        ..SkinData::default()
    });
    let sub = levelled(sub);
    let halved = &levels(&sub)[2];
    let bends = |x: f32| (0.75..=1.25).contains(&x);
    let used = halved
        .indices
        .iter()
        .map(|&i| sub.vertices[i as usize].position[0]);
    let kept = used.filter(|&x| bends(x)).count();
    assert!(
        kept * 5 > halved.indices.len() * 2,
        "{kept} of {}",
        halved.indices.len()
    );
}
