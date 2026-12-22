use super::super::fixture::MIRROR;
use super::transparent::pool;
use super::{red_share, room, shot};
use crate::rays::Path;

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
