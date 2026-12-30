use glam::{DMat3, DVec3};

use super::milky_way::{galactic, MilkyWay};

/// The mean over a patch 10 degrees wide about a galactic longitude and latitude, in degrees.
fn mean(sky: &MilkyWay, longitude: f64, latitude: f64) -> DVec3 {
    let whole = (0..400).map(|i| {
        let along = (longitude + f64::from(i % 20) / 2.0 - 5.0).to_radians();
        let across = (latitude + f64::from(i / 20) / 2.0 - 5.0).to_radians();
        let (up, level) = across.sin_cos();
        let there = DVec3::new(level * along.cos(), level * along.sin(), up);
        sky.radiance(galactic().transpose() * there)
    });
    whole.sum::<DVec3>() / 400.0
}

#[test]
fn the_galaxys_axes_are_where_the_catalogues_put_them() {
    // Deneb, Hipparcos' place and its galactic one: 84.28, +2.00 degrees.
    let deneb = {
        let (ra, dec) = (310.3580_f64.to_radians(), 45.2803_f64.to_radians());
        DVec3::new(dec.cos() * ra.cos(), dec.cos() * ra.sin(), dec.sin())
    };
    let [x, y, z] = (galactic() * deneb).to_array();
    assert!((y.atan2(x).to_degrees() - 84.28).abs() < 0.05);
    assert!((z.asin().to_degrees() - 2.0).abs() < 0.05);
}

#[test]
fn it_lies_along_the_plane_and_brightens_to_its_centre() {
    for seed in [0, 1, 2] {
        let sky = MilkyWay::new(DMat3::IDENTITY, seed);
        let bright = |longitude, latitude| mean(&sky, longitude, latitude).y;
        let (centre, away) = (bright(0.0, 0.0), bright(180.0, 0.0));
        assert!(centre > 1.5 * away, "{centre} {away}");
        for longitude in [0.0, 90.0, 180.0, 270.0] {
            let plane = bright(longitude, 0.0) + bright(longitude, 6.0);
            let off = bright(longitude, 50.0) + bright(longitude, -50.0);
            assert!(plane > 10.0 * off, "{plane} {off} at {longitude}");
        }
    }
}

#[test]
fn it_turns_with_the_stars() {
    let turn = DMat3::from_rotation_y(1.0);
    let (still, turned) = (MilkyWay::new(DMat3::IDENTITY, 3), MilkyWay::new(turn, 3));
    let view = galactic().transpose() * DVec3::X;
    let off = (turned.radiance(turn * view) / still.radiance(view) - 1.0).abs();
    assert!(off.max_element() < 1e-3, "{off}");
}

#[test]
fn its_dust_reddens_it_and_the_seed_moves_its_clouds() {
    let [one, other] = [1, 2].map(|seed| MilkyWay::new(DMat3::IDENTITY, seed));
    let (rift, clear) = (mean(&one, 5.0, 0.0), mean(&one, 5.0, -10.0));
    assert!(rift.x / rift.z > 1.1 * clear.x / clear.z, "{rift} {clear}");
    let view = galactic().transpose() * DVec3::new(0.9, 0.4, 0.05).normalize();
    assert_ne!(one.radiance(view), other.radiance(view));
}
