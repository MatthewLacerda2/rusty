// Unity 6's GPU occlusion culling, two-phase Hi-Z per instance, run once per camera by
// `render::hiz`: `cs_select` flags the instances visible last frame (`history`, by object
// slot) and `cs_compact_early` keeps them, with their indirect args; phase one draws them
// into the view's depth; `hiz_pyramid.wgsl` reduces it; `cs_test` tests each instance's bounds
// against the pyramid into `visible` and next frame's `history`; `cs_compact` keeps the
// visible ones and writes the args every opaque pass draws with. The late set is the visible
// instances phase one did not draw. The flags take a thread per instance; a compaction takes
// a workgroup per batch, whose prefix sum (`hiz::scan`) keeps the batch's near-to-far order.
// The depth is reversed (`depth`), and the pyramid keeps the farthest depth under each texel.

#import hiz::hidden::{hidden, Eye}
#import hiz::scan::{flat, scan, CHUNK, PER_LANE}

struct Params {
    view_proj: mat4x4<f32>,
    size: vec2<f32>,
    levels: u32,
    instances: u32,
    batches: u32,
    _pad0: u32,
    _pad1: u32,
    _pad2: u32,
};

// `min.w` is 1 when the instance is tested at all, else it is always drawn.
struct Bounds {
    min: vec4<f32>,
    max: vec4<f32>,
};

struct Batch {
    first: u32,
    count: u32,
    index_count: u32,
    first_index: u32,
    clustered: u32,
    _pad0: u32,
    _pad1: u32,
    _pad2: u32,
};

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var<storage, read> bounds: array<Bounds>;
@group(0) @binding(2) var<storage, read> batches: array<Batch>;
@group(0) @binding(3) var<storage, read> instances: array<vec4<u32>>;
@group(0) @binding(4) var<storage, read_write> history: array<u32>;
// `visible`'s bits: this frame draws it (`cs_test`); phase one drew it (`cs_select`).
const DRAWN: u32 = 1u;
const EARLY: u32 = 2u;
@group(0) @binding(5) var<storage, read_write> visible: array<u32>;
@group(0) @binding(6) var<storage, read_write> kept: array<vec4<u32>>;
@group(0) @binding(7) var<storage, read_write> args: array<u32>;
@group(0) @binding(8) var pyramid: texture_2d<f32>;

// `at` counts words: one `DrawIndexedIndirectArgs` is five.
fn write_args(at: u32, b: u32, n: u32, first: u32) {
    let batch = batches[b];
    args[at] = batch.index_count;
    args[at + 1u] = n;
    args[at + 2u] = batch.first_index;
    args[at + 3u] = 0u;
    args[at + 4u] = first;
}

// `x`: in the pass's list; `y`: in the late set.
fn listed(flags: u32, early: bool) -> vec2<u32> {
    if early {
        return vec2<u32>(u32((flags & EARLY) != 0u), 0u);
    }
    return vec2<u32>(u32((flags & DRAWN) != 0u), u32(flags == DRAWN));
}

fn compact(b: u32, lane: u32, early: bool) {
    if b >= params.batches {
        return;
    }
    let batch = batches[b];
    // A clustered batch keeps every instance at its own place: `hiz_clusters.wgsl` draws each
    // one's visible clusters.
    let in_place = !early && batch.clustered != 0u;
    let late_first = params.instances + batch.first;
    var before = vec2<u32>(0u);
    for (var chunk = 0u; chunk < batch.count; chunk += CHUNK) {
        let start = chunk + lane * PER_LANE;
        var keep = array<vec2<u32>, PER_LANE>();
        var own = vec2<u32>(0u);
        for (var i = 0u; i < PER_LANE; i++) {
            if start + i < batch.count {
                keep[i] = listed(visible[batch.first + start + i], early);
                own += keep[i];
            }
        }
        let sums = scan(lane, own);
        var at = before + sums.before;
        for (var i = 0u; i < PER_LANE; i++) {
            let k = start + i;
            if k >= batch.count {
                break;
            }
            let instance = instances[batch.first + k];
            if in_place {
                kept[batch.first + k] = instance;
            } else if keep[i].x != 0u {
                kept[batch.first + at.x] = instance;
            }
            // A clustered batch's late instances draw whole: their depth equals their kept
            // clusters'.
            if keep[i].y != 0u {
                kept[late_first + at.y] = instance;
            }
            at += keep[i];
        }
        before += sums.all;
    }
    if lane == 0u {
        write_args(b * 5u, b, before.x, batch.first);
        if !early {
            write_args((params.batches + b) * 5u, b, before.y, late_first);
        }
    }
}

@compute @workgroup_size(64)
fn cs_select(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if i >= params.instances {
        return;
    }
    let keep = bounds[i].min.w < 0.5 || history[instances[i].x] != 0u;
    visible[i] = select(0u, EARLY, keep);
}

@compute @workgroup_size(64)
fn cs_compact_early(
    @builtin(workgroup_id) group: vec3<u32>,
    @builtin(num_workgroups) groups: vec3<u32>,
    @builtin(local_invocation_index) lane: u32,
) {
    compact(flat(group, groups), lane, true);
}

@compute @workgroup_size(64)
fn cs_compact(
    @builtin(workgroup_id) group: vec3<u32>,
    @builtin(num_workgroups) groups: vec3<u32>,
    @builtin(local_invocation_index) lane: u32,
) {
    compact(flat(group, groups), lane, false);
}

@compute @workgroup_size(64)
fn cs_test(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if i >= params.instances {
        return;
    }
    let b = bounds[i];
    var drawn = true;
    if b.min.w > 0.5 {
        let eye = Eye(params.view_proj, params.size, params.levels);
        drawn = !hidden(eye, pyramid, b.min.xyz, b.max.xyz);
    }
    visible[i] = (visible[i] & EARLY) | select(0u, DRAWN, drawn);
    history[instances[i].x] = u32(drawn);
}
