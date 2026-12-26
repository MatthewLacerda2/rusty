//! The streamed list and the ray maps are made again once for each change to what they read, and
//! never over a still scene.

mod scenes;
mod textures;

use super::super::fixture::{H, MIRROR, W};
use super::streamed::checker;
use super::{eye, room};
use crate::{RenderView, Renderer, OFFSCREEN_FORMAT};
use rusty_asset::MapRef;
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
