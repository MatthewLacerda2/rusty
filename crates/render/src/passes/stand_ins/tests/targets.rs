//! What a stand-in writes beside its colour: its motion, and no reflection.

#[path = "cached.rs"]
mod cached;
#[path = "ssil.rs"]
mod ssil;

use super::*;
use rusty_components::{
    CameraComponent, MaterialAsset, MaterialComponent, PostProcessingComponent, Ssr,
};
use rusty_core::color::f16_to_f32;
use rusty_scene::create::{create_entity, default_post_processing, Primitive};

/// A camera with these effects, the others off.
fn filmed(motion_blur_active: bool, ssr: Ssr) -> Scene {
    let mut scene = dark();
    let cam = scene.add_entity("Camera".to_string());
    let lens = CameraComponent {
        motion_blur_active,
        ..Default::default()
    };
    scene.world.set_camera(cam, Some(lens));
    let mut volume: PostProcessingComponent = default_post_processing();
    (volume.bloom.active, volume.ssao.active) = (false, false);
    volume.ssr = ssr;
    scene.world.set_post_processing(cam, Some(volume));
    scene
}

/// A mirror floor, and a glowing wall across its far end for it to show.
fn mirrored(ssr: bool) -> Scene {
    let reflections = Ssr {
        active: ssr,
        min_smoothness: 0.3,
        ..Default::default()
    };
    let mut scene = filmed(false, reflections);
    let floor = create_entity(&mut scene, "Floor", Some(Primitive::Box));
    {
        let mut t = scene.world.transform_mut(floor).expect("placed");
        (t.position, t.scale) = (Vec3::new(0.0, -0.8, -10.0), Vec3::new(20.0, 0.1, 30.0));
    }
    let lamp = create_entity(&mut scene, "Lamp", Some(Primitive::Box));
    {
        let mut t = scene.world.transform_mut(lamp).expect("placed");
        (t.position, t.scale) = (Vec3::new(0.0, 0.0, -14.0), Vec3::new(9.0, 4.0, 0.5));
    }
    let mirror = MaterialAsset {
        metallic: 1.0,
        roughness: 0.0,
        ..Default::default()
    };
    let glow = MaterialAsset {
        emissive: [1.0; 3],
        ..Default::default()
    };
    for (id, name, asset) in [(floor, "mirror", mirror), (lamp, "glow", glow)] {
        scene.materials.insert(name.into(), asset);
        let worn = Some(MaterialComponent::new(name.to_string()));
        scene.world.set_material(id, worn);
    }
    scene
}

/// Its top lies just over the mirror floor, so a reflection left under it would show the lamp.
const LOW: Block = block(Vec3::new(0.0, -1.7, -7.0));

fn lower(px: &[u8]) -> [i32; 3] {
    let at = ((RES * 5 / 8 * RES + RES / 2) * 4) as usize;
    [0, 1, 2].map(|c| i32::from(px[at + c]))
}

#[test]
fn gpu_a_stand_in_before_a_mirror_shows_no_reflection() {
    let Some(mut r) = renderer() else { return };
    let shown = |r: &mut Renderer, ssr| {
        let (bare, _) = shot(r, &mirrored(ssr), &eye());
        let town = Town::spoilt(mirrored(ssr), &[LOW], |_| {});
        let (covered, counters) = shot(r, &town.scene, &eye());
        assert_eq!(counters.ssr_surface_passes, u32::from(ssr));
        assert_eq!(counters.stand_ins, 1);
        eprintln!("[stand-in] wall {:?}", centre(&bare));
        (lower(&bare), lower(&covered))
    };
    let (off, covered_off) = shown(&mut r, false);
    let (on, covered_on) = shown(&mut r, true);
    eprintln!("[stand-in] floor {off:?} to {on:?}, covered {covered_off:?} to {covered_on:?}");
    assert!(on[0] > off[0] + 40, "the floor reflects the lamp");
    assert_eq!(covered_off, covered_on);
}

/// The velocity texel at the frame's centre: motion, depth, stack.
fn motion(r: &Renderer, view: &RenderView) -> [f32; 4] {
    let target = view
        .post_fx
        .motion
        .active_target()
        .expect("a velocity target");
    let bytes = readback::read_texture_bytes(&r.device, &r.queue, &target.texture, (RES, RES), 8);
    let at = ((RES / 2 * RES + RES / 2) * 8) as usize;
    std::array::from_fn(|c| {
        f16_to_f32(u16::from_le_bytes([
            bytes[at + c * 2],
            bytes[at + c * 2 + 1],
        ]))
    })
}

#[test]
fn gpu_a_stand_in_writes_the_camera_s_motion_and_an_origin_shift_is_none() {
    let Some(mut r) = renderer() else { return };
    let blurred = filmed(
        true,
        Ssr {
            active: false,
            ..Default::default()
        },
    );
    let mut town = Town::spoilt(blurred, &[block(AHEAD)], |_| {});
    let mut view = RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, RES, RES);
    let out = view.color_target_view().expect("a target");
    let mut at = |r: &mut Renderer, scene: &Scene, eye: Vec3| {
        let eye = Camera::new(eye, -90.0, 0.0);
        r.render(&mut view, scene, &eye, &out, false);
        motion(r, &view)
    };
    at(&mut r, &town.scene, Vec3::ZERO);
    let still = at(&mut r, &town.scene, Vec3::ZERO);
    assert!(
        still[0].abs() < 1e-3 && (still[2] - 5.0).abs() < 0.1,
        "{still:?}"
    );
    let moved = at(&mut r, &town.scene, Vec3::X * 0.2);
    assert!(moved[0] < -0.02, "the box slides left: {moved:?}");
    let by = town.scene.shift_origin(glam::IVec3::new(2, 0, 0));
    let shifted = at(&mut r, &town.scene, by + Vec3::X * 0.2);
    assert!(shifted[0].abs() < 1e-3, "{shifted:?}");
}
