#define_import_path hiz::scan

// The one prefix sum both cull shaders and the surface cache place what they keep by: a
// workgroup walks its list `CHUNK` entries at a time, four a lane, and each kept entry lands
// in the order it was given.

const LANES: u32 = 64u;
const PER_LANE: u32 = 4u;
const CHUNK: u32 = 256u;

struct Sums {
    // The lanes' below this one.
    before: vec2<u32>,
    all: vec2<u32>,
};

var<workgroup> sums: array<vec2<u32>, LANES>;

// Every lane of the workgroup calls it, in uniform control flow.
fn scan(lane: u32, own: vec2<u32>) -> Sums {
    sums[lane] = own;
    workgroupBarrier();
    for (var d = 1u; d < LANES; d <<= 1u) {
        var v = sums[lane];
        if lane >= d {
            v += sums[lane - d];
        }
        workgroupBarrier();
        sums[lane] = v;
        workgroupBarrier();
    }
    let out = Sums(sums[lane] - own, sums[LANES - 1u]);
    // The next call writes `sums`.
    workgroupBarrier();
    return out;
}

// A dispatch past 65,535 workgroups spills into `y`.
fn flat(group: vec3<u32>, groups: vec3<u32>) -> u32 {
    return group.y * groups.x + group.x;
}
