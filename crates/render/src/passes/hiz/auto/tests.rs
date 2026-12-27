use glam::{Mat4, Vec3};

use super::super::counters::Triangles;
use super::{AutoCull, Load, Pays, ANSWER, PAYS, RETRY};
use crate::motion::HistoryKey;
use rusty_core::frame_stats::CullWhy;
use rusty_scene::Scene;

const M: u64 = 1_000_000;

pub(super) struct Camera {
    pub(super) auto: AutoCull,
    key: HistoryKey,
    /// Of the frame whose read is in flight.
    kept: Option<u64>,
}

impl Camera {
    pub(super) fn new() -> Self {
        Self {
            auto: AutoCull::default(),
            key: HistoryKey::new(&Scene::new(), None),
            kept: None,
        }
    }

    /// A frame of a view of `whole` triangles, of which the cull keeps `kept` over its passes.
    fn frame(&mut self, x: f32, (whole, kept): (u64, u64)) -> CullWhy {
        self.with(x, (whole, kept), true)
    }

    pub(super) fn with(&mut self, x: f32, (whole, kept): (u64, u64), enough: bool) -> CullWhy {
        if self.auto.arrive(self.key) {
            self.kept = None;
        } else if self.auto.answers() {
            let read = self.kept.take().map(|kept| Triangles {
                last: kept,
                ..Triangles::default()
            });
            self.auto.judge(read, PAYS);
        }
        let eye = Mat4::from_translation(Vec3::X * x);
        let why = self.auto.choose(eye, PAYS);
        if why == CullWhy::Trial || (why.culls() && self.kept.is_none()) {
            self.auto.ask(whole);
            self.kept = Some(kept);
        }
        let triangles = whole;
        self.auto.drew(Load { triangles, enough });
        why
    }

    pub(super) fn walk(&mut self, frames: u32, view: (u64, u64)) -> Vec<CullWhy> {
        (0..frames).map(|k| self.frame(k as f32, view)).collect()
    }
}

pub(super) fn culled(whys: &[CullWhy]) -> usize {
    whys.iter().filter(|w| w.culls()).count()
}

pub(super) const CITY: (u64, u64) = (6_630_000, 1_310_000);

#[test]
fn a_city_tries_the_cull_on_its_second_frame_and_keeps_it() {
    use CullWhy::*;
    let mut camera = Camera::new();
    let whys = camera.walk(12, CITY);
    let first = [FirstFrame, Trial, AwaitingTrial, AwaitingTrial, HidesEnough];
    assert_eq!(whys[..5], first);
    assert_eq!(culled(&whys[4..]), 8, "and stays on: {whys:?}");
    assert_eq!(camera.auto.saved, Some(5_320_000));
}

#[test]
fn a_camera_with_too_little_in_view_never_tries() {
    let whys = Camera::new().walk(3 * RETRY, (PAYS.turn_on.of_share - 1, 0));
    assert_eq!(culled(&whys), 0);
    assert_eq!(whys.last(), Some(&CullWhy::FewTriangles));
    let mut few = Camera::new();
    (0..RETRY).for_each(|k| _ = few.with(k as f32, CITY, false));
    assert_eq!(few.with(0.0, CITY, false), CullWhy::FewObjects);
}

#[test]
fn an_open_field_tries_one_frame_now_and_then_while_it_moves_and_none_held_still() {
    let mut camera = Camera::new();
    let field = (4 * M, 4 * M);
    let whys = camera.walk(2 + 3 * RETRY, field);
    assert_eq!(culled(&whys), 4, "at once, then one each {RETRY} frames");
    assert!(whys.contains(&CullWhy::HidesLittle));
    let still: Vec<_> = (0..3 * RETRY).map(|_| camera.frame(7.0, field)).collect();
    assert!(culled(&still) <= 1, "the move, then nothing new to learn");
    let grown = camera.frame(7.0, (5 * M, M));
    assert!(!grown.culls(), "seen only once drawn");
    assert_eq!(camera.frame(7.0, (5 * M, M)), CullWhy::Trial);
}

#[test]
fn between_the_two_thresholds_a_camera_stays_as_it_is() {
    let between = (6 * M, 6 * M - (PAYS.turn_on.saved + PAYS.stay_on.saved) / 2);
    let mut on = Camera::new();
    on.walk(20, CITY);
    assert_eq!(culled(&on.walk(500, between)), 500, "on stays on");
    let whys = Camera::new().walk(500, between);
    assert!(!whys.contains(&CullWhy::HidesEnough), "off stays off");
}

#[test]
fn a_culling_camera_turns_off_where_it_saves_too_little_or_sees_too_few() {
    let mut camera = Camera::new();
    camera.walk(20, CITY);
    let whys = camera.walk(20, (6 * M, 6 * M));
    assert!(
        (1..=2 * ANSWER as usize).contains(&culled(&whys)),
        "{whys:?}"
    );
    assert_eq!(whys.last(), Some(&CullWhy::HidesLittle));
    let mut camera = Camera::new();
    camera.walk(20, CITY);
    let whys = camera.walk(2, (PAYS.stay_on.of_share - 1, 0));
    assert_eq!(whys[1], CullWhy::FewTriangles, "at the next frame");
}

#[test]
fn a_cut_tries_again_at_once_or_keeps_the_cull_on() {
    let mut off = Camera::new();
    off.walk(10, (4 * M, 4 * M));
    off.key.cuts += 1;
    assert_eq!(off.frame(9.0, CITY), CullWhy::FirstFrame);
    assert_eq!(off.frame(9.0, CITY), CullWhy::Trial);
    let mut on = Camera::new();
    on.walk(10, CITY);
    on.key.cuts += 1;
    assert_eq!(culled(&on.walk(10, CITY)), 10, "no frame lost to a cut");
    on.key.scene = Scene::new().id();
    assert_eq!(on.frame(0.0, CITY), CullWhy::FirstFrame, "a load");
    assert_eq!(on.frame(0.0, CITY), CullWhy::Trial);
}

#[test]
fn a_read_that_fails_decides_nothing() {
    let pays: Pays = PAYS;
    let mut camera = Camera::new();
    camera.walk(20, CITY);
    camera.auto.ask(CITY.0);
    camera.auto.judge(None, pays);
    assert!(camera.auto.on);
    assert!(!camera.auto.answers(), "none is awaited, so the next goes");
}
