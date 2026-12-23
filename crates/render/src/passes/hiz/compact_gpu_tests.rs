use super::cull::CameraCull;
use super::gpu_tests::words;
use super::stage::{dispatch, per_instance};
use super::upload::Params;
use crate::gpu::grow_buffer::GrowBuffer;
use crate::gpu::pipelines::LazyCompute;
use crate::passes::hiz::clusters::workgroups;
use crate::Renderer;

const EARLY: u32 = 2;
const DRAWN: u32 = 1;

/// Around a workgroup's 64 lanes and the scan's 256 entries, and one past several thousand.
const COUNTS: [u32; 12] = [0, 1, 0, 3, 63, 64, 65, 255, 256, 257, 5003, 0];

/// `(first, count)` of batches lying one after another in one buffer.
fn runs(counts: &[u32]) -> Vec<(u32, u32)> {
    let mut first = 0;
    let run = |&count: &u32| {
        let at = (first, count);
        first += count;
        at
    };
    counts.iter().map(run).collect()
}

/// An instance's words: its own slot, then words that follow it.
fn instance(i: u32) -> [u32; 4] {
    [i, i ^ 0x55, 7 * i, !i]
}

struct Out {
    kept: Vec<u32>,
    args: Vec<u32>,
}

/// Runs `steps` over batches of `counts`, with `flags` as their `visible` and `history` words.
fn run(
    r: &Renderer,
    (counts, clustered): (&[u32], u32),
    flags: &[u32],
    steps: &[(&LazyCompute, (u32, u32))],
) -> Out {
    let (device, queue) = (&r.device, &r.queue);
    let mut cam = CameraCull::new(device);
    let n = flags.len() as u32;
    let params = Params::counting(n, counts.len() as u32);
    queue.write_buffer(&cam.params, 0, bytemuck::bytes_of(&params));
    // Every one is tested: `min.w` is 1.
    let bounds = vec![[0.0f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0]; flags.len().max(1)];
    cam.bounds
        .upload(device, queue, bytemuck::cast_slice(&bounds));
    let row = |(b, (first, count)): (u32, (u32, u32))| [first, count, 36, b, clustered, 0, 0, 0];
    let rows: Vec<_> = (0..).zip(runs(counts)).map(row).collect();
    cam.batches
        .upload(device, queue, bytemuck::cast_slice(&rows));
    let given: Vec<_> = (0..n).map(instance).collect();
    let usage = wgpu::BufferUsages::STORAGE;
    let mut instances = GrowBuffer::new(device, "Test Instances", usage);
    instances.upload(device, queue, bytemuck::cast_slice(&given));
    let bytes = bytemuck::cast_slice(flags);
    cam.visible.upload(device, queue, bytes);
    cam.history.upload(device, queue, bytes);
    cam.kept[1].reserve(device, 32 * u64::from(n));
    let pyramid = super::pyramid::Pyramid::new(device, (8, 8));
    let group = r.cull_group((&cam, instances.buffer()), 1, &pyramid.view);
    let mut encoder = device.create_command_encoder(&Default::default());
    let mut pass = encoder.begin_compute_pass(&Default::default());
    for &(pipeline, count) in steps {
        dispatch(&mut pass, (pipeline, &group), count);
    }
    drop(pass);
    queue.submit([encoder.finish()]);
    Out {
        kept: words(r, cam.kept[1].buffer()),
        args: words(r, cam.args[1].buffer()),
    }
}

impl Out {
    /// Batch `b`'s list and args are its instances `keep` says, in their order, listed from
    /// `base` and drawn by the args at `slot`.
    fn holds(&self, (first, count): (u32, u32), at: (u32, u32, u32), keep: impl Fn(u32) -> bool) {
        let (b, slot, base) = at;
        let want: Vec<_> = (first..first + count).filter(|&i| keep(i)).collect();
        let args = &self.args[slot as usize * 5..][..5];
        assert_eq!(args, [36, want.len() as u32, b, 0, base], "batch {b}");
        let list = self.kept.chunks_exact(4).skip(base as usize);
        let got: Vec<_> = list.take(want.len()).collect();
        let want: Vec<_> = want.into_iter().map(instance).collect();
        assert!(got == want, "batch {b} of {count}: lost or out of order");
    }
}

type Pattern = (&'static str, fn(u32) -> u32);

/// `visible`'s flags by instance: phase one's bit, this frame's bit.
const PATTERNS: [Pattern; 5] = [
    ("all hidden", |_| 0),
    ("all hidden, all drawn early", |_| EARLY),
    ("none hidden", |_| EARLY | DRAWN),
    ("none hidden, all late", |_| DRAWN),
    ("mixed", |i| i.wrapping_mul(2_654_435_761) >> 30),
];

#[test]
fn gpu_a_compacted_batch_keeps_its_visible_instances_in_the_order_given() {
    let Some(r) = crate::test_gpu::culling::culling_or_skip(8, 8) else {
        return;
    };
    let n: u32 = COUNTS.iter().sum();
    let batches = COUNTS.len() as u32;
    for (what, flag) in PATTERNS {
        println!("{what}");
        let flags: Vec<_> = (0..n).map(flag).collect();
        let last = [(&r.hiz.compact, workgroups(batches))];
        let out = run(&r, (&COUNTS, 0), &flags, &last);
        for (b, at) in (0..).zip(runs(&COUNTS)) {
            out.holds(at, (b, b, at.0), |i| flag(i) & DRAWN != 0);
            let late = (b, batches + b, n + at.0);
            out.holds(at, late, |i| flag(i) == DRAWN);
        }
        let first = [
            (&r.hiz.select, per_instance(n)),
            (&r.hiz.compact_early, workgroups(batches)),
        ];
        let out = run(&r, (&COUNTS, 0), &flags, &first);
        for (b, at) in (0..).zip(runs(&COUNTS)) {
            out.holds(at, (b, b, at.0), |i| flag(i) != 0);
        }
    }
}

#[test]
fn gpu_a_clustered_batch_keeps_every_instance_in_place_and_compacts_its_late_ones() {
    let Some(r) = crate::test_gpu::culling::culling_or_skip(8, 8) else {
        return;
    };
    let flag = PATTERNS[4].1;
    let flags: Vec<_> = (0..300).map(flag).collect();
    let out = run(&r, (&[300], 1), &flags, &[(&r.hiz.compact, workgroups(1))]);
    let given: Vec<_> = (0..300).flat_map(instance).collect();
    assert!(out.kept[..1200] == given, "an instance left its place");
    let drawn = flags.iter().filter(|&&f| f & DRAWN != 0).count() as u32;
    assert_eq!(out.args[..5], [36, drawn, 0, 0, 0], "the kept count");
    out.holds((0, 300), (0, 1, 300), |i| flag(i) == DRAWN);
}
