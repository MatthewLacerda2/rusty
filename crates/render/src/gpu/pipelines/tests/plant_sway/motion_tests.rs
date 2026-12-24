use glam::Vec3;

use super::{leant, pole, set_strength, Sway, FURTHEST};
use crate::motion::gpu_fixture::{project, render, renderer, scene, view};
use rusty_scene::Camera;
use rusty_shadergen::blocks::find;
use rusty_shadergen::recipe::PassKind;

/// Eight plants in a row, a metre apart; per plant and time, its foot, top and top's normal, then
/// the normal a finite difference gives.
const PROBE: &str = "
struct SurfaceVertex { position: vec3<f32>, normal: vec3<f32>, tangent: vec3<f32>, to_world: mat4x4<f32> };
@group(0) @binding(0) var<storage, read_write> out: array<vec4<f32>>;
fn placed(root: vec3<f32>) -> mat4x4<f32> {
    return mat4x4<f32>(vec4<f32>(1.0, 0.0, 0.0, 0.0), vec4<f32>(0.0, 1.0, 0.0, 0.0), vec4<f32>(0.0, 0.0, 1.0, 0.0), vec4<f32>(root, 1.0));
}
fn at(root: vec3<f32>, p: vec3<f32>, n: vec3<f32>, time: f32) -> SurfaceVertex {
    return vtx_plant_sway(SurfaceVertex(root + p, n, vec3<f32>(1.0, 0.0, 0.0), placed(root)), time, 0.2, 0.3, vec2<f32>(1.0, 0.3));
}
@compute @workgroup_size(1)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let root = vec3<f32>(f32(id.x % 8u), 1.0, 0.0);
    let time = f32(id.x / 8u + id.y * 8u) * 0.21;
    let n = normalize(vec3<f32>(1.0, 0.5, 0.3));
    let u = normalize(cross(n, vec3<f32>(0.0, 0.0, 1.0)));
    let w = cross(u, n);
    let top = vec3<f32>(0.1, 3.0, 0.1);
    let e = 0.01;
    let du = at(root, top + u * e, n, time).position - at(root, top - u * e, n, time).position;
    let dw = at(root, top + w * e, n, time).position - at(root, top - w * e, n, time).position;
    let i = (id.y * 64u + id.x) * 2u;
    let base = root + vec3<f32>(0.1, 0.0, 0.1);
    let foot = at(root, base - root, n, time).position;
    let moved = at(root, top, n, time);
    let still = f32(all(abs(foot - base) < vec3<f32>(1e-6)));
    out[i] = vec4<f32>(still, moved.position - root - top);
    out[i + 1u] = vec4<f32>(dot(moved.normal, normalize(cross(dw, du))), dot(moved.normal, n), 0.0, 0.0);
}
";

#[test]
fn gpu_a_plants_root_is_still_its_top_moves_and_neighbours_are_out_of_step() {
    let Some(r) = renderer() else { return };
    let helper = find(PassKind::Surface, "plant_sway").unwrap().helper;
    let source = wgpu::ShaderSource::Wgsl(format!("{helper}\n{PROBE}").into());
    let out = crate::test_gpu::run_probe(&r.device, &r.queue, source);
    let samples: Vec<_> = out.chunks(2).collect();
    let mut reach = [0.0f32; 8];
    let mut apart = [0.0f32; 7];
    for (k, s) in samples.iter().enumerate() {
        assert!((s[0][0] - 1.0).abs() < 1e-6, "sample {k}: the root moved");
        assert!(s[1][0].abs() > 0.9995, "sample {k}: the normal {:?}", s[1]);
        reach[k % 8] = reach[k % 8].max(s[0][1].abs());
        if k % 8 < 7 {
            let gap = (s[0][1] - samples[k + 1][0][1]).abs();
            apart[k % 8] = apart[k % 8].max(gap);
        }
    }
    let furthest = 0.2 * 3.0 * Vec3::new(1.0, 0.0, 0.3).normalize().x;
    for (k, r) in reach.iter().enumerate() {
        assert!((furthest * 0.95..=furthest + 1e-4).contains(r), "{k}: {r}");
    }
    let least = apart.iter().copied().fold(f32::MAX, f32::min);
    assert!(least > furthest * 0.3, "two in step: {apart:?}");
}

#[test]
fn gpu_a_swaying_top_writes_its_own_motion_and_the_foot_none() {
    let sway = Sway::bake("motion");
    let Some(mut r) = renderer() else { return };
    let mut view = view(&r);
    let (mut scene, _) = scene(true);
    pole(&mut scene, Vec3::ZERO, Some(&sway.0));
    set_strength(&mut scene, 0.25);
    let cam = Camera::new(Vec3::new(0.0, 2.0, 5.0), -90.0, 0.0);
    scene.shader_time = 0.0;
    render(&mut r, &mut view, &scene, &cam).expect("motion blur on");
    scene.shader_time = FURTHEST;
    let moved = render(&mut r, &mut view, &scene, &cam).unwrap();
    for (height, least) in [(3.5, 0.1), (0.1, 0.0)] {
        let face = Vec3::new(0.0, height, 0.2);
        let now = face + leant(0.25, height);
        let expected = project(&cam, now) - project(&cam, face);
        let got = moved.at_ndc(project(&cam, now));
        eprintln!("[sway] at {height} m: got {got}, expected {expected}");
        assert!((got - expected).length() < 0.02, "{got} vs {expected}");
        assert!(expected.length() >= least);
    }
}
