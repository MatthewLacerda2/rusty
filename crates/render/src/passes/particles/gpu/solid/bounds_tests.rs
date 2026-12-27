use super::*;
use crate::passes::particles::gpu::record::bake_lut;
use rusty_components::particle::ParticleEmitterComponent;
use rusty_components::CollisionResponse::Bounce;
use rusty_core::curve::Curve;

/// The shader's.
fn ordered(v: f32) -> u32 {
    let bits = v.to_bits();
    match bits >> 31 {
        1 => !bits,
        _ => bits | 0x8000_0000,
    }
}

fn words(low: Vec3, high: Vec3, speed: f32) -> [u32; WORDS] {
    let l = -low;
    [high.x, high.y, high.z, l.x, l.y, l.z, speed].map(ordered)
}

#[test]
fn the_keys_order_as_the_floats_do_and_decode_to_them() {
    let sorted = [-1e9, -2.5, -1e-9, 0.0, 1e-9, 2.5, 1e9];
    let keys = sorted.map(ordered);
    assert!(keys.windows(2).all(|w| w[0] < w[1]), "{keys:?}");
    assert_eq!(keys.map(unordered), sorted);
    let (low, high) = (Vec3::new(-3.0, 0.5, -1.0), Vec3::new(-2.0, 4.0, 1.0));
    let seen = decode(words(low, high, 7.0)).expect("a box");
    assert_eq!((seen.low, seen.high, seen.speed), (low, high, 7.0));
    assert!(decode([0; WORDS]).expect("none alive").is_empty());
    for lost in [f32::NAN, f32::INFINITY] {
        assert_eq!(decode(words(low, high, lost)), None, "{lost}");
        assert_eq!(decode(words(low, high.with_y(lost), 0.0)), None, "{lost}");
    }
}

fn paced(edit: impl FnOnce(&mut ParticleEmitterComponent), frame: Mat4) -> f32 {
    let mut e = ParticleEmitterComponent {
        gravity: Vec3::new(0.0, -3.0, 4.0),
        collision: Bounce,
        ..Default::default()
    };
    edit(&mut e);
    pace(&GpuEmitter::new(&e, frame, [0.0; 4]), &bake_lut(&e))
}

#[test]
fn what_can_speed_a_particle_up_without_an_end_leaves_the_bounds_unknown() {
    let id = Mat4::IDENTITY;
    assert_eq!(paced(|_| {}, id), 5.0, "gravity alone");
    let scaled = |x, y| Mat4::from_scale(Vec3::new(x, y, 2.0));
    assert_eq!(paced(|_| {}, scaled(2.0, 2.0)), 2.5, "in the stored space");
    assert_eq!(paced(|_| {}, scaled(2.0, 1.0)), f32::INFINITY, "uneven");
    let bouncy = |e: &mut ParticleEmitterComponent| e.bounciness = 1.5;
    assert_eq!(paced(bouncy, id), f32::INFINITY);
    let pushed = |e: &mut ParticleEmitterComponent| e.drag = Curve::constant(-1.0);
    assert_eq!(paced(pushed, id), f32::INFINITY);
}

#[test]
fn no_force_exceeds_the_pace() {
    let mut e = ParticleEmitterComponent {
        gravity: Vec3::ZERO,
        ..Default::default()
    };
    e.forces.noise.strength = 2.0;
    e.forces.noise.octaves = 3;
    e.forces.vortex.strength = 3.0;
    e.forces.vortex.pull = -1.0;
    e.forces.attract.strength = 5.0;
    e.forces.attract.radius = 50.0;
    e.forces.force.acceleration = Vec3::new(1.0, -2.0, 0.5);
    let field = e.force_field().expect("on");
    let most = pace(
        &GpuEmitter::new(&e, Mat4::IDENTITY, [0.0; 4]),
        &bake_lut(&e),
    );
    let worst = (0..20_000)
        .map(|i| {
            let i = i as f32;
            let at = Vec3::new(i * 0.137 % 9.0, i * 0.311 % 7.0, i * 0.071 % 5.0) - 3.0;
            field.acceleration(at, 1.0, i * 0.01).length()
        })
        .fold(0.0, f32::max);
    assert!(worst > 5.0 && worst <= most, "{worst} against {most}");
}
