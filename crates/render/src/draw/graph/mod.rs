//! What each frame and camera stage declares it touches, the order derived from that,
//! and the debug check of the writes.

#[cfg(test)]
pub(crate) mod order;
mod tags;
pub(crate) mod written;

/// What more than one stage touches; a stage's own scratch is none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FrameResource {
    CameraUniform,
    Lights,
    Shadows,
    /// Sky, probes, lightmaps, decals.
    Environment,
    RayTree,
    /// The CPU's object and material tables.
    SceneTables,
    Particles,
    /// Every texture camera's output.
    RenderTextures,
    Ui,
    ClusterLists,
    FogVolume,
    /// With the tables' GPU copies.
    SolidDraws,
    DebrisDraws,
    DustBands,
    Culled,
    SceneColor,
    SceneDepth,
    /// For GPU particle collision.
    ParticleDepth,
    Velocity,
    TaaReactive,
    SsilSource,
    SsrSurface,
    SsrRays,
    OpaqueCopy,
    TransparentRays,
    EffectDraws,
    GizmoDepth,
    ChainOutput,
    Ldr,
    Effect(&'static str),
}

#[cfg(test)]
impl FrameResource {
    /// Read as last frame left it, before this frame writes it.
    pub(crate) const fn history(self) -> bool {
        matches!(
            self,
            FrameResource::SsilSource | FrameResource::ParticleDepth
        )
    }
}

/// A write lands in the encoder's order (or is CPU state); an upload is a queue write,
/// landing at submit ahead of all recorded before it. Declare what only some frames touch.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Access {
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "held by the order check, which runs as a test")
    )]
    pub reads: &'static [FrameResource],
    pub writes: &'static [FrameResource],
    pub uploads: &'static [FrameResource],
}

#[cfg(test)]
mod chain_tests;
#[cfg(test)]
mod tests;
