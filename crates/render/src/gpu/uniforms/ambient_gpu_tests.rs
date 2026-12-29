use glam::Vec3;

use crate::draw::scene_ambient;
use rusty_scene::{AmbientMode, Scene};

/// `Color` mode's ambient before the gradient: a frozen reference, never edited to follow a change.
const TODAY: &str = "
fn today_ambient(color: vec3<f32>, intensity: f32, N: vec3<f32>) -> vec3<f32> {
    let sky_color = color;
    let ground_color = sky_color * 0.25;
    return mix(ground_color, sky_color, N.y * 0.5 + 0.5) * intensity;
}
";

const IMPORTS: &str = "#import common::AmbientLight\n#import lighting::ambient::ambient_radiance\n";

const PROBE: &str = "
@group(0) @binding(0) var<storage, read_write> out: array<vec4<f32>>;
@compute @workgroup_size(1)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.y * 64u + id.x;
    let y = 1.0 - f32(i) / 127.0 * 2.0;
    let r = sqrt(max(1.0 - y * y, 0.0));
    let phi = f32(i) * 2.39996;
    let dir = vec3<f32>(r * cos(phi), y, r * sin(phi));
    out[2u * i] = vec4<f32>(ambient_radiance(AMBIENT, dir), 0.0);
    out[2u * i + 1u] = vec4<f32>(today_ambient(AMBIENT.color, AMBIENT.intensity, dir), 0.0);
}
";

fn directions() -> impl Iterator<Item = Vec3> {
    (0..128).map(|i| {
        let y = 1.0 - i as f32 / 127.0 * 2.0;
        let r = (1.0 - y * y).max(0.0).sqrt();
        let phi = i as f32 * 2.39996;
        Vec3::new(r * phi.cos(), y, r * phi.sin())
    })
}

fn literal(scene: &Scene) -> String {
    let u = scene_ambient(scene);
    let v = |c: [f32; 3]| format!("vec3<f32>({:?}, {:?}, {:?})", c[0], c[1], c[2]);
    let sh: Vec<String> = u
        .sky_sh
        .iter()
        .map(|c| format!("vec4<f32>({:?}, {:?}, {:?}, 0.0)", c[0], c[1], c[2]))
        .collect();
    format!(
        "AmbientLight({}, {:?}, {}, {:?}, {}, 0.0, {}, 0.0, array<vec4<f32>, 9>({}))",
        v(u.color),
        u.intensity,
        v(u.gradient_sky),
        u.mode,
        v(u.gradient_equator),
        v(u.gradient_ground),
        sh.join(", ")
    )
}

pub(super) fn probe(r: &crate::Renderer, scene: &Scene) -> Vec<(Vec3, Vec3)> {
    let base = rusty_shadergen::engine_shader_dir();
    let mut composer = rusty_shadergen::compose::composer_with_common(base).unwrap();
    let source = format!(
        "{IMPORTS}const AMBIENT = {};\n{TODAY}{PROBE}",
        literal(scene)
    );
    let module =
        rusty_shadergen::compose::compose(&mut composer, &source, "ambient_probe").unwrap();
    let source = wgpu::ShaderSource::Naga(std::borrow::Cow::Owned(module));
    let out = crate::test_gpu::run_probe(&r.device, &r.queue, source);
    out.chunks_exact(2)
        .take(128)
        .map(|p| (Vec3::from_slice(&p[0][..3]), Vec3::from_slice(&p[1][..3])))
        .collect()
}

pub(super) fn cpu_gap(scene: &Scene, gpu: &[(Vec3, Vec3)]) -> f32 {
    let cpu = scene.drawn_ambient().radiance();
    directions()
        .zip(gpu)
        .map(|(dir, (got, _))| (cpu.at(dir) - *got).abs().max_element())
        .fold(0.0, f32::max)
}

#[test]
fn gpu_the_ambient_is_todays_in_color_mode_and_the_cpus_in_both() {
    let Some(r) = crate::test_gpu::headless_or_skip(8, 8) else {
        return;
    };
    let (mut plain, mut bright) = (Scene::new(), Scene::new());
    plain.flat_ambient();
    bright.flat_ambient();
    bright.ambient_color = Vec3::new(0.9, 0.3, 0.1);
    bright.ambient_intensity = 2.5;
    for scene in [plain, bright] {
        let gpu = probe(&r, &scene);
        let drift = gpu.iter().map(|(n, t)| (*n - *t).abs().max_element());
        let drift = drift.fold(0.0, f32::max);
        // Today's expression term for term, so equal (lavapipe: 0); the slack is for a driver
        // contracting the two copies differently.
        assert!(drift <= 1e-6, "Color drifts {drift} from today");
        assert!(cpu_gap(&scene, &gpu) <= 1e-5, "Color: CPU and GPU disagree");
    }
    let mut gradient = Scene::new();
    gradient.ambient.mode = AmbientMode::Gradient;
    gradient.ambient.sky = Vec3::new(0.2, 0.4, 1.0);
    gradient.ambient.equator = Vec3::new(0.5, 0.5, 0.5);
    gradient.ambient.ground = Vec3::new(0.8, 0.4, 0.1);
    gradient.ambient_intensity = 1.5;
    let gpu = probe(&r, &gradient);
    let gap = cpu_gap(&gradient, &gpu);
    assert!(gap <= 1e-5, "Gradient: CPU and GPU disagree by {gap}");
    let moved = gpu.iter().map(|(n, t)| (*n - *t).abs().max_element());
    assert!(
        moved.fold(0.0, f32::max) > 0.1,
        "the probe sees the gradient"
    );
}
