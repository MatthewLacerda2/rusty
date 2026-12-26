use super::gpu_tests::{boxes, draw, dropped, gradient, settle, starve, RES};
use rusty_components::ImageComponent;

#[test]
fn gpu_a_streamed_texture_a_ui_image_starts_drawing_comes_back_whole() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    r.stream_textures(true);
    let map = gradient("stream_restore", 64);
    let mut scene = boxes(&[(&map, 150.0)]);
    starve(&mut r, &scene, RES, &[&map]);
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
fn gpu_streaming_turned_off_restores_a_streamed_texture() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    r.stream_textures(true);
    let map = gradient("stream_restore_off", 64);
    let scene = boxes(&[(&map, 150.0)]);
    starve(&mut r, &scene, RES, &[&map]);
    assert!(dropped(&r, &map) >= 4, "far: streamed down");
    r.quality.texture_streaming.active = false;
    settle(&mut r, &scene, RES, &[&map]);
    assert_eq!(dropped(&r, &map), 0, "off: whole");
}

#[test]
fn gpu_a_streamed_texture_made_the_sky_is_sampled_whole() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    r.stream_textures(true);
    let map = gradient("stream_restore_sky", 64);
    let mut scene = boxes(&[(&map, 150.0)]);
    starve(&mut r, &scene, RES, &[&map]);
    assert!(dropped(&r, &map) >= 4, "far: streamed down");
    scene.skybox_path = map.as_str().to_owned();
    draw(&mut r, &scene, RES);
    let small = r.sky_panorama().texture.mip_level_count();
    settle(&mut r, &scene, RES, &[&map]);
    let full = r.gpu_textures[&map].mips.expect("streamed").full;
    assert!(small < full, "the sky was first made from the small upload");
    let sky = r.sky_panorama().texture.size();
    assert_eq!(
        (sky.width, sky.height),
        (64, 64),
        "the sky samples it whole"
    );
    assert_eq!(r.sky_panorama().texture.mip_level_count(), full);
}

#[test]
fn gpu_a_restore_the_file_turns_down_is_given_up_not_asked_every_frame() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    r.stream_textures(true);
    let map = gradient("stream_restore_gone", 64);
    let mut scene = boxes(&[(&map, 150.0)]);
    starve(&mut r, &scene, RES, &[&map]);
    let was = dropped(&r, &map);
    assert!(was >= 4, "far: streamed down");
    gradient("stream_restore_gone", 256); // more levels than the upload knew
    scene.skybox_path = map.as_str().to_owned();
    settle(&mut r, &scene, RES, &[&map]);
    assert_eq!(dropped(&r, &map), was, "turned down: kept as it was");
    assert!(r.gave_up_on(&map, &r.gpu_textures[&map]), "given up");
    let plans = r.streaming.work().plans;
    for mb in 0..5 {
        r.quality.texture_streaming.budget_mb = 100 + mb;
        draw(&mut r, &scene, RES);
        assert_eq!(r.streaming.pending(), 0, "never asked again");
    }
    assert_eq!(r.streaming.work().plans, plans, "nor planned for");
}

#[test]
fn gpu_a_read_with_fewer_levels_than_asked_is_given_up() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    r.stream_textures(true);
    let map = gradient("stream_restore_fewer", 64);
    let mut scene = boxes(&[(&map, 150.0)]);
    starve(&mut r, &scene, RES, &[&map]);
    let was = dropped(&r, &map);
    gradient("stream_restore_fewer", 32); // one level short of the whole chain asked for
    scene.skybox_path = map.as_str().to_owned();
    settle(&mut r, &scene, RES, &[&map]);
    assert!(r.gave_up_on(&map, &r.gpu_textures[&map]), "given up");
    assert_eq!(dropped(&r, &map), was, "kept as it was");
}

#[test]
fn gpu_a_given_up_texture_streamed_further_down_stays_given_up() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    r.stream_textures(true);
    let map = gradient("stream_given_up_shrinks", 64);
    let scene = boxes(&[(&map, 2.0)]);
    settle(&mut r, &scene, RES, &[&map]);
    r.stream_down(&map, 1);
    gradient("stream_given_up_shrinks", 256); // its upgrade is turned down
    for _ in 0..100 {
        draw(&mut r, &scene, RES);
        if r.gave_up_on(&map, &r.gpu_textures[&map]) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(r.gave_up_on(&map, &r.gpu_textures[&map]), "given up");
    r.stream_down(&map, 1);
    assert!(
        r.gave_up_on(&map, &r.gpu_textures[&map]),
        "still, once shrunk"
    );
    for _ in 0..5 {
        draw(&mut r, &scene, RES);
        assert_eq!(r.streaming.pending(), 0, "never asked again");
    }
}
