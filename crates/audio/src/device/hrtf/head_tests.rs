use std::sync::Arc;

use glam::Vec3;

use super::filter::Head;
use super::set::HeadSet;

#[test]
fn a_jump_in_direction_crosses_over_a_block_instead_of_stepping() {
    let set = HeadSet::embedded(48_000).expect("the embedded set parses");
    let mut head = Head::new(Arc::new(set));
    let step = std::f32::consts::TAU / 96.0;
    let mut out = Vec::new();
    for i in 0..4096 {
        // Ahead to straight left, up and behind, at once, every 640 samples.
        let direction = [Vec3::Z, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Z][i / 640 % 4];
        let x = (i as f32 * step).sin() * 0.25;
        out.push(head.process(x, direction, 1.0));
    }
    let jump = out[256..]
        .windows(2)
        .map(|w| (w[1].0 - w[0].0).abs().max((w[1].1 - w[0].1).abs()))
        .fold(0.0, f32::max);
    // The hum's own steepest is 0.016, the near ear's boost about twice that.
    assert!(jump < 0.05, "{jump}");
}

#[test]
fn a_voice_joining_the_filtered_ones_has_its_past() {
    let set = Arc::new(HeadSet::embedded(48_000).expect("the embedded set parses"));
    let (mut always, mut joins) = (Head::new(Arc::clone(&set)), Head::new(set));
    let x = |i: usize| ((i * 7919) % 101) as f32 / 1_000.0 - 0.05;
    for i in 0..500 {
        always.process(x(i), Vec3::NEG_X, 1.0);
        joins.listen(x(i));
    }
    for i in 500..600 {
        let heard = always.process(x(i), Vec3::NEG_X, 1.0);
        assert_eq!(joins.process(x(i), Vec3::NEG_X, 1.0), heard, "at {i}");
    }
}
