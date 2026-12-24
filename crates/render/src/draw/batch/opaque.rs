use super::{DrawBatch, OpaqueOrder};
use crate::grass::GrassDraws;

#[derive(Default)]
pub(crate) struct OpaqueBatches {
    batches: Vec<DrawBatch>,
    order: OpaqueOrder,
    /// Drawn by every pass but the depth ones, after the other solids and before the grounds it
    /// stands on (`BatchKey::ground`). The Hi-Z stage never sees it: `grass::cull` culls it.
    pub grass: GrassDraws,
}

impl OpaqueBatches {
    pub(super) fn new(batches: Vec<DrawBatch>, order: OpaqueOrder) -> Self {
        Self {
            batches,
            order,
            grass: GrassDraws::default(),
        }
    }

    /// Whether they were sorted for a forward pass `primed` or not. No batches count as
    /// sorted for both.
    pub(crate) fn ranked_for(&self, primed: bool) -> bool {
        self.batches.is_empty() || self.order == OpaqueOrder::primed(primed)
    }

    /// The batches in draw order, never a slice: `draw_batches` takes one and would draw what the
    /// cull hid.
    pub(crate) fn iter(
        &self,
    ) -> impl ExactSizeIterator<Item = &DrawBatch> + DoubleEndedIterator + Clone + '_ {
        self.batches.iter()
    }

    pub(crate) fn len(&self) -> usize {
        self.batches.len()
    }

    pub(crate) fn last(&self) -> Option<&DrawBatch> {
        self.batches.last()
    }
}

impl std::ops::Index<usize> for OpaqueBatches {
    type Output = DrawBatch;

    fn index(&self, i: usize) -> &DrawBatch {
        &self.batches[i]
    }
}
