//! A mirrored rig and a Blender export's Z-up `Armature` get up the same way:
//! no snap, the clip's pose at the end, the root on the floor.

use std::f32::consts::FRAC_PI_2;

use glam::{Mat4, Quat, Vec3};
use rusty::components::{MeshComponent, TransformComponent};
use rusty::scene::Scene;

use super::blend::assert_standing;
use super::{assert_close, drawn, fallen, get_up, lay, rig, BLEND};

/// The rig under an `Armature` turned +90° about X and scaled 0.01.
fn exported(scene: &mut Scene) -> u32 {
    let armature = Mat4::from_scale_rotation_translation(
        Vec3::splat(0.01),
        Quat::from_rotation_x(FRAC_PI_2),
        Vec3::ZERO,
    );
    let into = armature.inverse();
    let mut skin = rig::skin();
    skin.bind_global = skin.bind_global.iter().map(|g| into * *g).collect();
    skin.inverse_bind = skin.bind_global.iter().map(|g| g.inverse()).collect();
    skin.mesh_inverse = into;
    let mut verts = rig::vertices();
    for v in &mut verts {
        v.position = into.transform_point3(Vec3::from(v.position)).to_array();
    }
    let parent = scene.add_entity("Armature".to_string());
    *scene.world.transform_mut(parent).unwrap() = TransformComponent::from_matrix(armature);
    let id = scene.add_entity("Rig".to_string());
    scene.set_parent(id, Some(parent)).unwrap();
    let mesh = MeshComponent {
        bind_palette: skin.bind_palette(),
        skin: Some(skin),
        ..MeshComponent::new("Asset", verts, Vec::new())
    };
    scene.world.set_mesh(id, Some(mesh));
    scene.sync_skeleton(id);
    id
}

fn gets_up(build: impl Fn(&mut Scene) -> u32, what: &str) {
    let mut scene = Scene::new();
    rig::floor(&mut scene);
    let rig = build(&mut scene);
    lay(&mut scene, rig, Vec3::new(0.4, 0.0, 0.3), 0.9, true);
    let mut gw = fallen(scene, rig);
    let before = drawn(&gw.scene().borrow(), rig);
    assert!(get_up(&gw, rig).is_some(), "{what}: it gets up");
    crate::play::run(&mut gw, 1);
    assert_close(&before, &drawn(&gw.scene().borrow(), rig), 1e-3, what);
    let root = gw.scene().borrow().world.world_position(rig);
    assert!(root.y.abs() < 1e-3, "{what}: on the floor, at {root}");
    crate::play::run(&mut gw, BLEND);
    assert_standing(&gw.scene().borrow(), rig);
}

#[test]
fn a_mirrored_rig_and_a_z_up_export_get_up_like_the_plain_rig() {
    gets_up(
        |s| {
            let rig = rig::character(s, Vec3::ZERO, false);
            s.world.transform_mut(rig).unwrap().scale = Vec3::new(-1.0, 1.0, 1.0);
            rig
        },
        "mirrored",
    );
    gets_up(exported, "Z-up export");
}
