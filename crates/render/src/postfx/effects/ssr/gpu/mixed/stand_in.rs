use super::super::fixture::MIRROR;
use super::{mean, room, shot};
use crate::rays::Path;
use rusty_components::RenderMode;
use rusty_scene::lighting::lightmap_set::LightmapEntry;
use rusty_scene::Scene;

/// The room's cube as leaves, `named` a red box for its rays, under a white ambient.
fn leaves(named: bool, still: bool) -> Scene {
    let mut s = room(MIRROR, still, |_| {});
    s.ambient_color = glam::Vec3::splat(1.0);
    s.ambient_intensity = 1.0;
    let cube = s.materials.get_mut("cube").unwrap();
    (cube.render_mode, cube.emissive) = (RenderMode::Cutout, [0.0; 3]);
    let id = s.find_entity_by_name("Cube").unwrap();
    let mut mesh = s.world.mesh_mut(id).unwrap();
    mesh.ray_mesh = named.then(|| "Box".to_string());
    mesh.ray_mesh_color = [1.0, 0.02, 0.02];
    drop(mesh);
    s
}

fn is_red([r, g, b]: [i32; 3]) -> bool {
    r > 2 * g && r > 2 * b && r > 40
}

#[test]
fn gpu_mixed_reflects_a_ray_mesh_in_its_colour_through_both_paths() {
    let Some(mut r) = super::super::fixture::renderer() else {
        return;
    };
    for path in [Path::Shader, Path::Hardware] {
        if !r.trace_through(path) {
            return;
        }
        for still in [true, false] {
            let [bare, named] = [false, true].map(|on| mean(&shot(&mut r, &leaves(on, still))));
            eprintln!("[ssr] {path:?} still {still}: {bare:?} without, {named:?} with");
            assert!(!is_red(bare), "{bare:?}: leaves are not hit");
            assert!(is_red(named), "{named:?}: the box is");
        }
    }
}

/// `scene`'s cube on a green lightmap page, reflected.
fn lightmapped(r: &mut crate::Renderer, scene: &mut Scene) -> [i32; 3] {
    let id = scene.find_entity_by_name("Cube").unwrap();
    let page =
        rusty_test_support::temp::dir().join(format!("ray_mesh_page_{}.png", std::process::id()));
    let green = image::RgbaImage::from_pixel(8, 8, image::Rgba([0, 255, 0, 255]));
    green.save(&page).unwrap();
    scene.lightmaps.pages = vec![page.to_string_lossy().into_owned()];
    scene.lightmaps.insert(LightmapEntry {
        entity: id,
        page: 0,
        scale_offset: [1.0, 1.0, 0.0, 0.0],
    });
    let got = mean(&shot(r, scene));
    let _ = std::fs::remove_file(&page);
    got
}

/// Its texels lie on the leaves, not on the shape.
#[test]
fn gpu_mixed_reads_no_lightmap_on_a_ray_mesh() {
    let Some(mut r) = super::super::fixture::renderer() else {
        return;
    };
    let mut scene = leaves(true, true);
    let want = mean(&shot(&mut r, &scene));
    assert_eq!(lightmapped(&mut r, &mut scene), want);
}

/// A dark hall under a bright sky ambient.
#[test]
fn gpu_mixed_lights_a_lightmapped_mesh_s_ray_mesh_by_the_probes() {
    let Some(mut r) = super::super::fixture::renderer() else {
        return;
    };
    let ambient = mean(&shot(&mut r, &leaves(true, true)));
    let [mover, still] = [false, true].map(|still| {
        let mut scene = leaves(true, still);
        let probe = scene.probes.add_probe(super::ABOVE);
        scene.probes.probes_mut()[probe].sh.coeffs[0] = [0.1; 3];
        match still {
            true => lightmapped(&mut r, &mut scene),
            false => mean(&shot(&mut r, &scene)),
        }
    });
    eprintln!("[ssr] {ambient:?} by the ambient, {mover:?} a mover's, {still:?} lightmapped");
    assert!(2 * still[0] < ambient[0], "{still:?}, not {ambient:?}");
    let apart = (0..3).map(|c| (still[c] - mover[c]).abs()).max();
    assert!(apart <= Some(2), "{still:?}, a mover's {mover:?}");
}
