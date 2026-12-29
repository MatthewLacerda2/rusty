use crate::gpu::pipelines::surface::cut_depth_tests::{frame, ground_halves, slab_yard, RES};
use rusty_asset::MapRef;
use rusty_components::RenderMode;

#[test]
fn gpu_a_cutout_caster_casts_no_shadow_where_its_texels_are_clear() {
    let albedo = image::RgbaImage::from_fn(4, 1, |x, _| {
        image::Rgba([255, 255, 255, 255 * (x / 2) as u8])
    });
    let path =
        rusty_test_support::temp::dir().join(format!("rusty_cutout_{}.png", std::process::id()));
    albedo.save(&path).expect("albedo written");
    let Some(mut r) = crate::test_gpu::headless_or_skip(32, 32) else {
        return;
    };
    let (mut scene, slab) = slab_yard(None);
    let key = scene.ensure_material_key(slab).unwrap();
    let map = path.to_string_lossy().into_owned();
    scene.materials.get_mut(&key).unwrap().base_color_map = Some(MapRef::from(map));
    scene.materials.get_mut(&key).unwrap().alpha_cutoff = 0.5;

    let mut halves = |mode| {
        scene.materials.get_mut(&key).unwrap().render_mode = mode;
        ground_halves(&mut r, &scene)
    };
    let opaque = halves(RenderMode::Opaque);
    let [clear, solid] = halves(RenderMode::Cutout);
    let _ = std::fs::remove_file(&path);
    eprintln!("[cutout shadow] opaque {opaque:?}; cutout: clear {clear:.1}, solid {solid:.1}");
    assert!(
        (opaque[0] - opaque[1]).abs() < 5.0,
        "control: opaque shades both halves"
    );
    assert!(
        (solid - opaque[1]).abs() < 5.0,
        "the opaque texels still shade"
    );
    assert!(clear > solid + 20.0, "the clear texels cast no shadow");
}

/// The middle of the slab's -X and +X halves, seen from over it.
fn from_above(r: &mut crate::Renderer, scene: &rusty_scene::Scene) -> [[u8; 3]; 2] {
    [-1.5, 1.5].map(|x| {
        let eye = glam::Vec3::new(x, 5.0, 0.0);
        let px = frame(r, scene, &rusty_scene::Camera::new(eye, -90.0, -89.9));
        let mid = px.len() / 2 + px.len() / (2 * RES as usize);
        [px[mid], px[mid + 1], px[mid + 2]]
    })
}

#[test]
fn gpu_a_cutouts_vertex_alpha_clips_its_shadow_its_depth_and_its_colour() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(32, 32) else {
        return;
    };
    let (mut scene, slab) = slab_yard(None);
    // A prepass runs for SSAO.
    let mut volume = rusty_scene::create::default_post_processing();
    (volume.ssao.active, volume.bloom.active) = (true, false);
    let cam = scene.add_entity("Camera".to_string());
    scene.world.set_camera(cam, Some(Default::default()));
    scene.world.set_post_processing(cam, Some(volume));
    let key = scene.ensure_material_key(slab).unwrap();
    let m = scene.materials.get_mut(&key).unwrap();
    (m.render_mode, m.alpha_cutoff) = (RenderMode::Cutout, 0.5);
    (m.base_color, m.emissive) = ([0.0; 3], [4.0, 0.0, 0.0]);
    let whole = ground_halves(&mut r, &scene);
    let red = |p: [u8; 3]| p[0] > p[1].saturating_add(60);
    let covered = from_above(&mut r, &scene);
    assert!(covered.map(red) == [true; 2], "control: {covered:?}");
    // Clear at -X, whole at +X, crossing the cutoff at the middle.
    crate::test_gpu::paint(&mut scene, slab, |v| {
        [255, 255, 255, 255 * u8::from(v.position[0] > 0.0)]
    });
    let [clear, solid] = ground_halves(&mut r, &scene);
    let [through, slab_top] = from_above(&mut r, &scene);
    crate::test_gpu::show_paint(&mut scene, slab, false);
    let unread = (
        ground_halves(&mut r, &scene),
        from_above(&mut r, &scene).map(red),
    );
    assert!(
        (unread.0[0] - whole[0]).abs() < 5.0,
        "{unread:?}, {whole:?}"
    );
    assert_eq!(unread.1, [true; 2], "whole where its colours are not read");
    scene.world.set_mesh(slab, None);
    let [ground, _] = from_above(&mut r, &scene);
    eprintln!("[vertex alpha] whole {whole:?}; clear {clear:.1}, solid {solid:.1}; {through:?} on {ground:?}, {slab_top:?}");
    assert!(
        (solid - whole[1]).abs() < 5.0,
        "the solid half still shades"
    );
    assert!(clear > solid + 20.0, "the clear half casts no shadow");
    assert!(red(slab_top), "{slab_top:?}");
    let near = |c: usize| through[c].abs_diff(ground[c]) <= 6;
    assert!(
        (0..3).all(near),
        "the ground shows through the clear half: {through:?} against {ground:?}"
    );
}
