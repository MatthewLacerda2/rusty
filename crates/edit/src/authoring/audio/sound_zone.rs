use glam::Vec3;

use rusty_components::SoundZoneComponent;
use rusty_scene::rules::sanitize::{finite3_or, MIN_EXTENT};

pub fn set_active(z: &mut SoundZoneComponent, active: bool) {
    z.active = active;
}

pub fn set_center(z: &mut SoundZoneComponent, center: Vec3) {
    z.center = finite3_or(center, z.center);
}

pub fn set_size(z: &mut SoundZoneComponent, size: Vec3) {
    z.size = finite3_or(size, z.size).max(Vec3::splat(MIN_EXTENT));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setters_keep_the_box_well_formed() {
        let mut z = SoundZoneComponent::default();
        set_center(&mut z, Vec3::new(1.0, 0.0, 2.0));
        set_center(&mut z, Vec3::NAN);
        assert_eq!(z.center, Vec3::new(1.0, 0.0, 2.0));
        set_size(&mut z, Vec3::new(3.0, -1.0, 2.0));
        assert_eq!(z.size, Vec3::new(3.0, MIN_EXTENT, 2.0));
        set_size(&mut z, Vec3::INFINITY);
        assert_eq!(z.size.x, 3.0, "a non-finite size is ignored");
        set_active(&mut z, false);
        assert!(!z.active);
    }
}
