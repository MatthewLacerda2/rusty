use super::super::fixture::{paint, rgb, H, MIRROR, W};
use super::transparent::pool;
use super::{red_share, room, shot};
use crate::rays::Path;
use rusty_components::MaterialComponent;
use rusty_scene::Scene;

/// Both ray pipelines, the opaque one and the translucents', draw what the shader's walk does.
#[test]
fn gpu_mixed_draws_the_same_frame_through_the_hardware_and_the_shader() {
    let Some(mut r) = super::super::fixture::renderer() else {
        return;
    };
    if !r.trace_through(Path::Hardware) {
        return;
    }
    let moving = room(MIRROR, false, |v| {
        v.ssr.quality = rusty_core::settings::quality::EffectQuality::Custom;
        v.ssr.trace_dynamic_objects = true;
    });
    let scenes = [
        ("a static cube", room(MIRROR, true, |_| {})),
        ("a moving cube", moving),
        ("a transparent floor", pool(true, |_| {})),
    ];
    for (name, scene) in scenes {
        let [asked, walked] = [Path::Hardware, Path::Shader].map(|path| {
            assert!(r.trace_through(path));
            let frame = shot(&mut r, &scene);
            let hardware = u32::from(path == Path::Hardware);
            assert_eq!(r.frame_counters.ray_tree_hardware, hardware, "{name}");
            frame
        });
        assert!(red_share(&asked) > 0.5, "{name} is reflected");
        let pairs = asked.iter().zip(&walked);
        let off = pairs.filter(|(a, b)| a.abs_diff(**b) > 2).count();
        // Lavapipe: 0.
        assert!(off * 1000 < asked.len(), "{name}: {off} channels differ");
    }
}

/// The room, its cube of two materials that part its underside along the diagonal: `bases`
/// their base colours, `color` every vertex's.
fn two_runs(bases: [[f32; 3]; 2], color: [u8; 4]) -> Scene {
    let mut s = room(MIRROR, true, |_| {});
    let id = s.find_entity_by_name("Cube").unwrap();
    for (name, base) in ["one", "two"].into_iter().zip(bases) {
        paint(&mut s, id, name, (base, 0.0, 1.0));
    }
    let mut slots = MaterialComponent::new("one");
    slots.materials = ["one", "two"].map(String::from).to_vec();
    s.world.set_material(id, Some(slots));
    crate::test_gpu::paint(&mut s, id, |_| color);
    let mut mesh = s.world.mesh_mut(id).unwrap();
    let under = |t: &[u32]| {
        t.iter()
            .all(|&i| mesh.vertices[i as usize].position[1] < 0.0)
    };
    let first = mesh.indices.chunks_exact(3).position(under).unwrap() as u32;
    let (split, end) = ((first + 1) * 3, mesh.indices.len() as u32);
    mesh.ranges = vec![0..split, split..end];
    drop(mesh);
    s
}

/// The middle third's pixels led by red, and by green.
fn led(frame: &[u8]) -> [usize; 2] {
    let at = (H / 3..2 * H / 3).flat_map(|y| (W / 3..2 * W / 3).map(move |x| (x, y)));
    let all: Vec<_> = at.map(|p| rgb(frame, p)).collect();
    let by = |c: usize, other: usize| all.iter().filter(|p| p[c] > p[other] + 10).count();
    [by(0, 1), by(1, 0)]
}

/// A triangle's run shares its word with a colour byte, which each path masks off.
#[test]
fn gpu_mixed_shades_a_painted_mesh_of_two_materials_alike_through_both_paths() {
    let Some(mut r) = super::super::fixture::renderer() else {
        return;
    };
    let paint = [230, 102, 26, 255];
    let bases = [[1.0; 3], [0.1, 1.0, 1.0]];
    let tinted = bases.map(|b| [0, 1, 2].map(|c| b[c] * f32::from(paint[c]) / 255.0));
    let painted = two_runs(bases, paint);
    let plain = two_runs(tinted, [255; 4]);
    let mut frames = Vec::new();
    for path in [Path::Shader, Path::Hardware] {
        if !r.trace_through(path) {
            return;
        }
        for scene in [&painted, &plain] {
            let frame = shot(&mut r, scene);
            let hardware = u32::from(path == Path::Hardware);
            assert_eq!(r.frame_counters.ray_tree_hardware, hardware);
            let led = led(&frame);
            eprintln!("[ssr] mixed two runs, {path:?}: led by red, green {led:?}");
            let least = (W * H / 9 / 10) as usize;
            assert!(led.iter().all(|&n| n > least), "{path:?}: {led:?}");
            frames.push(frame);
        }
    }
    for (i, frame) in frames.iter().enumerate().skip(1) {
        let pairs = frames[0].iter().zip(frame);
        let off = pairs.filter(|(a, b)| a.abs_diff(**b) > 2).count();
        // Lavapipe: 0.
        assert!(off * 1000 < frame.len(), "frame {i}: {off} channels differ");
    }
}
