//! What lights a hit: the patches, the lamps.

use super::*;
use rusty_components::RenderMode;

#[test]
fn gpu_a_mirror_shows_a_walls_bounced_colour_as_it_looks_directly() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut s = hall(|_| {});
    noon(&mut s);
    for spot in both(&mut r, &s, &[-1.5, 0.0, 1.5]) {
        let direct = spot[1];
        assert!(direct.x > 0.05 && direct.x > 5.0 * direct.y, "{direct}");
        assert!(alike(spot), "{spot:?}");
    }
}

#[test]
fn gpu_a_mirror_shows_a_lamp_lit_wall_and_the_lamps_shadow_on_it() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut s = hall(|v| v.surface_cache.intensity = 0.0);
    lamp(&mut s, Vec3::new(-1.5, 3.4, 2.0), Vec3::new(1.0, 0.2, 0.2));
    lamp(&mut s, Vec3::new(-0.5, 3.4, 2.0), Vec3::new(0.2, 0.2, 1.0));
    let post = create_entity(&mut s, "post", Some(Primitive::Box));
    place(
        &mut s,
        post,
        Vec3::new(0.6, 1.5, 3.0),
        Vec3::new(0.2, 3.0, 1.6),
    );
    paint(&mut s, post, "post", WHITE);
    s.world.set_static(post, true);
    let spots = both(&mut r, &s, &[-2.0, -1.0, 1.5]);
    for spot in &spots[..2] {
        assert!(spot[1].min_element() > 0.02 && alike(*spot), "{spots:?}");
    }
    let shadowed = spots[2][0].length() / spots[0][0].length();
    assert!(shadowed < 0.1, "{shadowed} behind the post");
}

#[test]
fn gpu_a_translucents_ray_is_lit_by_the_cache_too() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut s = hall(|_| {});
    noon(&mut s);
    let glass = s.materials.get_mut("mirror").unwrap();
    (glass.render_mode, glass.receive_ssr) = (RenderMode::Transparent, Some(true));
    let [mirrored, direct] = both(&mut r, &s, &[0.0])[0];
    assert!(mirrored.x > 0.5 * direct.x, "{mirrored} {direct}");
}
