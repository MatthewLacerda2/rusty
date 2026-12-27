use glam::Vec3;

use super::{dust, rig, Rig, DT};
use rusty_asset::{JointTransform, SkinData};
use rusty_core::curve::{ColorRange, Range};

fn skin(r: &mut Rig, pose: Vec3) {
    let scene = &mut *r.scene.borrow_mut();
    let mut mesh = scene.world.mesh(r.ball).expect("a mesh").clone();
    let one = glam::Mat4::IDENTITY;
    let skin = SkinData {
        inverse_bind: vec![one],
        bind_global: vec![one],
        local_bind: vec![JointTransform::default()],
        parents: vec![None],
        joint_nodes: vec![0],
        mesh_inverse: one,
        names: vec!["root".into()],
    };
    let vertices = mesh.vertices.iter().map(|v| rusty_asset::Vertex {
        joint_weights: [1.0, 0.0, 0.0, 0.0],
        ..*v
    });
    mesh = rusty_scene::MeshComponent {
        bind_palette: skin.bind_palette(),
        skin: Some(skin),
        pose_palette: vec![glam::Mat4::from_translation(pose)],
        ..rusty_scene::MeshComponent::new(
            "Skinned Ball",
            vertices.collect::<Vec<_>>(),
            mesh.indices.to_vec(),
        )
    };
    scene.world.set_mesh(r.ball, Some(mesh));
}

#[test]
fn gpu_a_skinned_mesh_sheds_where_its_pose_stands() {
    let mut e = dust(1.0);
    // Along the normal, in the world's units whatever the emitter's scale.
    e.speed = Range::constant(3.0);
    e.color = ColorRange::constant([0.5, 0.5, 0.5, 1.0]);
    let Some(mut r) = rig("skin", e) else {
        return;
    };
    // In the mesh's space, under the ball's scale of 2.
    skin(&mut r, Vec3::new(0.25, 0.0, 0.0));
    r.frame(0.0);
    r.frame(1.0);
    let flakes = r.living();
    assert!(flakes.len() > 500, "{}", flakes.len());
    let centre = Vec3::new(0.5, 0.0, 0.0);
    for p in &flakes {
        let out = Vec3::from(p.position) - centre;
        assert!((out.length() - 1.0).abs() < 0.03, "{:?}", p.position);
        let off = Vec3::from(p.velocity) - out * 3.0;
        assert!(off.length() < 0.3, "along its normal: {:?}", p.velocity);
    }
    r.frame(1.0);
    let moved = Vec3::from(r.living()[0].position) - centre;
    let want = 1.0 + 3.0 * DT;
    assert!((moved.length() - want).abs() < 0.03, "it flies on: {moved}");
}
