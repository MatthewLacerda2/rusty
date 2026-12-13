//! A point's span: the highest span of its column whose floor is at most `max_step` above the
//! point, else the lowest above it. Queries resolve a point on the polygons instead
//! (`poly::locate`), by the same rule; the bake and its tools read spans.

use glam::Vec3;

use super::{SpanGrid, SpanRef};

/// Cells out a snap searches when no polygon holds the point.
pub const SNAP_RINGS: i32 = 5;

impl SpanGrid {
    pub fn span_under(&self, pos: Vec3) -> Option<SpanRef> {
        let (gx, gz) = self.world_to_grid(pos);
        self.span_in_cell(gx, gz, pos.y)
    }

    fn span_in_cell(&self, gx: i32, gz: i32, y: f32) -> Option<SpanRef> {
        let range = self.span_range(gx, gz);
        let spans = &self.spans[range.clone()];
        // Spans are bottom-up, so the last one at or under the reach is the highest.
        let reach = y + self.max_step;
        let below = spans.iter().rposition(|s| s.y <= reach);
        let pick = below.or_else(|| (!spans.is_empty()).then_some(0))?;
        Some(SpanRef {
            gx,
            gz,
            index: (range.start + pick) as u32,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::NavSpan;
    use super::*;

    fn tower() -> crate::NavigationGraph {
        let mut g = crate::NavigationGraph::new(0.0, 0.0, 0.0, 0.0, 1.0);
        let floor = |y: f32, ceiling: f32| NavSpan {
            y,
            ceiling,
            area: 0,
            surface: crate::Surface::FLAT,
        };
        g.set_column(
            0,
            0,
            &[floor(0.0, 3.8), floor(4.0, 7.8), floor(8.0, f32::INFINITY)],
        );
        g
    }

    fn picked(g: &crate::NavigationGraph, y: f32) -> f32 {
        let r = g.snap(Vec3::new(0.0, y, 0.0)).expect("a polygon");
        g.closest_on(r, Vec3::new(0.0, y, 0.0)).y
    }

    #[test]
    fn picks_the_floor_under_the_feet() {
        let g = tower();
        assert_eq!(picked(&g, 0.0), 0.0);
        assert_eq!(
            picked(&g, 1.5),
            0.0,
            "chest height stays on the ground floor"
        );
        assert_eq!(picked(&g, 4.0), 4.0);
        assert_eq!(picked(&g, 7.0), 4.0);
        assert_eq!(picked(&g, 20.0), 8.0);
    }

    #[test]
    fn a_point_slightly_below_a_floor_still_resolves_to_it() {
        let g = tower();
        assert_eq!(
            picked(&g, 3.8),
            4.0,
            "within max_step under the second floor"
        );
        assert_eq!(picked(&g, -5.0), 0.0, "under the level: the lowest floor");
        assert_eq!(
            g.hand_spans()
                .and_then(|h| h.span_under(Vec3::new(0.0, 3.8, 0.0)))
                .map(|s| s.index),
            Some(1)
        );
    }

    #[test]
    fn a_point_off_the_polygons_snaps_to_the_nearest() {
        let mut g = crate::NavigationGraph::new(0.0, 10.0, 0.0, 10.0, 1.0);
        g.set_column(5, 5, &[]);
        let at = Vec3::new(5.0, 0.0, 5.0);
        assert!(g.poly_under(at).is_none());
        let r = g.snap(at).expect("a neighbour");
        let q = g.closest_on(r, at);
        assert!((q - at).length() <= 0.5 + 1e-4, "the hole's edge: {q}");
    }
}
