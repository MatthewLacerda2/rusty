// A `Gpu` alpha emitter's draw order for one camera (`passes::particles::gpu::sort`): a stable
// radix sort of (depth key, slot), farthest first, empty slots last. The particles never move.
// `cs_keys`, then per 4-bit digit `cs_count`, the three scans and `cs_scatter`, a tile of
// `TILE` pairs to a workgroup.

#import particles::gpu::{GpuParticle, EMPTY}

// Mirrors `sort::SortUniform` byte for byte.
struct Sort {
    // Stored space to world.
    frame: mat4x4<f32>,
    eye: vec4<f32>,
    forward: vec4<f32>,
    // Near plane; one over the key's depth range; 1 for a perspective (logarithmic) key.
    range: vec4<f32>,
    // Slots to sort; tiles of them; this digit's shift.
    info: vec4<u32>,
};

// `DrawIndexedIndirect`: the live count is the instance count.
struct Args {
    index_count: u32,
    instance_count: atomic<u32>,
    first_index: u32,
    base_vertex: i32,
    first_instance: u32,
};

const TILE: u32 = 256u;
const DIGITS: u32 = 16u;
// Live keys stop one short of the empty slots'.
const FARTHEST: f32 = 65534.0;
const NO_KEY: u32 = 0xffffu;

@group(0) @binding(0) var<uniform> sort: Sort;
@group(0) @binding(1) var<storage, read> particles: array<GpuParticle>;
@group(0) @binding(2) var<storage, read> pairs_in: array<vec2<u32>>;
@group(0) @binding(3) var<storage, read_write> pairs_out: array<vec2<u32>>;
// Pairs per digit and tile, `digit * tiles + tile`: counts, then where each run starts.
@group(0) @binding(4) var<storage, read_write> hist: array<u32>;
// One total per `TILE` entries of `hist`.
@group(0) @binding(5) var<storage, read_write> sums: array<u32>;
@group(0) @binding(6) var<storage, read_write> args: Args;

// Ascending keys draw far to near.
fn depth_key(position: vec3<f32>) -> u32 {
    let world = (sort.frame * vec4<f32>(position, 1.0)).xyz;
    let depth = dot(world - sort.eye.xyz, sort.forward.xyz);
    let near = sort.range.x;
    var t = (depth - near) * sort.range.y;
    if (sort.range.z > 0.0) {
        t = log(max(depth, near) / near) * sort.range.y;
    }
    return u32(FARTHEST) - min(u32(clamp(t, 0.0, 1.0) * FARTHEST), u32(FARTHEST));
}

var<workgroup> alive: atomic<u32>;

@compute @workgroup_size(256)
fn cs_keys(
    @builtin(global_invocation_id) id: vec3<u32>,
    @builtin(local_invocation_index) lane: u32,
) {
    if (id.x < sort.info.x) {
        var key = NO_KEY;
        if (particles[id.x].next != EMPTY) {
            key = depth_key(particles[id.x].position);
            atomicAdd(&alive, 1u);
        }
        pairs_out[id.x] = vec2<u32>(key, id.x);
    }
    workgroupBarrier();
    if (lane == 0u) {
        atomicAdd(&args.instance_count, atomicLoad(&alive));
    }
}

fn digit_of(pair: vec2<u32>) -> u32 {
    return (pair.x >> sort.info.z) & (DIGITS - 1u);
}

var<workgroup> counts: array<atomic<u32>, DIGITS>;

@compute @workgroup_size(256)
fn cs_count(
    @builtin(workgroup_id) tile: vec3<u32>,
    @builtin(local_invocation_index) lane: u32,
) {
    let at = tile.x * TILE + lane;
    if (at < sort.info.x) {
        atomicAdd(&counts[digit_of(pairs_in[at])], 1u);
    }
    workgroupBarrier();
    if (lane < DIGITS) {
        hist[lane * sort.info.y + tile.x] = atomicLoad(&counts[lane]);
    }
}

var<workgroup> block: array<u32, TILE>;

@compute @workgroup_size(256)
fn cs_scan_blocks(
    @builtin(workgroup_id) group: vec3<u32>,
    @builtin(local_invocation_index) lane: u32,
) {
    let entries = DIGITS * sort.info.y;
    let at = group.x * TILE + lane;
    block[lane] = 0u;
    if (at < entries) {
        block[lane] = hist[at];
    }
    workgroupBarrier();
    if (lane == 0u) {
        var total = 0u;
        for (var i = 0u; i < TILE; i = i + 1u) {
            let count = block[i];
            block[i] = total;
            total = total + count;
        }
        sums[group.x] = total;
    }
    workgroupBarrier();
    if (at < entries) {
        hist[at] = block[lane];
    }
}

// `sums` holds at most `TILE` totals: `GPU_MAX_PARTICLES` makes 245.
@compute @workgroup_size(256)
fn cs_scan_sums(@builtin(local_invocation_index) lane: u32) {
    let blocks = (DIGITS * sort.info.y + TILE - 1u) / TILE;
    block[lane] = 0u;
    if (lane < blocks) {
        block[lane] = sums[lane];
    }
    workgroupBarrier();
    if (lane == 0u) {
        var total = 0u;
        for (var i = 0u; i < TILE; i = i + 1u) {
            let count = block[i];
            block[i] = total;
            total = total + count;
        }
    }
    workgroupBarrier();
    if (lane < blocks) {
        sums[lane] = block[lane];
    }
}

@compute @workgroup_size(256)
fn cs_add_sums(
    @builtin(workgroup_id) group: vec3<u32>,
    @builtin(local_invocation_index) lane: u32,
) {
    let at = group.x * TILE + lane;
    if (at < DIGITS * sort.info.y) {
        hist[at] = hist[at] + sums[group.x];
    }
}

// Which lanes of the tile hold each digit, a bit each: a pair's place among its digit's is the
// count of bits below its own, so equal keys keep their order.
var<workgroup> holders: array<atomic<u32>, 128>;

@compute @workgroup_size(256)
fn cs_scatter(
    @builtin(workgroup_id) tile: vec3<u32>,
    @builtin(local_invocation_index) lane: u32,
) {
    let at = tile.x * TILE + lane;
    var pair = vec2<u32>(0u);
    var digit = 0u;
    let word = lane / 32u;
    let bit = 1u << (lane % 32u);
    if (at < sort.info.x) {
        pair = pairs_in[at];
        digit = digit_of(pair);
        atomicOr(&holders[digit * 8u + word], bit);
    }
    workgroupBarrier();
    if (at >= sort.info.x) {
        return;
    }
    var rank = countOneBits(atomicLoad(&holders[digit * 8u + word]) & (bit - 1u));
    for (var w = 0u; w < word; w = w + 1u) {
        rank = rank + countOneBits(atomicLoad(&holders[digit * 8u + w]));
    }
    pairs_out[hist[digit * sort.info.y + tile.x] + rank] = pair;
}
