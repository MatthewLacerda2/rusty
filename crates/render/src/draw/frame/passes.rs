//! The frame's stages in run order, each declaring what it touches ([`Access`]) and
//! which cameras it runs, where the order check splices in `CAMERA_PASSES`.

use super::stages::*;
use super::FramePass;
use crate::draw::graph::Access;
use crate::draw::graph::FrameResource::{self, *};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Cameras {
    None,
    /// A recording each.
    Texture,
    Screen,
}

pub(crate) struct FrameStage {
    pub name: &'static str,
    pub run: FramePass,
    pub access: Access,
    pub cameras: Cameras,
    /// Its recording is submitted by its end: each stage before `shadows` submits an
    /// encoder of its own, or only uploads.
    pub sends: bool,
}

const fn stage(
    name: &'static str,
    run: FramePass,
    [reads, writes, uploads]: [&'static [FrameResource]; 3],
) -> FrameStage {
    FrameStage {
        name,
        run,
        access: Access {
            reads,
            writes,
            uploads,
        },
        cameras: Cameras::None,
        sends: false,
    }
}

const fn sending(mut stage: FrameStage) -> FrameStage {
    stage.sends = true;
    stage
}

const fn running(cameras: Cameras, mut stage: FrameStage) -> FrameStage {
    stage.cameras = cameras;
    stage
}

const ASSETS: FrameStage = sending(stage(
    "assets",
    assets,
    [&[], &[Environment], &[Environment]],
));
const REFLECTION_PROBES: FrameStage = sending(stage(
    "reflection_probes",
    reflection_probes,
    [&[], &[Environment], &[Environment]],
));
/// Each realtime probe's capture is a render of its own, watched by its own stages.
const REALTIME_PROBES: FrameStage = sending(stage(
    "realtime_probes",
    realtime_probes,
    [&[], &[Environment], &[Environment]],
));
const LIGHTMAPS: FrameStage = sending(stage(
    "lightmaps",
    lightmaps,
    [&[], &[Environment], &[Environment]],
));
const FOG_VOLUME: FrameStage = sending(stage("fog_volume", fog_volume, [&[], &[FogVolume], &[]]));
const LIGHTING: FrameStage = sending(stage("lighting", lighting, [&[], &[], &[Lights]]));
/// Once the textures, shaders and lightmaps objects read are settled.
const EXTRACT: FrameStage = sending(stage(
    "extract",
    extract,
    [&[Environment], &[SceneTables], &[SceneTables]],
));
const SKY_REFLECTION: FrameStage = sending(stage(
    "sky_reflection",
    sky_reflection,
    [&[Environment], &[Environment], &[Environment]],
));
const DECALS: FrameStage = sending(stage(
    "decals",
    decals,
    [&[], &[Environment], &[Environment]],
));
const PARTICLES: FrameStage = sending(stage(
    "particles",
    particles,
    [
        &[ParticleDepth, RayTree, SceneTables],
        &[Particles],
        &[Particles],
    ],
));
const SHADOWS: FrameStage = stage(
    "shadows",
    shadows,
    [
        &[Environment, Lights, SceneTables],
        &[Shadows],
        &[Shadows, Lights],
    ],
);

/// `[reads, writes, uploads]` per stage of `Renderer::render`.
pub(crate) const FRAME_PASSES: &[FrameStage] = &[
    ASSETS,
    REFLECTION_PROBES,
    REALTIME_PROBES,
    LIGHTMAPS,
    FOG_VOLUME,
    LIGHTING,
    EXTRACT,
    SKY_REFLECTION,
    DECALS,
    stage("camera_stack", camera_stack, [&[], &[], &[]]),
    stage(
        "ray_tree",
        ray_tree,
        [&[SceneTables], &[RayTree], &[RayTree]],
    ),
    PARTICLES,
    SHADOWS,
    running(
        Cameras::Texture,
        stage(
            "render_textures",
            render_textures,
            [&[], &[RenderTextures], &[]],
        ),
    ),
    stage("ui", ui, [&[], &[Ui], &[Ui]]),
    // A material samples a texture camera's output; a world-space canvas, this frame's UI.
    running(
        Cameras::Screen,
        stage("cameras", cameras, [&[RenderTextures, Ui], &[], &[]]),
    ),
    sending(stage(
        "screen",
        screen,
        [&[ChainOutput, Ui], &[ChainOutput], &[]],
    )),
    stage("finish", finish, [&[], &[RayTree], &[Environment]]),
];

/// `[reads, writes, uploads]` per stage of `Renderer::render_capture_face`.
pub(crate) const CAPTURE_PASSES: &[FrameStage] = &[
    ASSETS,
    REFLECTION_PROBES,
    REALTIME_PROBES,
    LIGHTMAPS,
    FOG_VOLUME,
    LIGHTING,
    EXTRACT,
    SKY_REFLECTION,
    DECALS,
    PARTICLES,
    SHADOWS,
    running(
        Cameras::Screen,
        stage("cameras", capture_camera, [&[], &[], &[]]),
    ),
    stage("counters", counters, [&[], &[], &[]]),
];
