use crate::{FrameCost, RenderView, Renderer, OFFSCREEN_FORMAT};
use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::{Camera, Scene};

fn level(playing: bool) -> Scene {
    let mut scene = Scene::new();
    scene.skybox_path = String::new();
    create_entity(&mut scene, "Box", Some(Primitive::Box));
    if playing {
        scene.set_playing(true);
    }
    scene
}

fn draw(r: &mut Renderer, scene: &Scene) -> (FrameCost, usize) {
    let mut view = RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, 16, 16);
    let out = view.color_target_view().unwrap();
    let camera = Camera::new(glam::Vec3::new(0.0, 0.0, 4.0), -90.0, 0.0);
    r.render(&mut view, scene, &camera, &out, false);
    (r.frame_cost(), r.frame_stages().len())
}

/// A window times no stage but on the one frame a level change first draws.
#[test]
fn gpu_the_first_frame_of_a_level_loaded_over_another_is_split_by_stage() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(16, 16) else {
        return;
    };
    let (first, second, edit) = (level(true), level(true), level(false));
    let mut split = |scene: &Scene| {
        let (cost, stages) = draw(&mut r, scene);
        assert_eq!(cost.level_change, stages > 0, "timed on that frame alone");
        cost.level_change
    };
    assert!(!split(&first), "the game's first frame loads over nothing");
    assert!(!split(&first));
    assert!(split(&second), "a level change");
    assert!(
        !split(&second),
        "its second frame is a frame like any other"
    );
    assert!(!split(&edit), "Stop puts the edit scene back");
}
