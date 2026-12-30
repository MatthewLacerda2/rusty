use rusty_components::{LodGroupComponent, LodLevel};
use rusty_scene::Scene;

use super::fixture::{lay, place, said, worn, Project};

/// Two levels of one model, a face each, as an `LODGroup`: `(group, near, far)`.
fn levels(scene: &mut Scene, project: &Project, surface: &str, sizes: [[f32; 2]; 2]) -> [u32; 3] {
    let near = project.model("tower", &[(said("part", surface), sizes[0])]);
    let (_, near) = place(scene, &near);
    let far = project.model("tower_far", &[(said("part", surface), sizes[1])]);
    let (_, far) = place(scene, &far);
    // One file holds both levels of a set.
    let shared = scene.world.mesh(near).unwrap().asset_ref.clone();
    scene.world.mesh_mut(far).unwrap().asset_ref = shared;
    let own = crate::authoring::material::keys(&scene.world, near);
    scene.world.material_mut(far).unwrap().materials = own;
    let group = scene.add_entity("Tower".into());
    for id in [near, far] {
        scene.set_parent(id, Some(group)).unwrap();
    }
    let level = |id| LodLevel {
        renderers: vec![id],
        ..LodLevel::default()
    };
    let lods = LodGroupComponent {
        levels: vec![level(near), level(far)],
        ..LodGroupComponent::default()
    };
    scene.world.set_lod_group(group, Some(lods));
    [group, near, far]
}

#[test]
fn a_wall_far_away_wears_what_it_wears_near() {
    let project = Project::new("lod");
    let mut scene = Scene::new();
    // The coarse level's wall is one narrow face.
    let sizes = [[8.0, 8.0], [0.4, 8.0]];
    let [group, near, far] = levels(&mut scene, &project, "brick", sizes);
    project.apply(&mut scene, group, "old").unwrap();
    assert!(worn(&scene, near)[0].starts_with("old.brick.broad."));
    assert_eq!(worn(&scene, near), worn(&scene, far));
}

#[test]
fn a_walk_far_away_keeps_the_slabs_it_has_near() {
    let project = Project::new("lod_walk");
    project.paving();
    let mut scene = Scene::new();
    // Without its kerb's bevel the coarse level is wide enough for a third slab.
    let sizes = [[3.7, 20.0], [4.0, 20.0]];
    let [group, near, far] = levels(&mut scene, &project, "walk", sizes);
    lay(&mut scene, group);
    let applied = project.apply(&mut scene, group, "paving").unwrap();
    let key = &worn(&scene, near)[0];
    assert!(key.ends_with(".18500"), "{key}");
    assert_eq!(worn(&scene, near), worn(&scene, far));
    assert_eq!(applied.baked.len(), 1);
}
