use rusty_components::particle::ParticleTrails;
use rusty_components::{ParticleEmitterComponent, RibbonStyle};
use rusty_scene::rules::sanitize::{clamped, non_negative};

use crate::authoring::ribbon;

/// `ratio` is clamped to 0..1, `time` and `min_vertex_distance` to `≥ 0`; the style goes
/// through the ribbon ops, as a `Trail`'s does.
pub fn set_trails(p: &mut ParticleEmitterComponent, trails: ParticleTrails) {
    let ParticleTrails {
        ratio,
        time,
        min_vertex_distance,
        style,
    } = trails;
    p.trails.ratio = clamped(ratio, 0.0, 1.0);
    p.trails.time = non_negative(time);
    p.trails.min_vertex_distance = non_negative(min_vertex_distance);
    set_style(&mut p.trails.style, style);
    super::Dishonoured::Trails.warn(p);
}

fn set_style(held: &mut RibbonStyle, v: RibbonStyle) {
    ribbon::set_width(held, v.width);
    ribbon::set_color(held, v.color);
    let texture = v.texture.map(|t| t.as_str().to_owned());
    ribbon::set_texture(held, texture.unwrap_or_default());
    ribbon::set_texture_mode(held, v.texture_mode);
    ribbon::set_blend(held, v.blend);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trail_settings_are_made_safe() {
        let mut p = ParticleEmitterComponent::default();
        let trails = ParticleTrails {
            ratio: 7.0,
            time: -1.0,
            min_vertex_distance: f32::NAN,
            ..Default::default()
        };
        set_trails(&mut p, trails);
        let t = &p.trails;
        assert_eq!((t.ratio, t.time, t.min_vertex_distance), (1.0, 0.0, 0.0));
    }
}
