//! What the GPU occlusion cull did on each camera of the newest drawn frame.

use serde::Serialize;

crate::named_enum! {
    /// Why a camera's opaque meshes were culled by the GPU this frame, or were not.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub enum CullWhy {
        #[default]
        Off = "Off",
        On = "On",
        HidesEnough = "HidesEnough",
        Trial = "Trial",
        AwaitingTrial = "AwaitingTrial",
        HidesLittle = "HidesLittle",
        FewTriangles = "FewTriangles",
        FewObjects = "FewObjects",
        NothingOpaque = "NothingOpaque",
        FirstFrame = "FirstFrame",
        CameraFlag = "CameraFlag",
        Unsupported = "Unsupported",
    }
}

impl CullWhy {
    pub fn culls(self) -> bool {
        matches!(self, Self::On | Self::HidesEnough | Self::Trial)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct OcclusionCamera {
    /// `None`: the Scene view's own camera.
    pub camera: Option<u32>,
    pub ran: bool,
    pub why: CullWhy,
    /// What its opaque passes would draw with the cull off.
    pub triangles: u64,
    /// `"Auto"`'s last measure of what the cull saves of them.
    pub saved: Option<u64>,
}
