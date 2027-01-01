use glam::Vec3;

use rusty_components::AudioPortalComponent;
use rusty_scene::rules::sanitize::{finite3_or, MIN_EXTENT};

pub fn set_open(p: &mut AudioPortalComponent, open: bool) {
    p.open = open;
}

pub fn set_center(p: &mut AudioPortalComponent, center: Vec3) {
    p.center = finite3_or(center, p.center);
}

pub fn set_size(p: &mut AudioPortalComponent, size: Vec3) {
    p.size = finite3_or(size, p.size).max(Vec3::splat(MIN_EXTENT));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setters_keep_the_box_well_formed() {
        let mut p = AudioPortalComponent::default();
        set_center(&mut p, Vec3::new(1.0, 0.0, 2.0));
        set_center(&mut p, Vec3::NAN);
        assert_eq!(p.center, Vec3::new(1.0, 0.0, 2.0));
        set_size(&mut p, Vec3::new(3.0, -1.0, 2.0));
        assert_eq!(p.size, Vec3::new(3.0, MIN_EXTENT, 2.0));
        set_size(&mut p, Vec3::INFINITY);
        assert_eq!(p.size.x, 3.0, "a non-finite size is ignored");
        set_open(&mut p, false);
        assert!(!p.open);
    }
}
