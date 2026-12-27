
#define_import_path forward::lighting

#import common::{DecalSurface, PI, apply_decal}
#import lighting::ambient::ambient_radiance
#import lighting::sh::sh_basis
#import lighting::ssil_alpha
#import forward::proxy_volume::proxy_irradiance
#import forward::transparent
#import forward::bindings::{camera, cluster_lights, cluster_ranges, decals, lighting, objects, s_decal, t_ao, t_decal_color, t_decal_data, t_lightmaps, t_opaque, t_ssr_rays}

// Derivatives are taken here, before the cluster's own loop, so the walk may diverge
// per pixel.
fn fold_decals(s: DecalSurface, cluster: u32, world: vec3<f32>, facing: vec3<f32>) -> DecalSurface {
    let footprint = exp2(camera.lod.x);
    let dx = dpdx(world) * footprint;
    let dy = dpdy(world) * footprint;
    let dims = camera.clusters.dims;
    let range = cluster_ranges[dims.x * dims.y * dims.z + cluster];
    var out = s;
    for (var i = 0u; i < range.y; i = i + 1u) {
        let d = decals[cluster_lights[range.x + i]];
        out = apply_decal(out, d, world, facing, dx, dy, t_decal_color, t_decal_data, s_decal);
    }
    return out;
}

fn ambient_occlusion(frag: vec2<f32>) -> f32 {
    let last = textureDimensions(t_ao) - vec2<u32>(1u);
    return textureLoad(t_ao, min(vec2<u32>(frag), last), 0).r;
}

// A cached pixel drops light gathered `whole`.
fn fitting(whole: f32, cached: f32, paged: bool) -> f32 {
    if (paged) {
        return whole / max(whole * whole, 0.0625);
    }
    return 1.0 - smoothstep(0.1, 0.35, whole + cached - 1.0);
}

// SSIL's, E / π.
fn indirect_bounce(frag: vec2<f32>, paged: bool) -> vec3<f32> {
    if (camera.ssil.x <= 0.5) {
        return vec3<f32>(0.0);
    }
    let last = textureDimensions(t_opaque) - vec2<u32>(1u);
    let bounce = textureLoad(t_opaque, min(vec2<u32>(frag), last), 0);
    if (camera.ssil.y <= 0.5) {
        return bounce.rgb;
    }
    return bounce.rgb * fitting(bounce.a, cached_light(frag).a, paged);
}

fn with_bounce(indirect: vec3<f32>, frag: vec2<f32>, paged: bool) -> vec3<f32> {
    return max(indirect + indirect_bounce(frag, paged), vec3<f32>(0.0));
}

// The surface cache's: rgb E / π times a, its share.
fn cached_light(frag: vec2<f32>) -> vec4<f32> {
    if (camera.ssil.y <= 0.5) {
        return vec4<f32>(0.0);
    }
    let last = textureDimensions(t_ssr_rays) - vec2<u32>(1u);
    return textureLoad(t_ssr_rays, min(vec2<u32>(frag), last), 0, 0);
}

// 2 at most: no light from behind. Both normals go to the side seen if `translucent`.
fn cached_rebalance(frag: vec2<f32>, turned: vec3<f32>, geometric: vec3<f32>, V: vec3<f32>, translucent: bool) -> f32 {
    if (camera.ssil.y <= 0.5) {
        return 1.0;
    }
    var N = turned;
    var Ng = geometric;
    if (translucent) {
        Ng = faceForward(Ng, -V, Ng);
        N = faceForward(N, -Ng, N);
    }
    if (all(N == Ng)) {
        return 1.0;
    }
    let last = textureDimensions(t_ssr_rays) - vec2<u32>(1u);
    let toward = textureLoad(t_ssr_rays, min(vec2<u32>(frag), last), 1, 0).xyz;
    return lightmap_direction_rebalance(toward - Ng * min(dot(toward, Ng), 0.0), N, Ng);
}

// Realtime diffuse light and glow, never a specular lobe: an HDR highlight drew bright squares.
var<private> ssil_realtime: vec3<f32>;
// The share of the light reaching the surface that it passes on: its indirect diffuse's factor,
// dimmed by the fog. Stays zero where unlit.
var<private> ssil_response: vec3<f32>;
// 1 with a lightmap.
var<private> ssil_paged: f32;

fn lamp(N: vec3<f32>, V: vec3<f32>, L: vec3<f32>, front: vec3<f32>, back: vec3<f32>, F0: vec3<f32>, F90: f32, metallic: f32, roughness: f32, albedo: vec3<f32>, transmission: vec4<f32>, bounce_baked: f32) -> vec3<f32> {
    let lobes = calculate_pbr(N, V, L, front, F0, F90, metallic, roughness, albedo);
    var c = lobes.diffuse + lobes.specular;
    var passed = lobes.diffuse;
    if (transmission.w > 0.0) {
        let through = transparent::transmitted(N, L, back, albedo, transmission.rgb);
        c += through;
        passed += through;
    }
    ssil_realtime += passed * (1.0 - bounce_baked);
    return c;
}

// By the brightest channel, so a coloured light keeps its weight; 0 for a black pixel.
fn realtime_share(lit: vec3<f32>, realtime: vec3<f32>) -> f32 {
    let whole = max(lit.r, max(lit.g, lit.b));
    let part = max(realtime.r, max(realtime.g, realtime.b));
    return select(0.0, saturate(part / whole), whole > 0.0);
}

// The realtime share in alpha for SSIL's source, packed with the response past one bounce. Only
// the `_ssil` entries call it: a flag here would hold `ssil_*` to the end of every opaque pixel.
fn with_ssil_share(c: vec4<f32>, frag: vec2<f32>) -> vec4<f32> {
    let share = realtime_share(c.rgb, ssil_realtime);
    let beside = camera.ssil.y > 0.5;
    if (camera.ssil.z <= 0.5) {
        return vec4<f32>(c.rgb, select(share, ssil_alpha::pack_share(share, ssil_paged), beside));
    }
    return vec4<f32>(c.rgb, ssil_alpha::pack(ssil_alpha::Bounced(share, ssil_response, ssil_paged), beside, frag));
}

// Call before any per-pixel branch (derivatives); the sample then reads with
// `textureSampleLevel`.
fn lightmap_level(uv: vec2<f32>) -> f32 {
    let edge = f32(textureDimensions(t_lightmaps).x);
    let levels = f32(textureNumLevels(t_lightmaps));
    let dx = dpdx(uv) * edge;
    let dy = dpdy(uv) * edge;
    let footprint = max(dot(dx, dx), dot(dy, dy));
    return clamp(0.5 * log2(max(footprint, 1e-8)), 0.0, levels - 1.0);
}

// Unity's half-Lambert rebalance.
fn lightmap_direction_rebalance(dir: vec3<f32>, N: vec3<f32>, Ng: vec3<f32>) -> f32 {
    let shaded = dot(N, dir) * 0.5 + 0.5;
    let baked = dot(Ng, dir) * 0.5 + 0.5;
    // Bytes round: the decoded vector can be a hair over 1.
    return max(shaded, 0.0) / max(baked, 1e-3);
}

// Mirrors `scene::lighting::page::encode::decode_direction`: 128 + 127x per component.
fn decode_lightmap_direction(texel: vec4<f32>) -> vec4<f32> {
    return vec4<f32>((texel.xyz * 255.0 - 128.0) / 127.0, texel.a);
}

fn DistributionGGX(N: vec3<f32>, H: vec3<f32>, roughness: f32) -> f32 {
    let a = roughness * roughness;
    let a2 = a * a;
    let NdotH = max(dot(N, H), 0.0);
    let NdotH2 = NdotH * NdotH;

    let nom   = a2;
    let denom = (NdotH2 * (a2 - 1.0) + 1.0);
    return nom / (PI * denom * denom);
}

fn GeometrySchlickGGX(NdotV: f32, roughness: f32) -> f32 {
    let r = (roughness + 1.0);
    let k = (r * r) / 8.0;

    let nom   = NdotV;
    let denom = NdotV * (1.0 - k) + k;

    return nom / denom;
}

fn GeometrySmith(N: vec3<f32>, V: vec3<f32>, L: vec3<f32>, roughness: f32) -> f32 {
    let NdotV = max(dot(N, V), 0.0);
    let NdotL = max(dot(N, L), 0.0);
    let ggx2 = GeometrySchlickGGX(NdotV, roughness);
    let ggx1 = GeometrySchlickGGX(NdotL, roughness);

    return ggx2 * ggx1;
}

fn FresnelSchlick(cosTheta: f32, F0: vec3<f32>, F90: f32) -> vec3<f32> {
    return F0 + (F90 - F0) * pow(clamp(1.0 - cosTheta, 0.0, 1.0), 5.0);
}

fn ggx_specular(N: vec3<f32>, V: vec3<f32>, L: vec3<f32>, H: vec3<f32>, F: vec3<f32>, roughness: f32) -> vec3<f32> {
    let NdotL = max(dot(N, L), 0.0);
    let NdotV = max(dot(N, V), 0.0);
    let D = DistributionGGX(N, H, roughness);
    let G = GeometrySmith(N, V, L, roughness);
    let numerator = D * G * F;
    let denominator = 4.0 * NdotV * NdotL + 0.0001;
    return numerator / denominator;
}

fn specular_response(N: vec3<f32>, V: vec3<f32>, L: vec3<f32>, radiance: vec3<f32>, F0: vec3<f32>, F90: f32, roughness: f32) -> vec3<f32> {
    let H = normalize(L + V);
    let F = FresnelSchlick(max(dot(H, V), 0.0), F0, F90);
    return ggx_specular(N, V, L, H, F, roughness) * radiance * max(dot(N, L), 0.0);
}

// The bakes share this model (`DiffuseModel::response`): change both together.
fn diffuse_response(NdotL_raw: f32) -> f32 {
    let wrap = clamp(NdotL_raw * 0.5 + 0.5, 0.0, 1.0);
    return select(max(NdotL_raw, 0.0), wrap * wrap, lighting.diffuse_wrap > 0.5);
}

struct Lobes {
    diffuse: vec3<f32>,
    specular: vec3<f32>,
};

fn calculate_pbr(
    N: vec3<f32>, 
    V: vec3<f32>, 
    L: vec3<f32>, 
    radiance: vec3<f32>, 
    F0: vec3<f32>, 
    F90: f32, 
    metallic: f32, 
    roughness: f32, 
    albedo: vec3<f32>
) -> Lobes {
    let H = normalize(L + V);
    let NdotL = max(dot(N, L), 0.0);
    let F = FresnelSchlick(max(dot(H, V), 0.0), F0, F90);

    let kS = F;
    var kD = vec3<f32>(1.0) - kS;
    kD *= 1.0 - metallic;

    let specular = ggx_specular(N, V, L, H, F, roughness);
    let diffuse = kD * albedo / PI;

    return Lobes(diffuse * radiance * diffuse_response(dot(N, L)), specular * radiance * NdotL);
}

// Mirrors `Sh9::eval`'s band factors (π, 2π/3, π/4), so the GPU and headless path agree.
fn eval_sh(N: vec3<f32>, object: u32) -> vec3<f32> {
    let b = sh_basis(N);
    let a0 = PI;
    let a1 = 2.0 * PI / 3.0;
    let a2 = PI / 4.0;
    var lobe: array<f32, 9>;
    lobe[0] = a0;
    lobe[1] = a1; lobe[2] = a1; lobe[3] = a1;
    lobe[4] = a2; lobe[5] = a2; lobe[6] = a2; lobe[7] = a2; lobe[8] = a2;
    var out = vec3<f32>(0.0);
    for (var i = 0u; i < 9u; i = i + 1u) {
        out += objects[object].sh[i].xyz * b[i] * lobe[i];
    }
    return max(out, vec3<f32>(0.0));
}

fn probe_irradiance(world_pos: vec3<f32>, N: vec3<f32>, instance: vec3<u32>) -> vec3<f32> {
    let proxy = proxy_irradiance(world_pos, N, instance.z);
    return select(eval_sh(N, instance.x), proxy.rgb, proxy.w > 0.5);
}

fn flat_ambient(N: vec3<f32>) -> vec3<f32> {
    return ambient_radiance(lighting.ambient, N);
}
