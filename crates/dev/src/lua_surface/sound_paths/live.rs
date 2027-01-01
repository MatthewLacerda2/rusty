//! The routes voices are heard along now, each a yellow line from the listener to its voice.

use glam::Vec3;

use super::draw::Line;

const YELLOW: [f32; 4] = [1.0, 0.85, 0.1, 1.0];

pub(super) fn draw(routes: &[Vec<Vec3>], lines: &mut Vec<Line>) {
    for way in routes {
        lines.extend(way.windows(2).map(|p| (p[0], p[1], YELLOW)));
    }
}
