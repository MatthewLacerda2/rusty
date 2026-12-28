use rusty_components::BreakableComponent;
use rusty_scene::rules::sanitize::non_negative;

pub fn set_damage_threshold(b: &mut BreakableComponent, damage: f32) {
    b.damage_threshold = non_negative(damage);
}

pub fn set_impact_threshold(b: &mut BreakableComponent, impulse: f32) {
    b.impact_threshold = non_negative(impulse);
}

pub fn set_impulse(b: &mut BreakableComponent, impulse: f32) {
    b.impulse = non_negative(impulse);
}

pub fn set_lifetime(b: &mut BreakableComponent, seconds: f32) {
    b.lifetime = non_negative(seconds);
}
