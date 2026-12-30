use glam::DVec3;

/// A table over the unit square, its first and last nodes on the edges, read bilinearly. Each
/// node holds `N` colours.
pub(super) struct Grid<const N: usize> {
    width: usize,
    height: usize,
    nodes: Vec<[DVec3; N]>,
}

impl<const N: usize> Grid<N> {
    pub fn new(width: usize, height: usize, f: impl Fn(f64, f64) -> [DVec3; N]) -> Self {
        let nodes = (0..width * height).map(|i| {
            let (x, y) = (i % width, i / width);
            f(
                x as f64 / (width - 1) as f64,
                y as f64 / (height - 1) as f64,
            )
        });
        Self {
            width,
            height,
            nodes: nodes.collect(),
        }
    }

    /// A table of `u` alone.
    pub fn row(width: usize, f: impl Fn(f64) -> [DVec3; N]) -> Self {
        let mut grid = Self::new(
            width,
            2,
            |u, v| if v == 0.0 { f(u) } else { [DVec3::ZERO; N] },
        );
        grid.nodes.copy_within(..width, width);
        grid
    }

    pub fn read(&self, u: f64, v: f64) -> [DVec3; N] {
        let (x, fx) = cell(u, self.width);
        let (y, fy) = cell(v, self.height);
        let at = y * self.width + x;
        let [a, b] = [&self.nodes[at], &self.nodes[at + 1]];
        let [c, d] = [
            &self.nodes[at + self.width],
            &self.nodes[at + self.width + 1],
        ];
        std::array::from_fn(|n| a[n].lerp(b[n], fx).lerp(c[n].lerp(d[n], fx), fy))
    }
}

/// A table's place for a cosine from -1 to 1, its nodes closest at 0, the horizon.
pub(super) fn signed_root(cosine: f64) -> f64 {
    0.5 + 0.5 * cosine.signum() * cosine.abs().sqrt()
}

/// The cosine at that place.
pub(super) fn signed_square(place: f64) -> f64 {
    let x = 2.0 * place - 1.0;
    x * x.abs()
}

/// For a table that falls fast from node to node, read back with `exp`; no light stays finite.
pub(super) fn logarithm(light: DVec3) -> DVec3 {
    light.max(DVec3::splat(1e-30)).ln()
}

fn cell(t: f64, nodes: usize) -> (usize, f64) {
    let at = t.clamp(0.0, 1.0) * (nodes - 1) as f64;
    let low = (at as usize).min(nodes - 2);
    (low, at - low as f64)
}
