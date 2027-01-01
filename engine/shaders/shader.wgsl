#import common::{DecalSurface, cluster_index, local_light_radiance}
#import forward::bindings::{camera, cluster_lights, cluster_ranges, decals, draw, instance_of, lighting, lod_fade_of, local_lights, material, objects, s_decal, s_diffuse, s_emissive, s_metallic, s_normal, s_roughness, s_shadow, shadow_tiles, stands_still, t_ao, t_decal_color, t_decal_data, t_diffuse, t_emissive, t_lightmap_dirs, t_lightmaps, t_metallic, t_normal, t_refl_cube, t_roughness, t_shadow, t_shadow_atlas, t_skybox, vertex_color, vertex_to_world, vertex_to_world_prev}
#import lighting::ssr_surface
#import forward::transparent
#import forward::layers
#import forward::ssr_rays
#import forward::mapping
#import forward::{bake_bits, detail, parallax, specular_aa, view_mode}
#import lighting::environment::{baked_diffuse, environment_brdf}
#import forward::reflection::{environment_reflection, specular_occlusion}
#import forward::lighting::{ambient_occlusion, fold_decals, lamp, lightmap_level, ssil_paged, ssil_realtime, ssil_response, with_bounce, with_ssil_share}
#import forward::sun_shadow::sun_shadow_sides
#import forward::shadowmask::{baked_occlusion, directional_shadows, local_shadows}
#import forward::facing::{facing_normal, facing_tangent, seen_from_behind, toward_viewer}
#import forward::lightmap::indirect_diffuse
#import forward::motion::{DepthPostpassTargets, VelocitySsrTargets, VelocityTargets, motion_texel}
#import forward::{clump_light, cutout, lod_fade}
#import forward::vertex::{PackedVertex, VertexInput, bare, unpacked}
#import forward::surface_vertex::{SurfaceVertex, world_vertex}
#import forward::shadow_caster::{cast_of, caster_color, caster_of, casters, clip_caster, shadow_light, toward_light}

struct VertexOutput {
    @invariant @builtin(position) clip_position: vec4<f32>,
    @location(0) world_position: vec3<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) tex_coords: vec2<f32>,
    @location(3) world_tangent: vec4<f32>,
    @location(4) @interpolate(flat) instance: vec4<u32>,
    @location(5) lightmap_uv: vec2<f32>,
    @location(6) color: vec4<f32>,
    // Under a clump of grass.
    @location(7) ground: vec4<f32>,
};

@vertex fn vs_main(packed: PackedVertex, @builtin(instance_index) instance: u32) -> VertexOutput {
    return forward_vertex(unpacked(packed), instance);
}

// `vs_main`'s position, where nothing clips or moves it.
@vertex fn vs_depth(@location(0) position: vec3<f32>, @builtin(vertex_index) index: u32, @builtin(instance_index) instance: u32) -> @invariant @builtin(position) vec4<f32> {
    let world_pos = vertex_to_world(bare(position, index), instance) * vec4<f32>(position, 1.0);
    return camera.view_proj * vec4<f32>(world_pos.xyz, world_pos.w);
}

fn forward_vertex(model: VertexInput, instance: u32) -> VertexOutput {
    var out: VertexOutput;
    let to_world = vertex_to_world(model, instance);
    let world_pos = to_world * vec4<f32>(model.position, 1.0);
    let moved = surface_vertex(world_vertex(model, to_world, world_pos), camera.time, toward_viewer(to_world[3].xyz));

    out.world_position = moved.position;
    let drawn = instance_of(instance);
    let lit = clump_light::at(model, instance, moved.normal, lod_fade_of(drawn.motion));
    out.world_normal = lit.normal;
    out.tex_coords = model.tex_coords;
    out.world_tangent = vec4<f32>(moved.tangent, model.tangent.w);
    // `w` as transformed and `@invariant`: every pass reproduces the prepass depth bit for bit,
    // which primed passes test nearer-or-equal (`render::gpu::depth`).
    out.clip_position = camera.view_proj * vec4<f32>(moved.position, world_pos.w);
    out.instance = vec4<u32>(drawn.object, drawn.reflection_probe, drawn.proxy_volume, lit.fade);
    let st = objects[drawn.object].lightmap_st;
    out.lightmap_uv = view_mode::lightmap_uv(lit.lightmap_uv * st.xy + st.zw, lit.lightmap_uv);
    out.color = vertex_color(model.color);
    out.ground = lit.ground;
    return out;
}

fn surface_vertex(v: SurfaceVertex, time: f32, toward: vec3<f32>) -> SurfaceVertex {
    return v;
}

fn prepass_clip(in: VertexOutput) {
    cutout::clip(in.tex_coords, in.world_position, in.world_normal, in.color.a);
    fade_clip(in);
}

fn fade_clip(in: VertexOutput) {
    lod_fade::clip(in.instance.w, in.clip_position.xy, camera.lod.y);
}

@fragment
fn fs_prepass(in: VertexOutput) {
    prepass_clip(in);
}

@fragment fn fs_overdraw(in: VertexOutput) -> @location(0) f32 { prepass_clip(in); return 1.0; }

// Fills only what a clip reads; the tangent stays zero.
@vertex
fn vs_shadow(packed: PackedVertex, @builtin(instance_index) instance: u32) -> VertexOutput {
    let model = unpacked(packed);
    let casting = cast_of(model, instance);
    let world = casting.to_world * vec4<f32>(model.position, 1.0);
    let moved = surface_vertex(world_vertex(model, casting.to_world, world), camera.time, toward_light(casting.to_world[3].xyz));
    var out: VertexOutput;
    out.clip_position = shadow_light.light_space * vec4<f32>(moved.position, world.w);
    out.world_position = moved.position;
    out.world_normal = moved.normal;
    out.tex_coords = model.tex_coords;
    out.instance = vec4<u32>(caster_of(instance), 0u, 0u, casting.fade);
    out.color = caster_color(casters[out.instance.x], model.color);
    return out;
}

@vertex fn vs_shadow_depth(@location(0) position: vec3<f32>, @builtin(vertex_index) index: u32, @builtin(instance_index) instance: u32) -> @builtin(position) vec4<f32> {
    return shadow_light.light_space * (cast_of(bare(position, index), instance).to_world * vec4<f32>(position, 1.0));
}

fn shadow_clip(in: VertexOutput) {
    clip_caster(casters[in.instance.x], in.tex_coords, in.world_position, in.world_normal, in.color.a);
    lod_fade::clip(in.instance.w, in.clip_position.xy, 0.0);
}

@fragment
fn fs_shadow(in: VertexOutput) {
    shadow_clip(in);
}

@fragment
fn fs_gizmo(in: VertexOutput) -> @location(0) vec4<f32> {
    return material().color_tint;
}

@vertex fn vs_gizmo(@location(0) position: vec3<f32>, @location(1) color: vec4<f32>, @builtin(instance_index) instance: u32) -> VertexOutput {
    var out = forward_vertex(bare(position, 0u), instance);
    out.world_tangent = color;
    return out;
}

@fragment fn fs_gizmo_vertex(in: VertexOutput) -> @location(0) vec4<f32> {
    return material().color_tint * in.world_tangent;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    return shaded(in);
}

fn shaded(in: VertexOutput) -> vec4<f32> { return transparent::with_bent(solid(in)); }

fn solid(in: VertexOutput) -> vec4<f32> {
    let color = transparent::finite_hdr(surface_color(in));
    fade_clip(in);
    return color;
}

// What the `_ssil` entries write; the others read no `ssil_*`, so they compile without it.
fn shaded_for_ssil(in: VertexOutput) -> vec4<f32> {
    let color = with_ssil_share(transparent::finite_hdr(surface_color(in)), in.clip_position.xy);
    fade_clip(in);
    return color;
}

@fragment fn fs_main_ssil(in: VertexOutput) -> @location(0) vec4<f32> { return shaded_for_ssil(in); }

@fragment
fn fs_transparent(in: VertexOutput) -> transparent::ReactiveTargets {
    return transparent::reactive_targets(shaded(in), stands_still(in.instance.z), in.instance.w);
}

struct VelocityVertex {
    @invariant @builtin(position) clip_position: vec4<f32>,
    @location(0) world_position: vec3<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) tex_coords: vec2<f32>,
    @location(3) world_tangent: vec4<f32>,
    @location(4) @interpolate(flat) instance: vec4<u32>,
    @location(5) lightmap_uv: vec2<f32>,
    @location(6) clip_now: vec4<f32>,
    @location(7) clip_prev: vec4<f32>,
    @location(8) color: vec4<f32>,
    @location(9) ground: vec4<f32>,
};

@vertex fn vs_velocity(packed: PackedVertex, @builtin(instance_index) instance: u32) -> VelocityVertex {
    let model = unpacked(packed);
    let v = forward_vertex(model, instance);
    let prev_to_world = vertex_to_world_prev(model, instance);
    let prev_world = prev_to_world * vec4<f32>(model.position, 1.0);
    let prev = surface_vertex(world_vertex(model, prev_to_world, prev_world), camera.stack.y, toward_viewer(prev_to_world[3].xyz));
    return VelocityVertex(
        v.clip_position, v.world_position, v.world_normal, v.tex_coords,
        v.world_tangent, v.instance, v.lightmap_uv,
        v.clip_position, camera.prev_view_proj * vec4<f32>(prev.position, prev_world.w), v.color, v.ground,
    );
}

@fragment fn fs_velocity(in: VelocityVertex) -> VelocityTargets {
    return VelocityTargets(solid(still_part(in)), velocity_texel(in));
}

@fragment fn fs_velocity_ssil(in: VelocityVertex) -> VelocityTargets {
    return VelocityTargets(shaded_for_ssil(still_part(in)), velocity_texel(in));
}

fn still_part(in: VelocityVertex) -> VertexOutput {
    return VertexOutput(
        in.clip_position, in.world_position, in.world_normal, in.tex_coords,
        in.world_tangent, in.instance, in.lightmap_uv, in.color, in.ground,
    );
}

fn velocity_texel(in: VelocityVertex) -> vec4<f32> {
    return motion_texel(in.clip_now, in.clip_prev, in.world_position);
}

// HDRP's Transparent Depth Postpass: after the translucents, a surface that asks writes its
// depth and velocity, so depth of field and motion blur see it.
@fragment
fn fs_depth_postpass(in: VelocityVertex) -> DepthPostpassTargets {
    lod_fade::clip(in.instance.w, in.clip_position.xy, camera.lod.y);
    return DepthPostpassTargets(velocity_texel(in));
}

var<private> ssr_texels: ssr_surface::SsrTexels;

@fragment
fn fs_velocity_ssr(in: VelocityVertex) -> VelocitySsrTargets {
    return with_ssr(VelocityTargets(solid(still_part(in)), velocity_texel(in)));
}

@fragment fn fs_velocity_ssr_ssil(in: VelocityVertex) -> VelocitySsrTargets {
    return with_ssr(VelocityTargets(shaded_for_ssil(still_part(in)), velocity_texel(in)));
}

fn with_ssr(t: VelocityTargets) -> VelocitySsrTargets {
    return VelocitySsrTargets(t.color, t.velocity, ssr_texels.weight, ssr_texels.applied);
}

// The translucents' prepass: the surface a reflected or a bent ray leaves.
@fragment
fn fs_ssr_transparent(in: VertexOutput) -> @location(0) vec4<f32> {
    let v = surface_in(in);
    let b = layers::base(v);
    let l = layers::lit(v, b);
    var N = l.surface.normal;
    if (material().transmission.w > 0.0) {
        N = faceForward(N, -l.V, N);
    }
    fade_clip(in);
    return ssr_rays::surface_texel(in.world_position, N, b.geometric, l.surface.roughness);
}

fn surface_in(in: VertexOutput) -> layers::VertexIn {
    return layers::VertexIn(in.world_position, in.world_normal, in.tex_coords, in.world_tangent, in.lightmap_uv, in.color, in.ground, in.instance.x);
}

fn surface_color(in: VertexOutput) -> vec4<f32> {
    let m = material();
    let b = layers::base(surface_in(in));
    var base_color = b.base_color;
    let geometric = b.geometric;
    let lightmap_lod = b.lightmap_lod;
    let maps = b.maps;
    if (m.is_lit == 0u) {
        if (view_mode::debug_view()) {
            return transparent::debug_composite(view_mode::unlit(base_color.rgb, geometric, in.world_position, maps, in.instance.xyz, in.lightmap_uv), base_color.a, false, vec3<f32>(0.0), in.world_position, geometric, in.clip_position.xy, in.instance.y);
        }
        return vec4<f32>(transparent::fogged(base_color.rgb, in.world_position), base_color.a);
    }
    let l = layers::lit(surface_in(in), b);
    var specular_kernel = l.specular_kernel;
    let V = l.V;
    var surface = l.surface;
    var N = surface.normal;
    let white = view_mode::lights_white();
    var albedo = select(surface.albedo, vec3<f32>(1.0), white);
    if (m.blend_mode == 3u) {
        albedo = mix(vec3<f32>(1.0), albedo, base_color.a);
    }
    // Preserve specular (URP's `_ALPHAPREMULTIPLY_ON`): only the diffuse takes alpha here, and
    // the blend is premultiplied, so highlights and reflections keep full strength.
    let diffuse_albedo = albedo * select(1.0, base_color.a, m.premultiply_diffuse == 1u);
    let transmission = select(m.transmission, vec4<f32>(0.0), draw.clumps == 1u);
    let translucent = transmission.w > 0.0;
    if (translucent) {
        N = faceForward(N, -V, N);
    }
    let metallic = select(surface.metallic, 0.0, white);
    // Only highlights take the widened roughness; the environment BRDF's weight, opacity and
    // transparent SSR's fade read `surface.roughness`.
    let roughness = specular_aa::widen(surface.roughness, specular_kernel);

    // A dielectric's F0 comes from its ior and `KHR_materials_specular`, computed once on the
    // CPU (`MaterialAsset::dielectric_f0`).
    let dielectric = mapping::dielectric_reflectance(maps);
    let F0 = mix(dielectric.rgb, albedo, metallic);
    // Written as `reflectivity` is below, not `mix`: at the default F90 of 1 it is exactly 1
    // for any `metallic`.
    let F90 = dielectric.w + (1.0 - dielectric.w) * metallic;
    let dielectric_reflectivity = max(dielectric.r, max(dielectric.g, dielectric.b));

    let lightmap_page = objects[in.instance.x].lightmap_page;
    // E / π, whichever source lights it (`probe_irradiance` alone returns E).
    let indirect = indirect_diffuse(in.clip_position.xy, in.world_position, in.lightmap_uv, in.instance.xyz, lightmap_lod, b.behind, translucent, N, geometric, V, F0, F90, roughness);
    let ambient_irradiance = indirect.light.irradiance;
    let ao = min(ambient_occlusion(in.clip_position.xy), mapping::occlusion(maps)) * surface.occlusion;
    // The diffuse share is URP's `albedo * oneMinusReflectivity`: what the environment
    // reflection takes, a dielectric's reflectivity, is not diffused too.
    let diffuse_share = (1.0 - dielectric_reflectivity) * (1.0 - metallic);
    var lighting_color = with_bounce(ambient_irradiance, in.clip_position.xy, lightmap_page > 0u) * diffuse_albedo * diffuse_share * ao;
    lighting_color += indirect.light.specular * specular_occlusion(saturate(abs(dot(N, V))), ao, roughness);
    let indirect_light = lighting_color;

    let skip_baked = lightmap_page > 0u;

    let baked_shadow = baked_occlusion(in.lightmap_uv, lightmap_page, lightmap_lod, in.instance.x);
    var sun_sides = array<vec2<f32>, 2>(vec2<f32>(1.0), vec2<f32>(1.0));
    if (m.receive_shadows == 1u) {
        sun_sides = sun_shadow_sides(in.world_position, N, translucent);
    }
    for (var i = 0u; i < lighting.num_dir_lights; i = i + 1u) {
        let sun = lighting.dir_lights[i];
        if (skip_baked && sun.baked > 0.5) {
            continue;
        }
        let L = normalize(-sun.direction);
        let radiance = sun.color * sun.intensity;
        let shadowed = directional_shadows(i, sun_sides[0], sun_sides[1], sun.mask_channel, baked_shadow);
        lighting_color += lamp(N, V, L, radiance * shadowed.x, radiance * shadowed.y, F0, F90, metallic, roughness, diffuse_albedo, transmission, sun.bounce_baked);
    }

    let range = cluster_ranges[l.cluster];
    for (var i = 0u; i < range.y; i = i + 1u) {
        let light = local_lights[cluster_lights[range.x + i]];
        if (skip_baked && light.baked > 0.5) {
            continue;
        }
        let radiance = local_light_radiance(light, in.world_position, 0.0);
        if (all(radiance == vec3<f32>(0.0))) {
            continue;
        }
        let lit = local_shadows(light, in.world_position, N, m.receive_shadows == 1u, translucent, baked_shadow);
        let L = normalize(light.position - in.world_position);
        lighting_color += lamp(N, V, L, radiance * lit.x, radiance * lit.y, F0, F90, metallic, roughness, diffuse_albedo, transmission, light.bounce_baked);
    }

    let direct = lighting_color - indirect_light;
    let R = reflect(-V, N);
    let env_brdf = environment_brdf(F0, F90, dielectric_reflectivity, metallic, surface.roughness, N, V);
    let reflection_weight = env_brdf * specular_occlusion(saturate(abs(dot(N, V))), ao, roughness);
    let reflection = transparent::reflect_ssr(environment_reflection(in.world_position, R, N, roughness, in.instance.y, baked_diffuse(indirect.baked, lightmap_page > 0u || objects[in.instance.x].use_sh == 1u)) * reflection_weight, reflection_weight, in.world_position, N, R, surface.roughness, in.clip_position.xy);
    lighting_color += reflection;
    let surface_fog = transparent::surface_fog(in.world_position);
    ssr_texels = ssr_surface::encode(N, roughness, reflection, reflection_weight, surface_fog);
    if (material().receive_ssr == 0u) {
        ssr_texels = ssr_surface::scale(ssr_texels, vec3<f32>(0.0));
    }

    var emissive = m.emissive.rgb;
    if (m.use_emissive_map == 1u) {
        emissive *= mapping::sample(t_emissive, s_emissive, maps).rgb;
    }
    if (view_mode::debug_view()) {
        let value = view_mode::lit(surface, N, V, emissive, ao, direct, indirect_light + reflection, indirect.source, range.y, in.world_position, maps, in.instance.xyz, in.lightmap_uv);
        return transparent::debug_composite(value, base_color.a, white, env_brdf, in.world_position, N, in.clip_position.xy, in.instance.y);
    }
    lighting_color += emissive;
    ssil_realtime += emissive * f32(lightmap_page == 0u && !bake_bits::in_bake_flag(objects[in.instance.x].in_bake));
    ssil_realtime *= (1.0 - surface_fog);
    ssil_response = diffuse_albedo * diffuse_share * ao * (1.0 - surface_fog);
    ssil_paged = f32(lightmap_page > 0u);

    return transparent::composite(lighting_color, base_color.a, env_brdf, in.world_position, N, in.clip_position.xy, in.instance.y);
}
