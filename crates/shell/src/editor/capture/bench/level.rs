//! A level change, as a window plays it: the scene reloads itself in Play through
//! `Scene.LoadAsync`, prepared on the worker and warmed a slice a frame.

use std::time::Instant;

use rusty_app::GameWorld;
use rusty_dev::bench::scenes::level::{self, Change};
use rusty_dev::bench::scenes::report::Row;
use rusty_dev::bench::DrawClock;
use rusty_dev::capture::CaptureHost;
use rusty_scene::runtime::loads::LoadStatus;

use super::Round;
use crate::frame::load::{warm::warm_load, worker::Threaded};
use crate::frame::{advance_sim, FixedTicks, Step};

/// Frames drawn before the first load, so a game's own start is not the change's.
const SETTLE: u32 = 30;
const AFTER: u32 = 10;
/// Frames: a load that never lands ends the round.
const PATIENCE: u32 = 30_000;

/// The rows of `opts.level_changes` loads of the scene over itself; none with no adapter.
pub fn rows(game: &mut GameWorld, opts: &Round) -> Result<Vec<Row>, String> {
    let mut host = CaptureHost::new();
    let size = (opts.size.0.max(1), opts.size.1.max(1));
    let Some(renderer) = host
        .renderer(size.0, size.1)
        .filter(|_| opts.level_changes > 0)
    else {
        return Ok(Vec::new());
    };
    renderer.set_switches(opts.switches);
    renderer.stream_textures(true);
    renderer.fit_memory(true);
    if opts.warm {
        renderer.warm_pipelines(false);
    }
    let path = game.script_manager().scene_path_cell().borrow().clone();
    let path = path.ok_or("level change: the scene has no file")?;
    game.set_scene_loader(Box::new(Threaded::warming()));
    game.set_playing(true);
    game.tick(rusty_time::FIXED_DELTA_TIME);
    let mut ticks = FixedTicks::default();
    for _ in 0..SETTLE {
        frame(&mut host, game, &mut ticks, size)?;
    }
    let changes: Result<Vec<Change>, String> = (0..opts.level_changes)
        .map(|_| change(&mut host, game, (&mut ticks, size), &path))
        .collect();
    game.set_playing(false);
    game.tick(rusty_time::FIXED_DELTA_TIME);
    Ok(level::rows(&changes?))
}

fn change(
    host: &mut CaptureHost,
    game: &mut GameWorld,
    (ticks, size): (&mut FixedTicks, (u32, u32)),
    path: &str,
) -> Result<Change, String> {
    let op = (game.scene().borrow_mut().loads).request_async(path.to_string());
    let mut change = Change::default();
    for _ in 0..PATIENCE {
        let (ms, draw) = frame(host, game, ticks, size)?;
        let drawn = host.last_frame.as_ref().filter(|f| f.level_change);
        if let Some(drawn) = drawn {
            let stats = game.script_manager().stats_cell();
            change.swap(ms, drawn, draw, &stats.borrow());
            for _ in 0..AFTER {
                change.after(frame(host, game, ticks, size)?.0);
            }
            return Ok(change);
        }
        change.before(ms);
        match game.scene().borrow().loads.status(op) {
            Some(LoadStatus::Failed | LoadStatus::Replaced) => break,
            _ if !game.play_requested() => break,
            _ => {}
        }
    }
    Err(format!("level change: {path} never landed"))
}

fn frame(
    host: &mut CaptureHost,
    game: &mut GameWorld,
    ticks: &mut FixedTicks,
    (w, h): (u32, u32),
) -> Result<(f64, Option<f64>), String> {
    let start = Instant::now();
    let renderer = host.renderer(w, h).ok_or("no adapter")?;
    advance_sim(
        game,
        Step::of(ticks, &mut renderer.draw_poses),
        rusty_time::FIXED_DELTA_TIME,
    );
    warm_load(renderer, game);
    let camera = game.main_view();
    let probing = Instant::now();
    let clock = DrawClock::start();
    // The probe is the bench's, not the frame's.
    let probed = probing.elapsed();
    let mut draw = None;
    let recorded = || draw = clock.speed();
    host.draw_recorded(&game.scene().borrow(), &camera, (w, h), recorded)?;
    let ms = start.elapsed().saturating_sub(probed).as_secs_f64() * 1000.0;
    Ok((ms, draw))
}
