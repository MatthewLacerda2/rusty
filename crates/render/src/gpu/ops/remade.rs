//! The lists the renderer keeps and makes again only when what they read moves. Each says so
//! here when it is made, so the still-frame budget (`tests/gpu/stills/`) sees one that has
//! started being made every frame. **A new kept list is a row below and a [`remade`] call
//! where it is made.**

use super::bump;

rusty_core::named_enum! {
    /// Each row's name is what a failed budget prints.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum KeptList {
        StreamedTextures = "streamed textures",
        UnstreamedMaps = "maps that never stream",
        TextureSights = "texture sights",
        MipPlan = "mip plan",
        RayMaps = "ray hit maps",
        RayProbes = "ray probe blends",
        RayTree = "static ray tree",
        RayMovingTree = "moving ray tree",
        CasterIndex = "static shadow casters",
        AtlasCasters = "shadow atlas casters",
        StaticDraws = "static draws",
        Occlusion = "occlusion binding",
        FogLamps = "baked fog lamps",
        LodGroups = "LOD groups",
        LodPick = "LOD pick of shadows",
        KeptCasters = "casters by view",
    }
}

/// `list` is being made again, on a path a frame at rest must not reach.
#[track_caller]
pub(crate) fn remade(list: KeptList) {
    bump("lists_remade", Some(list.name()), |n| n.lists_remade += 1);
}
