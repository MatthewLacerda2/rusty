//! What a warmed level's first frame makes for the first time, counted beside its second
//! frame, on a level that shares nothing with the one drawn before it.

use rusty::asset::MapRef;
use rusty::components::MaterialComponent;
use rusty::render::{OpCounts, RenderView, Renderer, OFFSCREEN_FORMAT};
use rusty::scene::create::{create_entity, primitive_mesh_component, Primitive};
use rusty::scene::{Camera, MaterialAsset, Scene};

use crate::gpu::height_map::Boost;

use super::first_frame::{prepare, warm};

const W: u32 = 64;
/// More props than the object table's first buffer holds, in as many materials as `MAPS`.
const PROPS: usize = 200;
const MAPS: usize = 6;

fn png(dir: &std::path::Path, name: &str, shade: u8) -> MapRef {
    let path = dir.join(format!("{name}.png"));
    let texel = image::Rgba([shade, 90, 40, 255]);
    image::RgbaImage::from_pixel(8, 8, texel)
        .save(&path)
        .unwrap();
    MapRef::from(path.to_string_lossy().as_ref())
}

fn level(shader: &str) -> String {
    let dir = crate::temp::dir().join("rusty_warm_ops");
    std::fs::create_dir_all(&dir).unwrap();
    let mut scene = Scene::new();
    scene.skybox_path = String::new();
    for n in 0..MAPS {
        let map = png(&dir, &format!("map_{n}"), n as u8 * 30);
        let mapped = MaterialAsset {
            base_color_map: Some(map),
            shader: (n == 0).then(|| shader.to_string()),
            ..MaterialAsset::default()
        };
        scene.materials.insert(format!("mapped_{n}"), mapped);
    }
    for n in 0..PROPS {
        let id = scene.add_entity("Prop".into());
        let at = glam::Vec3::new((n % 20) as f32 - 10.0, (n / 20) as f32 - 5.0, -20.0);
        scene.world.transform_mut(id).unwrap().position = at;
        scene
            .world
            .set_mesh(id, primitive_mesh_component(Primitive::Box));
        let worn = MaterialComponent::new(format!("mapped_{}", n % MAPS));
        scene.world.set_material(id, Some(worn));
    }
    let canvas = scene.add_entity("Canvas".into());
    scene.world.set_canvas(canvas, Some(Default::default()));
    let icon = scene.add_entity("Icon".into());
    scene
        .world
        .set_rect_transform(icon, Some(Default::default()));
    let image = rusty::components::ImageComponent {
        texture: Some(png(&dir, "icon", 250)),
        ..Default::default()
    };
    scene.world.set_image(icon, Some(image));
    scene.set_parent(icon, Some(canvas)).unwrap();
    let monitor = scene.add_entity("Monitor".into());
    let to_texture = rusty::components::CameraComponent {
        target_texture: Some(rusty::components::RenderTarget::new("monitor", 32, 16)),
        ..Default::default()
    };
    scene.world.set_camera(monitor, Some(to_texture));
    let path = rusty::core::paths::to_slash(&dir.join("level.scene"));
    rusty::edit::save_to_file(&scene, &path).unwrap();
    path
}

fn frame(r: &mut Renderer, view: &mut RenderView, scene: &Scene) -> OpCounts {
    let out = view.color_target_view().unwrap();
    let cam = Camera::new(glam::Vec3::ZERO, -90.0, 0.0);
    r.render(view, scene, &cam, &out, false);
    r.frame_counters.ops
}

/// The first two frames of the level loaded over another scene, warmed or cold.
fn first_two(shader: &str, warmed: bool) -> Option<[OpCounts; 2]> {
    let mut r = rusty::render::test_gpu::headless_or_skip(W, W)?;
    let mut view = RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, W, W);
    let mut scene = Scene::new();
    scene.skybox_path = String::new();
    // As many as the level draws unprimed, or its first frame builds what a window's start-up does.
    for _ in 0..40 {
        create_entity(&mut scene, "Ball", Some(Primitive::Sphere));
    }
    frame(&mut r, &mut view, &scene);
    let prepared = prepare(&level(shader));
    if warmed {
        warm(&mut r, &prepared);
        frame(&mut r, &mut view, &scene);
    }
    rusty::edit::load::swap_in_prepared(&mut scene, prepared, &Default::default()).unwrap();
    Some([(); 2].map(|()| frame(&mut r, &mut view, &scene)))
}

#[test]
fn gpu_a_warmed_levels_first_frame_makes_what_its_second_does() {
    let boost = Boost::bake("test_warm_ops");
    let (Some(cold), Some(warm)) = (first_two(&boost.0, false), first_two(&boost.0, true)) else {
        return;
    };
    let made = |c: &OpCounts| [c.textures_created, c.buffers_grown, c.pipelines_built];
    eprintln!("cold {cold:?}\nwarm {warm:?}");
    assert!(cold.iter().take(1).all(|c| made(c).iter().all(|n| *n > 0)));
    assert_eq!(made(&warm[0]), [0, 0, 0], "{:#?}", warm[0]);
    let groups = warm.map(|c| c.bind_groups_created);
    // Two on lavapipe, the custom shader's params group one of them.
    assert!(groups[0] <= groups[1] + 2, "{groups:?}, cold {cold:?}");
}
