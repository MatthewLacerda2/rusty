//! The light the opaque pass takes under a normal map, and the way it comes from.

use super::*;
use crate::motion::gpu_fixture::f16_to_f32;
use crate::readback::read_mip_bytes;

/// The back wall under a map of one normal, turned `y` of the way along its bitangent.
fn mapped(on: bool, y: Option<f32>) -> Scene {
    let mut scene = room(on, WHITE);
    scene.ambient_color = Vec3::ZERO;
    let Some(y) = y else { return scene };
    let byte = |v: f32| ((v * 0.5 + 0.5) * 255.0).round() as u8;
    let texel = [128, byte(y), byte((1.0 - y * y).sqrt()), 255];
    let name = format!("rusty_cache_{}_{y}.png", std::process::id());
    let path = rusty_test_support::temp::dir().join(name);
    let map = image::RgbaImage::from_pixel(4, 4, image::Rgba(texel));
    map.save(&path).unwrap();
    let back = scene.materials.get_mut("back").unwrap();
    back.normal_map = Some(path.to_string_lossy().into_owned().into());
    scene
}

/// The way the light comes from, by pixel.
fn ways(r: &Renderer, view: &RenderView) -> Vec<Vec3> {
    let cache = view.post_fx.targets.get::<SurfaceCache>().expect("runs");
    let full = &cache.sized.value().expect("drawn").screen.full;
    let bytes = read_mip_bytes(&r.device, &r.queue, (full, 0, 1), (W, H), 8);
    let half = |t: &[u8], at| f16_to_f32(u16::from_le_bytes([t[at], t[at + 1]]));
    let texel = |t: &[u8]| Vec3::from([0, 2, 4].map(|at| half(t, at)));
    bytes.chunks_exact(8).map(texel).collect()
}

/// The wall is lit by the sun's patch on the floor alone, from below it.
#[test]
fn gpu_a_normal_mapped_wall_is_brighter_where_it_leans_to_the_bounced_light() {
    let Some(mut r) = renderer() else {
        return;
    };
    // Which of the two maps leans to the floor, as a lamp down there lights it.
    let mut lamplit = |y| {
        let mut scene = mapped(false, Some(y));
        ssil::lamp(&mut scene, Vec3::new(0.5, 0.3, -4.8), 6.0);
        at(&ssil::settled(&mut r, &scene, 2), UNLIT).x
    };
    let (one, other) = (lamplit(0.6), lamplit(-0.6));
    assert!(one.max(other) > 2.0 * one.min(other), "{one} {other}");
    let down = if one > other { 0.6 } else { -0.6 };
    one_bounce(|| {
        let mut lit = |y| {
            let mut scene = mapped(true, y);
            for id in scene.world.ids_with_post_processing() {
                let mut volume = scene.world.post_processing_mut(id).unwrap();
                volume.surface_cache.intensity = 4.0;
            }
            at(&ssil::settled(&mut r, &scene, SETTLED), UNLIT).x
        };
        let [flat, to, off] = [None, Some(down), Some(-down)].map(&mut lit);
        eprintln!("[surface cache] a flat wall {flat}, leaning to the light {to}, off it {off}");
        // lavapipe: 1.06 and 0.74 of the flat wall's.
        assert!(to > 1.03 * flat && off < 0.85 * flat, "{flat} {to} {off}");
    });
}

#[test]
fn gpu_a_wall_with_no_map_takes_the_light_as_it_was_gathered() {
    let Some(mut r) = renderer() else {
        return;
    };
    let dark = at(&ssil::settled(&mut r, &mapped(false, None), 2), UNLIT);
    let mut view = ssil::view(&r);
    let (scene, eye) = (mapped(true, None), ssil::eye(0.0));
    frames(&mut r, &mut view, &scene, &eye, SETTLED);
    let lit = at(&ssil::draw(&mut r, &mut view, &scene, &eye), UNLIT) - dark;
    let (x, y) = ssil::pixel_at(UNLIT, 0.0);
    let gathered = corner::read(&r, &view)[(y * W + x) as usize];
    let taken = gathered * WHITE[0] * 0.96;
    eprintln!("[surface cache] a flat wall: {lit}, of the light {taken}");
    // lavapipe: within 0.5%.
    assert!((lit / taken - 1.0).abs().max_element() < 0.02);
}

/// A panel in front of the back wall, lit from under it.
#[test]
fn gpu_the_way_the_light_comes_from_crosses_no_depth_edge() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut scene = mapped(true, None);
    let panel = (Vec3::new(1.0, 1.2, -3.0), Vec3::new(1.2, 1.2, 0.1));
    ssil::block(&mut scene, "panel", panel, WHITE);
    let mut view = ssil::view(&r);
    frames(&mut r, &mut view, &scene, &ssil::eye(0.0), SETTLED);
    let ways = ways(&r, &view);
    let (x, y) = ssil::pixel_at(Vec3::new(0.4, 1.4, -2.95), 0.0);
    let way = |x: u32| ways[(y * W + x) as usize];
    let (wall, panel) = (way(x - 6), way(x + 6));
    eprintln!("[surface cache] the light's way at the wall {wall}, at the panel {panel}");
    assert!(wall.distance(panel) > 0.3, "two ways");
    for (near, far) in [(x - 1, wall), (x - 2, wall), (x + 1, panel), (x + 2, panel)] {
        let off = way(near).distance(far);
        assert!(off < 0.08, "{near}: {off} off its own surface's");
    }
}
