use rusty_components::RectMaskComponent;
use rusty_scene::Scene;

use super::gpu_fixture::{element, minimap, Frames, SIZE};
use crate::fixture::Stage;

fn made(stage: &mut Stage, frames: &mut Frames, scene: &Scene) -> u32 {
    frames.frame(stage, scene);
    stage.ops.bind_groups_created
}

#[test]
fn gpu_a_still_hud_makes_no_batch_group_and_a_replaced_resource_remakes_one() {
    let Some(mut stage) = Stage::or_skip() else {
        return;
    };
    let mut empty = Frames::new(&stage);
    made(&mut stage, &mut empty, &Scene::new());
    let base = made(&mut stage, &mut empty, &Scene::new());

    let (mut scene, panel, mask, _) = minimap();
    let mut frames = Frames::new(&stage);
    made(&mut stage, &mut frames, &scene);
    assert_eq!(made(&mut stage, &mut frames, &scene), base, "still: none");

    for n in 0..20 {
        let clip = element(&mut scene, panel, [n as f32, 0.0, 2.0, 2.0]);
        scene
            .world
            .set_rect_mask(clip, Some(RectMaskComponent::default()));
        element(&mut scene, clip, [0.0, 0.0, 2.0, 2.0]);
    }
    assert!(made(&mut stage, &mut frames, &scene) > base, "a new buffer");
    assert_eq!(made(&mut stage, &mut frames, &scene), base, "then kept");

    frames.0.resize(&stage, SIZE / 2);
    assert!(
        made(&mut stage, &mut frames, &scene) > base,
        "a new mask target"
    );
    assert_eq!(made(&mut stage, &mut frames, &scene), base, "then kept");

    let held = frames.0.cache.effects.group_count();
    scene.world.set_mask(mask, None);
    made(&mut stage, &mut frames, &scene);
    made(&mut stage, &mut frames, &scene);
    assert!(
        frames.0.cache.effects.group_count() < held,
        "the removed Mask's group"
    );
}
