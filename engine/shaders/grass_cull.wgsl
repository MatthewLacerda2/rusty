// Culls grass clump by clump, run once per camera by `render::grass::cull` after the occlusion
// stage: a workgroup a cell keeps the clumps that still stand at their distance, are in view and,
// where that stage built a pyramid, are not hidden by it, and writes the cell's indirect draw.
// What it keeps goes nearest first, in four steps across the cell, so nearer blades hide farther
// ones before they are shaded.

#import forward::grass
#import hiz::hidden::{hidden, Eye}
#import hiz::scan::{flat, scan, CHUNK, PER_LANE}

struct Params {
    view_proj: mat4x4<f32>,
    // Of the view, pointing in.
    planes: array<vec4<f32>, 6>,
    eye: vec3<f32>,
    cells: u32,
    // The depth target's, in pixels.
    size: vec2<f32>,
    // 0 where no pyramid was built this frame.
    levels: u32,
    _pad: u32,
};

struct Field {
    origin: vec3<f32>,
    // How far the clump mesh reaches from its foot, sideways whatever its turn.
    side: f32,
    thin: vec4<f32>,
    low: f32,
    high: f32,
    // Metres it sways, per metre it stands.
    lean: f32,
    // What may drop it besides its distance: 0 nothing, as a shader may move it past those bounds;
    // 1 the view; 2 the pyramid too.
    judged: u32,
};

struct Cell {
    first: u32,
    count: u32,
    // Where in `kept` its run starts.
    into: u32,
    field: u32,
    index_count: u32,
    first_index: u32,
    // The distances its steps run between.
    near: f32,
    far: f32,
};

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var<storage, read> fields: array<Field>;
@group(0) @binding(2) var<storage, read> cells: array<Cell>;
// A clump is two words of four, `grass::unpacked`.
@group(0) @binding(3) var<storage, read> clumps: array<vec4<u32>>;
@group(0) @binding(4) var<storage, read_write> steps: array<u32>;
@group(0) @binding(5) var<storage, read_write> kept: array<vec4<u32>>;
@group(0) @binding(6) var<storage, read_write> args: array<u32>;
@group(0) @binding(7) var pyramid: texture_2d<f32>;

const GONE: u32 = 4u;

fn in_view(lo: vec3<f32>, hi: vec3<f32>) -> bool {
    for (var p = 0u; p < 6u; p++) {
        let plane = params.planes[p];
        let farthest_in = select(lo, hi, plane.xyz >= vec3<f32>(0.0));
        if dot(plane.xyz, farthest_in) + plane.w < 0.0 {
            return false;
        }
    }
    return true;
}

// Its step from the camera, or `GONE`.
fn step_of(cell: Cell, i: u32) -> u32 {
    let field = fields[cell.field];
    let clump = grass::unpacked(clumps[i * 2u], clumps[i * 2u + 1u]);
    let foot = field.origin + clump.foot;
    let away = distance(params.eye, foot);
    if !grass::there(clump.rank, away, field.thin) {
        return GONE;
    }
    if field.judged > 0u {
        let sway = field.lean * max(field.high, 0.0);
        let side = clump.size * (field.side * grass::widened(away, field.thin) + sway);
        let lo = foot + vec3<f32>(-side, clump.size * (field.low - sway), -side);
        let hi = foot + vec3<f32>(side, clump.size * (field.high + sway), side);
        if !in_view(lo, hi) {
            return GONE;
        }
        let eye = Eye(params.view_proj, params.size, params.levels);
        if field.judged > 1u && params.levels > 0u && hidden(eye, pyramid, lo, hi) {
            return GONE;
        }
    }
    let along = (away - cell.near) / max(cell.far - cell.near, 1e-3);
    return u32(clamp(along * 4.0, 0.0, 3.0));
}

// A step's count, in 16 bits of `hiz::scan`'s two words: a chunk has 256.
fn one(at: u32) -> vec2<u32> {
    if at >= GONE {
        return vec2<u32>(0u);
    }
    let bit = 1u << (16u * (at & 1u));
    return select(vec2<u32>(0u, bit), vec2<u32>(bit, 0u), at < 2u);
}

fn counts(packed: vec2<u32>) -> vec4<u32> {
    return vec4<u32>(packed.x & 0xffffu, packed.x >> 16u, packed.y & 0xffffu, packed.y >> 16u);
}

@compute @workgroup_size(64)
fn cs_cull(
    @builtin(workgroup_id) group: vec3<u32>,
    @builtin(num_workgroups) groups: vec3<u32>,
    @builtin(local_invocation_index) lane: u32,
) {
    let c = flat(group, groups);
    if c >= params.cells {
        return;
    }
    let cell = cells[c];
    var all = vec4<u32>(0u);
    for (var chunk = 0u; chunk < cell.count; chunk += CHUNK) {
        var own = vec2<u32>(0u);
        for (var i = 0u; i < PER_LANE; i++) {
            let k = chunk + lane * PER_LANE + i;
            if k < cell.count {
                let at = step_of(cell, cell.first + k);
                steps[cell.into + k] = at;
                own += one(at);
            }
        }
        all += counts(scan(lane, own).all);
    }
    var next = vec4<u32>(0u, all.x, all.x + all.y, all.x + all.y + all.z) + cell.into;
    for (var chunk = 0u; chunk < cell.count; chunk += CHUNK) {
        var keep = array<u32, PER_LANE>();
        var own = vec2<u32>(0u);
        for (var i = 0u; i < PER_LANE; i++) {
            let k = chunk + lane * PER_LANE + i;
            // Its own lane's write above.
            keep[i] = GONE;
            if k < cell.count {
                keep[i] = steps[cell.into + k];
            }
            own += one(keep[i]);
        }
        let sums = scan(lane, own);
        var to = next + counts(sums.before);
        for (var i = 0u; i < PER_LANE; i++) {
            let at = keep[i];
            if at < GONE {
                let source = cell.first + chunk + lane * PER_LANE + i;
                kept[to[at] * 2u] = clumps[source * 2u];
                kept[to[at] * 2u + 1u] = clumps[source * 2u + 1u];
                to[at]++;
            }
        }
        next += counts(sums.all);
    }
    // One `DrawIndexedIndirectArgs`: five words.
    if lane == 0u {
        args[c * 5u] = cell.index_count;
        args[c * 5u + 1u] = all.x + all.y + all.z + all.w;
        args[c * 5u + 2u] = cell.first_index;
        args[c * 5u + 3u] = 0u;
        args[c * 5u + 4u] = cell.into;
    }
}
