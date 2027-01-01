use glam::{Quat, Vec3};

use super::wood::{eye, wood, Pair, Wood};
use rusty_components::{LodFadeMode, ShadowCasting};
use rusty_scene::create::create_entity;

pub(super) type Event = (&'static str, fn(&mut Wood));

fn part(wood: &Wood, tree: usize, name: &str) -> u32 {
    let children = wood.scene.world.children(wood.trees[tree]);
    let named = |id: &u32| wood.scene.world.name(*id).is_some_and(|n| *n == *name);
    children.into_iter().find(named).expect("the tree's part")
}

pub(super) const EVENTS: &[Event] = &[
    ("a group moves", |w| {
        let mut t = w.scene.world.transform_mut(w.trees[3]).unwrap();
        t.position.x += 1.5;
    }),
    ("a group grows", |w| {
        w.scene.world.transform_mut(w.trees[4]).unwrap().scale = Vec3::splat(1.7);
    }),
    ("thresholds change", |w| {
        let mut lod = w.scene.world.lod_group_mut(w.trees[2]).unwrap();
        lod.levels[0].screen_height = 0.9;
    }),
    ("a group is hidden", |w| {
        _ = w.scene.world.set_active(w.trees[1], false)
    }),
    ("a group is shown", |w| {
        _ = w.scene.world.set_active(w.trees[1], true)
    }),
    ("a group is destroyed", |w| {
        let id = w.trees[5];
        w.scene.destroy_entity(id);
    }),
    ("a group goes, its meshes stay", |w| {
        w.scene.world.set_lod_group(w.trees[6], None);
    }),
    ("the sun turns", |w| {
        let mut t = w.scene.world.transform_mut(w.sun).unwrap();
        t.rotation = Quat::from_rotation_x(-0.7) * Quat::from_rotation_y(0.4);
    }),
    ("leaves turn Shadows Only", |w| {
        let leaves = part(w, 2, "Leaves");
        let mut mesh = w.scene.world.mesh_mut(leaves).unwrap();
        mesh.cast_shadows = ShadowCasting::ShadowsOnly;
    }),
    ("a far level casts nothing", |w| {
        let far = part(w, 8, "Far");
        w.scene.world.mesh_mut(far).unwrap().cast_shadows = ShadowCasting::Off;
    }),
    ("the leaves' cut changes", |w| {
        w.scene.materials.get_mut("leaves").unwrap().alpha_cutoff = 1.1;
    }),
    ("a trunk is no longer static", |w| {
        let trunk = part(w, 0, "Trunk");
        w.scene.world.set_static(trunk, false);
    }),
    ("the sun goes out", |w| {
        _ = w.scene.world.set_active(w.sun, false)
    }),
    ("a group moves in the dark", |w| {
        let mut t = w.scene.world.transform_mut(w.trees[7]).unwrap();
        t.position.x -= 1.5;
    }),
    ("the sun comes back", |w| {
        _ = w.scene.world.set_active(w.sun, true)
    }),
    ("the change log is dropped", |w| {
        w.scene.world.rewind_changes()
    }),
];

/// After each, a tree changes level too, then nothing does.
#[test]
fn gpu_every_event_casts_what_a_wood_cast_each_frame_does() {
    let Some(mut pair) = Pair::new() else {
        return;
    };
    let mut wood = wood(4, LodFadeMode::None);
    pair.frame("the first frame", &wood.scene, &eye(2.0));
    for (i, (name, event)) in EVENTS.iter().enumerate() {
        event(&mut wood);
        let back = eye(2.0 + (i % 4) as f32 * 4.0);
        for at in [eye(2.0), back.clone(), back] {
            pair.frame(name, &wood.scene, &at);
        }
    }
}

/// The second camera picks its own levels from far off; the shadows stay the first one's.
#[test]
fn gpu_a_second_camera_moves_no_shadow() {
    let Some(mut pair) = Pair::new() else {
        return;
    };
    let mut wood = wood(4, LodFadeMode::None);
    for (render_order, z) in [(0, 2.0), (1, 40.0)] {
        let id = create_entity(&mut wood.scene, "Eye", None);
        let camera = rusty_components::CameraComponent {
            render_order,
            clear_flags: rusty_components::ClearFlags::DepthOnly,
            ..Default::default()
        };
        wood.scene.world.set_camera(id, Some(camera));
        let mut t = wood.scene.world.transform_mut(id).unwrap();
        t.position = Vec3::new(0.5, 1.7, z);
    }
    let far = wood.scene.world.ids_with_camera()[1];
    for z in [2.0, 8.0] {
        let sun = [false, true].map(|both| {
            wood.scene.world.set_active(far, both);
            pair.frame(&format!("at {z}, both: {both}"), &wood.scene, &eye(z));
            pair.sun()
        });
        assert!(sun[0] == sun[1], "at {z}");
        assert_ne!(sun[0].len(), 0);
    }
}

#[test]
fn gpu_a_layer_left_unused_comes_back_with_todays_trees() {
    let Some(mut pair) = Pair::new() else {
        return;
    };
    let mut wood = wood(4, LodFadeMode::None);
    let camera = create_entity(&mut wood.scene, "Eye", None);
    let mut volume = rusty_components::PostProcessingComponent::default();
    volume.shadows.cascades = 4;
    wood.scene.world.set_post_processing(camera, Some(volume));
    let world = &mut wood.scene.world;
    world.set_camera(camera, Some(rusty_components::CameraComponent::default()));
    world.transform_mut(camera).unwrap().position = Vec3::new(0.5, 1.7, 2.0);
    let mut cascades = |wood: &mut Wood, count| {
        let mut volume = wood.scene.world.post_processing_mut(camera).unwrap();
        volume.shadows.cascades = count;
        drop(volume);
        pair.frame(&format!("{count} cascades"), &wood.scene, &eye(2.0));
    };
    cascades(&mut wood, 4);
    cascades(&mut wood, 1);
    let mut t = wood.scene.world.transform_mut(wood.trees[1]).unwrap();
    t.position.x += 1.5;
    drop(t);
    cascades(&mut wood, 1);
    cascades(&mut wood, 4);
}
