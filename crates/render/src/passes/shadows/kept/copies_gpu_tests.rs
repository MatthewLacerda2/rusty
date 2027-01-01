//! A layer is copied only when it needs it: each frame beside a renderer that copies them all.

use glam::Vec3;

use super::wood::{eye, wood, Pair, Wood};
use crate::RenderCounters;
use rusty_components::{GrassRendererComponent, LodFadeMode, MaterialComponent, ShadowCasting};
use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::Scene;

pub(super) const CASCADES: u64 = 4;

/// Layers copied, of the default preset's side; nothing else in these frames copies a texture.
pub(super) fn layers([kept, each]: [RenderCounters; 2]) -> u64 {
    let layer = each.ops.texels_copied / CASCADES;
    assert!(layer > 0, "the other copies all: {each:?}");
    kept.ops.texels_copied / layer
}

fn trees() -> Wood {
    wood(4, LodFadeMode::None)
}

/// Past its first frame, and still.
pub(super) fn settle(pair: &mut Pair, scene: &Scene) {
    let first = pair.frame("the first frame", scene, &eye(2.0));
    assert_eq!(layers(first), CASCADES);
    let still = pair.frame("still", scene, &eye(2.0));
    assert_eq!(still[0].ops.texture_copies, 0);
}

fn crate_near(wood: &mut Wood) -> u32 {
    let id = create_entity(&mut wood.scene, "Crate", Some(Primitive::Box));
    let mut t = wood.scene.world.transform_mut(id).unwrap();
    (t.position, t.scale) = (Vec3::new(0.5, 0.4, 0.0), Vec3::splat(0.5));
    id
}

#[test]
fn gpu_a_mover_costs_the_layers_it_is_drawn_in_and_one_more_frame() {
    let Some(mut pair) = Pair::new() else {
        return;
    };
    let mut wood = trees();
    settle(&mut pair, &wood.scene);
    let id = crate_near(&mut wood);
    let bare = pair.sun();
    for step in 0..3 {
        let mut t = wood.scene.world.transform_mut(id).unwrap();
        t.position.x += 0.2;
        drop(t);
        let moving = pair.frame(&format!("step {step}"), &wood.scene, &eye(2.0));
        assert!(moving[0].shadow_draws > 0 && pair.sun() != bare);
    }
    wood.scene.world.mesh_mut(id).unwrap().cast_shadows = ShadowCasting::Off;
    let gone = pair.frame("it casts no more", &wood.scene, &eye(2.0));
    assert!((1..=CASCADES).contains(&layers(gone)), "{gone:?}");
    assert!(pair.sun() == bare, "its shadow is wiped that frame");
    let still = pair.frame("still again", &wood.scene, &eye(2.0));
    assert_eq!(layers(still), 0);
}

#[test]
fn gpu_a_mover_far_off_copies_no_near_layer() {
    let Some(mut pair) = Pair::new() else {
        return;
    };
    let mut wood = trees();
    settle(&mut pair, &wood.scene);
    let id = crate_near(&mut wood);
    wood.scene.world.transform_mut(id).unwrap().position = Vec3::new(0.5, 0.4, -50.0);
    pair.frame("it comes", &wood.scene, &eye(2.0));
    let there = pair.frame("it stands", &wood.scene, &eye(2.0));
    assert!((1..CASCADES).contains(&layers(there)), "{there:?}");
    assert!(there[0].ops.texture_copies <= there[1].ops.texture_copies);
}

/// A static that moves is drawn each frame until it rests, then baked where it stopped.
#[test]
fn gpu_a_static_that_moves_and_stops_leaves_one_shadow() {
    let Some(mut pair) = Pair::new() else {
        return;
    };
    let mut wood = trees();
    settle(&mut pair, &wood.scene);
    let id = crate_near(&mut wood);
    wood.scene.world.set_static(id, true);
    pair.frame("it is baked", &wood.scene, &eye(2.0));
    for step in 0..3 {
        let mut t = wood.scene.world.transform_mut(id).unwrap();
        t.position.x += 0.4;
        drop(t);
        pair.frame(&format!("step {step}"), &wood.scene, &eye(2.0));
    }
    let rest = [0; 3].map(|_| layers(pair.frame("at rest", &wood.scene, &eye(2.0))));
    assert_eq!(rest[2], 0, "{rest:?}");
}

#[test]
fn gpu_grass_costs_the_first_layer_alone_and_one_more_frame() {
    let Some(mut pair) = Pair::new() else {
        return;
    };
    let mut wood = trees();
    settle(&mut pair, &wood.scene);
    let bare = pair.sun();
    let lawn = create_entity(&mut wood.scene, "Lawn", Some(Primitive::Plane));
    let world = &mut wood.scene.world;
    world.transform_mut(lawn).unwrap().position.y = 0.1;
    world.mesh_mut(lawn).unwrap().cast_shadows = ShadowCasting::Off;
    world.set_material(lawn, Some(MaterialComponent::new("far")));
    let grass = GrassRendererComponent {
        mesh: Some("Box".into()),
        material: Some("far".into()),
        density: 6.0,
        size: 0.3,
        cast_shadows: true,
        ..Default::default()
    };
    world.set_grass_renderer(lawn, Some(grass));
    pair.frame("it grows", &wood.scene, &eye(2.0));
    let grown = pair.frame("it stands", &wood.scene, &eye(2.0));
    assert_eq!(layers(grown), 1);
    assert!(pair.sun()[0] != bare[0], "control: it casts");
    let mut grass = wood.scene.world.grass_renderer_mut(lawn).unwrap();
    grass.cast_shadows = false;
    drop(grass);
    let gone = pair.frame("it casts no more", &wood.scene, &eye(2.0));
    assert_eq!(layers(gone), 1);
    assert!(pair.sun() == bare);
    let still = pair.frame("still again", &wood.scene, &eye(2.0));
    assert_eq!(layers(still), 0);
}
