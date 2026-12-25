use super::ahead_gpu_tests::{bake, renderer};
use super::{SolidPass, STANDARD};
use crate::gpu::pipelines::{Facing, TransparentBlend};
use std::time::{Duration, Instant};

#[test]
fn gpu_a_warm_renderer_builds_the_ssil_twin_of_what_an_authored_surface_draws_with() {
    let Some((mut r, dir)) = renderer("twins") else {
        return;
    };
    bake(&dir, "blue");
    let id = r.surface_shaders.pipeline_id(&r.device, Some("blue"));
    assert_ne!(id, STANDARD);
    let draw = |r: &crate::Renderer| {
        let pass = SolidPass::Opaque(&r.render_pipeline, Some(&r.primed_pipelines));
        let shaders = &r.surface_shaders;
        shaders.pick(pass, id, true, TransparentBlend::ALL[0], Facing::Ccw);
    };
    let built = |r: &crate::Renderer| {
        let ssil = &r.surface_shaders.get(id).expect("baked").ssil;
        ssil.lazies().map(|p| p.is_built()).collect::<Vec<_>>()
    };
    draw(&r);
    assert!(r.surface_shaders.ssil_twins.idle(), "headless stays lazy");

    r.surface_shaders.warm();
    draw(&r);
    let from = Instant::now();
    while !built(&r).contains(&true) && from.elapsed() < Duration::from_secs(60) {
        std::thread::sleep(Duration::from_millis(5));
    }
    // Colour alone, primed, `Ccw`.
    let twin = Facing::ALL.len();
    let only: Vec<_> = (0..built(&r).len()).map(|i| i == twin).collect();
    assert_eq!(built(&r), only, "its own twin and no other");
}
