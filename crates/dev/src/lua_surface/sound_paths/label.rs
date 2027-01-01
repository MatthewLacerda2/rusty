//! Numbers as debug lines, in the seven strokes of a pocket calculator's.

use glam::{Vec2, Vec3};

/// Metres.
const TALL: f32 = 0.5;
const WIDE: f32 = 0.25;
const STEP: f32 = 0.4;
const ROW: f32 = 0.7;
/// Over the place it is for.
const LIFT: f32 = 0.5;

/// Top, upper left and right, middle, lower left and right, bottom: across and up, `0..1`.
const STROKES: [[Vec2; 2]; 7] = {
    let [low, mid, top] = [0.0, 0.5, 1.0];
    [
        [Vec2::new(0.0, top), Vec2::new(1.0, top)],
        [Vec2::new(0.0, mid), Vec2::new(0.0, top)],
        [Vec2::new(1.0, mid), Vec2::new(1.0, top)],
        [Vec2::new(0.0, mid), Vec2::new(1.0, mid)],
        [Vec2::new(0.0, low), Vec2::new(0.0, mid)],
        [Vec2::new(1.0, low), Vec2::new(1.0, mid)],
        [Vec2::new(0.0, low), Vec2::new(1.0, low)],
    ]
};
/// A bit for each stroke, the top's the lowest.
const DIGITS: [u8; 10] = [
    0b111_0111, 0b010_0100, 0b101_1101, 0b110_1101, 0b010_1110, 0b110_1011, 0b111_1011, 0b010_0101,
    0b111_1111, 0b110_1111,
];
const POINT: [Vec2; 2] = [Vec2::new(0.5, 0.0), Vec2::new(0.5, 0.15)];

/// Rows of digits and points, the first on top, upright over `at` and turned to `eye`.
pub(super) fn label(at: Vec3, eye: Vec3, rows: &[String], mut line: impl FnMut(Vec3, Vec3)) {
    let way = (eye - at).with_y(0.0).normalize_or(Vec3::Z);
    let right = Vec3::Y.cross(way);
    for (row, text) in rows.iter().enumerate() {
        let up = LIFT + ROW * (rows.len() - 1 - row) as f32;
        let first = -(text.len() as f32 * STEP - (STEP - WIDE)) * 0.5;
        for (k, c) in text.chars().enumerate() {
            let corner = at + right * (first + k as f32 * STEP) + Vec3::Y * up;
            let place = |p: Vec2| corner + right * (p.x * WIDE) + Vec3::Y * (p.y * TALL);
            let on = c.to_digit(10).map_or(0, |d| DIGITS[d as usize]);
            let strokes = (0..7).filter(|s| on >> s & 1 == 1).map(|s| STROKES[s]);
            let point = (c == '.').then_some(POINT);
            for [a, b] in strokes.chain(point) {
                line(place(a), place(b));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(eye: Vec3, rows: &[&str]) -> Vec<[Vec3; 2]> {
        let mut out = Vec::new();
        let rows: Vec<String> = rows.iter().map(|r| r.to_string()).collect();
        label(Vec3::ZERO, eye, &rows, |a, b| out.push([a, b]));
        out
    }

    #[test]
    fn a_number_reads_left_to_right_from_the_eye_the_first_row_on_top() {
        let strokes = |text: &str| lines(Vec3::Z, &[text]).len();
        let all: Vec<usize> = (0..10).map(|d| strokes(&d.to_string())).collect();
        assert_eq!(all, [6, 2, 5, 5, 4, 5, 6, 3, 7, 6]);
        // Seen from +z, right is +x; from -z, it is -x.
        for (eye, right) in [(Vec3::Z, 1.0), (-Vec3::Z, -1.0)] {
            let one = lines(eye * 9.0, &["1."]);
            assert_eq!(one.len(), 3);
            assert!((one[2][0].x - one[0][0].x) * right > 0.0, "{one:?}");
        }
        let rows = lines(Vec3::Z, &["1", "1"]);
        assert!(rows[0][0].y > rows[2][0].y, "{rows:?}");
        // From right above it still stands.
        assert!(lines(Vec3::Y, &["8"])
            .iter()
            .flatten()
            .all(|p| p.is_finite()));
    }
}
