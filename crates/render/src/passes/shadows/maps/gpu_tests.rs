use glam::{Quat, Vec3};

use super::Casting;
use crate::{RenderView, Renderer, OFFSCREEN_FORMAT};
use rusty_components::{CameraComponent, LightMode};
use rusty_scene::create::{create_entity, default_post_processing, Primitive};
use rusty_scene::{Camera, Scene};

pub(super) const RES: u32 = 64;
pub(super) const NONE: Casting = Casting {
    sun: false,
    lamps: false,
};
const SUN: Casting = Casting { sun: true, ..NONE };
pub(super) const LAMPS: Casting = Casting {
    lamps: true,
    ..NONE
};

/// A slab over a floor under a baked sun and a lamp that casts nothing, drawn with SSAO.
pub(super) fn yard() -> (Scene, u32, u32) {
    let mut scene = Scene::new();
    scene.skybox_path = String::new();
    let volume = create_entity(&mut scene, "Volume", None);
    let mut post = default_post_processing();
    post.ssao.active = true;
    scene.world.set_post_processing(volume, Some(post));
    let camera = Some(CameraComponent::default());
    scene.world.set_camera(volume, camera);
    let mut block = |at: Vec3, scale: Vec3| {
        let id = create_entity(&mut scene, "Block", Some(Primitive::Box));
        let mut t = scene.world.transform_mut(id).unwrap();
        (t.position, t.scale) = (at, scale);
    };
    block(Vec3::new(0.0, -0.5, 0.0), Vec3::new(20.0, 1.0, 20.0));
    block(Vec3::new(0.0, 1.0, 0.0), Vec3::new(2.0, 0.2, 2.0));
    let sun = create_entity(&mut scene, "Sun", Some(Primitive::DirectionalLight));
    let down = Quat::from_rotation_x(-1.2);
    scene.world.transform_mut(sun).unwrap().rotation = down;
    scene.world.light_mut(sun).unwrap().mode = LightMode::Baked;
    scene.lightmaps.took_in_baked(sun);
    let lamp = create_entity(&mut scene, "Lamp", Some(Primitive::PointLight));
    scene.world.transform_mut(lamp).unwrap().position = Vec3::new(0.5, 3.0, 0.5);
    let mut light = scene.world.light_mut(lamp).unwrap();
    (light.mode, light.cast_shadows) = (LightMode::Realtime, false);
    (light.range, light.intensity) = (12.0, 20.0);
    drop(light);
    (scene, sun, lamp)
}

pub(super) fn view(r: &Renderer) -> RenderView {
    RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, RES, RES)
}

pub(super) fn draw(r: &mut Renderer, view: &mut RenderView, scene: &Scene) -> Vec<u8> {
    let out = view.color_target_view().unwrap();
    let cam = Camera::new(Vec3::new(0.0, 5.0, 5.0), -90.0, -45.0);
    r.render(view, scene, &cam, &out, false);
    let target = view.color_target().unwrap();
    crate::readback::read_texture_rgba8(&r.device, &r.queue, target, RES, RES)
}

pub(super) fn set_casting(scene: &mut Scene, lamp: u32, on: bool) {
    scene.world.light_mut(lamp).unwrap().cast_shadows = on;
}

/// Whichever group, SSAO's or the renderer's own, hands the forward pass the maps `cast` needs.
fn first_frame_is_right(made: Casting, cast: impl Fn(&mut Scene, u32, u32)) {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    assert_eq!(
        r.shadow_renderer.made(),
        NONE,
        "a renderer starts with none"
    );
    for ssao in [true, false] {
        let (mut scene, sun, lamp) = yard();
        let volume = scene.world.ids_with_post_processing()[0];
        let post = scene.world.post_processing_mut(volume);
        post.unwrap().ssao.active = ssao;
        let mut kept = view(&r);
        let open = draw(&mut r, &mut kept, &scene);
        assert_eq!(r.shadow_renderer.made(), NONE, "nothing casts live");

        cast(&mut scene, sun, lamp);
        let first = draw(&mut r, &mut kept, &scene);
        assert_eq!(r.shadow_renderer.made(), made);
        let mut fresh = view(&r);
        let fresh = draw(&mut r, &mut fresh, &scene);
        assert!(first == fresh, "the first shadowed frame is the steady one");
        let count = |is: fn(u8, u8) -> bool| {
            let pairs = first.chunks(4).zip(open.chunks(4));
            pairs.filter(|(a, b)| is(a[0], b[0])).count()
        };
        let darker = count(|a, b| a < b.saturating_sub(10));
        let as_lit = count(|a, b| a >= b);
        assert!(as_lit > 1000, "lit past the shadow: {as_lit}");
        assert!(made == SUN || darker > 100, "shadowed: {darker}");
    }
}

#[test]
fn gpu_a_lamp_that_starts_casting_is_right_on_its_first_frame() {
    first_frame_is_right(LAMPS, |scene, _, lamp| set_casting(scene, lamp, true));
}

#[test]
fn gpu_a_sun_going_live_is_right_on_its_first_frame() {
    first_frame_is_right(SUN, |scene, sun, _| {
        scene.world.light_mut(sun).unwrap().mode = LightMode::Realtime;
    });
}

#[test]
fn gpu_a_flashing_light_makes_its_maps_once_and_the_next_scene_lets_them_go() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let (mut scene, _, lamp) = yard();
    let mut view = view(&r);
    set_casting(&mut scene, lamp, true);
    let lit = draw(&mut r, &mut view, &scene);
    let maps = r.shadow_renderer.views();
    for on in [false, true] {
        set_casting(&mut scene, lamp, on);
        let again = draw(&mut r, &mut view, &scene);
        assert!(r.shadow_renderer.views() == maps, "kept while it is off");
        assert_eq!(again == lit, on);
    }

    let (preview, ..) = yard();
    r.aside(|r| {
        draw(
            r,
            &mut RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, RES, RES),
            &preview,
        )
    });
    assert_eq!(
        r.shadow_renderer.made(),
        LAMPS,
        "a preview replaces nothing"
    );
    let (unshadowed, ..) = yard();
    let open = draw(&mut r, &mut view, &unshadowed);
    assert_eq!(r.shadow_renderer.made(), NONE);
    assert!(open != lit, "drawn unshadowed with the maps gone");
    assert!(draw(&mut r, &mut view, &scene) == lit, "and made again");
}
