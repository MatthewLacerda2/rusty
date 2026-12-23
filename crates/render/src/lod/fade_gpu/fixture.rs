use glam::Vec3;

use crate::lod::relative_height;
use crate::motion::gpu_fixture::{cube, eye, scene as yard, view, H, W};
use crate::test_gpu::black_sky;
use crate::{readback, RenderView, Renderer};
use rusty_components::{
    LodFadeMode, LodGroupComponent, LodLevel, MaterialAsset, Projection, RenderMode,
};
use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::{Camera, Scene};

pub(super) const DEEP: f32 = 2.0;

/// The last of `n` frames.
pub(super) fn settle(
    r: &mut Renderer,
    view: &mut RenderView,
    scene: &Scene,
    cam: &Camera,
    n: u32,
) -> Vec<u8> {
    let out = view.color_target_view().unwrap();
    (0..n).for_each(|_| r.render(view, scene, cam, &out, false));
    let target = view.color_target().unwrap();
    readback::read_texture_rgba8(&r.device, &r.queue, target, W, H)
}

pub(super) fn fresh_frame(r: &mut Renderer, scene: &Scene, cam: &Camera) -> Vec<u8> {
    let mut v = view(r);
    settle(r, &mut v, scene, cam, 1)
}

/// Sets `levels` so that the group, seen from `distance` by a `fov` camera, has `left` of its
/// first level left.
pub(super) fn fade_from(scene: &mut Scene, group: u32, (distance, fov): (f32, f32), left: f32) {
    let height = relative_height(1.0, distance, fov, Projection::Perspective);
    let end = height * 0.8;
    let mut lod = scene.world.lod_group_mut(group).unwrap();
    lod.levels[0].screen_height = end;
    lod.levels[0].fade_width = (height - end) / (left * (1.0 - end));
}

fn glowing(scene: &mut Scene, id: u32, emissive: [f32; 3]) {
    let key = scene.ensure_material_key(id).unwrap();
    let asset = scene.materials.get_mut(&key).unwrap();
    (asset.base_color, asset.emissive, asset.roughness) = ([0.0; 3], emissive, 1.0);
}

/// A red sphere as LOD0 and a green box as LOD1, filling most of the view.
pub(super) struct Swap {
    pub(super) scene: Scene,
    pub(super) group: u32,
    pub(super) levels: [u32; 2],
}

impl Swap {
    pub(super) fn new(left: f32) -> Self {
        let (mut scene, cam) = yard(false);
        scene.world.camera_mut(cam).unwrap().fxaa_active = false;
        black_sky(&mut scene);
        // Each level's colour is its glow alone: no shadow of the other falls on it.
        for lamp in scene.world.ids_with_light() {
            scene.world.set_active(lamp, false);
        }
        let group = scene.add_entity("Prop".to_string());
        scene.world.transform_mut(group).unwrap().position = -Vec3::Z * DEEP;
        let ball = create_entity(&mut scene, "Prop_LOD0", Some(Primitive::Sphere));
        scene.world.transform_mut(ball).unwrap().position = -Vec3::Z * DEEP;
        let block = cube(&mut scene, -Vec3::Z * DEEP);
        for (id, name, emissive) in [
            (ball, "red", [1.0, 0.0, 0.0]),
            (block, "green", [0.0, 1.0, 0.0]),
        ] {
            scene
                .materials
                .insert(name.into(), MaterialAsset::default());
            let worn = rusty_components::MaterialComponent::new(name);
            scene.world.set_material(id, Some(worn));
            glowing(&mut scene, id, emissive);
        }
        let level = |id| LodLevel {
            screen_height: 0.0,
            renderers: vec![id],
            ..Default::default()
        };
        let lod = LodGroupComponent {
            levels: vec![level(ball), level(block)],
            fade_mode: LodFadeMode::CrossFade,
            ..Default::default()
        };
        scene.world.set_lod_group(group, Some(lod));
        fade_from(&mut scene, group, (DEEP, eye(0.0).fov), left);
        Self {
            scene,
            group,
            levels: [ball, block],
        }
    }

    pub(super) fn mode(mut self, mode: LodFadeMode) -> Self {
        let mut lod = self.scene.world.lod_group_mut(self.group).unwrap();
        lod.fade_mode = mode;
        drop(lod);
        self
    }

    pub(super) fn statics(mut self) -> Self {
        for id in self.levels {
            self.scene.world.set_static(id, true);
        }
        self
    }

    pub(super) fn drawn_as(mut self, mode: RenderMode) -> Self {
        for name in ["red", "green"] {
            self.scene.materials.get_mut(name).unwrap().render_mode = mode;
        }
        self
    }

    /// The frame of one level alone.
    pub(super) fn alone(&mut self, r: &mut Renderer, level: usize) -> Vec<u8> {
        let other = self.levels[1 - level];
        let world = &mut self.scene.world;
        let lod = world.lod_group(self.group).map(|g| g.clone());
        world.set_lod_group(self.group, None);
        world.set_active(other, false);
        let px = fresh_frame(r, &self.scene, &eye(0.0));
        self.scene.world.set_active(other, true);
        self.scene.world.set_lod_group(self.group, lod);
        px
    }

    /// The share of pixels taken from LOD0, of those where the two levels differ. Fails on a
    /// pixel that is neither's.
    pub(super) fn share_of_first(&mut self, r: &mut Renderer) -> f32 {
        let [first, second] = [0, 1].map(|level| self.alone(r, level));
        let faded = fresh_frame(r, &self.scene, &eye(0.0));
        let (mut from_first, mut apart) = (0, 0);
        let pixels = first.chunks(4).zip(second.chunks(4));
        for (i, ((a, b), px)) in pixels.zip(faded.chunks(4)).enumerate() {
            assert!(px == a || px == b, "pixel {i}: {px:?} of {a:?} and {b:?}");
            apart += u32::from(a != b);
            from_first += u32::from(a != b && px == a);
        }
        assert!(apart > W * H / 4, "control: the levels cover the view");
        from_first as f32 / apart as f32
    }
}

pub(super) fn near(got: f32, want: f32) -> bool {
    // 3 000 pixels of a noise spread evenly over them.
    (got - want).abs() < 0.05
}
