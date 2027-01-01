use super::label::label;
use glam::Vec3;
use mlua::Lua;

use rusty_acoustics::{Point, SoundPaths, Zone};
use rusty_components::ReverbParams;
use rusty_scene::runtime::debug_lines::{duration_ticks, MAX_DEBUG_LINES};
use rusty_script::api::{global_table, put, ApiCtx, Reg};

pub(super) type Line = (Vec3, Vec3, [f32; 4]);

/// Metres.
const CROSS: f32 = 0.15;
const GATE: f32 = 0.4;
const WHITE: [f32; 4] = [1.0; 4];

pub(super) fn register(lua: &Lua, ctx: &ApiCtx) -> Reg {
    let (scene, console, audio) = (ctx.scene, ctx.console, ctx.audio);
    put(
        &global_table(lua, "Debug")?,
        "DrawSoundPaths",
        lua.create_function(move |lua, duration: Option<f32>| {
            let scene = scene.get(lua)?;
            let mut scene = scene.borrow_mut();
            let shift = scene.loaded.origin.offset_f32();
            let camera = scene.world.ids_with_camera().into_iter().min();
            let eye = camera.map_or(Vec3::ZERO, |id| scene.world.world_position(id)) + shift;
            let mut lines: Vec<Line> = Vec::new();
            for (_, paths) in scene.sound_paths_sets() {
                paths.iter().for_each(|p| draw(p, eye, &mut lines));
            }
            super::live::draw(&audio.get(lua)?.borrow().live_routes(), &mut lines);
            let all = lines.len();
            if all > MAX_DEBUG_LINES {
                let far = |l: &Line| ((l.0 + l.1) * 0.5).distance_squared(eye);
                lines.sort_by(|a, b| far(a).total_cmp(&far(b)));
                lines.truncate(MAX_DEBUG_LINES);
                console.get(lua)?.borrow_mut().warn(format!(
                    "[Audio] Debug.DrawSoundPaths: {MAX_DEBUG_LINES} of {all} lines drawn, the \
                     nearest the camera"
                ));
            }
            let ticks = duration_ticks(duration.unwrap_or(0.0), rusty_time::FIXED_DELTA_TIME);
            for (a, b, color) in &lines {
                (scene.debug_lines).push(*a - shift, *b - shift, *color, ticks);
            }
            Ok(lines.len())
        }),
    )
}

fn draw(paths: &SoundPaths, eye: Vec3, lines: &mut Vec<Line>) {
    for (k, zone) in paths.zones.iter().enumerate() {
        let color = hue(k);
        frame(zone, color, lines);
        ring(zone, eye, color, lines);
        for link in &zone.links {
            let [a, b] = link.points.map(|p| zone.points[p as usize].at);
            lines.push((a, b, [color[0], color[1], color[2], 0.6]));
        }
        let own = zone.points.iter().filter(|p| p.gate.is_none());
        own.for_each(|p| cross(p.at, CROSS, color, lines));
    }
    let spots = paths.openings.iter().flat_map(|o| &o.spots);
    spots.for_each(|&at| cross(at, GATE, WHITE, lines));
}

/// Its decay in seconds, and its wet under it, by the point nearest its middle, clear of its doors.
fn ring(zone: &Zone, eye: Vec3, color: [f32; 4], lines: &mut Vec<Line>) {
    let middle = (zone.min + zone.max) * 0.5;
    let far = |p: &Point| (p.gate.is_some(), p.at.distance_squared(middle));
    let nearer = |a: &&Point, b: &&Point| {
        let (a, b) = (far(a), far(b));
        a.0.cmp(&b.0).then(a.1.total_cmp(&b.1))
    };
    let Some(Point { at, .. }) = zone.points.iter().min_by(nearer) else {
        return;
    };
    let echo = ReverbParams::of_room(zone.echo.length, zone.echo.absorption);
    let rows = [
        format!("{:.1}", echo.decay_time),
        format!("{:.2}", echo.wet),
    ];
    label(*at, eye, &rows, |a, b| lines.push((a, b, color)));
}

fn cross(at: Vec3, half: f32, color: [f32; 4], lines: &mut Vec<Line>) {
    for way in [Vec3::X, Vec3::Y, Vec3::Z] {
        lines.push((at - way * half, at + way * half, color));
    }
}

/// The twelve edges of its box.
fn frame(zone: &Zone, color: [f32; 4], lines: &mut Vec<Line>) {
    let corner = |k: usize| {
        let pick = |bit: usize| if k & bit == 0 { zone.min } else { zone.max };
        Vec3::new(pick(1).x, pick(2).y, pick(4).z)
    };
    for k in 0..8 {
        for bit in [1, 2, 4].into_iter().filter(|bit| k & bit == 0) {
            lines.push((corner(k), corner(k | bit), color));
        }
    }
}

/// Neighbours in number far apart in colour.
fn hue(k: usize) -> [f32; 4] {
    let turn = (k as f32 * 0.618_034).fract() * 6.0;
    let part = |by: f32| (((turn + by) % 6.0 - 3.0).abs() - 1.0).clamp(0.1, 1.0);
    [part(0.0), part(4.0), part(2.0), 1.0]
}
