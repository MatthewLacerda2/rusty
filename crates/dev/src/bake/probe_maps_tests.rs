//! The frame that starts the trace decodes no image: a level's material maps take seconds.

use glam::Vec3;

use super::probe_tests::floor_scene;
use rusty_components::LightMode;

#[test]
fn the_trace_reads_the_maps_off_the_frame_that_starts_it() {
    let mut scene = floor_scene(Some(LightMode::Mixed));
    let map = std::env::temp_dir().join(format!("rusty_2963_{}.png", std::process::id()));
    let white = scene.materials.get_mut("white").unwrap();
    white.base_color_map = Some(map.to_str().unwrap().into());
    let work = super::Work::of(&scene, &scene.probes);
    let red = image::RgbaImage::from_pixel(2, 2, image::Rgba([255, 0, 0, 255]));
    red.save(&map).unwrap();
    let light = work.run(&Default::default());
    std::fs::remove_file(&map).unwrap();
    let down = light.unwrap()[0].sh.eval(Vec3::NEG_Y);
    assert!(down.x > 0.05 && down.y < 0.01, "a red floor: {down}");
}
