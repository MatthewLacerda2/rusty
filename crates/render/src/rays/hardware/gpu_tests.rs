use glam::{Mat4, Quat, Vec3};

use super::Path;
use crate::rays::fixtures::{rays, trs, Fixture};
use crate::rays::probe::trace_tops;
use crate::rays::walk::Hit;
use crate::stats::RenderSwitch;
use crate::Renderer;
use rusty_components::{MaterialAsset, MaterialComponent, RenderFace, RenderMode};
use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::Scene;

impl Renderer {
    /// `false` where this adapter has no ray queries to trace through.
    pub(crate) fn trace_through(&mut self, path: Path) -> bool {
        let on = path == Path::Hardware;
        self.switches.set(RenderSwitch::HardwareRays, on);
        let taken = self.ray_path() == path;
        if !taken {
            eprintln!("[rays] skipped: this adapter has no ray queries");
        }
        taken
    }
}

pub(super) fn renderer() -> Option<Renderer> {
    let mut r = crate::test_gpu::headless_or_skip(8, 8)?;
    r.trace_through(Path::Hardware).then_some(r)
}

pub(super) type Rays = Vec<(Vec3, Vec3, f32)>;
/// A ray's closest hit, and whether any was met.
type Answer = (Option<Hit>, bool);
type Hits = Vec<Answer>;

pub(super) fn eyes(n: usize) -> Rays {
    let mut eyes = Fixture::one(0, Mat4::IDENTITY);
    eyes.eyes = (Vec3::new(-4.0, 0.2, -4.0), Vec3::new(4.0, 3.0, 4.0));
    rays(&eyes, n)
}

/// Each path's hits.
pub(super) fn both(r: &mut Renderer, scene: &Scene, rays: &Rays) -> [Hits; 2] {
    [Path::Shader, Path::Hardware].map(|path| {
        assert!(r.trace_through(path));
        r.extract_scene(scene);
        trace_tops(r, scene, rays, true)
    })
}

/// Rays the paths tell apart: by distance, or by the object where one is not in the other's
/// place.
pub(super) fn apart([walked, asked]: &[Hits; 2]) -> usize {
    let differs = |(a, b): &(&Answer, &Answer)| match (a.0, b.0) {
        (Some(x), Some(y)) => (x.t - y.t).abs() > 1e-3 || a.1 != b.1,
        (x, y) => x.is_some() != y.is_some() || a.1 != b.1,
    };
    walked.iter().zip(asked).filter(differs).count()
}

fn add(scene: &mut Scene, kind: Primitive, world: Mat4, material: &str, still: bool) -> u32 {
    let id = create_entity(scene, "Solid", Some(kind));
    let (scale, rotation, position) = world.to_scale_rotation_translation();
    if let Some(mut t) = scene.world.transform_mut(id) {
        (t.position, t.rotation, t.scale) = (position, rotation, scale);
    }
    let material = MaterialComponent::new(material.to_string());
    scene.world.set_material(id, Some(material));
    scene.world.set_static(id, still);
    id
}

/// Boxes and planes of every face, some mirrored, still and moving.
pub(super) fn faces() -> Scene {
    let mut scene = Scene::new();
    scene.skybox_path = String::new();
    let all = [RenderFace::Front, RenderFace::Back, RenderFace::Both];
    for (name, render_face) in ["front", "back", "both"].into_iter().zip(all) {
        let asset = MaterialAsset {
            render_face,
            ..Default::default()
        };
        scene.materials.insert(name.into(), asset);
    }
    for i in 0..27 {
        let at = Vec3::new((i % 3) as f32, (i / 9) as f32, (i / 3 % 3) as f32) * 2.0 - Vec3::X;
        let mirror = Vec3::new(if i % 2 == 0 { 1.0 } else { -1.0 }, 1.0, 1.0);
        let world = trs(mirror * 0.8, Quat::from_rotation_y(0.7 * i as f32), at);
        let kind = [Primitive::Box, Primitive::Plane][usize::from(i % 5 == 0)];
        let material = ["front", "back", "both"][i % 3];
        add(&mut scene, kind, world, material, i % 4 != 0);
    }
    scene
}

#[test]
fn gpu_the_hardware_culls_every_face_as_the_shader_does() {
    let Some(mut r) = renderer() else {
        return;
    };
    let hits = both(&mut r, &faces(), &eyes(4000));
    let met = hits[0].iter().filter(|h| h.0.is_some()).count();
    assert!(met > 1000 && met < 3900, "hits and misses: {met}");
    // Lavapipe: 0. A ray down a triangle's edge may go either way.
    let apart = apart(&hits);
    assert!(apart <= 8, "{apart} of 4000 rays differ");
}

/// A run its material hides, before one it shows, in one mesh.
#[test]
fn gpu_the_hardware_passes_a_run_that_is_not_traced() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut scene = faces();
    let glass = MaterialAsset {
        render_mode: RenderMode::Transparent,
        ..Default::default()
    };
    scene.materials.insert("glass".into(), glass);
    let at = trs(Vec3::ONE, Quat::IDENTITY, Vec3::new(0.0, 20.0, 0.0));
    let id = add(&mut scene, Primitive::Box, at, "both", true);
    let down = vec![(Vec3::new(0.2, 25.0, 0.1), Vec3::NEG_Y, 10.0)];
    let whole = both(&mut r, &scene, &down).map(|h| h[0].0.expect("its top face").t);
    let top = {
        let mesh = scene.world.mesh(id).expect("a box");
        let upper = |t: &[u32]| {
            t.iter()
                .all(|&i| mesh.vertices[i as usize].position[1] > 0.0)
        };
        mesh.indices.chunks_exact(3).position(upper)
    };
    let first = top.expect("two triangles face up") as u32 * 3;
    if let Some(mut mesh) = scene.world.mesh_mut(id) {
        let end = mesh.indices.len() as u32;
        mesh.ranges = vec![0..first, first..first + 6, first + 6..end];
        mesh.vertices_mut();
    }
    let mut slots = MaterialComponent::new("both");
    slots.materials = ["both", "glass", "both"].map(String::from).to_vec();
    scene.world.set_material(id, Some(slots));
    let holed = both(&mut r, &scene, &down).map(|h| h[0].0.expect("its bottom face").t);
    for (whole, holed) in whole.into_iter().zip(holed) {
        assert!((holed - whole - 1.0).abs() < 1e-3, "{whole} then {holed}");
    }
}
