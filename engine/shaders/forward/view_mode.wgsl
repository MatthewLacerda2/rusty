// Debug view modes (`rusty_scene::view_mode`): what the forward pass writes instead of the lit
// colour, picked by `camera.view.x`, uniform across a draw, so `"Shaded"` pays one branch.
// One `VIEW_<NAME>` constant per row of `VIEW_MODES`, at its id; adding a mode is a row there,
// a constant here and a case of `output`.

#define_import_path forward::view_mode

#import forward::bindings::camera
#import color::srgb::decode_srgb

const VIEW_ALBEDO: u32 = 1u;
const VIEW_NORMALS: u32 = 2u;
const VIEW_METALLIC: u32 = 3u;
const VIEW_ROUGHNESS: u32 = 4u;
const VIEW_EMISSIVE: u32 = 5u;
const VIEW_AMBIENT_OCCLUSION: u32 = 6u;
const VIEW_LIGHTING_ONLY: u32 = 7u;
const VIEW_DIRECT_ONLY: u32 = 8u;
const VIEW_INDIRECT_ONLY: u32 = 9u;
const VIEW_INDIRECT_SOURCE: u32 = 10u;
const VIEW_LIGHT_COUNT: u32 = 11u;
const VIEW_SHADOW_CASCADES: u32 = 12u;
const VIEW_MIP_LEVEL: u32 = 13u;
const VIEW_LOD_LEVEL: u32 = 14u;

const NO_MAP_MIP: f32 = 1000.0;

// The most local lights a cluster lists, `render::clusters::MAX_CLUSTER_LIGHTS`: the top of
// `LightCount`'s ramp.
const LIGHT_COUNT_CAP: f32 = 32.0;

// Where a surface's indirect diffuse comes from, `IndirectSource`'s tints.
const SOURCE_NONE: u32 = 0u;
const SOURCE_LIGHTMAP: u32 = 1u;
const SOURCE_PROBE: u32 = 2u;
const SOURCE_PROXY_VOLUME: u32 = 3u;
const SOURCE_FLAT_AMBIENT: u32 = 4u;

struct ViewInputs {
    albedo: vec3<f32>,
    normal: vec3<f32>,
    metallic: f32,
    roughness: f32,
    emissive: vec3<f32>,
    occlusion: f32,
    direct: vec3<f32>,
    indirect: vec3<f32>,
    source: u32,
    // |N·V|, shading `IndirectSource`'s flat tints so shapes read.
    facing: f32,
    // Local lights the pixel's cluster lists, for `LightCount`.
    lights: f32,
    // The sun's cascade, -1 for none, for `ShadowCascades`.
    cascade: i32,
    // `MipLevel`; `NO_MAP_MIP` with no map.
    mip: f32,
    // `LodLevel`'s level, -1 none.
    lod: i32,
};

fn debug_view() -> bool {
    return camera.view.x != 0u;
}

// The lighting modes shade a white, non-metal surface, keeping its normal and roughness.
fn lights_white() -> bool {
    let m = camera.view.x;
    return m == VIEW_LIGHTING_ONLY || m == VIEW_DIRECT_ONLY || m == VIEW_INDIRECT_ONLY;
}

// A count from 0 to 1 on a ramp: dark grey at 0, then blue, green, yellow and red at 1.
fn heat(t: f32) -> vec3<f32> {
    let x = clamp(t, 0.0, 1.0) * 4.0;
    let grey = vec3<f32>(0.1, 0.1, 0.1);
    let blue = vec3<f32>(0.0, 0.0, 1.0);
    let green = vec3<f32>(0.0, 1.0, 0.0);
    let yellow = vec3<f32>(1.0, 1.0, 0.0);
    let red = vec3<f32>(1.0, 0.0, 0.0);
    if (x < 1.0) {
        return mix(grey, blue, x);
    } else if (x < 2.0) {
        return mix(blue, green, x - 1.0);
    } else if (x < 3.0) {
        return mix(green, yellow, x - 2.0);
    }
    return mix(yellow, red, x - 3.0);
}

// A data channel reads as its value in the sRGB target: decoded here, encoded back on write.
fn data(v: vec3<f32>) -> vec3<f32> {
    return decode_srgb(saturate(v));
}

// sRGB bytes / 255, as `docs/api/Camera.md` lists them.
fn source_tint(source: u32) -> vec3<f32> {
    switch source {
        case 1u: { return vec3<f32>(0.2, 0.8, 0.2); }
        case 2u: { return vec3<f32>(0.2, 0.4, 1.0); }
        case 3u: { return vec3<f32>(0.9, 0.3, 0.9); }
        case 4u: { return vec3<f32>(1.0, 0.4, 0.1); }
        default: { return vec3<f32>(0.1, 0.1, 0.1); }
    }
}

// `ShadowCascades`' tints, sRGB bytes / 255; -1 is no cascade.
fn cascade_tint(c: i32) -> vec3<f32> {
    switch c {
        case 0: { return vec3<f32>(230.0, 70.0, 70.0) / 255.0; }
        case 1: { return vec3<f32>(70.0, 200.0, 70.0) / 255.0; }
        case 2: { return vec3<f32>(70.0, 110.0, 240.0) / 255.0; }
        case 3: { return vec3<f32>(230.0, 210.0, 60.0) / 255.0; }
        default: { return vec3<f32>(26.0, 26.0, 26.0) / 255.0; }
    }
}

fn lod_tint(l: i32) -> vec3<f32> {
    switch l {
        case -1: { return vec3<f32>(128.0, 128.0, 128.0) / 255.0; }
        case 0: { return vec3<f32>(240.0, 240.0, 240.0) / 255.0; }
        case 1: { return vec3<f32>(70.0, 200.0, 70.0) / 255.0; }
        case 2: { return vec3<f32>(70.0, 110.0, 240.0) / 255.0; }
        case 3: { return vec3<f32>(230.0, 210.0, 60.0) / 255.0; }
        default: { return vec3<f32>(230.0, 70.0, 70.0) / 255.0; }
    }
}

fn mip_colour(level: f32) -> vec3<f32> {
    if (level >= NO_MAP_MIP) {
        return data(vec3<f32>(0.5));
    }
    let l = select(level, 0.0, abs(level) < 0.01);
    if (l < 0.0) {
        return data(vec3<f32>(1.0, 0.0, 1.0));
    }
    return data(heat(l / 8.0));
}

fn output(v: ViewInputs) -> vec3<f32> {
    let m = camera.view.x;
    if (m == VIEW_ALBEDO) {
        return v.albedo;
    } else if (m == VIEW_NORMALS) {
        return data(v.normal * 0.5 + 0.5);
    } else if (m == VIEW_METALLIC) {
        return data(vec3<f32>(v.metallic));
    } else if (m == VIEW_ROUGHNESS) {
        return data(vec3<f32>(v.roughness));
    } else if (m == VIEW_EMISSIVE) {
        return v.emissive;
    } else if (m == VIEW_AMBIENT_OCCLUSION) {
        return data(vec3<f32>(v.occlusion));
    } else if (m == VIEW_LIGHTING_ONLY) {
        return v.direct + v.indirect;
    } else if (m == VIEW_DIRECT_ONLY) {
        return v.direct;
    } else if (m == VIEW_INDIRECT_ONLY) {
        return v.indirect;
    } else if (m == VIEW_INDIRECT_SOURCE) {
        return data(source_tint(v.source) * (0.5 + 0.5 * v.facing));
    } else if (m == VIEW_LIGHT_COUNT) {
        return data(heat(v.lights / LIGHT_COUNT_CAP));
    } else if (m == VIEW_SHADOW_CASCADES) {
        return data(cascade_tint(v.cascade) * (0.5 + 0.5 * v.facing));
    } else if (m == VIEW_LOD_LEVEL) {
        return data(lod_tint(v.lod) * (0.5 + 0.5 * v.facing));
    } else if (m == VIEW_MIP_LEVEL) {
        return mip_colour(v.mip);
    }
    // A mode the table has and this switch lacks: loud magenta.
    return vec3<f32>(1.0, 0.0, 1.0);
}

// An unlit surface: its colour is all it emits, and no light reaches it.
fn unlit(color: vec3<f32>, normal: vec3<f32>, at: vec3<f32>, cascade: i32, mip: f32, lod: i32) -> vec3<f32> {
    let none = vec3<f32>(0.0);
    let facing = saturate(abs(dot(normal, normalize(camera.camera_pos - at))));
    return output(ViewInputs(color, normal, 0.0, 1.0, color, 1.0, none, none, SOURCE_NONE, facing, 0.0, cascade, mip, lod));
}
