mod clock;
mod engine;
mod lua;
mod quiet;
mod report;
mod rig;
mod sample;
pub mod scenes;
pub mod stress;
pub mod verbs;
mod window;

pub use clock::DrawClock;
pub use lua::register;
pub(crate) use lua::spec_from_lua;
pub use report::{Report, Samples, Summary};

use super::capture::RenderedFrame;
use super::harness::Harness;
use super::stats;
use rusty_core::frame_stats::FrameStats;
use rusty_render::ClockProbe;
use rusty_scene::streaming::Streaming;
use sample::{sample, Speeds, Wall};

pub fn measure(harness: &mut Harness, ticks: u32) -> Report {
    let probe = harness.renderer().and_then(|r| ClockProbe::new(r));
    let (mut report, samples) = measure_posed(harness, ticks, probe.as_ref(), &mut |_| {});
    report.warnings = clock::cpu_warnings(&samples);
    report
}

pub(crate) fn measure_posed(
    harness: &mut Harness,
    ticks: u32,
    probe: Option<&ClockProbe>,
    pose: &mut dyn FnMut(&mut Harness),
) -> (Report, Samples) {
    measure_watched(harness, ticks, probe, pose, &mut |_, _| {})
}

/// [`measure_posed`], with `watch` called after each tick's frame, off the clock.
fn measure_watched(
    harness: &mut Harness,
    ticks: u32,
    probe: Option<&ClockProbe>,
    pose: &mut dyn FnMut(&mut Harness),
    watch: &mut dyn FnMut(&mut Harness, &mut Samples),
) -> (Report, Samples) {
    let mut samples = Samples::default();
    // Each probe's first run pays for its setup (the GPU's pipeline): discarded.
    time_probe(probe, harness);
    clock::cpu_probe_ms();
    let mut verbs = verbs::Window::start();
    let mut slowest_activation: Option<f64> = None;
    for _ in 0..ticks {
        if harness.world.borrow().quit_requested() {
            break;
        }
        let (frame, speed) = step_and_draw(harness, probe, pose);
        let drawn = frame.as_ref().map(|(f, wall)| (f, *wall));
        sample(&mut samples, &harness.stats.borrow(), drawn, speed);
        verbs.sample(&mut samples, &harness.stats.borrow(), speed.cpu);
        let took = activation_ms(harness, speed.cpu);
        slowest_activation = slowest_activation.into_iter().chain(took).reduce(f64::max);
        samples.end_frame();
        watch(harness, &mut samples);
    }
    if let Some(ms) = slowest_activation {
        samples.push("stream_activation_max_ms", ms);
    }
    (samples.report(), samples)
}

/// The tick's time, when a streamed piece activated on it.
fn activation_ms(harness: &Harness, cpu: Option<f64>) -> Option<f64> {
    let world = harness.world.borrow();
    let activated = Streaming::activated(&world.scene().borrow());
    let tick = harness.stats.borrow().get("frame_ms")?.last;
    activated.then(|| tick * cpu.unwrap_or(1.0))
}

/// What `frame_ms` leaves out of the tick: each `run_part` of `app::probe`, as
/// `<part>_ms`, and `probe_ms`; a new part joins here.
const BESIDE: [&str; 3] = ["loads_ms", "taps_ms", "probe_ms"];

fn step_and_draw(
    harness: &mut Harness,
    probe: Option<&ClockProbe>,
    pose: &mut dyn FnMut(&mut Harness),
) -> (Option<(RenderedFrame, Wall)>, Speeds) {
    let cpu_before = clock::cpu_probe_ms();
    let recorded = beside_counts(&harness.stats.borrow());
    let tick = stats::now();
    harness.step(1);
    let step_ms = stats::ms_since(tick) - beside_ms(&harness.stats.borrow(), recorded);
    let cpu = clock::cpu_speed(cpu_before, clock::cpu_probe_ms());
    pose(harness);
    let before = time_probe(probe, harness);
    let draw_clock = DrawClock::start();
    let start = stats::now();
    let mut draw = None;
    let frame = harness.render_frame_recorded(|| draw = draw_clock.speed());
    let idle = harness.idle_at().unwrap_or(start);
    let gpu = clock::speed(before, time_probe(probe, harness));
    let wall = Wall {
        step_ms: step_ms.max(0.0),
        draw_ms: stats::ms_between(start, idle),
    };
    (frame.map(|f| (f, wall)), Speeds { cpu, draw, gpu })
}

fn beside_counts(stats: &FrameStats) -> (u64, [u64; 3]) {
    let samples = BESIDE.map(|k| stats.get(k).map_or(0, |s| s.samples));
    (stats.frames, samples)
}

fn beside_ms(stats: &FrameStats, (frames, before): (u64, [u64; 3])) -> f64 {
    let restarted = stats.frames <= frames;
    let rows = BESIDE.iter().zip(before);
    let ran = rows.filter_map(|(k, n)| stats.get(k).filter(|s| restarted || s.samples != n));
    ran.map(|s| s.last).sum()
}

fn time_probe(probe: Option<&ClockProbe>, harness: &mut Harness) -> Option<f64> {
    let probe = probe?;
    let renderer = harness.renderer()?;
    probe.time(renderer)
}

#[cfg(test)]
#[path = "firefight_shot_tests.rs"]
mod firefight_shot_tests;
#[cfg(test)]
#[path = "firefight_tests.rs"]
mod firefight_tests;
#[cfg(test)]
#[path = "hud_tests.rs"]
mod hud_tests;
#[cfg(test)]
#[path = "move_cost_tests.rs"]
mod move_cost_tests;
#[cfg(test)]
#[path = "query_cost_tests.rs"]
mod query_cost_tests;
#[cfg(test)]
#[path = "renderer_clock_tests.rs"]
mod renderer_clock_tests;
#[cfg(test)]
#[path = "run_tests.rs"]
mod run_tests;
#[cfg(test)]
#[path = "stream_tests.rs"]
mod stream_tests;
#[cfg(test)]
#[path = "tests.rs"]
mod tests;
#[cfg(test)]
#[path = "wall_tests.rs"]
mod wall_tests;
