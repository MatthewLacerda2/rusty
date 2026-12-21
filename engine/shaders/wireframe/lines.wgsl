// The wireframe's lines (`passes::wireframe`): a pixel whose triangle (`ids.wgsl`) sorts after a
// neighbour's is on a line, so every line is one pixel wide wherever its
// triangles are, at any distance and on a grazing face, and a triangle hidden behind another
// has none. Everything else is discarded, leaving the image under it.

#import fullscreen

@group(0) @binding(0)
var t_ids: texture_2d<u32>;

@vertex
fn vs_fullscreen(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return fullscreen::triangle(i);
}

// Whether `a` sorts before `b`: one ID per pair of unequal neighbours is the later one, so a
// line is one pixel wide, a diagonal included.
fn before(a: vec2<u32>, b: vec2<u32>) -> bool {
    return a.x < b.x || (a.x == b.x && a.y < b.y);
}

fn on_line(px: vec2<i32>) -> bool {
    let dims = vec2<i32>(textureDimensions(t_ids));
    let here = textureLoad(t_ids, px, 0).rg;
    var line = false;
    for (var k = 0; k < 4; k++) {
        let step = vec2<i32>(select(0, 1, k == 0) - select(0, 1, k == 1), select(0, 1, k == 2) - select(0, 1, k == 3));
        let at = px + step;
        if (all(at >= vec2<i32>(0)) && all(at < dims)) {
            line = line || before(textureLoad(t_ids, at, 0).rg, here);
        }
    }
    return line;
}

// Lines on black: white.
@fragment
fn fs_alone(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    if (!on_line(vec2<i32>(at.xy))) {
        discard;
    }
    return vec4<f32>(0.9, 0.9, 0.9, 1.0);
}

// Lines over the shaded image: a hot pink that reads on a light surface and a dark one.
@fragment
fn fs_over(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    if (!on_line(vec2<i32>(at.xy))) {
        discard;
    }
    return vec4<f32>(1.0, 0.1, 0.7, 1.0);
}
