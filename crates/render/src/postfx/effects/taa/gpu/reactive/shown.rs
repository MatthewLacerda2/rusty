//! What a still translucent shows, moving: in its reflection, and under an overlay camera.

use glam::Vec3;

use super::still::{glass, still, tick, Pane};
use rusty_components::particle::{Particle, ParticleEmitterComponent};
use rusty_components::{
    CameraComponent, CanvasComponent, CanvasRenderMode, MaterialAsset, MaterialComponent,
    RefractionModel,
};
use rusty_components::{RenderMode, Ssr, SsrTracing};
use rusty_scene::create::{create_entity, default_post_processing, Primitive};
use rusty_scene::{Camera, ClearFlags};

const VIEWMODEL: u8 = 7;
/// In view, and well off the pane.
const ASIDE: Vec3 = Vec3::new(3.0, 0.0, -6.5);
const OUT_OF_VIEW: Vec3 = Vec3::new(0.0, 0.0, 12.0);

fn pool() -> MaterialAsset {
    MaterialAsset {
        roughness: 0.0,
        receive_ssr: Some(true),
        ..glass()
    }
}

fn reflecting(p: &mut Pane, i: u32, tracing: SsrTracing, on: bool) {
    if i > 0 {
        return;
    }
    p.scene.world.transform_mut(p.pane).unwrap().scale = Vec3::new(0.8, 0.8, 0.1);
    let mut volume = default_post_processing();
    (volume.bloom.active, volume.ssao.active) = (false, false);
    volume.ssr = Ssr {
        active: on,
        tracing,
        ..Default::default()
    };
    let cam = p.scene.world.ids_with_camera()[0];
    p.scene.world.set_post_processing(cam, Some(volume));
}

fn put(p: &mut Pane, at: Vec3) {
    p.scene.world.transform_mut(p.crate_).unwrap().position = at;
}

#[test]
fn gpu_a_pool_tracing_ssr_is_still_until_something_in_view_moves() {
    let Some(mut r) = super::super::fixture::renderer() else {
        return;
    };
    let march = SsrTracing::RayMarching;
    let rest = move |p: &mut Pane, i| reflecting(p, i, march, true);
    assert!(still(&mut r, &pool(), &rest), "nothing moved");
    let aside = |on: bool| {
        move |p: &mut Pane, i: u32| {
            reflecting(p, i, march, on);
            put(p, ASIDE + 0.05 * i as f32 * Vec3::Y);
        }
    };
    assert!(!still(&mut r, &pool(), &aside(true)), "a crate slid beside");
    assert!(still(&mut r, &pool(), &aside(false)), "SSR is off");
    let plain = MaterialAsset {
        receive_ssr: Some(false),
        ..pool()
    };
    assert!(still(&mut r, &plain, &aside(true)), "it traces nothing");
    let unseen = move |p: &mut Pane, i: u32| {
        reflecting(p, i, march, true);
        put(p, OUT_OF_VIEW + 0.05 * i as f32 * Vec3::Y);
    };
    assert!(still(&mut r, &pool(), &unseen), "the march cannot see it");
}

/// A row of boxes in view beside the pane, one fewer each frame.
fn vanishing(p: &mut Pane, i: u32) {
    if i == 0 {
        for n in 0..12 {
            let id = create_entity(&mut p.scene, &format!("bit {n}"), Some(Primitive::Box));
            let mut t = p.scene.world.transform_mut(id).unwrap();
            (t.position, t.scale) = (ASIDE + 0.2 * n as f32 * Vec3::Y, Vec3::splat(0.1));
        }
    }
    let bit = p.scene.find_entity_by_name(&format!("bit {i}")).unwrap();
    p.scene.world.set_active(bit, false);
}

#[test]
fn gpu_a_pool_tracing_ssr_is_not_still_while_what_it_shows_vanishes() {
    let Some(mut r) = super::super::fixture::renderer() else {
        return;
    };
    let vanish = |p: &mut Pane, i: u32| {
        reflecting(p, i, SsrTracing::RayMarching, true);
        vanishing(p, i);
    };
    assert!(!still(&mut r, &pool(), &vanish));
}

#[test]
fn gpu_a_ball_is_not_still_while_what_it_may_show_vanishes() {
    let Some(mut r) = super::super::fixture::renderer() else {
        return;
    };
    let ball = MaterialAsset {
        refraction_model: RefractionModel::Sphere,
        ..scope()
    };
    assert!(!still(&mut r, &ball, &vanishing));
    assert!(still(&mut r, &glass(), &vanishing), "it refracts nothing");
}

#[test]
fn gpu_a_pool_under_mixed_is_not_still_while_something_out_of_view_moves() {
    let Some(mut r) = super::super::fixture::renderer() else {
        return;
    };
    let unseen = |speed: f32| {
        move |p: &mut Pane, i: u32| {
            reflecting(p, i, SsrTracing::Mixed, true);
            put(p, OUT_OF_VIEW + speed * i as f32 * Vec3::Y);
        }
    };
    assert!(still(&mut r, &pool(), &unseen(0.0)), "nothing moved");
    assert!(!still(&mut r, &pool(), &unseen(0.05)), "a ray may hit it");
}

#[test]
fn gpu_a_ball_tracing_its_rays_is_not_still_while_something_out_of_view_moves() {
    let Some(mut r) = super::super::fixture::renderer() else {
        return;
    };
    let ball = |ray_traced_refraction: bool| MaterialAsset {
        refraction_model: RefractionModel::Sphere,
        ray_traced_refraction,
        ..scope()
    };
    let unseen = |p: &mut Pane, i: u32| put(p, OUT_OF_VIEW + 0.05 * i as f32 * Vec3::Y);
    assert!(!still(&mut r, &ball(true), &unseen), "a ray may hit it");
    assert!(still(&mut r, &ball(false), &unseen), "the march cannot");
    let rest = |p: &mut Pane, _: u32| put(p, OUT_OF_VIEW);
    assert!(still(&mut r, &ball(true), &rest), "nothing moved");
}

/// The pane on a viewmodel camera of its own, which the world's camera does not draw.
fn viewmodel(p: &mut Pane, i: u32) {
    if i > 0 {
        return;
    }
    let world = p.scene.world.ids_with_camera()[0];
    p.scene.world.camera_mut(world).unwrap().culling_mask = !(1 << VIEWMODEL);
    let overlay = p.scene.add_entity("ViewmodelCamera".to_string());
    let lens = CameraComponent {
        render_order: 1,
        clear_flags: ClearFlags::DepthOnly,
        culling_mask: 1 << VIEWMODEL,
        ..Default::default()
    };
    p.scene.world.set_camera(overlay, Some(lens));
    p.scene.world.set_layer(p.pane, VIEWMODEL);
}

fn scope() -> MaterialAsset {
    MaterialAsset {
        refraction_model: RefractionModel::Planar,
        thickness: 0.2,
        ..glass()
    }
}

#[test]
fn gpu_a_viewmodels_scope_is_still_until_the_world_under_it_moves() {
    let Some(mut r) = super::super::fixture::renderer() else {
        return;
    };
    let rest = |p: &mut Pane, i| {
        viewmodel(p, i);
        tick(p, i);
    };
    assert!(still(&mut r, &scope(), &rest), "nothing moved");
    let behind = |p: &mut Pane, i| {
        viewmodel(p, i);
        p.shift(p.crate_, 0.05);
    };
    assert!(!still(&mut r, &scope(), &behind), "a crate ran past");
    assert!(still(&mut r, &glass(), &behind), "it refracts nothing");
    let smoke = |p: &mut Pane, i| {
        viewmodel(p, i);
        let mut e = ParticleEmitterComponent::default();
        let at = Vec3::new(0.05 * i as f32, 0.0, -6.0);
        e.runtime.particles = vec![Particle::at(at, 0.4, [1.0; 4], 99.0)];
        p.scene.world.set_particles(p.crate_, Some(e));
    };
    assert!(!still(&mut r, &scope(), &smoke), "smoke drifted past");
    let window = |p: &mut Pane, i| {
        viewmodel(p, i);
        let look = MaterialAsset {
            render_mode: RenderMode::Transparent,
            alpha: 0.5,
            ..MaterialAsset::default()
        };
        p.scene.materials.insert("window".into(), look);
        let worn = MaterialComponent::new("window".to_string());
        p.scene.world.set_material(p.crate_, Some(worn));
        p.shift(p.crate_, 0.05);
    };
    assert!(!still(&mut r, &scope(), &window), "a window slid past");
    let screen = |p: &mut Pane, i| {
        viewmodel(p, i);
        let world = CanvasComponent {
            render_mode: CanvasRenderMode::WorldSpace,
            ..Default::default()
        };
        p.scene.world.set_canvas(p.crate_, Some(world));
        let image = rusty_components::ImageComponent::default();
        p.scene.world.set_image(p.crate_, Some(image));
    };
    assert!(!still(&mut r, &scope(), &screen), "a screen may change");
}

#[test]
fn gpu_a_viewmodels_glass_is_not_still_while_the_worlds_camera_moves() {
    let Some(mut r) = super::super::fixture::renderer() else {
        return;
    };
    let walk = |p: &mut Pane, i| {
        viewmodel(p, i);
        p.cam.position.x += 0.05;
    };
    let turn = |p: &mut Pane, i| {
        viewmodel(p, i);
        p.cam = Camera::new(Vec3::ZERO, -90.0 + 0.3 * i as f32, 0.0);
    };
    for look in [glass(), scope()] {
        assert!(!still(&mut r, &look, &walk), "it walked");
        assert!(!still(&mut r, &look, &turn), "it turned");
    }
}
