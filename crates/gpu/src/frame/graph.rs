//! What the stages of a frame declare they touch: the renderer's rows and a post effect's passes
//! name the same resources. `render::draw::graph` derives the order and holds the writes.

/// What more than one stage touches; a stage's own scratch is none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameResource {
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

/// A write lands in the encoder's order (or is CPU state); an upload is a queue write,
/// landing at submit ahead of all recorded before it. Declare what only some frames touch.
#[derive(Clone, Copy, Debug)]
pub struct Access {
    pub reads: &'static [FrameResource],
    pub writes: &'static [FrameResource],
    pub uploads: &'static [FrameResource],
}
