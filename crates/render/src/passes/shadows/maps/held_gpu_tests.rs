use super::gpu_tests::{draw, set_casting, view, yard, NONE, RES};
use crate::Renderer;
use glam::Vec3;
use rusty_components::{LightMode, MaterialAsset, MaterialComponent, RefractionModel, RenderMode};
use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::Scene;

/// What the device still holds of the maps, whoever holds it.
fn held(r: &Renderer) -> u64 {
    let _ = r.device.poll(wgpu::PollType::wait_indefinitely());
    let report = r.device.generate_allocator_report();
    let report = report.expect("Vulkan reports");
    let maps = report.allocations.iter().filter(|a| {
        a.name.starts_with("Shadow Cascade Depth") || a.name.starts_with("Shadow Atlas")
    });
    maps.map(|a| a.size).sum()
}

/// Water makes the translucents' group, SSAO the opaque pass's; both bind the maps.
fn shadowed_yard() -> Scene {
    let (mut scene, sun, lamp) = yard();
    scene.world.light_mut(sun).unwrap().mode = LightMode::Realtime;
    set_casting(&mut scene, lamp, true);
    let pane = create_entity(&mut scene, "Pane", Some(Primitive::Box));
    scene.world.transform_mut(pane).unwrap().position = Vec3::new(0.0, 2.0, 2.0);
    let water = Some(MaterialComponent::new("water"));
    scene.world.set_material(pane, water);
    let water = MaterialAsset {
        render_mode: RenderMode::Transparent,
        alpha: 0.5,
        refraction_model: RefractionModel::Planar,
        ..MaterialAsset::default()
    };
    scene.materials.insert("water".into(), water);
    scene
}

#[test]
fn gpu_no_view_holds_the_maps_a_scene_without_shadows_let_go() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let stand_ins = 1 << 20;
    assert!(held(&r) < stand_ins, "a renderer starts with stand-ins");
    let shadowed = shadowed_yard();
    let (mut drawn, mut idle) = (view(&r), view(&r));
    for view in [&mut drawn, &mut idle] {
        draw(&mut r, view, &shadowed);
        assert_eq!(r.frame_counters.opaque_copies, 1);
        assert!(r.frame_counters.ssao_samples > 0);
    }
    let maps = held(&r);
    assert!(maps >= 64 << 20, "the maps in use take {maps}");

    let (mut menu, ..) = yard();
    let volume = menu.world.ids_with_post_processing()[0];
    menu.world.set_post_processing(volume, None);
    draw(&mut r, &mut drawn, &menu);
    assert_eq!(r.frame_counters.ssao_samples, 0);
    assert_eq!(r.shadow_renderer.made(), NONE);
    let left = held(&r);
    assert!(left < stand_ins, "a view still holds {left} bytes of maps");
}
