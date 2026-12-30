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

fn cell(t: f64, nodes: usize) -> (usize, f64) {
    let at = t.clamp(0.0, 1.0) * (nodes - 1) as f64;
    let low = (at as usize).min(nodes - 2);
    (low, at - low as f64)
}
