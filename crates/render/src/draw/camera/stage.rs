//! A row of [`super::CAMERA_PASSES`].

use super::CameraPass;
use crate::draw::graph::{Access, FrameResource};

pub(crate) struct CameraStage {
    pub name: &'static str,
    pub run: CameraPass,
    pub declared: Declared,
}

#[derive(Clone, Copy)]
pub(crate) enum Declared {
    Row(Access),
    /// The post chain's: the union of its passes' (`postfx::effects::declared`), which
    /// the order check walks one by one.
    Chain,
}

impl CameraStage {
    pub(crate) fn access(&self) -> Access {
        match self.declared {
            Declared::Row(access) => access,
            Declared::Chain => crate::postfx::effects::declared::access(),
        }
    }
}

pub(super) const fn stage(
    name: &'static str,
    run: CameraPass,
    [reads, writes, uploads]: [&'static [FrameResource]; 3],
) -> CameraStage {
    CameraStage {
        name,
        run,
        declared: Declared::Row(Access {
            reads,
            writes,
            uploads,
        }),
    }
}
