use glam::{Vec2, Vec4};

use super::gpu_fixture::{element, hidden_mask, minimap, texture_file, Frames, SIZE};
use crate::fixture::Stage;
use rusty_components::{GradientStop, MaskComponent, RectMaskComponent, UiGradient};

fn fade() -> UiGradient {
    let stop = |t, a| GradientStop {
        t,
        color: Vec4::new(1.0, 1.0, 1.0, a),
    };
    UiGradient {
        stops: vec![stop(0.0, 0.5), stop(1.0, 1.0)],
        ..Default::default()
    }
}

#[test]
fn gpu_a_still_mask_is_drawn_once_and_again_only_when_an_input_changes() {
    let Some(mut stage) = Stage::or_skip() else {
        return;
    };
    let (mut scene, panel, mask, map) = minimap();
    let mut frames = Frames::new(&stage);
    let (passes, first) = frames.frame(&mut stage, &scene);
    assert_eq!(passes, 1, "the first frame draws the Mask");
    let (passes, still) = frames.frame(&mut stage, &scene);
    assert_eq!(passes, 0, "a still Mask is kept");
    assert_eq!(still, first, "and shows what it drew");
    assert_eq!(frames.0.cache.effects.uniform_uploads, 0, "its slots too");

    scene.world.image_mut(map).expect("map").color = Vec4::new(1.0, 0.0, 0.0, 1.0);
    let (passes, red) = frames.frame(&mut stage, &scene);
    assert_eq!(passes, 0, "only the masked content changed");
    assert_ne!(red, first, "and it is drawn red");

    scene.world.shape_mut(mask).expect("shape").gradient = Some(fade());
    assert_eq!(frames.frame(&mut stage, &scene).0, 1, "its graphic");
    let mut rt = scene.world.rect_transform_mut(mask).expect("rect");
    rt.size_delta = Vec2::splat(40.0);
    drop(rt);
    assert_eq!(frames.frame(&mut stage, &scene).0, 1, "its rect");
    let feather = RectMaskComponent {
        feather: 8.0,
        ..Default::default()
    };
    scene.world.set_rect_mask(panel, Some(feather));
    assert_eq!(
        frames.frame(&mut stage, &scene).0,
        1,
        "its slot (the clip above)"
    );
    assert_eq!(
        frames.0.cache.effects.uniform_uploads, 1,
        "a slot moved: uploaded"
    );
    frames.0.resize(&stage, SIZE / 2);
    assert_eq!(frames.frame(&mut stage, &scene).0, 1, "the view's size");
    assert_eq!(frames.frame(&mut stage, &scene).0, 0, "and still again");

    let files = [[255, 255, 255, 255], [255, 255, 255, 64]];
    let [a, b] = [0, 1].map(|n| texture_file(&format!("{n}.png"), files[n]));
    hidden_mask(&mut scene, map);
    scene.world.image_mut(map).expect("map").texture = Some(a.as_str().into());
    assert_eq!(frames.frame(&mut stage, &scene).0, 1, "a new Mask");
    assert_eq!(frames.frame(&mut stage, &scene).0, 0, "kept");
    scene.world.image_mut(map).expect("map").texture = Some(b.as_str().into());
    assert_eq!(frames.frame(&mut stage, &scene).0, 1, "its source texture");
}

#[test]
fn gpu_a_redrawn_parent_mask_redraws_its_children_and_a_live_source_every_frame() {
    let Some(mut stage) = Stage::or_skip() else {
        return;
    };
    let (mut scene, _, mask, map) = minimap();
    scene.world.set_mask(map, Some(MaskComponent::default()));
    element(&mut scene, map, [0.0, 0.0, 16.0, 16.0]);
    let mut frames = Frames::new(&stage);
    assert_eq!(frames.frame(&mut stage, &scene).0, 2, "both drawn first");
    assert_eq!(frames.frame(&mut stage, &scene).0, 0, "both kept");
    scene.world.shape_mut(mask).expect("shape").gradient = Some(fade());
    assert_eq!(
        frames.frame(&mut stage, &scene).0,
        2,
        "the child samples it"
    );
    scene.world.image_mut(map).expect("map").gradient = Some(fade());
    assert_eq!(frames.frame(&mut stage, &scene).0, 1, "the child alone");

    scene.world.image_mut(map).expect("map").texture = Some("rt:live".into());
    for _ in 0..2 {
        assert_eq!(frames.frame(&mut stage, &scene).0, 1, "the live source");
    }
}
