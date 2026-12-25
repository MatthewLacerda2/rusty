// What every debug view mode (`forward/view_modes/`) reads: one `ViewInputs` per pixel,
// gathered once by `forward::view_mode`, and the helpers more than one mode shares.

#define_import_path forward::view_inputs

#import color::srgb::decode_srgb

// `MipLevel`'s level with no base colour map.
const NO_MAP_MIP: f32 = 1000.0;

// Where a surface's indirect diffuse comes from, `IndirectSource`'s tints.
const SOURCE_NONE: u32 = 0u;
const SOURCE_LIGHTMAP: u32 = 1u;
const SOURCE_PROBE: u32 = 2u;
const SOURCE_PROXY_VOLUME: u32 = 3u;
const SOURCE_FLAT_AMBIENT: u32 = 4u;
const SOURCE_SURFACE_CACHE: u32 = 5u;

// A new input is a field here and its value in `forward::view_mode`'s `lit` and `unlit`.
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
    // |N·V|, shading the flat tints so shapes read.
    facing: f32,
    // Local lights the pixel's cluster lists, for `LightCount`.
    lights: f32,
    // The sun's cascade, -1 for none, for `ShadowCascades`.
    cascade: i32,
    // `MipLevel`; `NO_MAP_MIP` with no map.
    mip: f32,
    // `LodLevel`'s level, -1 none.
    lod: i32,
    // `LightmapDensity`: the raw lightmap UV (xy), the edge in texels the next bake gives the
    // mesh (z, 0 for none), and 1 when the packer held that edge at the page's cap (w).
    density: vec4<f32>,
};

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

// A flat tint shaded by facing, so shapes read, as a data channel.
fn tint_by_facing(tint: vec3<f32>, v: ViewInputs) -> vec3<f32> {
    return data(tint * (0.5 + 0.5 * v.facing));
}
