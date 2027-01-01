//! What a caller asks of the cut, and how it reads the grid.

mod hand;
mod sight;

pub(super) use self::hand::mark;
pub use self::hand::Volume;

#[derive(Clone, Copy, Debug)]
pub struct Cut<'a> {
    pub cell: f32,
    /// Never under two cells: a narrower one looks like a corner two spaces share.
    pub least_opening: f32,
    /// Cubic metres: a smaller one joins the neighbour it opens to most.
    pub least_space: f32,
    /// Where two overlap, the smaller has the air.
    pub by_hand: &'a [Volume],
}

impl Cut<'_> {
    /// The probes' cut.
    pub fn of(cell: f32) -> Self {
        Self {
            cell,
            least_opening: 0.0,
            least_space: 0.0,
            by_hand: &[],
        }
    }
}
