use glam::DVec3;

/// The sun's temperature, which this sky draws white, and the wavelengths the air is computed
/// at, in metres.
const SUN_KELVIN: f64 = 5772.0;
const WAVELENGTHS: DVec3 = DVec3::new(680e-9, 550e-9, 440e-9);

/// A black body's of luminance 1, by Ballesteros' temperature for a B-V.
pub fn color(color_index: f64) -> DVec3 {
    let index = 0.92 * color_index.clamp(-0.4, 2.0);
    let kelvin = 4600.0 * (1.0 / (index + 1.7) + 1.0 / (index + 0.62));
    let planck = |kelvin: f64| {
        let wave = WAVELENGTHS * kelvin / 0.014_387_77;
        (wave.recip().exp() - 1.0).recip()
    };
    let light = planck(kelvin) / planck(SUN_KELVIN);
    light / f64::from(rusty_core::color::luminance(light.as_vec3()))
}
