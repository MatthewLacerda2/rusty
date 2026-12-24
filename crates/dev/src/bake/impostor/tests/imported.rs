//! An object whose `LODGroup` stands under it, as an import of `Oak_LOD0` and `Oak_LOD1` makes.

use super::looks::apart;
use super::*;
use crate::bake::impostor::{level::Plan, subject::Subject};
use glam::Mat4;
use rusty_components::{LodGroupComponent, LodLevel};

/// The file's root, the group's entity (off the root, lying down and scaled, as a node may be)
/// and its two levels' meshes, which stand upright in the root.
fn import(scene: &mut Scene) -> (u32, u32, [u32; 2]) {
    let root = scene.add_entity("oak".into());
    let group = scene.add_entity("Oak".into());
    scene.set_parent(group, Some(root)).unwrap();
    let mut t = scene.world.transform_mut(group).unwrap();
    t.position = Vec3::new(3.0, 0.5, -1.0);
    t.rotation = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
    t.scale = Vec3::splat(2.0);
    drop(t);
    // The group's Z is the root's up.
    let at = Vec3::new(0.2, 0.0, 1.0);
    let fine = part(scene, group, Primitive::Box, at, Vec3::new(1.0, 0.5, 2.0));
    let coarse = part(scene, group, Primitive::Box, at, Vec3::splat(3.0));
    let level = |id, screen_height| LodLevel {
        screen_height,
        renderers: vec![id],
        ..Default::default()
    };
    let levels = LodGroupComponent {
        levels: vec![level(fine, 0.5), level(coarse, 0.01)],
        ..Default::default()
    };
    scene.world.set_lod_group(group, Some(levels));
    (root, group, [fine, coarse])
}

#[test]
fn the_picture_joins_the_group_under_the_object_and_stands_upright_there() {
    let mut scene = dark();
    let (root, group, [fine, _]) = import(&mut scene);
    let turned = Quat::from_rotation_y(0.7);
    scene.world.transform_mut(root).unwrap().rotation = turned;
    let subject = Subject::of(&scene, root).unwrap();
    assert_eq!(subject.drawn, [fine], "the finest level's mesh alone");
    let picture = scene.add_entity("Picture".into());
    let plan = Plan::of(&scene, &subject, None).unwrap();
    plan.apply(&mut scene, picture).unwrap();
    assert!(!scene.world.has_lod_group(root));
    let levels = scene.world.lod_group(group).unwrap().levels.clone();
    assert_eq!(levels.len(), 3);
    assert_eq!(levels[2].renderers, [picture]);
    let want = Mat4::from_rotation_translation(turned, turned * Vec3::new(3.0, 0.5, -1.0));
    let stands = scene.world.local_to_world(picture);
    assert!(stands.abs_diff_eq(want, 1e-4), "{stands}, not {want}");
}

#[test]
fn groups_that_share_no_one_picture_are_refused() {
    let refused = |scene: &Scene, root| Subject::of(scene, root).err().unwrap_or_default();
    let mut scene = dark();
    let (root, group, _) = import(&mut scene);
    let loose = part(&mut scene, root, Primitive::Box, Vec3::ZERO, Vec3::ONE);
    let why = refused(&scene, root);
    assert!(why.contains(&format!("[{group}]")), "{why}");
    scene.world.set_active(loose, false);
    assert!(Subject::of(&scene, root).is_ok(), "nothing else is shown");
    let (second, _, _) = import(&mut scene);
    scene.set_parent(second, Some(root)).unwrap();
    assert!(refused(&scene, root).contains("bake each"));
    assert!(Subject::of(&scene, group).is_ok(), "one by its own id");
}

#[test]
fn gpu_an_import_s_picture_covers_its_finest_level_and_is_replaced_by_the_next() {
    let named = Named::new("import");
    let mut scene = dark();
    let (root, group, _) = import(&mut scene);
    // So that `from`'s view, on the origin, holds it.
    scene.world.transform_mut(root).unwrap().position = Vec3::new(-3.0, 0.0, 1.0);
    if baked(&mut scene, root, &named).is_none() {
        return;
    }
    let (mut host, picture) = baked(&mut scene, root, &named).unwrap();
    assert_eq!(scene.world.lod_group(group).unwrap().levels.len(), 3);
    assert_eq!(scene.world.parent_id(picture), Some(group));
    for view in 0..8 {
        let camera = from(view as f32 * 45.0);
        let [mesh, picture] = [false, true].map(|far| {
            let mut levels = scene.world.lod_group_mut(group).unwrap();
            let at = if far { [1e9, 1e8] } else { [1e-8, 1e-9] };
            (
                levels.levels[0].screen_height,
                levels.levels[1].screen_height,
            ) = (at[0], at[1]);
            drop(levels);
            shot(&mut host, &mut scene, "Normals", &camera)
        });
        let (odd, whole) = apart(&mesh, &picture);
        assert!(whole > 4000, "control: it fills the view, {whole}");
        let share = odd as f32 / whole as f32;
        assert!(share < 0.05, "view {view}: {share} of the silhouette");
    }
}
