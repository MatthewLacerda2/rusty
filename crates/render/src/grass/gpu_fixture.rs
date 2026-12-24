use glam::{Quat, Vec3};

use crate::motion::gpu_fixture::{H, W};
use crate::test_gpu::black_sky;
use crate::{readback, RenderCounters, RenderView, Renderer, OFFSCREEN_FORMAT};
use rusty_components::{GrassRendererComponent, MaterialAsset, MeshComponent, RenderFace};
use rusty_scene::create::{create_entity, create_live_light, Primitive};
use rusty_scene::{Camera, Scene};

/// A 40 m black square under a black sky, grown with boxes that glow red.
pub(super) fn meadow(density: f32) -> (Scene, u32) {
    let mut scene = Scene::new();
    black_sky(&mut scene);
    let glow = |emissive| MaterialAsset {
        base_color: [0.0; 3],
        roughness: 1.0,
        emissive,
        ..Default::default()
    };
    let materials = [("soil", [0.0; 3]), ("blade", [1.0, 0.0, 0.0])];
    for (name, emissive) in materials {
        scene.materials.insert(name.into(), glow(emissive));
    }
    let ground = create_entity(&mut scene, "Ground", Some(Primitive::Plane));
    let corners = [(-20.0, -20.0), (-20.0, 20.0), (20.0, 20.0), (20.0, -20.0)];
    let corner =
        |(x, z)| rusty_components::mesh::Vertex::new(Vec3::new(x, 0.0, z), Vec3::Y, [0.0; 2]);
    let square = MeshComponent::new(
        "Square",
        corners.map(corner).to_vec(),
        vec![0, 1, 2, 0, 2, 3],
    );
    scene.world.set_mesh(ground, Some(square));
    let soil = rusty_components::MaterialComponent::new("soil");
    scene.world.set_material(ground, Some(soil));
    let grass = GrassRendererComponent {
        mesh: Some("Box".into()),
        material: Some("blade".into()),
        density,
        size: 0.3,
        ..Default::default()
    };
    scene.world.set_grass_renderer(ground, Some(grass));
    (scene, ground)
}

/// From 1.7 m up, looking along -z and a little down.
pub(super) fn walker() -> Camera {
    Camera::new(Vec3::new(0.0, 1.7, 0.0), -90.0, -20.0)
}

pub(super) fn shot(r: &mut Renderer, scene: &Scene, cam: &Camera) -> (Vec<u8>, RenderCounters) {
    let mut view = RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, W, H);
    let out = view.color_target_view().unwrap();
    r.render(&mut view, scene, cam, &out, false);
    let target = view.color_target().unwrap();
    let px = readback::read_texture_rgba8(&r.device, &r.queue, target, W, H);
    (px, r.frame_counters)
}

pub(super) fn red(px: &[u8]) -> usize {
    px.chunks(4)
        .filter(|p| p[0] > 40 && p[0] / 2 > p[1])
        .count()
}

/// Blades and soil of one grey under a low sun, a roof over half of them.
pub(super) fn grey(density: f32) -> (Scene, u32) {
    let (mut scene, ground) = meadow(density);
    for name in ["soil", "blade"] {
        let m = scene.materials.get_mut(name).unwrap();
        (m.emissive, m.base_color) = ([0.0; 3], [0.1; 3]);
    }
    let sun = create_live_light(&mut scene, "Sun", Primitive::DirectionalLight);
    scene.world.transform_mut(sun).unwrap().rotation = Quat::from_rotation_x(-1.2);
    let roof = create_entity(&mut scene, "Roof", Some(Primitive::Box));
    let mut at = scene.world.transform_mut(roof).unwrap();
    (at.position, at.scale) = (Vec3::new(20.0, 6.0, 0.0), Vec3::new(40.0, 0.2, 60.0));
    drop(at);
    (scene, ground)
}

/// Two blades leaning apart, so one shows the camera its underside whichever way it is turned.
pub(super) fn leaning(scene: &mut Scene, ground: u32) {
    let blade = |z: f32| [[-0.3, 0.0, 0.0], [0.3, 0.0, 0.0], [0.0, 1.0, z]];
    let pair = rusty_components::mesh::MeshData {
        positions: [blade(0.8), blade(-0.8)].concat(),
        indices: (0..6).collect(),
        ..Default::default()
    };
    scene.define_mesh("pair", pair).unwrap();
    let mut grass = scene.world.grass_renderer_mut(ground).unwrap();
    (grass.mesh, grass.size) = (Some("pair".into()), 0.5);
    scene.materials.get_mut("blade").unwrap().render_face = RenderFace::Both;
}

/// Level squares a little off the ground, which shade an overhead sun by their area.
pub(super) fn plates(scene: &mut Scene, ground: u32) {
    let plate = rusty_components::mesh::MeshData {
        positions: [(-0.5, -0.5), (-0.5, 0.5), (0.5, 0.5), (0.5, -0.5)]
            .map(|(x, z)| [x, 0.2, z])
            .to_vec(),
        indices: vec![0, 1, 2, 0, 2, 3],
        ..Default::default()
    };
    scene.define_mesh("plate", plate).unwrap();
    let mut grass = scene.world.grass_renderer_mut(ground).unwrap();
    (grass.mesh, grass.size) = (Some("plate".into()), 0.3);
    scene.materials.get_mut("blade").unwrap().render_face = RenderFace::Both;
}
