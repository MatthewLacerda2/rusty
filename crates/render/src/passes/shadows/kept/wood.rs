//! A wood drawn by two renderers: one keeps its trees in the sun's static layers, the other
//! casts each of them every frame, and copies every layer. The sun's maps and the picture must be
//! the same bits.

use glam::{Quat, Vec3};

use crate::{readback, RenderCounters, RenderView, Renderer, OFFSCREEN_FORMAT};
use rusty_components::{LodFadeMode, LodGroupComponent, LodLevel, MaterialAsset};
use rusty_components::{MaterialComponent, RenderMode};
use rusty_scene::create::{create_entity, create_live_light, Primitive};
use rusty_scene::{Camera, Scene};

const RES: u32 = 64;

pub(super) struct Wood {
    pub scene: Scene,
    /// Each tree's group.
    pub trees: Vec<u32>,
    pub sun: u32,
}

fn still(scene: &mut Scene, name: &str, kind: Primitive, at: Vec3, scale: Vec3) -> u32 {
    let id = create_entity(scene, name, Some(kind));
    let mut t = scene.world.transform_mut(id).unwrap();
    (t.position, t.scale) = (at, scale);
    drop(t);
    scene.world.set_static(id, true);
    id
}

/// A trunk and cutout leaves near, a box farther, nothing far off.
fn tree(scene: &mut Scene, at: Vec3, fade: LodFadeMode) -> u32 {
    let up = |y: f32| at + Vec3::Y * y;
    let trunk = still(
        scene,
        "Trunk",
        Primitive::Box,
        up(1.0),
        Vec3::new(0.3, 2.0, 0.3),
    );
    let leaves = still(
        scene,
        "Leaves",
        Primitive::Sphere,
        up(2.5),
        Vec3::splat(1.6),
    );
    let leafy = Some(MaterialComponent::new("leaves".to_string()));
    scene.world.set_material(leaves, leafy);
    let far = still(
        scene,
        "Far",
        Primitive::Box,
        up(1.5),
        Vec3::new(1.0, 3.0, 0.2),
    );
    scene.world.mesh_mut(far).unwrap().min_screen_size = 0.06;
    let flat = Some(MaterialComponent::new("far".to_string()));
    scene.world.set_material(far, flat);
    let group = scene.world.spawn("Tree".to_string());
    scene.world.transform_mut(group).unwrap().position = at;
    scene.world.set_static(group, true);
    for part in [trunk, leaves, far] {
        scene.set_parent(part, Some(group)).unwrap();
    }
    let level = |screen_height, renderers| LodLevel {
        screen_height,
        renderers,
        fade_width: 0.2,
    };
    let mut lod = LodGroupComponent {
        levels: vec![level(0.2, vec![trunk, leaves]), level(0.03, vec![far])],
        size: 3.0,
        ..LodGroupComponent::default()
    };
    lod.fade_mode = fade;
    scene.world.set_lod_group(group, Some(lod));
    group
}

pub(super) fn wood(side: u32, fade: LodFadeMode) -> Wood {
    let mut scene = Scene::new();
    scene.skybox_path = String::new();
    let sun = create_live_light(&mut scene, "Sun", Primitive::DirectionalLight);
    scene.world.transform_mut(sun).unwrap().rotation = Quat::from_rotation_x(-0.9);
    let leaves = MaterialAsset {
        render_mode: RenderMode::Cutout,
        ..MaterialAsset::default()
    };
    scene.materials.insert("leaves".into(), leaves);
    let far = MaterialAsset::default();
    scene.materials.insert("far".into(), far);
    let ground = Vec3::new(120.0, 0.1, 120.0);
    still(&mut scene, "Ground", Primitive::Box, Vec3::ZERO, ground);
    let place = |i: u32| {
        let (x, z) = ((i % side) as f32, (i / side) as f32);
        Vec3::new(x * 4.0 - side as f32 * 2.0, 0.0, -z * 4.0)
    };
    let trees = (0..side * side).map(|i| tree(&mut scene, place(i), fade));
    let trees = trees.collect();
    Wood { scene, trees, sun }
}

pub(super) fn eye(z: f32) -> Camera {
    Camera::new(Vec3::new(0.5, 1.7, z), -90.0, -8.0)
}

fn layers(r: &Renderer) -> Vec<Vec<u8>> {
    let sun = &r.shadow_renderer;
    let layers = 0..sun.cascades.len() as u32;
    let layers = layers.map(|i| sun.sun_layer(&r.device, &r.queue, i));
    layers.collect()
}

/// Boxed: moved by value, two renderers overflow a test's stack.
pub(super) struct Pair {
    kept: Box<(Renderer, RenderView)>,
    each: Box<(Renderer, RenderView)>,
}

impl Pair {
    pub(super) fn new() -> Option<Self> {
        let (kept, pair) = crate::test_gpu::headless_pair_or_skip(RES, RES)?;
        let mut each = pair.renderer(RES, RES);
        each.shadow_renderer.keeps_by_view = false;
        let [kept, each] = [kept, each].map(|r| {
            let view = RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, RES, RES);
            Box::new((r, view))
        });
        Some(Self { kept, each })
    }

    /// The other reads every caster from its object in every sweep.
    pub(super) fn beside_a_walk(mut self) -> Self {
        self.each.0.shadow_renderer.index_casters = false;
        self
    }

    /// The sun's maps where the trees are kept.
    pub(super) fn sun(&self) -> Vec<Vec<u8>> {
        layers(&self.kept.0)
    }

    pub(super) fn both(&mut self, change: impl Fn(&mut Renderer)) {
        change(&mut self.kept.0);
        change(&mut self.each.0);
    }

    /// Draws a frame on each, asserts them equal, and gives their counters: keeping, casting
    /// each frame.
    pub(super) fn frame(&mut self, at: &str, scene: &Scene, eye: &Camera) -> [RenderCounters; 2] {
        self.each.0.shadow_renderer.copied = Default::default();
        let [kept, each] = [&mut self.kept, &mut self.each].map(|side| {
            let (r, view) = &mut **side;
            let out = view.color_target_view().unwrap();
            r.render(view, scene, eye, &out, false);
            let target = view.color_target().unwrap();
            let px = readback::read_texture_rgba8(&r.device, &r.queue, target, RES, RES);
            (layers(r), px, r.frame_counters)
        });
        for (i, (kept, each)) in kept.0.iter().zip(&each.0).enumerate() {
            let texels = kept.chunks_exact(4).zip(each.chunks_exact(4));
            let differ = texels.filter(|(a, b)| a != b).count();
            assert_eq!(differ, 0, "{at}: texels of cascade {i}");
        }
        assert_eq!(kept.0.len(), each.0.len(), "{at}: cascades");
        assert!(kept.1 == each.1, "{at}: the picture");
        [kept.2, each.2]
    }
}
