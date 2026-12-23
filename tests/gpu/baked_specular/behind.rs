//! A surface seen from behind. The bake lights a `Both` one's front only: its back shows that
//! light, the page's direction mirrored with its normals, so a normal-mapped back reads what
//! the non-directional bake gives, reshaped a little, never many times brighter or black. A
//! `Back` one is baked on the side it draws: no mirror, and it keeps its lobe.

use glam::{Quat, Vec3};
use rusty::components::{LightMode, MaterialAsset, RenderFace};
use rusty::scene::{Camera, Scene};

use super::{bake, lamp, plane, point, shot, SIZE};

/// A normal map whose low-U half tilts about 35° toward -tangent, the rest toward +tangent.
fn bumps(path: &std::path::Path) {
    let img = image::RgbaImage::from_fn(64, 64, |x, _| match x < 32 {
        true => image::Rgba([64, 128, 218, 255]),
        false => image::Rgba([192, 128, 218, 255]),
    });
    img.save(path).expect("write normal map");
}

fn scene(name: &str, render_face: RenderFace, lamp_at: Vec3) -> Scene {
    let dir = crate::temp::dir().join(format!("rusty_gpu_baked_spec_{name}_map"));
    std::fs::create_dir_all(&dir).unwrap();
    let map = dir.join("bumps.png");
    bumps(&map);
    let mut scene = Scene::new();
    crate::gpu::black_sky(&mut scene);
    scene.ambient_intensity = 0.0;
    let material = MaterialAsset {
        base_color: [0.8; 3],
        roughness: 0.25,
        normal_map: Some(map.to_string_lossy().into_owned().into()),
        render_face,
        ..MaterialAsset::default()
    };
    plane(
        &mut scene,
        "panel",
        Vec3::ZERO,
        Quat::IDENTITY,
        0.2,
        material,
    );
    lamp(&mut scene, lamp_at, Quat::IDENTITY, point(LightMode::Baked));
    scene
}

fn from_behind(directional: bool, face: RenderFace, lamp_at: Vec3) -> Option<Vec<f32>> {
    let name = format!("behind_{}_{directional}", face.name());
    below(scene(&name, face, lamp_at), &name, directional)
}

fn below(mut scene: Scene, name: &str, directional: bool) -> Option<Vec<f32>> {
    bake(&mut scene, name, directional, super::DENSITY);
    let camera = Camera::new(Vec3::new(0.0, -2.0, 0.0), 0.0, 89.9);
    shot(&scene, &camera, name)
}

/// Mean of the top and bottom thirds: the normal map's halves run along X, vertical looking up.
fn halves(img: &[f32]) -> [f32; 2] {
    let band = |ys: std::ops::Range<u32>| {
        let rows = &img[(ys.start * SIZE) as usize..(ys.end * SIZE) as usize];
        rows.iter().sum::<f32>() / rows.len() as f32
    };
    [band(0..SIZE / 3), band(SIZE - SIZE / 3..SIZE)]
}

#[test]
fn a_two_sided_back_face_reads_its_front_s_baked_light() {
    let Some(lobed) = from_behind(true, RenderFace::Both, Vec3::Y) else {
        return;
    };
    let plain = halves(&from_behind(false, RenderFace::Both, Vec3::Y).unwrap());
    let lobed = halves(&lobed);
    eprintln!("[baked-spec] behind: directional {lobed:?}, plain {plain:?}");
    for (d, p) in lobed.iter().zip(&plain) {
        assert!(*p > 10.0, "the front's baked light shows behind: {p:.1}");
        let ratio = d / p;
        assert!(
            (0.7..1.1).contains(&ratio),
            "reshaped a little, not many times over or black: {ratio:.2}"
        );
    }
}

#[test]
fn a_back_surface_reads_the_light_of_the_side_it_draws() {
    let from = |directional| from_behind(directional, RenderFace::Back, Vec3::NEG_Y);
    let Some(lobed) = from(true) else {
        return;
    };
    let (lobed, plain) = (halves(&lobed), halves(&from(false).unwrap()));
    eprintln!("[baked-spec] back: directional {lobed:?}, plain {plain:?}");
    for (d, p) in lobed.iter().zip(&plain) {
        assert!(*p > 10.0, "lit on the side it draws: {p:.1}");
        let ratio = d / p;
        assert!((0.7..1.1).contains(&ratio), "reshaped a little: {ratio:.2}");
    }
}

#[test]
fn a_back_surface_keeps_the_highlight_of_the_side_it_draws() {
    let from = |directional| {
        let name = format!("back_smooth_{directional}");
        let mut scene = scene(&name, RenderFace::Back, Vec3::NEG_Y);
        scene.materials.get_mut("panel").unwrap().normal_map = None;
        below(scene, &name, directional)
    };
    let Some(lobed) = from(true) else {
        return;
    };
    let (_, _, gain) = super::peak(&lobed, &from(false).unwrap());
    eprintln!("[baked-spec] back: the lobe adds {gain:.1}");
    assert!(gain > 20.0, "a highlight: {gain:.1}");
}
