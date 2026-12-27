// What a `Gpu` emitter that draws meshes adds to its step (`passes::particles::gpu::solid`):
// `cs_bounds`, how far its particles reach and how fast they go, read back so that a camera
// facing away records nothing; and `cs_list`, a camera's draw of the live slots, in no order.
#import particles::gpu::{GpuEmitter, GpuParticle, EMPTY}

// `DrawIndexedIndirect`.
struct Args {
    index_count: u32,
    instance_count: atomic<u32>,
    first_index: u32,
    base_vertex: i32,
    first_instance: u32,
};

@group(0) @binding(0) var<uniform> emitter: GpuEmitter;
@group(0) @binding(1) var<storage, read> particles: array<GpuParticle>;
@group(0) @binding(2) var<storage, read_write> slots: array<vec2<u32>>;
@group(0) @binding(3) var<storage, read_write> args: Args;
// The greatest `ordered` x, y, z, then of their negatives, then the greatest speed's; 0 for none.
@group(0) @binding(4) var<storage, read_write> bounds: array<atomic<u32>, 7>;

var<workgroup> alive: atomic<u32>;
var<workgroup> start: u32;

@compute @workgroup_size(64)
fn cs_list(
    @builtin(global_invocation_id) id: vec3<u32>,
    @builtin(local_invocation_index) lane: u32,
) {
    var mine = 0u;
    var live = false;
    if (id.x < emitter.info.y) {
        live = particles[id.x].next != EMPTY;
    }
    if (live) {
        mine = atomicAdd(&alive, 1u);
    }
    workgroupBarrier();
    if (lane == 0u) {
        start = atomicAdd(&args.instance_count, atomicLoad(&alive));
    }
    workgroupBarrier();
    if (live) {
        slots[start + mine] = vec2<u32>(0u, id.x);
    }
}

// Unsigned keys that order as the floats do; a NaN of the common sign is the greatest.
fn ordered(v: f32) -> u32 {
    let bits = bitcast<u32>(v);
    return select(bits | 0x80000000u, ~bits, (bits >> 31u) == 1u);
}

var<workgroup> most: array<atomic<u32>, 7>;

@compute @workgroup_size(64)
fn cs_bounds(
    @builtin(global_invocation_id) id: vec3<u32>,
    @builtin(local_invocation_index) lane: u32,
) {
    if (id.x < emitter.info.y) {
        let p = particles[id.x];
        if (p.next != EMPTY) {
            for (var k = 0u; k < 3u; k = k + 1u) {
                atomicMax(&most[k], ordered(p.position[k]));
                atomicMax(&most[k + 3u], ordered(-p.position[k]));
            }
            atomicMax(&most[6], ordered(length(p.velocity)));
        }
    }
    workgroupBarrier();
    if (lane < 7u) {
        atomicMax(&bounds[lane], atomicLoad(&most[lane]));
    }
}
