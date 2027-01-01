use glam::Vec3;

use rusty_lighting::placement::spaces::Spaces;

/// Metres of a wide opening a spot is for.
const APART: f32 = 4.0;

/// A place an opening is crossed: a cell on each side, the lower space's first.
pub(super) type Spot = [usize; 2];

/// Whether it is as high as it must be: `Cut::least_opening` holds its width.
pub(super) fn is_wide(spaces: &Spaces, opening: usize, least: f32) -> bool {
    let (mut lo, mut hi, mut level) = (f32::MAX, f32::MIN, false);
    for [a, b] in spaces.faces(opening) {
        let (a, b) = (spaces.centre(a), spaces.centre(b));
        level |= (a.y - b.y).abs() > spaces.cell() * 0.5;
        (lo, hi) = (lo.min(a.y), hi.max(a.y));
    }
    let least = least.max(2.0 * spaces.cell());
    // Half a cell of slack: the grid eats up to a cell of a gap.
    level || hi - lo + spaces.cell() * 1.5 >= least
}

/// One for every few metres it is wide, spread evenly.
pub(super) fn spots(spaces: &Spaces, opening: usize) -> Vec<Spot> {
    let faces: Vec<Spot> = spaces.faces(opening).collect();
    let at = |f: &Spot| between(spaces, f);
    let (lo, hi) =
        (faces.iter().map(at)).fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| (lo.min(p), hi.max(p)));
    let size = hi - lo;
    let axis = if size.x >= size.z { 0 } else { 2 };
    let parts = ((size[axis] / APART).round() as usize).max(1);
    let part = |f: &Spot| {
        let along = (at(f)[axis] - lo[axis]) / size[axis].max(f32::MIN_POSITIVE);
        ((along * parts as f32) as usize).min(parts - 1)
    };
    let mut of = vec![Vec::new(); parts];
    faces.iter().for_each(|f| of[part(f)].push(*f));
    of.iter().filter_map(|some| middle(spaces, some)).collect()
}

/// The box it fills, and the way from its lower space to the one across.
pub(super) fn extent(spaces: &Spaces, opening: usize) -> ([Vec3; 2], Vec3) {
    let (mut lo, mut hi, mut way) = (Vec3::MAX, Vec3::MIN, Vec3::ZERO);
    for face in spaces.faces(opening) {
        let [a, b] = face.map(|c| spaces.centre(c));
        let middle = (a + b) * 0.5;
        // A face is as wide as a cell, and flat.
        let half = (Vec3::splat(spaces.cell()) - (b - a).abs()).max(Vec3::ZERO) * 0.5;
        lo = lo.min(middle - half);
        hi = hi.max(middle + half);
        way += b - a;
    }
    ([lo, hi], way.normalize_or_zero())
}

pub(super) fn between(spaces: &Spaces, &[a, b]: &Spot) -> Vec3 {
    (spaces.centre(a) + spaces.centre(b)) * 0.5
}

/// The one nearest the middle of some.
fn middle(spaces: &Spaces, some: &[Spot]) -> Option<Spot> {
    let sum = some.iter().map(|f| between(spaces, f).as_dvec3());
    let mean = (sum.sum::<glam::DVec3>() / some.len().max(1) as f64).as_vec3();
    let far = |f: &Spot| between(spaces, f).distance_squared(mean);
    some.iter()
        .min_by(|a, b| far(a).total_cmp(&far(b)))
        .copied()
}
