use super::gpu_tests::{boxes, dropped, gradient, settle, RES};
use rusty_components::ImageComponent;

#[test]
fn gpu_a_streamed_texture_a_ui_image_starts_drawing_comes_back_whole() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    r.stream_textures(true);
    let map = gradient("stream_restore", 64);
    let mut scene = boxes(&[(&map, 150.0)]);
    settle(&mut r, &scene, RES, &[&map]);
    assert!(dropped(&r, &map) >= 4, "far: streamed down");
    let id = scene.add_entity("Image".to_string());
    let image = ImageComponent {
        texture: Some(map.clone()),
        ..Default::default()
    };
    scene.world.set_image(id, Some(image));
    settle(&mut r, &scene, RES, &[&map]);
    assert_eq!(
        dropped(&r, &map),
        0,
        "a texture that stops streaming is whole"
    );
}

#[test]
fn gpu_streaming_turned_off_restores_a_texture_that_no_longer_streams() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    r.stream_textures(true);
    let map = gradient("stream_restore_off", 64);
    let scene = boxes(&[(&map, 150.0)]);
    settle(&mut r, &scene, RES, &[&map]);
    assert!(dropped(&r, &map) >= 4, "far: streamed down");
    let mut sky = boxes(&[(&map, 150.0)]);
    sky.skybox_path = map.as_str().to_owned();
    r.quality.texture_streaming.active = false;
    settle(&mut r, &sky, RES, &[&map]);
    assert_eq!(dropped(&r, &map), 0, "off, and bound by the sky: whole");
}
