use super::GpuPass;

#[test]
fn gpu_a_rendered_frame_reports_its_passes_when_the_adapter_has_timestamps() {
    use crate::{test_gpu, RenderView, OFFSCREEN_FORMAT};
    use rusty_scene::create::{create_entity, Primitive};
    let Some(mut renderer) = test_gpu::headless_or_skip(64, 64) else {
        return;
    };
    let mut view = RenderView::offscreen(&renderer.device, OFFSCREEN_FORMAT, 64, 64);
    let mut scene = rusty_scene::Scene::new();
    create_entity(&mut scene, "Box", Some(Primitive::Box));
    rusty_scene::create::create_live_light(&mut scene, "Sun", Primitive::DirectionalLight);
    let camera = rusty_scene::Camera::new(glam::Vec3::new(0.0, 1.0, 5.0), -90.0, 0.0);
    let target = view.color_target_view().expect("offscreen view");
    renderer.render(&mut view, &scene, &camera, &target, false);
    renderer.wait_idle();
    let times = renderer.take_gpu_times();
    if !renderer.times_gpu() {
        assert_eq!(times, None);
        return;
    }
    let times = times.expect("a waited-for frame is resolved");
    let kinds: Vec<_> = times.passes.iter().map(|(p, _)| *p).collect();
    assert!(kinds.contains(&GpuPass::Shadows), "{kinds:?}");
    assert!(kinds.contains(&GpuPass::Forward), "{kinds:?}");
    assert!(kinds.contains(&GpuPass::PostFx), "{kinds:?}");
    assert!(times.total_ms() > 0.0, "{times:?}");
    // Taken once: the same frame is never reported twice.
    assert_eq!(renderer.take_gpu_times(), None);
}
