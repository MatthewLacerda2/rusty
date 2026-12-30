use super::tests::{baked, options};
use super::*;

#[test]
fn the_milky_way_just_shows_over_a_moonless_desert_and_a_city_hides_it() {
    // Its brighter parts, and the sky they stand on.
    let seen = |light_pollution| {
        let bake = |stars| {
            let desert = Options {
                latitude: -24.6,
                longitude: -70.4,
                altitude: 2600.0,
                light_pollution,
                stars,
                ..options("2026-07-14T04:30Z", 256)
            };
            let sky = baked(desert, "desert.exr").1;
            let green = sky.pixels().take(256 * 60).map(|texel| texel.0[1]);
            green.collect::<Vec<_>>()
        };
        let (with, without) = (bake(1), bake(0));
        let mut added: Vec<_> = with.iter().zip(&without).map(|(a, b)| a - b).collect();
        added.sort_by(f32::total_cmp);
        let sky = without.iter().sum::<f32>() / without.len() as f32;
        (added[added.len() * 95 / 100], sky)
    };
    let ((dark, black), (city, glow)) = (seen(0.0), seen(1.0));
    assert!(
        (0.005..0.05).contains(&dark) && dark > 1.5 * black,
        "{dark} on {black}"
    );
    assert!(city < 0.05 * glow, "{city} on {glow}");
}
