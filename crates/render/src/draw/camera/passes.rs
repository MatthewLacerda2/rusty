//! The per-camera stages in draw order, each declaring what it touches ([`Access`]).

use super::stages::*;
use super::CameraPass;
use crate::draw::graph::Access;
use crate::draw::graph::FrameResource::{self, *};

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

const fn stage(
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
    stage(
        "ssil_source",
        ssil_source,
        [&[SceneColor, SceneDepth], &[SsilSource, CameraUniform], &[]],
    ),
    // Once `ssil_source` cleared SSIL's bounce and the surface cache from the camera: their slots
    // hold neither here.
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
            &[Particles],
        ],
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
            &[CameraUniform, SolidDraws, SceneColor, SceneDepth],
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
                SsrRays,
                OpaqueCopy,
            ],
            &[TransparentRays],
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
        [&[CameraUniform, SolidDraws, Culled, SceneDepth], &[], &[]],
    ),
    stage(
        "depth_postpass",
        depth_postpass,
        [&GLOBALS_AND_SOLIDS, &[SceneDepth, Velocity], &[]],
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
    stage(
        "wireframe",
        wireframe,
        [&GLOBALS_AND_SOLIDS, &[ChainOutput], &[]],
    ),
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
