//! What each camera stage declares it touches, the order rules derived from that, and
//! the debug-build check that the declared writes are true.

#[cfg(test)]
pub(crate) mod order;
mod tags;
pub(crate) mod written;

/// What more than one stage touches; a stage's own scratch is none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FrameResource {
    CameraUniform,
    /// With the lighting uniform and shadow maps.
    Lights,
    /// Sky, probes, lightmaps, decals.
    Environment,
    RayTree,
    ClusterLists,
    FogVolume,
    /// With the object and material tables.
    SolidDraws,
    Culled,
    SceneColor,
    SceneDepth,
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
}

/// A write lands in the encoder's order (an attachment stored, a copy's or clear's
/// destination, a storage write, CPU state on `CameraCtx`); an upload is a queue write,
/// landing at the submit ahead of all recorded before it. Declare what a stage
/// touches only on some frames too.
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
mod tests;
