use rusty_asset::MapRef;
use rusty_components::rendering::grass_renderer::{
    MAX_DENSITY, MAX_DRAW_DISTANCE, MAX_SLOPE, SIZE_RANGE,
};
use rusty_components::{GrassMask, GrassRendererComponent as Grass};
use rusty_scene::rules::sanitize::{clamped, finite_or, unit};

fn named(name: &str) -> Option<String> {
    (!name.is_empty()).then(|| name.to_string())
}

/// `""` clears it: nothing grows.
pub fn set_mesh(g: &mut Grass, mesh: &str) {
    g.mesh = named(mesh);
}

/// `""` clears it: the default material.
pub fn set_material(g: &mut Grass, material: &str) {
    g.material = named(material);
}

pub fn set_density(g: &mut Grass, density: f32) {
    g.density = clamped(finite_or(density, g.density), 0.0, MAX_DENSITY);
}

pub fn set_seed(g: &mut Grass, seed: u32) {
    g.seed = seed;
}

pub fn set_size(g: &mut Grass, size: f32) {
    g.size = clamped(finite_or(size, g.size), SIZE_RANGE.0, SIZE_RANGE.1);
}

pub fn set_size_variation(g: &mut Grass, share: f32) {
    g.size_variation = unit(finite_or(share, g.size_variation));
}

pub fn set_max_slope(g: &mut Grass, degrees: f32) {
    g.max_slope = clamped(finite_or(degrees, g.max_slope), 0.0, MAX_SLOPE);
}

pub fn set_mask(g: &mut Grass, mask: GrassMask) {
    g.mask = mask;
}

/// `""` clears it.
pub fn set_mask_map(g: &mut Grass, map: &str) {
    g.mask_map = named(map).map(MapRef::from);
}

pub fn set_draw_distance(g: &mut Grass, metres: f32) {
    let metres = finite_or(metres, g.draw_distance);
    g.draw_distance = clamped(metres, 0.0, MAX_DRAW_DISTANCE);
}

pub fn set_cast_shadows(g: &mut Grass, on: bool) {
    g.cast_shadows = on;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_setter_holds_its_range_and_keeps_the_value_on_a_nan() {
        type Number = (fn(&mut Grass, f32), fn(&Grass) -> f32, f32, f32);
        let numbers: [Number; 5] = [
            (set_density, |g| g.density, 0.0, MAX_DENSITY),
            (set_size, |g| g.size, SIZE_RANGE.0, SIZE_RANGE.1),
            (set_size_variation, |g| g.size_variation, 0.0, 1.0),
            (set_max_slope, |g| g.max_slope, 0.0, MAX_SLOPE),
            (
                set_draw_distance,
                |g| g.draw_distance,
                0.0,
                MAX_DRAW_DISTANCE,
            ),
        ];
        for (set, get, low, high) in numbers {
            let mut g = Grass::default();
            set(&mut g, -1.0);
            assert_eq!(get(&g), low);
            set(&mut g, 1e9);
            assert_eq!(get(&g), high);
            set(&mut g, f32::NAN);
            assert_eq!(get(&g), high, "NaN keeps the value");
        }
    }

    #[test]
    fn an_empty_name_clears_the_reference() {
        let mut g = Grass::default();
        set_mesh(&mut g, "clump");
        set_material(&mut g, "blade");
        set_mask_map(&mut g, "mask.png");
        assert_eq!(g.mesh.as_deref(), Some("clump"));
        assert_eq!(g.mask_map, Some("mask.png".into()));
        set_mesh(&mut g, "");
        set_material(&mut g, "");
        set_mask_map(&mut g, "");
        assert_eq!(g, Grass::default());
    }
}
