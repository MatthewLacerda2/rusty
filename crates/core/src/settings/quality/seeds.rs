use super::{
    levels, GpuOcclusionCulling, LampAtlas, QualityValues, RealtimeReflectionProbes,
    RefractionQuality, ShadowQuality, ShadowmaskMode, SsaoQuality, SsilQuality, SsrQuality,
    SurfaceCacheQuality, TextureStreaming, VolumetricFogQuality,
};

const fn ssao(samples: u32, resolution_divisor: u32) -> SsaoQuality {
    SsaoQuality {
        samples,
        resolution_divisor,
    }
}

const fn ssil(samples: u32, resolution_divisor: u32) -> SsilQuality {
    SsilQuality {
        samples,
        resolution_divisor,
    }
}

const fn cache(
    (patch_size, rings): (f32, u32),
    rays: u32,
    resolution_divisor: u32,
) -> SurfaceCacheQuality {
    SurfaceCacheQuality {
        patch_size,
        rings,
        rays,
        resolution_divisor,
    }
}

const CACHE_LOW: SurfaceCacheQuality = cache((1.0, 3), 4, 3);
const CACHE_MEDIUM: SurfaceCacheQuality = cache((0.5, 4), 4, 2);
const CACHE_HIGH: SurfaceCacheQuality = cache((0.25, 5), 6, 2);

// The `Medium` preset's SSR rows march HDRP's Max Ray Steps (16, 32, 64); steps × step length
// is the reach in metres (8, 12, 16).  *Mixed*'s rays trace at half resolution at every level,
// as HDRP's ray-traced reflections do unless *Full Resolution* is ticked: at full, the
// heaviest view of a bar level cost 7.6 ms on an RTX 2060, at half 3.2 (`Graphics.md`).
const fn march(steps: u32, step_length: f32, resolution_divisor: u32) -> SsrQuality {
    SsrQuality {
        steps,
        step_length,
        resolution_divisor,
        trace_resolution_divisor: 2,
        trace_dynamic_objects: true,
    }
}

const fn refraction(steps: u32, trace_resolution_divisor: u32) -> RefractionQuality {
    RefractionQuality {
        active: true,
        steps,
        trace_resolution_divisor,
        ray_length: 80.0,
    }
}

// 1024 MB, over Unity's 512 on purpose, halved and doubled.
const fn streaming(budget_mb: u32) -> TextureStreaming {
    TextureStreaming {
        active: true,
        budget_mb,
    }
}

const fn froxels(resolution: u32, slices: u32) -> VolumetricFogQuality {
    VolumetricFogQuality { resolution, slices }
}

const fn probes(faces_per_frame: u32) -> RealtimeReflectionProbes {
    RealtimeReflectionProbes {
        active: true,
        faces_per_frame,
    }
}

const fn shadows(
    (sun_resolution, sun_distance_scale): (u32, f32),
    lamp_distance: f32,
) -> ShadowQuality {
    ShadowQuality {
        active: true,
        sun_resolution,
        sun_distance_scale,
        lamp_atlas_resolution: LampAtlas::Auto,
        lamp_distance,
    }
}

/// The `Low` preset: an integrated GPU's floor.
pub(super) fn low() -> QualityValues {
    QualityValues {
        ssao: levels(ssao(4, 2), ssao(6, 2), ssao(8, 2)),
        ssil: levels(ssil(4, 2), ssil(6, 2), ssil(8, 2)),
        surface_cache: levels(CACHE_LOW, CACHE_LOW, CACHE_MEDIUM),
        ray_traced_refraction: refraction(32, 4),
        ssr: levels(march(16, 0.5, 2), march(16, 0.5, 2), march(32, 0.375, 1)),
        bloom_resolution_divisor: levels(4, 4, 2),
        depth_of_field_resolution_divisor: levels(4, 2, 2),
        motion_blur_samples: levels(4, 8, 16),
        volumetric_fog: levels(froxels(64, 32), froxels(80, 48), froxels(120, 64)),
        ui_blur_divisor: 4,
        shadowmask_mode: ShadowmaskMode::Shadowmask,
        gpu_occlusion_culling: GpuOcclusionCulling::Auto,
        gpu_cluster_culling: false,
        mesh_lod_threshold: 1.0,
        texture_streaming: streaming(512),
        realtime_reflection_probes: probes(1),
        shadows: shadows((512, 0.5), 30.0),
    }
}

/// The `Medium` preset, and the values that run when a game defines none.
pub(super) fn medium() -> QualityValues {
    QualityValues {
        ssao: levels(ssao(6, 2), ssao(8, 2), ssao(16, 1)),
        ssil: levels(ssil(6, 2), ssil(8, 2), ssil(12, 2)),
        surface_cache: levels(CACHE_LOW, CACHE_MEDIUM, CACHE_HIGH),
        ray_traced_refraction: refraction(48, 2),
        ssr: levels(march(16, 0.5, 2), march(32, 0.375, 2), march(64, 0.25, 1)),
        bloom_resolution_divisor: levels(4, 2, 2),
        depth_of_field_resolution_divisor: levels(2, 2, 1),
        motion_blur_samples: levels(16, 32, 32),
        volumetric_fog: levels(froxels(80, 48), froxels(120, 64), froxels(160, 64)),
        ui_blur_divisor: 2,
        shadowmask_mode: ShadowmaskMode::Shadowmask,
        gpu_occlusion_culling: GpuOcclusionCulling::Auto,
        gpu_cluster_culling: false,
        mesh_lod_threshold: 1.0,
        texture_streaming: streaming(1024),
        realtime_reflection_probes: probes(2),
        shadows: shadows((1024, 1.0), 60.0),
    }
}

/// The `High` preset: a discrete GPU.
pub(super) fn high() -> QualityValues {
    QualityValues {
        ssao: levels(ssao(8, 2), ssao(16, 1), ssao(32, 1)),
        ssil: levels(ssil(8, 2), ssil(12, 2), ssil(16, 1)),
        surface_cache: levels(CACHE_MEDIUM, CACHE_HIGH, CACHE_HIGH),
        ray_traced_refraction: refraction(64, 2),
        ssr: levels(march(32, 0.375, 2), march(64, 0.25, 2), march(128, 0.2, 1)),
        bloom_resolution_divisor: levels(4, 3, 2),
        depth_of_field_resolution_divisor: levels(2, 1, 1),
        motion_blur_samples: levels(16, 32, 32),
        volumetric_fog: levels(froxels(120, 64), froxels(160, 64), froxels(160, 128)),
        ui_blur_divisor: 2,
        shadowmask_mode: ShadowmaskMode::DistanceShadowmask,
        gpu_occlusion_culling: GpuOcclusionCulling::Auto,
        gpu_cluster_culling: false,
        mesh_lod_threshold: 1.0,
        texture_streaming: streaming(2048),
        realtime_reflection_probes: probes(2),
        shadows: shadows((1024, 1.0), 100.0),
    }
}
