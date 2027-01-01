use super::*;

/// The largest change of gain, pan and cutoff (octaves) between two ticks.
fn steps(mixes: &[VoiceMix]) -> [f32; 3] {
    let mut most = [0.0_f32; 3];
    for m in mixes.windows(2) {
        let change = [
            m[1].gain - m[0].gain,
            m[1].pan - m[0].pan,
            (m[1].low_pass / m[0].low_pass).log2(),
        ];
        most = std::array::from_fn(|k| most[k].max(change[k].abs()));
    }
    most
}

#[test]
fn a_door_shut_and_opened_while_a_loop_plays_moves_it_over_a_quarter_second() {
    let mut level = Level::new(&[2.0]);
    level.door(1, true, 2.0);
    level.play();
    let open = level.ticks(5)[4];
    level.door(1, false, 2.0);
    let shutting = level.ticks(30);
    let shut = shutting[29];
    assert!(open.pan < 0.0 && shut.pan > 0.3, "{open:?} {shut:?}");
    let mut bare = Level::bare(&[2.0]);
    bare.play();
    assert_eq!(shut, bare.ticks(5)[4], "the wall alone");
    let [gain, pan, cutoff] = steps(&[vec![open], shutting].concat());
    assert!(
        gain < 0.06 && pan < 0.15 && cutoff < 0.4,
        "{gain} {pan} {cutoff}"
    );
    level.door(1, true, 2.0);
    let opening = level.ticks(30);
    assert!((opening[29].pan - open.pan).abs() < 1e-3);
    assert!((opening[29].gain - open.gain).abs() < 1e-3);
    let [gain, pan, cutoff] = steps(&opening);
    assert!(
        gain < 0.06 && pan < 0.15 && cutoff < 0.4,
        "{gain} {pan} {cutoff}"
    );
}

#[test]
fn walking_through_the_doorway_and_round_its_corner_has_no_step() {
    let mut level = Level::new(&[2.0]);
    let legs = [
        Vec3::new(5.0, 1.0, 8.0),
        Vec3::new(8.0, 1.0, 2.0),
        Vec3::new(12.0, 1.0, 2.0),
        Vec3::new(12.0, 1.0, 6.0),
    ];
    level.ear = legs[0];
    level.play();
    let mut mixes = Vec::new();
    for leg in legs.windows(2) {
        let n = (leg[0].distance(leg[1]) / (4.0 * DT)) as usize;
        for k in 1..=n {
            level.ear = leg[0].lerp(leg[1], k as f32 / n as f32);
            mixes.push(level.tick());
        }
    }
    let [gain, pan, cutoff] = steps(&mixes);
    assert!(
        gain < 0.06 && pan < 0.15 && cutoff < 0.5,
        "{gain} {pan} {cutoff}"
    );
    let last = mixes[mixes.len() - 1];
    assert_eq!(last.low_pass, 22_000.0, "in sight by then");
}

#[test]
fn turning_on_the_spot_moves_the_pan_and_nothing_else() {
    let mut level = Level::new(&[2.0]);
    level.play();
    let first = level.ticks(2)[1];
    level.yaw = 1.0;
    let turned = level.tick();
    assert!((turned.pan - first.pan).abs() > 0.3, "{first:?} {turned:?}");
    let same = VoiceMix {
        pan: first.pan,
        direction: first.direction,
        ..turned
    };
    assert_eq!(same, first);
}

#[test]
fn two_equal_routes_never_take_turns() {
    let run = || {
        let mut level = Level::new(&[2.0, 8.0]);
        level.at = Vec3::new(15.0, 1.0, 5.0);
        level.play();
        let first = level.route().unwrap();
        let mut others = 0;
        for k in 0..240 {
            // Back and forth over the line both are as long from, far enough to look again.
            level.ear.z = 5.0 + 0.25 * (k as f32 * 0.1).sin();
            level.ear.x = 5.0 + (k as f32 * 0.07).sin();
            level.tick();
            others += usize::from(level.route().unwrap()[0] != first[0]);
        }
        (first, others, level.mix())
    };
    let (first, others, mix) = run();
    assert_eq!(others, 0);
    assert_eq!(run(), (first, 0, mix), "the same every run");
}

#[test]
fn a_clearly_louder_route_takes_over() {
    let mut level = Level::new(&[2.0, 8.0]);
    level.at = Vec3::new(15.0, 1.0, 5.0);
    for z in [1.0, 9.0, 1.0] {
        level.ear.z = z;
        match z {
            1.0 if level.route().is_none() => level.play(),
            _ => {}
        }
        level.ticks(20);
        let door = if z < 5.0 { 2.0 } else { 8.0 };
        assert_eq!(level.route().unwrap()[0].z, door);
    }
}
