//! A second bake of an object whose first picked another mesh.

use super::*;
use rusty_components::{LodGroupComponent, LodLevel};

/// `None` for no `LODGroup`; else whether the crown is in its coarser level.
fn baked_again(coarser: Option<bool>) {
    let mut scene = Scene::new();
    let root = scene.add_entity("Tree".into());
    let crown = part(&mut scene, root, CROWN, leaves([0.1, 0.4, 0.05]));
    let modelled = part(&mut scene, root, CROWN, leaves([0.1, 0.4, 0.05]));
    scene.world.mesh_mut(modelled).unwrap().ray_mesh = Some("Sphere".into());
    let (first, again) = (Named::new("first"), Named::new("again"));
    let named = |scene: &Scene, id| scene.world.mesh(id).unwrap().ray_mesh.clone();
    assert_eq!(
        bake_ray_mesh(&mut scene, root, &first.0, 1.0),
        Ok(crown),
        "no wood yet"
    );
    let stem = (Vec3::Y * 1.5, Vec3::new(0.4, 3.0, 0.4));
    let trunk = part(&mut scene, root, stem, MaterialAsset::default());
    if let Some(coarser) = coarser {
        let level = |renderers| LodLevel {
            renderers,
            ..LodLevel::default()
        };
        let levels = match coarser {
            true => vec![level(vec![trunk, modelled]), level(vec![crown])],
            false => vec![level(vec![trunk, modelled, crown])],
        };
        let group = LodGroupComponent {
            levels,
            ..LodGroupComponent::default()
        };
        scene.world.set_lod_group(root, Some(group));
    }
    for name in [&first.0, &again.0] {
        assert_eq!(bake_ray_mesh(&mut scene, root, name, 1.0), Ok(trunk));
        assert_eq!(
            named(&scene, trunk),
            Some(format!("{DIR}/{name}.glb::{name}"))
        );
        // A group's others are given none while one names its own.
        let left = coarser.is_none().then(|| "None".to_string());
        assert_eq!(named(&scene, crown), left, "{coarser:?}: one shape a tree");
        let color = scene.world.mesh(crown).unwrap().ray_mesh_color;
        assert_eq!(color, [1.0; 3]);
        let kept = named(&scene, modelled);
        assert_eq!(kept.as_deref(), Some("Sphere"), "not a baked one");
    }
}

#[test]
fn baking_again_takes_the_shape_off_the_mesh_an_earlier_bake_picked() {
    for coarser in [None, Some(false), Some(true)] {
        baked_again(coarser);
    }
}
