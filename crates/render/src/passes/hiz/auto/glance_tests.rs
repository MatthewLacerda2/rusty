//! A culling camera that looks for a moment at next to nothing, and back.

use super::tests::{culled, Camera, CITY};
use super::{PAYS, RETRY};
use rusty_core::frame_stats::CullWhy::{self, *};

const SKY: (u64, u64) = (PAYS.stay_on.of_share - 1, 0);

/// Two frames of `sky`, the first still judged by the street's count, then the street again.
fn glance(camera: &mut Camera, sky: (u64, u64), enough: bool) -> Vec<CullWhy> {
    let mut whys: Vec<_> = (0..2).map(|_| camera.with(0.5, sky, enough)).collect();
    whys.extend(camera.walk(12, CITY));
    whys
}

#[test]
fn a_glance_at_too_little_costs_a_culling_camera_one_trial_and_no_wait() {
    for (sky, enough, few) in [(SKY, true, FewTriangles), (CITY, false, FewObjects)] {
        let mut camera = Camera::new();
        camera.walk(20, CITY);
        let whys = glance(&mut camera, sky, enough);
        let back = [HidesEnough, few, few, Trial, AwaitingTrial, AwaitingTrial];
        assert_eq!(whys[..6], back, "{whys:?}");
        assert_eq!(culled(&whys[6..]), 8, "on again, and stays: {whys:?}");
    }
}

#[test]
fn a_glance_wins_a_camera_whose_trial_failed_no_sooner_one() {
    let field = (CITY.0, CITY.0);
    let mut camera = Camera::new();
    let whys = camera.walk(20, field);
    assert_eq!((culled(&whys), whys[19]), (1, HidesLittle));
    camera.walk(2, SKY);
    let whys = camera.walk(RETRY - 30, field);
    assert_eq!(culled(&whys), 0, "{whys:?}");
    assert_eq!(whys.last(), Some(&HidesLittle));
}
