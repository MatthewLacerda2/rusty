use std::cell::RefCell;

use super::{compared_differences, main_camera_alone, one_colour, same_bytes};
use rusty_scene::camera::screen_cameras;
use rusty_scene::create::default_camera;
use rusty_scene::Scene;

fn png(name: &str, image: &image::RgbaImage) -> std::path::PathBuf {
    let path = rusty_test_support::temp::dir().join(name);
    image.save(&path).unwrap();
    path
}

#[test]
fn a_flat_image_is_one_colour_and_one_differing_pixel_is_not() {
    let mut image = image::RgbaImage::from_pixel(8, 4, image::Rgba([0, 0, 0, 255]));
    assert!(one_colour(&png("flat.png", &image)).unwrap());
    image.put_pixel(7, 3, image::Rgba([0, 0, 1, 255]));
    assert!(!one_colour(&png("dot.png", &image)).unwrap());
}

#[test]
fn bake_reports_and_the_drivers_pipelines_are_left_out_and_everything_else_is_compared() {
    let dir = rusty_test_support::temp::dir().join("compared");
    let left_out = [
        "assets/scenes/x.scene.bake/probes.json",
        "assets/scenes/x.scene.bake/sub/probes.json",
        "cache/pipelines/adapter.bin",
        "cache/pipelines/bake/adapter.bin",
    ];
    let compared = [
        "assets/bread.bake/probes.json",
        "assets/cache/pipelines/x.bin",
        "assets/scenes/x.scene.lighting.json",
        "cache/pipelines.json",
    ];
    for (side, text) in [("a", "1"), ("b", "2")] {
        for rel in left_out.iter().chain(&compared) {
            let path = dir.join(side).join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
    }
    let differ = compared_differences(&dir.join("a"), &dir.join("b")).unwrap();
    assert_eq!(differ, compared.map(std::path::PathBuf::from));
}

#[test]
fn a_file_that_is_no_png_is_an_error() {
    let path = rusty_test_support::temp::dir().join("broken.png");
    std::fs::write(&path, b"not a png").unwrap();
    assert!(one_colour(&path).is_err());
}

#[test]
fn the_shots_see_the_main_camera_alone_and_the_others_come_back() {
    let mut scene = Scene::new();
    let mut add = |name: &str, order: i32, target: Option<&str>| {
        let id = scene.add_entity(name.to_string());
        let mut camera = default_camera();
        camera.render_order = order;
        camera.target_texture =
            target.map(|name| rusty_components::RenderTarget::new(name, 64, 64));
        scene.world.set_camera(id, Some(camera));
        id
    };
    let top = add("Top", 1, None);
    let main = add("Main", 0, None);
    let map = add("Map", 0, Some("map"));
    let scene = RefCell::new(scene);
    let on = |id| scene.borrow().world.camera(id).unwrap().active;
    main_camera_alone(&scene, || {
        assert_eq!(screen_cameras(&scene.borrow()), [main]);
        assert!(
            on(map),
            "a render texture's camera draws nothing over the shot"
        );
    });
    assert_eq!(screen_cameras(&scene.borrow()), [main, top]);
}

#[test]
fn files_of_the_same_bytes_are_named_in_pairs_and_others_are_not() {
    let dir = rusty_test_support::temp::dir().join("same-bytes");
    std::fs::create_dir_all(&dir).unwrap();
    let file = |name: &str, bytes: &[u8]| {
        let path = dir.join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    };
    let files = [
        file("a.png", b"one"),
        file("b.png", b"two"),
        file("c.png", b"one"),
        file("d.png", b"one"),
    ];
    let same = same_bytes(&files).unwrap();
    let pair = |i: usize| (files[0].as_path(), files[i].as_path());
    assert_eq!(same, [pair(2), pair(3)]);
}
