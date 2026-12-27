//! Where an emitter's particles may be: the box the GPU measured a few frames ago (`cs_bounds`),
//! widened by how far they may have gone and by the births since.

use glam::{Mat4, Vec3};

use crate::gpu::ops::CountedEncoder as _;
use crate::passes::hiz::counters::{Counter, Read};
use crate::passes::particles::gpu::emitter::{EmitterBuffers, Fresh};
use crate::passes::particles::gpu::record::{GpuEmitter, EMPTY, LUT_SIZE};
use crate::Frustum;
use rusty_components::particle::GpuSim;

const WORDS: usize = 7;
/// Metres off its path a bounce may move one.
const SLACK: f32 = 0.02;
/// A bound on three octaves of `particles::forces::curl`.
const MOST_CURL: f32 = 75.0;

/// Positions as they would be had the origin never shifted.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Swept {
    low: Vec3,
    high: Vec3,
    speed: f32,
}

impl Swept {
    const NONE: Self = Self {
        low: Vec3::INFINITY,
        high: Vec3::NEG_INFINITY,
        speed: 0.0,
    };

    fn join(self, other: Self) -> Self {
        Self {
            low: self.low.min(other.low),
            high: self.high.max(other.high),
            speed: self.speed.max(other.speed),
        }
    }

    fn is_empty(&self) -> bool {
        self.low.cmpgt(self.high).any()
    }
}

#[derive(Clone, Copy, Debug)]
struct Since {
    births: Swept,
    pace: f32,
}

impl Since {
    const NOTHING: Self = Self {
        births: Swept::NONE,
        pace: 0.0,
    };
}

#[derive(Clone, Copy, Debug)]
struct Mark {
    time: f64,
    moved: Vec3,
}

pub(in super::super) struct Bounds {
    pub(super) buffer: wgpu::Buffer,
    counter: Counter,
    asked: Option<Mark>,
    seen: Option<(f64, Swept)>,
    since_seen: Since,
    since_asked: Since,
}

impl Bounds {
    pub(super) fn new(device: &wgpu::Device) -> Self {
        use wgpu::BufferUsages as U;
        Self {
            buffer: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("GPU Particle Bounds"),
                size: 4 * WORDS as u64,
                usage: U::STORAGE | U::COPY_SRC | U::COPY_DST,
                mapped_at_creation: false,
            }),
            counter: Counter::default(),
            asked: None,
            seen: None,
            since_seen: Since::NOTHING,
            since_asked: Since::NOTHING,
        }
    }

    pub(in super::super) fn forget(&mut self) {
        self.counter.forget();
        (self.asked, self.seen) = (None, None);
    }

    fn note(&mut self, births: Swept, pace: f32) {
        for since in [&mut self.since_seen, &mut self.since_asked] {
            since.births = since.births.join(births);
            since.pace = since.pace.max(pace);
        }
    }

    pub(in super::super) fn collect(&mut self, device: &wgpu::Device) -> bool {
        let mut words = [0; WORDS];
        let came = self.counter.collect(device, |read| {
            words.copy_from_slice(&read[..WORDS]);
            Read::default()
        });
        if let Some(mark) = self.asked.take_if(|_| came) {
            self.seen = decode(words).map(|b| {
                let shifted = Swept {
                    low: b.low - mark.moved,
                    high: b.high - mark.moved,
                    ..b
                };
                (mark.time, shifted)
            });
            self.since_seen = self.since_asked;
        }
        self.counter.idle()
    }

    pub(in super::super) fn clear(&self, encoder: &mut wgpu::CommandEncoder) {
        encoder.counted_clear_buffer(&self.buffer, 0, None);
    }

    pub(in super::super) fn ask(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        (time, moved): (f64, Vec3),
    ) {
        let bytes = self.buffer.size();
        self.counter
            .copy(device, encoder, &[(&self.buffer, 0, bytes)]);
        self.asked = Some(Mark { time, moved });
        self.since_asked = Since::NOTHING;
    }

    pub(in super::super) fn sent(&mut self, submit: &wgpu::SubmissionIndex) {
        if let Some(map) = self.counter.mapping(0) {
            map(submit);
        }
    }

    /// In the stored space; `None` when unknown.
    fn reach(&self, sim: &GpuSim) -> Option<(Vec3, Vec3)> {
        let (time, seen) = self.seen?;
        let since = self.since_seen;
        let all = seen.join(since.births);
        let t = (sim.time() - time).max(0.0) as f32;
        // Semi-implicit steps go up to twice as far as `a t^2 / 2`.
        let gone = t * (all.speed + since.pace * t) + SLACK;
        let (low, high) = (all.low + sim.moved() - gone, all.high + sim.moved() + gone);
        (all.is_empty() || (low.is_finite() && high.is_finite())).then_some((low, high))
    }
}

fn unordered(key: u32) -> f32 {
    f32::from_bits(match key >> 31 {
        1 => key & 0x7fff_ffff,
        _ => !key,
    })
}

fn decode(words: [u32; WORDS]) -> Option<Swept> {
    if words == [0; WORDS] {
        return Some(Swept::NONE);
    }
    let at = |k: usize| unordered(words[k]);
    let b = Swept {
        low: -Vec3::new(at(3), at(4), at(5)),
        high: Vec3::new(at(0), at(1), at(2)),
        speed: at(6),
    };
    (b.low.is_finite() && b.high.is_finite() && b.speed.is_finite()).then_some(b)
}

/// The greatest acceleration, or infinite.
fn pace(emitter: &GpuEmitter, lut: &[[f32; 4]]) -> f32 {
    let curves = &lut[..LUT_SIZE.min(lut.len())];
    let xyz = |v: [f32; 4]| Vec3::new(v[0], v[1], v[2]).length();
    let mut most = xyz(emitter.gravity);
    let f = &emitter.forces;
    if f.force[3] > 0.0 {
        let scale = curves.iter().map(|c| c[3].abs()).fold(0.0, f32::max);
        let columns = f.from_sim.iter().map(|v| v * v).sum::<f32>().sqrt();
        most += xyz(f.force) * scale + f.noise[0].abs() * MOST_CURL * columns;
        most += f.axis[3].abs() + f.center[3].abs() + f.attract[3].abs();
    }
    let speeds_up = curves.iter().any(|c| c[1] < 0.0) || bounce_speeds_up(emitter);
    match speeds_up || !most.is_finite() {
        true => f32::INFINITY,
        false => most,
    }
}

/// A frame of uneven scale turns a reflection into a longer one.
fn bounce_speeds_up(emitter: &GpuEmitter) -> bool {
    let frame = Mat4::from_cols_array(&emitter.frame);
    let sides = [frame.x_axis, frame.y_axis, frame.z_axis].map(|c| c.length());
    let uneven = sides.iter().any(|s| (s - sides[0]).abs() > 1e-3 * sides[0]);
    emitter.hit[0] > 0.0 && (emitter.hit[1].abs() > 1.0 || uneven)
}

impl EmitterBuffers {
    pub(in super::super) fn note_births(
        &mut self,
        births: &[Fresh],
        sim: &GpuSim,
        emitter: &GpuEmitter,
    ) {
        let mut swept = Swept::NONE;
        for (b, _) in births.iter().filter(|(b, _)| b.particle.next != EMPTY) {
            let p = &b.particle;
            self.largest = self.largest.max(p.size);
            let at = Vec3::from(p.position) - sim.moved();
            swept = swept.join(Swept {
                low: at,
                high: at,
                speed: Vec3::from(p.velocity).length(),
            });
        }
        let pace = pace(emitter, &self.baked);
        if let Some(solid) = &mut self.solid {
            solid.bounds.note(swept, pace);
        }
    }

    pub(super) fn in_view(&self, sim: &GpuSim, mesh: f32, frustum: &Frustum) -> bool {
        // No list holds a dissolve's births.
        let solid = self.solid.as_ref().filter(|_| self.dust.is_none());
        let Some((low, high)) = solid.and_then(|s| s.bounds.reach(sim)) else {
            return true;
        };
        if low.cmpgt(high).any() {
            return false;
        }
        let curves = &self.baked[..LUT_SIZE.min(self.baked.len())];
        let grown = curves.iter().map(|c| c[0]).fold(0.0, f32::max);
        let radius = Vec3::splat(mesh * self.largest * grown);
        let frame = Mat4::from_cols_array(&self.emitter.frame);
        let corner = |i: u32| {
            let pick = |bit, l, h| if i & bit == 0 { l } else { h };
            let at = Vec3::new(
                pick(1, low.x, high.x),
                pick(2, low.y, high.y),
                pick(4, low.z, high.z),
            );
            frame.transform_point3(at)
        };
        let (low, high) = (0..8)
            .map(corner)
            .fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |b, at| {
                (b.0.min(at), b.1.max(at))
            });
        let (low, high) = (low - radius, high + radius);
        !(low.is_finite() && high.is_finite()) || frustum.intersects_aabb(low, high)
    }
}

#[cfg(test)]
#[path = "bounds_tests.rs"]
mod tests;
