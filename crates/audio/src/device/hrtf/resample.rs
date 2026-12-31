//! A minimum-phase filter at another sample rate, still minimum-phase.

/// Half the sinc, in input samples.
const SINC: f64 = 16.0;

type Complex = (f64, f64);

/// Radix-2, in place; `sign` -1 forward, 1 back (unscaled).
fn fft(a: &mut [Complex], sign: f64) {
    let n = a.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            a.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let (s, c) = (sign * std::f64::consts::TAU / len as f64).sin_cos();
        for block in a.chunks_mut(len) {
            let (low, high) = block.split_at_mut(len / 2);
            let mut w = (1.0, 0.0);
            for (x, y) in low.iter_mut().zip(high) {
                let v = (y.0 * w.0 - y.1 * w.1, y.0 * w.1 + y.1 * w.0);
                *y = (x.0 - v.0, x.1 - v.1);
                *x = (x.0 + v.0, x.1 + v.1);
                w = (w.0 * c - w.1 * s, w.0 * s + w.1 * c);
            }
        }
        len *= 2;
    }
}

/// Per output sample: the first input read, and the weights from there.
struct Kernel(Vec<(usize, Vec<f64>)>);

impl Kernel {
    /// Delayed so no sinc falls before the first output, where a
    /// minimum-phase filter has its energy.
    fn new(inputs: usize, ratio: f64) -> Self {
        let cut = ratio.min(1.0);
        let half = SINC / cut;
        let len = ((inputs as f64 + 2.0 * half) * ratio).ceil() as usize;
        let weight = |t: f64, k: usize| {
            let at = std::f64::consts::PI * (t - k as f64);
            let sinc = if at == 0.0 {
                1.0
            } else {
                (at * cut).sin() / (at * cut)
            };
            sinc * (0.5 + 0.5 * (at / half).cos()) * cut / ratio
        };
        let rows = (0..len).map(|n| {
            let t = n as f64 / ratio - half;
            let from = (t - half).ceil().max(0.0) as usize;
            let to = ((t + half + 1.0).floor().max(0.0) as usize).min(inputs);
            (from, (from..to).map(|k| weight(t, k)).collect())
        });
        Self(rows.collect())
    }

    fn apply(&self, input: &[f32]) -> Vec<f64> {
        let row = |(from, weights): &(usize, Vec<f64>)| {
            let read = input.iter().skip(*from);
            read.zip(weights).map(|(x, w)| f64::from(*x) * w).sum()
        };
        self.0.iter().map(row).collect()
    }
}

/// Through the real cepstrum, which also drops the delay.
fn minimum_phase(response: &[f64], taps: usize) -> Vec<f64> {
    let n = (response.len().max(taps) * 2).next_power_of_two();
    let scale = 1.0 / n as f64;
    let mut a: Vec<Complex> = vec![(0.0, 0.0); n];
    for (a, x) in a.iter_mut().zip(response) {
        a.0 = *x;
    }
    fft(&mut a, -1.0);
    for v in &mut a {
        *v = (f64::hypot(v.0, v.1).max(1e-5).ln(), 0.0);
    }
    fft(&mut a, 1.0);
    // Folding onto positive time makes the phase minimal.
    for (i, v) in a.iter_mut().enumerate() {
        let fold = match i {
            0 => 1.0,
            i if i < n / 2 => 2.0,
            i if i == n / 2 => 1.0,
            _ => 0.0,
        };
        *v = (v.0 * fold * scale, 0.0);
    }
    fft(&mut a, -1.0);
    for v in &mut a {
        let magnitude = v.0.exp();
        *v = (magnitude * v.1.cos(), magnitude * v.1.sin());
    }
    fft(&mut a, 1.0);
    a.iter().take(taps).map(|v| v.0 * scale).collect()
}

pub struct Resampler {
    /// `None` at their own rate.
    kernel: Option<Kernel>,
    taps: usize,
    fade: usize,
}

impl Resampler {
    pub fn new(inputs: usize, ratio: f64, taps: usize, fade: usize) -> Self {
        Self {
            kernel: (ratio != 1.0).then(|| Kernel::new(inputs, ratio)),
            taps,
            fade,
        }
    }

    pub fn push(&self, input: &[f32], out: &mut Vec<f32>) {
        let start = out.len();
        match &self.kernel {
            None => out.extend((0..self.taps).map(|n| input.get(n).copied().unwrap_or(0.0))),
            Some(kernel) => {
                let response = minimum_phase(&kernel.apply(input), self.taps);
                out.extend(response.into_iter().map(|v| v as f32));
            }
        }
        for (i, v) in out[start..].iter_mut().rev().take(self.fade).enumerate() {
            *v *= (i as f32 + 0.5) / self.fade as f32;
        }
    }
}
