use std::time::Instant;

use super::lighting::{plan_probes, LightingBakeParams, PlannedProbes};
use rusty_lighting::placement::six_levels::six;
use rusty_lighting::placement::{FitScene, LightFit, Reach, ReflectionFit, Spread};
use rusty_navigation::NavigationGraph;
use rusty_scene::Scene;

/// Probes, their share unreached, the error's median and p95; for reflections, the p95 and
/// the worst past a wall.
type Reflections = (usize, [f32; 5]);
type Light = (usize, [f32; 3]);

const BASELINE: [(&str, Reflections, Light); 6] = [
    (
        "shooter",
        (5, [0.00, 0.00, 3.99, 0.00, 0.00]),
        (163, [0.02, 1.46, 2.23]),
    ),
    (
        "tiers",
        (28, [0.00, 3.12, 16.43, 0.40, 2.00]),
        (153, [0.56, 1.85, 5.09]),
    ),
    (
        "curve",
        (12, [0.02, 0.04, 5.12, 0.00, 1.21]),
        (110, [0.00, 1.14, 1.92]),
    ),
    (
        "streets",
        (17, [0.00, 41.75, 50.0, 0.0, 0.0]),
        (1000, [0.49, 1.80, 6.26]),
    ),
    (
        "streets turned",
        (17, [0.00, 40.79, 50.0, 0.0, 0.0]),
        (1067, [0.50, 1.78, 6.275]),
    ),
    (
        "flown",
        (2, [0.00, 0.0, 50.0, 0.0, 0.0]),
        (197, [0.36, 1.79, 5.47]),
    ),
];
/// How far a number may drift with the platform's float maths.
const DRIFT: f32 = 0.02;

struct Placed {
    probes: PlannedProbes,
    reflections: ReflectionFit,
    light: LightFit,
    // Milliseconds: the placement, then the measure.
    ms: [f64; 2],
}

fn place(scene: &Scene, navmesh: bool) -> Placed {
    let nav = navmesh.then(|| {
        let mut nav = NavigationGraph::new(0.0, 1.0, 0.0, 1.0, 1.0);
        nav.bake(scene);
        nav
    });
    let since = |t: Instant| t.elapsed().as_secs_f64() * 1000.0;
    let start = Instant::now();
    let (probes, _) = plan_probes(scene, nav.as_ref(), LightingBakeParams::default());
    let placing = since(start);
    let start = Instant::now();
    let level = FitScene::of(scene);
    let (reflections, light) = (
        level.reflections(&probes.reflections),
        level.light(&probes.light),
    );
    Placed {
        probes,
        reflections,
        light,
        ms: [placing, since(start)],
    }
}

fn row(p: &Placed) -> (Reflections, Light) {
    let share = |r: &Reach| r.unreached.unwrap_or(1.0);
    let of = |s: Option<Spread>| s.map_or([0.0; 3], |s| [s.median, s.p95, s.worst]);
    let (r, l) = (&p.reflections, &p.light);
    let ([median, p95, _], [_, past, worst], [near, far, _]) =
        (of(r.error), of(r.through_walls), of(l.nearest));
    (
        (
            p.probes.reflections.len(),
            [share(&r.reach), median, p95, past, worst],
        ),
        (p.probes.light.probes().len(), [share(&l.reach), near, far]),
    )
}

fn print(name: &str, p: &Placed) {
    let ((n, r), (m, l)) = row(p);
    let reach = |r: &Reach| (r.unreached_surfaces, r.unreached_air);
    println!(
        "{name:14} | {n:4} {r:.2?} | {m:5} {l:.2?} | placed {:.0} ms, measured {:.0} ms \
         over {} points; surfaces and air: {:.2?}, {:.2?}",
        p.ms[0],
        p.ms[1],
        p.light.reach.points,
        reach(&p.reflections.reach),
        reach(&p.light.reach),
    );
}

fn scores_its_baseline(name: &str) {
    let of = |named: &str| named == name;
    let (_, scene) = (six().into_iter().find(|l| of(l.0))).expect("one of the six");
    let want = (BASELINE.iter().find(|l| of(l.0))).expect("a row of the table");
    let placed = place(&scene, name != "flown");
    print(name, &placed);
    let got = row(&placed);
    let near = |a: &[f32], b: &[f32]| a.iter().zip(b).all(|(a, b)| (a - b).abs() <= DRIFT);
    let same = (got.0 .0, got.1 .0) == (want.1 .0, want.2 .0);
    let close = near(&got.0 .1, &want.1 .1) && near(&got.1 .1, &want.2 .1);
    assert!(same && close, "{name} moved from the baseline: {got:.3?}");
}

#[test]
fn four_levels_score_their_baseline() {
    let quick = ["shooter", "tiers", "curve", "flown"];
    quick.into_iter().for_each(scores_its_baseline);
}

// The slowest, side by side.
#[test]
fn the_streets_score_their_baseline() {
    scores_its_baseline("streets");
}

#[test]
fn the_turned_streets_score_their_baseline() {
    scores_its_baseline("streets turned");
}

#[test]
// lint: allow(skip) a timing measurement in a release build, run by hand, never a gate
#[ignore = "a release-build measurement, run by hand"]
fn probe_fit_cost_at_dust2_scale() {
    let scene = rusty_scene::test_levels::rooms::rooms(20);
    print("rooms(20)", &place(&scene, true));
}
