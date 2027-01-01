//! The per-camera stages in draw order, each declaring what it touches ([`Access`]).

use super::stage::stage;
pub(crate) use super::stage::{CameraStage, Declared};
use super::stages::*;
use crate::draw::graph::FrameResource::{self, *};

/// `[reads, writes, uploads]` per stage.
pub(crate) const CAMERA_PASSES: &[CameraStage] = &[
    stage(
        "camera_uniform",
        upload_camera,
        [&[], &[], &[CameraUniform]],
    ),
    stage(
        "clusters",
        bin_clusters,
        [&[Lights, Environment], &[], &[ClusterLists]],
    ),
    stage(
        "volumetric_fog",
        volumetric_fog,
        [
            &[CameraUniform, Lights, Shadows, ClusterLists],
            &[FogVolume],
            &[],
        ],
    ),
    stage(
        "solids",
        batch_solids,
        [&[SceneTables], &[SolidDraws], &[SolidDraws]],
    ),
    stage(
        "occlusion",
        occlusion,
        [&GLOBALS_AND_SOLIDS, &[SceneDepth, Culled], &[]],
    ),
    stage(
        "scene",
        scene_pass,
        [
            &[
                CameraUniform,
                Lights,
                Shadows,
                Environment,
                ClusterLists,
                FogVolume,
                SolidDraws,
                Culled,
                SceneDepth,
                SsilSource,
                RayTree,
            ],
            &[SceneColor, SceneDepth, Velocity, SsrSurface],
            &[],
        ],
    ),
    stage(
        "particle_depth",
        particle_depth,
        [&[SceneDepth], &[ParticleDepth], &[]],
    ),
    // Ahead of `debris`, which draws these births as meshes and whose depth would hide the cut
    // pixels behind an older flake.
    stage(
        "dissolve_births",
        dissolve_births,
        [
            &[
                CameraUniform,
                Lights,
                Shadows,
                Environment,
                ClusterLists,
                FogVolume,
                SolidDraws,
                SceneDepth,
            ],
            &[Particles],
            &[DustBands],
        ],
    ),
    // After the depth particles collide with is kept, or debris would bounce off itself; before
    // `ssil_source`, whose bounce it is lit by.
    stage(
        "debris",
        debris,
        [
            &[
                CameraUniform,
                Lights,
                Shadows,
                Environment,
                ClusterLists,
                FogVolume,
                SolidDraws,
                SceneDepth,
                SsilSource,
                Particles,
            ],
            &[SceneColor, SceneDepth, Velocity, SsrSurface, DebrisDraws],
            &[DebrisDraws],
        ],
    ),
    stage(
        "ssil_source",
        ssil_source,
        [&[SceneColor, SceneDepth], &[SsilSource, CameraUniform], &[]],
    ),
    // Its view mode alone draws over the scene's colour.
    stage(
        "surface_cache",
        surface_cache,
        [&[SceneColor, SceneDepth], &[SceneColor], &[]],
    ),
    stage(
        "ssr",
        ssr,
        [
            &[
                CameraUniform,
                Lights,
                Shadows,
                Environment,
                RayTree,
                SolidDraws,
                SceneColor,
                Velocity,
                SsrSurface,
            ],
            &[SceneColor, SsrRays],
            &[],
        ],
    ),
    stage(
        "opaque_copy",
        opaque_copy,
        [
            &[
                CameraUniform,
                SolidDraws,
                DebrisDraws,
                SceneColor,
                SceneDepth,
            ],
            &[OpaqueCopy],
            &[],
        ],
    ),
    stage(
        "transparent_rays",
        transparent_rays,
        [
            &[
                CameraUniform,
                Lights,
                Shadows,
                Environment,
                ClusterLists,
                FogVolume,
                RayTree,
                SolidDraws,
                DebrisDraws,
                SsrRays,
                OpaqueCopy,
            ],
            &[TransparentRays, CameraUniform],
            &[],
        ],
    ),
    stage(
        "transparent",
        transparent,
        [
            &[
                CameraUniform,
                Lights,
                Shadows,
                Environment,
                ClusterLists,
                FogVolume,
                SolidDraws,
                DebrisDraws,
                SceneDepth,
                OpaqueCopy,
                TransparentRays,
            ],
            &[SceneColor, SceneDepth, TaaReactive],
            &[],
        ],
    ),
    stage(
        "overdraw",
        overdraw,
        [
            &[CameraUniform, SolidDraws, DebrisDraws, Culled, SceneDepth],
            &[],
            &[],
        ],
    ),
    stage(
        "depth_postpass",
        depth_postpass,
        [&WITH_DEBRIS, &[SceneDepth, Velocity], &[]],
    ),
    stage(
        "world_ui",
        world_ui,
        [&[SceneDepth], &[SceneColor, SceneDepth], &[]],
    ),
    stage(
        "effects",
        effects,
        [
            &[
                CameraUniform,
                Lights,
                Shadows,
                Environment,
                ClusterLists,
                FogVolume,
                Particles,
                SceneDepth,
            ],
            &[SceneColor, SceneDepth, TaaReactive, EffectDraws],
            &[],
        ],
    ),
    stage(
        "overdraw_ramp",
        overdraw_ramp,
        [&[SceneDepth], &[SceneColor], &[]],
    ),
    stage(
        "gizmo_depth",
        gizmo_depth,
        [&[SceneDepth], &[GizmoDepth], &[]],
    ),
    stage(
        "count",
        count,
        [&[SolidDraws, Culled, EffectDraws], &[], &[]],
    ),
    CameraStage {
        name: "post_fx",
        run: post_fx,
        declared: Declared::Chain,
    },
    stage("wireframe", wireframe, [&WITH_DEBRIS, &[ChainOutput], &[]]),
    stage(
        "outline",
        outline,
        [&GLOBALS_AND_SOLIDS, &[ChainOutput], &[]],
    ),
    stage(
        "handles",
        handles,
        [
            &[CameraUniform, Lights, Environment, SceneDepth, GizmoDepth],
            &[ChainOutput, SceneDepth, GizmoDepth, CameraUniform],
            &[],
        ],
    ),
];

/// What a pass drawing the batches through `groups::GLOBAL` reads.
const GLOBALS_AND_SOLIDS: [FrameResource; 7] = [
    CameraUniform,
    Lights,
    Shadows,
    Environment,
    ClusterLists,
    FogVolume,
    SolidDraws,
];

/// [`GLOBALS_AND_SOLIDS`], and the `Gpu` emitters' meshes among them.
const WITH_DEBRIS: [FrameResource; 8] = [
    CameraUniform,
    Lights,
    Shadows,
    Environment,
    ClusterLists,
    FogVolume,
    SolidDraws,
    DebrisDraws,
];
