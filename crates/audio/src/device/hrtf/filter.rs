//! One voice's two ears: delay, then a filter crossfaded per block.
//! Allocated with the voice, on the main thread.

use std::sync::Arc;

use glam::Vec3;

use super::set::{HeadSet, LANES};

/// The loudest; the rest are panned.
pub const VOICES: usize = 32;
pub const BLOCK: usize = 128;

/// Written twice over, so the latest samples are one slice, newest first.
struct History {
    data: Vec<f32>,
    at: usize,
}

impl History {
    fn new(len: usize) -> Self {
        let len = len.next_power_of_two();
        Self {
            data: vec![0.0; len * 2],
            at: 0,
        }
    }

    fn len(&self) -> usize {
        self.data.len() / 2
    }

    fn push(&mut self, x: f32) {
        let len = self.len();
        self.at = (self.at + len - 1) & (len - 1);
        self.data[self.at] = x;
        self.data[self.at + len] = x;
    }

    fn latest(&self) -> &[f32] {
        &self.data[self.at..self.at + self.len()]
    }

    fn clear(&mut self) {
        self.data.fill(0.0);
    }
}

/// Four-point Lagrange; linear under a sample.
fn read(history: &[f32], ago: usize, delay: f32) -> f32 {
    let whole = delay as usize;
    let f = delay - whole as f32;
    let x = |n: usize| history.get(ago + n).copied().unwrap_or(0.0);
    if whole == 0 {
        return x(0) + (x(1) - x(0)) * f;
    }
    let (a, b, c, d) = (x(whole - 1), x(whole), x(whole + 1), x(whole + 2));
    a * (-f * (f - 1.0) * (f - 2.0) / 6.0)
        + b * ((f + 1.0) * (f - 1.0) * (f - 2.0) / 2.0)
        + c * (-(f + 1.0) * f * (f - 2.0) / 2.0)
        + d * ((f + 1.0) * f * (f - 1.0) / 6.0)
}

/// In lanes the compiler vectorises.
fn dot(a: &[f32], b: &[f32]) -> f32 {
    let (a, b) = (a.as_chunks::<LANES>().0, b.as_chunks::<LANES>().0);
    let mut sums = [0.0f32; LANES];
    for (x, y) in a.iter().zip(b) {
        sums = std::array::from_fn(|i| sums[i] + x[i] * y[i]);
    }
    sums.iter().sum()
}

struct Ear {
    delayed: History,
    old: Vec<f32>,
    new: Vec<f32>,
    delay: [f32; 2],
}

pub struct Head {
    set: Arc<HeadSet>,
    dry: History,
    ears: [Ear; 2],
    /// What `new` was made for.
    aimed: Option<(Vec3, f32)>,
    fading: bool,
    phase: usize,
}

impl Head {
    pub fn new(set: Arc<HeadSet>) -> Self {
        let taps = set.taps();
        let ear = || Ear {
            delayed: History::new(taps),
            old: vec![0.0; taps],
            new: vec![0.0; taps],
            delay: [0.0; 2],
        };
        Self {
            dry: History::new(taps + set.max_delay().ceil() as usize + 4),
            ears: [ear(), ear()],
            set,
            aimed: None,
            fading: false,
            phase: 0,
        }
    }

    pub fn tail(&self) -> usize {
        self.set.taps() + self.set.max_delay().ceil() as usize
    }

    /// While panned: keeps the past the filter needs on joining.
    pub fn listen(&mut self, x: f32) {
        self.dry.push(x);
        self.aimed = None;
    }

    /// No tail of an old direction outlives a pause.
    pub fn reset(&mut self) {
        self.dry.clear();
        self.aimed = None;
    }

    fn aim(&mut self, direction: Vec3, amount: f32) {
        let [l, r] = &mut self.ears;
        let delays = self.set.blend(direction, amount, &mut l.new, &mut r.new);
        for (ear, delay) in self.ears.iter_mut().zip(delays) {
            ear.delay[1] = delay;
        }
        self.aimed = Some((direction, amount));
    }

    /// No fade: the past already heard runs through the new delay.
    fn join(&mut self, direction: Vec3, amount: f32) {
        self.aim(direction, amount);
        (self.phase, self.fading) = (0, false);
        let dry = self.dry.latest();
        for ear in &mut self.ears {
            ear.delay[0] = ear.delay[1];
            ear.delayed.clear();
            for ago in (0..ear.old.len()).rev() {
                ear.delayed.push(read(dry, ago, ear.delay[1]));
            }
        }
    }

    fn turn(&mut self, direction: Vec3, amount: f32) {
        self.phase = 0;
        for ear in &mut self.ears {
            ear.delay[0] = ear.delay[1];
        }
        self.fading = self.aimed != Some((direction, amount));
        if self.fading {
            for ear in &mut self.ears {
                std::mem::swap(&mut ear.old, &mut ear.new);
            }
            self.aim(direction, amount);
        }
    }

    /// `direction` is (right, up, ahead); `amount` 0 is unfiltered.
    pub fn process(&mut self, x: f32, direction: Vec3, amount: f32) -> (f32, f32) {
        self.dry.push(x);
        if self.aimed.is_none() {
            self.join(direction, amount);
        } else {
            if self.phase == BLOCK {
                self.turn(direction, amount);
            }
            for ear in &mut self.ears {
                let [from, to] = ear.delay;
                let t = (self.phase + 1) as f32 / BLOCK as f32;
                let delay = from + (to - from) * t.min(1.0);
                ear.delayed.push(read(self.dry.latest(), 0, delay));
            }
        }
        self.phase += 1;
        let t = self.phase.min(BLOCK) as f32 / BLOCK as f32;
        let fading = self.fading;
        let [left, right] = &mut self.ears;
        let out = |ear: &Ear| {
            let past = ear.delayed.latest();
            let new = dot(&ear.new, past);
            if !fading {
                return new;
            }
            let old = dot(&ear.old, past);
            old + (new - old) * t
        };
        (out(left), out(right))
    }
}
