//! A quad facing a camera entity, and frames read as "is this pixel a line".

use glam::{Quat, Vec3};

use crate::{readback, RenderView, Renderer, OFFSCREEN_FORMAT};
use rusty_components::mesh::primitives::generate_sphere;
use rusty_components::MeshComponent;
use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::view_mode::ViewMode;
use rusty_scene::{Camera, Scene};

pub(super) const RES: u32 = 64;

/// A frame's RGBA bytes.
#[derive(PartialEq, Eq)]
pub(super) struct Frame(pub Vec<u8>);

impl Frame {
    pub fn px(&self, x: u32, y: u32) -> [u8; 3] {
        let i = ((y * RES + x) * 4) as usize;
        [self.0[i], self.0[i + 1], self.0[i + 2]]
    }

    /// White lines on black (`"Wireframe"`).
    pub fn white(&self, x: u32, y: u32) -> bool {
        self.px(x, y).iter().all(|&c| c > 128)
    }

    /// The line pink over the shaded image (`"ShadedWireframe"`).
    pub fn pink(&self, x: u32, y: u32) -> bool {
        let [r, g, b] = self.px(x, y);
        r > 200 && g < 100 && b > 120
    }

    /// The white pixels, row by row.
    pub fn whites(&self) -> Vec<(u32, u32)> {
        let all = (0..RES * RES).map(|i| (i % RES, i / RES));
        all.filter(|&(x, y)| self.white(x, y)).collect()
    }

    pub fn pinks(&self) -> Vec<(u32, u32)> {
        let all = (0..RES * RES).map(|i| (i % RES, i / RES));
        all.filter(|&(x, y)| self.pink(x, y)).collect()
    }
}

/// A sphere of `radius` at `at`, cut in `rings` by `segments`: the more, the more triangles.
pub(super) fn sphere(scene: &mut Scene, at: Vec3, radius: f32, cut: (u32, u32)) -> u32 {
    let (vertices, indices) = generate_sphere(radius, cut.0, cut.1);
    let id = scene.add_entity(format!("Sphere{}-{}", cut.0, cut.1));
    scene.world.transform_mut(id).unwrap().position = at;
    let mesh = MeshComponent::new(format!("Sphere{}-{}", cut.0, cut.1), vertices, indices);
    scene.world.set_mesh(id, Some(mesh));
    id
}

/// One quad (two triangles) `depth` metres ahead of the camera, `size` wide.
pub(super) fn quad(depth: f32, size: f32) -> (Scene, u32) {
    let mut scene = Scene::new();
    scene.skybox_path = String::new();
    let id = create_entity(&mut scene, "Quad", Some(Primitive::Plane));
    {
        let mut t = scene.world.transform_mut(id).unwrap();
        t.position = Vec3::new(0.0, 0.0, -depth);
        t.rotation = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
        t.scale = Vec3::splat(size);
    }
    let cam = scene.add_entity("Camera".into());
    scene.world.set_camera(cam, Some(Default::default()));
    (scene, cam)
}

/// A plane `size` wide at `at`, on `layer`, standing up and facing the camera at the origin
/// (or away from it, with `away`).
pub(super) fn plane(scene: &mut Scene, (at, size): (Vec3, Vec3), (layer, away): (u8, bool)) -> u32 {
    let id = create_entity(scene, "Plane", Some(Primitive::Plane));
    let tilt = std::f32::consts::FRAC_PI_2 * if away { -1.0 } else { 1.0 };
    {
        let mut t = scene.world.transform_mut(id).unwrap();
        t.position = at;
        t.rotation = Quat::from_rotation_x(tilt);
        t.scale = size;
    }
    scene.world.set_layer(id, layer);
    id
}

pub(super) fn frame(r: &mut Renderer, scene: &mut Scene, cam: Option<u32>, mode: &str) -> Frame {
    scene
        .cameras
        .view_modes
        .set(cam, ViewMode::parse(mode).unwrap());
    let mut view = RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, RES, RES);
    let out = view.color_target_view().unwrap();
    r.render(
        &mut view,
        scene,
        &Camera::new(Vec3::ZERO, -90.0, 0.0),
        &out,
        false,
    );
    let px =
        readback::read_texture_rgba8(&r.device, &r.queue, view.color_target().unwrap(), RES, RES);
    Frame(px)
}
