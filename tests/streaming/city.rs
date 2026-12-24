//! A street of boxes, one per 10 m cell, a deck above the first, and a `Walker` in the base.

use std::path::{Path, PathBuf};

use glam::Vec3;
use rusty::app::SceneLoader;
use rusty::dev::harness::Harness;
use rusty::edit::split::split_scene;
use rusty::scene::create::{create_entity, Primitive};
use rusty::scene::streaming::Streaming;
use rusty::scene::Scene;

pub const NEAR: f32 = 6.0;
pub const FAR: f32 = 14.0;
pub const STACK: Vec3 = Vec3::new(5.0, 30.0, 5.0);
pub const BOXES: [f32; 5] = [5.0, 15.0, 25.0, 35.0, 45.0];

pub struct City {
    pub dir: PathBuf,
    pub harness: Harness,
}

pub fn cut(dir: &Path) {
    std::fs::create_dir_all(dir).unwrap();
    let mut scene = Scene::new();
    create_entity(&mut scene, "Walker", None);
    let mut place = |name: String, at: Vec3| {
        let id = create_entity(&mut scene, &name, Some(Primitive::Box));
        scene.world.transform_mut(id).unwrap().position = at;
        scene.world.set_static(id, true);
    };
    for (i, x) in BOXES.into_iter().enumerate() {
        place(format!("Box{i}"), Vec3::new(x, 0.0, 5.0));
    }
    place("Deck".to_string(), STACK);
    let path = dir.join("city.scene").to_string_lossy().into_owned();
    rusty::edit::save_to_file(&scene, &path).unwrap();
    split_scene(&path, Vec3::splat(10.0)).unwrap();
}

impl City {
    /// Open, base loaded, source on the `Walker`.
    pub fn open(tag: &str) -> Self {
        let dir = crate::temp::dir().join(tag);
        cut(&dir);
        let mut city = Self::closed(&dir, tag);
        city.start();
        city
    }

    pub fn closed(dir: &Path, tag: &str) -> Self {
        let city = Self::unplayed(dir, tag);
        city.step(1);
        city
    }

    /// Before its first tick, which is where a demo starts.
    pub fn unplayed(dir: &Path, tag: &str) -> Self {
        let harness = Harness::new(dir.join(format!("run_{tag}")), "");
        Self {
            dir: dir.to_path_buf(),
            harness,
        }
    }

    pub fn start(&mut self) {
        self.with(|scene| Streaming::open(scene, &self.dir, "city.world.json"))
            .unwrap();
        self.harness.step(1);
        let walker = self.entity("Walker");
        self.with(|s| Streaming::set_source(s, walker)).unwrap();
        self.with(|s| Streaming::set_range(s, NEAR, FAR)).unwrap();
    }

    pub fn with<T>(&self, run: impl FnOnce(&mut Scene) -> T) -> T {
        run(&mut self.harness.world.borrow().scene().borrow_mut())
    }

    pub fn entity(&self, name: &str) -> u32 {
        let found = self.with(|s| s.find_entity_by_name(name));
        found.unwrap_or_else(|| panic!("no {name}"))
    }

    pub fn has(&self, name: &str) -> bool {
        self.with(|s| s.find_entity_by_name(name)).is_some()
    }

    /// Recorded by demos, as a script's call is.
    pub fn lua(&self, line: &str) -> String {
        let world = self.harness.world.borrow();
        world.script_manager().eval(line).unwrap()
    }

    pub fn walk_to(&self, at: Vec3) {
        self.lua(&format!(
            "Transform.SetPosition(Scene.FindEntityByName('Walker'), {}, {}, {})",
            at.x, at.y, at.z
        ));
    }

    pub fn step(&self, ticks: u32) {
        self.harness.step(ticks);
    }

    pub fn loaded(&self) -> Vec<String> {
        let paths = self.with(|s| Streaming::loaded(s)).unwrap();
        let name = |p: String| p.rsplit('/').next().unwrap_or_default().to_string();
        paths.into_iter().map(name).collect()
    }

    pub fn set_loader(&self, loader: impl SceneLoader) {
        let mut world = self.harness.world.borrow_mut();
        world.set_scene_loader(Box::new(loader));
    }
}
