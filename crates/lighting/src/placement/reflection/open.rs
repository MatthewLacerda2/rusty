use glam::{Quat, Vec3};

use super::capture::CLEAR;
use super::level::Level;
use super::{ReflectionPlan, OPEN_AIR_IMPORTANCE};
use rusty_scene::ReflectionProbe;

/// The open air's one probe: unprojected, captured nearest the middle of where actors stand
/// in it, or of all of it where none does.
pub(super) fn plan(level: &Level) -> Option<ReflectionPlan> {
    let open: Vec<usize> = (0..level.spaces.spaces.len())
        .filter(|&s| level.spaces.spaces[s].open && level.ours(s))
        .collect();
    let of = || open.iter().map(|&s| &level.spaces.spaces[s]);
    // To the surfaces, which take the cells beside the air's.
    let skin = level.spaces.cell();
    let min = of().map(|s| s.min).reduce(Vec3::min)? - skin;
    let max = of().map(|s| s.max).reduce(Vec3::max)? + skin;
    let outside = |p: &Vec3| {
        let space = level.spaces.at(*p);
        level.dry(*p) && space.is_some_and(|s| level.spaces.spaces[s].open)
    };
    let all = || open.iter().flat_map(|&s| level.samples(s));
    let mut places: Vec<Vec3> = (all().filter_map(|&p| level.eyes(p)))
        .filter(outside)
        .collect();
    if places.is_empty() {
        places = all().copied().filter(outside).collect();
    }
    let middle = places.iter().sum::<Vec3>() / places.len().max(1) as f32;
    let far = |p: &Vec3| p.distance_squared(middle);
    places.sort_by(|a, b| far(a).total_cmp(&far(b)));
    let clear = places.iter().find(|&&p| level.clear(p) >= CLEAR);
    Some(ReflectionPlan {
        position: *clear.or(places.first())?,
        box_min: min,
        box_max: max.max(Vec3::new(max.x, level.top, max.z)),
        rotation: Quat::IDENTITY,
        box_projection: false,
        blend_distance: ReflectionProbe::default().blend_distance,
        importance: OPEN_AIR_IMPORTANCE,
    })
}
