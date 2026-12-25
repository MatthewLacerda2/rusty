//! The streamed list and the ray maps are made again once for each change to what they read, and
//! never over a still scene.

use super::super::fixture::{place, H, MIRROR, W};
use super::streamed::checker;
use super::{eye, room, ABOVE};
use crate::{RenderView, Renderer, OFFSCREEN_FORMAT};
use rusty_asset::MapRef;
use rusty_components::{ImageComponent, MaterialAsset, MaterialComponent};
use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::Scene;

struct Still {
    r: Renderer,
    view: RenderView,
    scene: Scene,
    map: MapRef,
}

impl Still {
    /// The mirror room, a map on the cube overhead (off screen: its levels stay where a test
    /// puts them) and one on the floor, streamed and traced, at rest.
    fn new(name: &str) -> Option<Self> {
        let mut r = super::super::fixture::renderer()?;
        r.stream_textures(true);
        r.stream_in_line();
        let map = checker(256, &format!("{name}_cube"));
        let mut scene = room(MIRROR, true, |_| {});
        wear(&mut scene, "cube", &map);
        wear(&mut scene, "floor", &checker(64, &format!("{name}_floor")));
        let view = RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, W, H);
        let mut still = Self {
            r,
            view,
            scene,
            map,
        };
        still.frames(4);
        assert_eq!(still.frames(4), (0, 0), "at rest");
        Some(still)
    }

    /// Lists made and ray maps gathered over `n` frames.
    fn frames(&mut self, n: usize) -> (u32, u32) {
        let count = |r: &Renderer| (r.streaming.work().lists, r.ray_maps_gathered());
        let before = count(&self.r);
        let out = self.view.color_target_view().unwrap();
        for _ in 0..n {
            (self.r).render(&mut self.view, &self.scene, &eye(), &out, false);
        }
        let now = count(&self.r);
        (now.0 - before.0, now.1 - before.1)
    }

    /// After a change: what a few frames made again, at rest by their end.
    fn made(&mut self) -> (u32, u32) {
        let made = self.frames(4);
        let looks = self.r.streaming.work();
        assert_eq!(self.frames(3), (0, 0), "at rest again");
        assert_eq!(self.r.streaming.work(), looks, "and no level looked at");
        made
    }
}

fn wear(scene: &mut Scene, material: &str, map: &MapRef) {
    scene.materials.get_mut(material).unwrap().base_color_map = Some(map.clone());
}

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

#[test]
fn gpu_an_additive_scene_joining_and_leaving_each_count_once() {
    let Some(mut s) = Still::new("book_joined") else {
        return;
    };
    let set = s.scene.settings();
    let id = create_entity(&mut s.scene, "Joined", Some(Primitive::Box));
    place(&mut s.scene, id, ABOVE * 2.0, glam::Vec3::ONE);
    let asset = MaterialAsset {
        base_color_map: Some(checker(128, "book_joined_piece")),
        ..Default::default()
    };
    s.scene.materials.insert("joined".into(), asset);
    let worn = Some(MaterialComponent::new("joined".to_string()));
    s.scene.world.set_material(id, worn);
    let base = Some("base.scene".to_string());
    let piece = (s.scene).join_loaded(base, "b.scene".into(), set, &[id], Default::default());
    assert_eq!(s.made(), (1, 1), "its map arrived");
    s.scene.unload_scene(piece).unwrap();
    s.scene.materials.remove("joined");
    assert_eq!(s.made(), (1, 2), "its material went, then its map");
}

#[test]
fn gpu_play_and_stop_make_nothing_again_but_what_play_changed() {
    let Some(mut s) = Still::new("book_play") else {
        return;
    };
    let edit = (*s.scene.materials).clone();
    s.scene.set_playing(true);
    assert_eq!(s.made(), (0, 0), "Play changes no map");
    wear(&mut s.scene, "cube", &checker(128, "book_play_other"));
    assert_eq!(s.made(), (1, 1), "a script's new map");
    // As a Stop puts the edit scene's document back: a new library, every cursor rewound.
    s.scene.set_playing(false);
    s.scene.materials = edit.into();
    s.scene.world.rewind_changes();
    assert_eq!(s.made(), (0, 1), "Stop puts the edit scene's back");
    assert_eq!(s.r.streaming.work().plans, 0, "with room, no plan is made");
}
