mod draws;
mod dressed;
mod imported;
mod levels;
mod looks;
mod shadow;

use glam::{Quat, Vec3};

use super::*;
use rusty_components::{MaterialAsset, Projection};
use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::view_mode::ViewMode;
use rusty_scene::{Camera, ClearFlags};

const RES: u32 = 256;

/// Files under a name of the test's own, removed with it.
struct Named(String);

impl Named {
    fn new(tag: &str) -> Self {
        Self(format!("test_{tag}_{}", std::process::id()))
    }

    fn files(&self) -> [String; 3] {
        [".glb", "_base_color.png", "_normal.png"].map(|end| format!("{DIR}/{}{end}", self.0))
    }

    fn bytes(&self) -> [Vec<u8>; 3] {
        self.files().map(|f| std::fs::read(f).unwrap())
    }
}

impl Drop for Named {
    fn drop(&mut self) {
        for file in self.files() {
            let _ = std::fs::remove_file(&file);
            let _ = std::fs::remove_file(format!("{file}.meta"));
        }
    }
}

fn dark() -> Scene {
    let mut scene = Scene::new();
    scene.skybox_path = String::new();
    scene
}

fn part(scene: &mut Scene, parent: u32, shape: Primitive, at: Vec3, size: Vec3) -> u32 {
    let id = create_entity(scene, "Part", Some(shape));
    scene.set_parent(id, Some(parent)).unwrap();
    let mut t = scene.world.transform_mut(id).unwrap();
    (t.position, t.scale) = (at, size);
    drop(t);
    let key = format!("part_{id}");
    let painted = MaterialAsset {
        vertex_colors: true,
        ..MaterialAsset::default()
    };
    scene.materials.insert(key.clone(), painted);
    let worn = MaterialComponent::new(key);
    scene.world.set_material(id, Some(worn));
    id
}

/// A trunk, and a crown off its axis: no two sides look the same.
fn tree(scene: &mut Scene) -> u32 {
    let root = scene.add_entity("Tree".into());
    let (thin, wide) = (Vec3::new(0.4, 3.0, 0.4), Vec3::new(2.0, 1.6, 1.4));
    part(scene, root, Primitive::Box, Vec3::Y * 1.5, thin);
    part(
        scene,
        root,
        Primitive::Sphere,
        Vec3::new(0.5, 3.4, 0.3),
        wide,
    );
    root
}

/// Only the picture, or only what it was taken of.
fn show(scene: &mut Scene, root: u32, picture: bool) {
    let mut group = scene.world.lod_group_mut(root).unwrap();
    group.levels[0].screen_height = if picture { 1e9 } else { 1e-9 };
}

/// Level, 6 m tall in the frame, from `degrees` about Y off +Z.
fn from(degrees: f32) -> Camera {
    let turn = degrees.to_radians();
    let toward = Vec3::new(turn.sin(), 0.0, turn.cos());
    let yaw = (-toward.z).atan2(-toward.x).to_degrees();
    let mut camera = Camera::new(toward * 20.0 + Vec3::Y * 2.0, yaw, 0.0);
    camera.projection = Projection::Orthographic { size: 3.0 };
    camera.clear_flags = ClearFlags::SolidColor;
    camera.background_color = [0.0; 3];
    camera
}

fn shot(host: &mut CaptureHost, scene: &mut Scene, mode: &str, camera: &Camera) -> Vec<u8> {
    let mode = ViewMode::parse(mode).unwrap();
    scene.cameras.view_modes.set(None, mode);
    let (r, view) = host.frame(RES, RES, Default::default()).unwrap();
    let out = view.color_target_view().unwrap();
    r.render(view, scene, camera, &out, false);
    let texture = view.color_target().unwrap();
    read_texture_rgba8(&r.device, &r.queue, texture, RES, RES)
}

/// `None` without an adapter: the test is skipped.
fn baked(scene: &mut Scene, root: u32, named: &Named) -> Option<(CaptureHost, u32)> {
    let settings = ImpostorSettings {
        atlas: 512,
        ..Default::default()
    };
    let picture = bake_impostor(scene, root, &named.0, &settings).unwrap()?;
    Some((CaptureHost::new(), picture))
}

fn at(pixels: &[u8], x: u32, y: u32) -> [i32; 3] {
    let i = ((y * RES + x) * 4) as usize;
    [pixels[i], pixels[i + 1], pixels[i + 2]].map(i32::from)
}
