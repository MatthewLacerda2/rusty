use super::super::streamed::checker;
use super::{wear, Still};
use rusty_components::ImageComponent;

#[test]
fn gpu_a_materials_new_map_and_a_texture_come_or_gone_each_count_once() {
    let Some(mut s) = Still::new("book_maps") else {
        return;
    };
    let other = checker(128, "book_maps_other");
    wear(&mut s.scene, "cube", &other);
    assert_eq!(s.made(), (1, 1), "a map uploaded for its material");
    let first = s.map.clone();
    wear(&mut s.scene, "cube", &first);
    assert_eq!(s.made(), (0, 1), "a resident one: the same textures stream");
    s.r.load_texture(&checker(128, "book_maps_loose"));
    assert_eq!(s.made(), (1, 1), "a texture arrived");
    assert!(s.r.release_unused_textures(&s.scene) > 0);
    assert_eq!(s.made(), (1, 1), "the unworn ones left");
}

#[test]
fn gpu_a_level_dropped_or_read_back_and_a_new_budget_each_count_once() {
    let Some(mut s) = Still::new("book_levels") else {
        return;
    };
    let map = s.map.clone();
    s.r.stream_down(&map, 1);
    assert_eq!(s.made(), (1, 1), "a level dropped");
    s.r.stream_up(&map, 0);
    assert_eq!(s.made(), (1, 1), "and read back");
    assert_eq!(s.r.gpu_textures[&map].mips.unwrap().dropped, 0);
    let plans = s.r.streaming.work().plans;
    let budget = std::mem::replace(&mut s.r.quality.texture_streaming.budget_mb, 0);
    assert_eq!(s.frames(1), (0, 0), "the budget holds in its own frame");
    assert!(s.r.gpu_textures[&map].mips.unwrap().dropped > 0);
    assert_eq!(s.made(), (1, 1), "whose smaller uploads are listed once");
    assert_eq!(s.r.streaming.work().plans, plans + 2);
    let looks = s.r.streaming.work().looks;
    s.r.quality.texture_streaming.budget_mb = budget;
    s.frames(1);
    assert_eq!(s.r.streaming.work().looks, looks + 1, "a raised one");
}

#[test]
fn gpu_a_hot_reload_and_a_ui_image_wearing_a_map_each_count_once() {
    let Some(mut s) = Still::new("book_reload") else {
        return;
    };
    let file = s.map.as_str().to_owned();
    s.r.invalidate_textures(&[file]);
    assert_eq!(s.made(), (1, 1), "the file written again");
    let id = s.scene.add_entity("Image".to_string());
    let image = ImageComponent {
        texture: Some(s.map.clone()),
        ..Default::default()
    };
    s.scene.world.set_image(id, Some(image));
    assert_eq!(s.made(), (1, 0), "a map an image draws streams no more");
    s.scene.world.image_mut(id).unwrap().color.x = 0.5;
    assert_eq!(s.made(), (0, 0), "its colour lists nothing again");
}
