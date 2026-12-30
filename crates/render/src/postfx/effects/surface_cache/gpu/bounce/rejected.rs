//! Lamps thrown out by their place and range alone: only those that light nothing.

use super::*;
use crate::gpu::shaders::{walk, ShaderRegistry};
use crate::postfx::effects::surface_cache::SurfaceCachePasses;
use rusty_components::LightType;

/// A room with a stand, under a lamp of each kind and a bulb that glows. `far`: and lamps outside
/// it, listed by its cells but reaching no surface.
fn room(far: bool) -> Scene {
    let mut scene = closed(0.0, Vec3::new(6.0, 3.0, 6.0), [0.5; 3]);
    let stand = (Vec3::new(0.5, 0.6, 0.0), Vec3::new(1.0, 1.2, 1.0));
    ssil::block(&mut scene, "stand", stand, [0.5; 3]);
    let bulb = (Vec3::new(-2.0, 0.8, 2.0), Vec3::splat(0.1));
    ssil::block(&mut scene, "bulb", bulb, BLACK);
    scene.materials.get_mut("bulb").unwrap().emissive = [100.0; 3];
    // The Area light's stand-in lights what is behind its edge as a point would.
    let near = [
        (LightType::Point, Vec3::new(-1.5, 1.0, -1.0)),
        (LightType::Spotlight, Vec3::new(1.5, 2.5, 1.5)),
        (LightType::Area, Vec3::new(1.0, 1.4, -2.8)),
        (LightType::Point, Vec3::new(0.5, 1.3, 0.0)),
    ];
    for (kind, at) in near {
        let id = ssil::lamp(&mut scene, at, 3.0);
        let mut light = scene.world.light_mut(id).unwrap();
        (light.light_type, light.cast_shadows) = (kind, true);
    }
    for i in (0..24).filter(|_| far) {
        let side = if i % 2 == 0 { 1.0 } else { -1.0 };
        let at = Vec3::new(side * 5.5, 1.5, (i / 2) as f32 * 0.4 - 2.2);
        let id = ssil::lamp(&mut scene, at, 50.0);
        scene.world.light_mut(id).unwrap().range = 2.0;
    }
    scene
}

/// The cache's passes from a copy of the shaders where a hit weighs every lamp listed.
fn weighing_all(r: &Renderer) -> SurfaceCachePasses {
    let dir = rusty_test_support::temp::dir().join("rusty-3280");
    let base = rusty_shadergen::engine_shader_dir();
    for name in walk(std::path::Path::new(base)) {
        let to = dir.join(&name);
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        let mut source = std::fs::read_to_string(format!("{base}/{name}")).unwrap();
        if name == "surface_cache/lamps.wgsl" {
            let asked = "if (unlit(";
            assert_eq!(source.matches(asked).count(), 2, "both walks'");
            source = source.replace(asked, "if (false && unlit(");
        }
        std::fs::write(to, source).unwrap();
    }
    let mut registry = ShaderRegistry::new(dir.to_string_lossy().into_owned());
    let shade = &r.post_passes.ray_shade.layout;
    let passes = SurfaceCachePasses::new(&r.device, &mut registry, shade);
    std::fs::remove_dir_all(&dir).ok();
    passes
}

/// Each patch's light, by its place.
fn lit(r: &mut Renderer, scene: &Scene) -> Vec<([u32; 6], Vec3)> {
    let mut view = ssil::view(r);
    let eye = Camera::new(Vec3::new(2.5, 1.5, 2.5), -135.0, -10.0);
    frames(r, &mut view, scene, &eye, SETTLED);
    let all = slots(r, &view);
    let held = all.iter().filter(|p| p.blended > 0);
    let mut held: Vec<_> = held
        .map(|p| {
            let ([x, y, z], [a, b, c]) = (p.position, p.normal);
            ([x, y, z, a, b, c].map(f32::to_bits), p.irradiance())
        })
        .collect();
    held.sort_by_key(|p| p.0);
    held
}

#[test]
fn gpu_lamps_out_of_reach_change_no_light_nor_does_weighing_them() {
    let Some(mut r) = renderer() else {
        return;
    };
    let [near, many] = [false, true].map(|far| lit(&mut r, &room(far)));
    r.post_passes.surface_cache = weighing_all(&r);
    let weighed = lit(&mut r, &room(true));
    let mean = near.iter().map(|p| p.1.x).sum::<f32>() / near.len() as f32;
    assert!(near.len() > 500 && mean > 0.05, "{} of {mean}", near.len());
    for (other, name) in [(many, "with far lamps"), (weighed, "all weighed")] {
        assert_eq!(near.len(), other.len(), "{name}");
        let apart = near.iter().zip(&other).filter(|(a, b)| a != b).count();
        eprintln!("[surface cache] {name}: {apart} of {} differ", near.len());
        assert_eq!(apart, 0, "{name}");
    }
}
