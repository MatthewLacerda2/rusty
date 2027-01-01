use glam::{Mat3, Mat4, Quat, Vec3};

use crate::{RenderView, Renderer, OFFSCREEN_FORMAT};
use rusty_components::mesh::primitives::generate_box;
use rusty_components::mesh::Vertex;
use rusty_components::CameraComponent;
use rusty_scene::create::{create_entity, create_live_light, default_post_processing, Primitive};
use rusty_scene::{Camera, MeshComponent, Scene};

const RES: u32 = 96;

/// A 2 m post of stacked boxes, its weights sliding from joint 0 at its foot to joint 1.
pub(super) fn post() -> (Vec<Vertex>, Vec<u32>) {
    let (mut vertices, mut indices) = (Vec::new(), Vec::new());
    for k in 0..8 {
        let (boxed, of) = generate_box(0.5, 0.25, 0.5);
        indices.extend(of.iter().map(|i| i + vertices.len() as u32));
        vertices.extend(boxed.into_iter().map(|mut v| {
            v.position[1] += 0.25 * k as f32 + 0.125;
            let up = v.position[1] / 2.0;
            v.with_skin([0, 1, 0, 0], [1.0 - up, up, 0.0, 0.0])
        }));
    }
    (vertices, indices)
}

/// The CPU's pose, as `blend_joints` blends one.
fn posed(v: &Vertex, palette: &[Mat4; 2]) -> Vertex {
    let m = palette[0] * v.joint_weights[0] + palette[1] * v.joint_weights[1];
    let normal = Mat3::from_mat4(m).inverse().transpose() * Vec3::from(v.normal);
    let at = m.transform_point3(v.position.into());
    Vertex::new(at, normal.normalize(), v.tex_coords)
}

/// Lit, shadowed, and under SSAO, whose prepass draws the post by its position alone.
fn stage() -> Scene {
    let mut scene = Scene::new();
    scene.skybox_path = String::new();
    let sun = create_live_light(&mut scene, "Sun", Primitive::DirectionalLight);
    let low = Quat::from_rotation_y(0.9) * Quat::from_rotation_x(-0.8);
    scene.world.transform_mut(sun).unwrap().rotation = low;
    create_entity(&mut scene, "Floor", Some(Primitive::Plane));
    let volume = create_entity(&mut scene, "Volume", None);
    let mut post_fx = default_post_processing();
    post_fx.ssao.active = true;
    scene.world.set_post_processing(volume, Some(post_fx));
    let camera = CameraComponent::default();
    scene.world.set_camera(volume, Some(camera));
    scene
}

fn stand(scene: &mut Scene, name: &str, mesh: MeshComponent, x: f32) -> u32 {
    let id = scene.add_entity(name.to_string());
    scene.world.set_mesh(id, Some(mesh));
    scene.world.transform_mut(id).unwrap().position = Vec3::X * x;
    id
}

fn shot(r: &mut Renderer, scene: &Scene) -> Vec<u8> {
    let mut view = RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, RES, RES);
    let out = view.color_target_view().unwrap();
    let eye = Camera::new(Vec3::new(0.0, 2.0, 5.0), -90.0, -12.0);
    r.render(&mut view, scene, &eye, &out, false);
    let texture = view.color_target().unwrap();
    crate::readback::read_texture_rgba8(&r.device, &r.queue, texture, RES, RES)
}

/// The pixels further apart than 2 levels (lavapipe: none).
fn apart(a: &[u8], b: &[u8]) -> usize {
    let pixels = a.chunks_exact(4).zip(b.chunks_exact(4));
    let far = |(a, b): &(&[u8], &[u8])| a.iter().zip(*b).any(|(a, b)| a.abs_diff(*b) > 2);
    pixels.filter(far).count()
}

fn bent() -> [Mat4; 2] {
    let lean = Mat4::from_rotation_z(-0.5);
    [Mat4::IDENTITY, Mat4::from_translation(Vec3::X * 0.4) * lean]
}

fn rig(name: &str, palette: [Mat4; 2]) -> MeshComponent {
    let (vertices, indices) = post();
    MeshComponent {
        bind_palette: palette.to_vec(),
        ..MeshComponent::new(name, vertices, indices)
    }
}

#[test]
fn gpu_a_posed_mesh_draws_and_casts_as_its_vertices_placed_by_hand() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let (vertices, indices) = post();
    let by_hand: Vec<Vertex> = vertices.iter().map(|v| posed(v, &bent())).collect();
    let mut still = stage();
    let placed = MeshComponent::new("Placed", by_hand, indices);
    stand(&mut still, "Placed", placed, 0.0);
    let want = shot(&mut r, &still);

    let mut scene = stage();
    // First in the pool, so the one looked at starts past it.
    stand(
        &mut scene,
        "Other",
        rig("Other", [Mat4::IDENTITY; 2]),
        400.0,
    );
    stand(&mut scene, "Rig", rig("Rig", bent()), 0.0);
    let got = shot(&mut r, &scene);
    let moved = apart(&want, &shot(&mut r, &stage()));
    assert!(moved > 300, "control: the post shows, {moved} pixels");
    let off = apart(&want, &got);
    assert!(
        off <= 12,
        "{off} pixels differ from the post placed by hand"
    );
}

#[test]
fn gpu_a_pool_that_grows_keeps_every_mesh_posed() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let mut scene = stage();
    stand(&mut scene, "Rig", rig("Rig", bent()), 0.0);
    let before = shot(&mut r, &scene);
    let small = r.draw_buffers.skins().size();
    let (vertices, indices) = post();
    let many: Vec<Vertex> = vertices.iter().copied().cycle().take(40 * 192).collect();
    let crowd = MeshComponent {
        bind_palette: vec![Mat4::IDENTITY; 2],
        ..MeshComponent::new("Crowd", many, indices)
    };
    stand(&mut scene, "Crowd", crowd, 400.0);
    let after = shot(&mut r, &scene);
    let grown = r.draw_buffers.skins().size();
    assert!(grown > small, "control: {small} -> {grown}");
    assert_eq!(apart(&before, &after), 0, "the rig lost its rows");
}
