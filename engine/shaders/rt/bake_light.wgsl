#define_import_path rt::bake_light

// A lightmap bake's lights on the GPU: `lighting::lightmap::lights`' shapes and
// `trace::direct::arrival`'s falloff, mirrored from `rays::bake::tracer::lamps::Lamp`.

#import lighting::falloff::{light_falloff, light_window, spot_cone, FALLOFF_EPSILON_SQ}

const LAMP_DIRECTIONAL: u32 = 0u;
const LAMP_POINT: u32 = 1u;
const LAMP_SPOT: u32 = 2u;
const LAMP_AREA: u32 = 3u;
// `Lamp::flags`: a `Baked` light, or a `Mixed` one that fell back for want of a mask channel.
const LAMP_BAKES_DIRECT: u32 = 1u;
const LAMP_NO_MASK: u32 = 0xffffffffu;
// `area::EMIT_OFFSET`.
const LAMP_EMIT_OFFSET: f32 = 1e-3;
const LAMP_FAR: f32 = 3.40282347e38;

// `position` is an Area light's centre and `direction` its `forward`; `right` and `up` its
// sides, scaled by its size.
struct BakeLamp {
    kind: u32,
    flags: u32,
    mask: u32,
    pad: u32,
    radiance: vec3<f32>,
    range: f32,
    position: vec3<f32>,
    cos_inner: f32,
    direction: vec3<f32>,
    cos_outer: f32,
    right: vec3<f32>,
    pad_a: f32,
    up: vec3<f32>,
    pad_b: f32,
};

// `ok` false where the light sends nothing; `d` from the receiver to the light.
struct Arrived {
    ok: bool,
    to: vec3<f32>,
    d: f32,
    lit: vec3<f32>,
};

const NOTHING: Arrived = Arrived(false, vec3<f32>(0.0), 0.0, vec3<f32>(0.0));

fn bake_luminance(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

// `DiffuseModel::response`.
fn bake_response(cos: f32, half_lambert: bool) -> f32 {
    let w = clamp(cos * 0.5 + 0.5, 0.0, 1.0);
    return select(max(cos, 0.0), w * w, half_lambert);
}

// `AreaShape::reaches`.
fn lamp_reaches(lamp: BakeLamp, receiver: vec3<f32>) -> bool {
    return distance(receiver, lamp.position) < lamp.range
        && dot(receiver - lamp.position, lamp.direction) > 0.0;
}

fn lamp_area_point(lamp: BakeLamp, u: vec2<f32>) -> vec3<f32> {
    return lamp.position + lamp.right * (u.x - 0.5) + lamp.up * (u.y - 0.5);
}

// `AreaShape::arrival`, its scale folded into the radiance.
fn lamp_area(lamp: BakeLamp, receiver: vec3<f32>, u: vec2<f32>) -> Arrived {
    let window = light_window(distance(receiver, lamp.position), lamp.range);
    if window <= 0.0 {
        return NOTHING;
    }
    let offset = lamp_area_point(lamp, u) + lamp.direction * LAMP_EMIT_OFFSET - receiver;
    let d = length(offset);
    if d <= 0.0 {
        return NOTHING;
    }
    let dir = offset / d;
    let cos_emit = -dot(dir, lamp.direction);
    let area = length(lamp.right) * length(lamp.up);
    let scale = cos_emit * area * window / max(d * d, FALLOFF_EPSILON_SQ);
    if scale <= 0.0 {
        return NOTHING;
    }
    return Arrived(true, dir, d, lamp.radiance * scale);
}

// `trace::direct::arrival`: what reaches `point` from the light's point at `u` (an Area
// light's), before the surface's response.
fn lamp_arrival(lamp: BakeLamp, point: vec3<f32>, u: vec2<f32>) -> Arrived {
    if lamp.kind == LAMP_AREA {
        return lamp_area(lamp, point, u);
    }
    if lamp.kind == LAMP_DIRECTIONAL {
        return Arrived(true, -lamp.direction, LAMP_FAR, lamp.radiance);
    }
    let offset = lamp.position - point;
    let d = length(offset);
    if !(d <= lamp.range && d > 0.0) {
        return NOTHING;
    }
    let dir = offset / d;
    var scale = light_falloff(d, lamp.range);
    if lamp.kind == LAMP_SPOT {
        let theta = dot(dir, -lamp.direction);
        if theta <= lamp.cos_outer {
            return NOTHING;
        }
        scale *= spot_cone(theta, lamp.cos_inner, lamp.cos_outer);
    }
    return Arrived(true, dir, d, lamp.radiance * scale);
}

// `Tracer::received`: the arrival times the surface's response and `weight`.
fn lamp_received(
    lamp: BakeLamp,
    point: vec3<f32>,
    normal: vec3<f32>,
    u: vec2<f32>,
    weight: f32,
    half_lambert: bool,
) -> Arrived {
    var a = lamp_arrival(lamp, point, u);
    if a.ok {
        a.lit *= bake_response(dot(normal, a.to), half_lambert) * weight;
    }
    return a;
}

// `trace::direct::casts`.
fn lamp_casts(a: Arrived) -> bool {
    return a.ok && max(max(a.lit.x, a.lit.y), a.lit.z) > 0.0;
}
