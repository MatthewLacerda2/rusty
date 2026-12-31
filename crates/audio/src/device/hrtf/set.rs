//! The measured responses at the device's rate, and their blend.

use glam::Vec3;

use super::resample::Resampler;

const PACKED: &[u8] = include_bytes!("kemar.bin");
/// 2.7 ms at any rate.
const TAPS_AT_48K: f64 = 128.0;
pub const LANES: usize = 8;

/// Azimuth in degrees clockwise from ahead; `swapped` mirrors the ears.
struct Point {
    azimuth: f32,
    response: usize,
    swapped: bool,
}

/// Sorted by azimuth from 0, all the way round.
struct Ring {
    elevation: f32,
    points: Vec<Point>,
}

impl Ring {
    fn at(&self, i: usize) -> (f32, &Point) {
        let turn = if i == self.points.len() { 360.0 } else { 0.0 };
        let point = &self.points[i % self.points.len()];
        (point.azimuth + turn, point)
    }
}

pub struct HeadSet {
    taps: usize,
    /// `[response][ear][tap]`
    filters: Vec<f32>,
    /// In samples.
    delays: Vec<[f32; 2]>,
    max_delay: f32,
    rings: Vec<Ring>,
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (head, rest) = self.0.split_first_chunk::<N>()?;
        self.0 = rest;
        Some(*head)
    }
    fn u16(&mut self) -> Option<u16> {
        self.take().map(u16::from_le_bytes)
    }
    fn u32(&mut self) -> Option<usize> {
        self.take().map(|b| u32::from_le_bytes(b) as usize)
    }
    fn f32(&mut self) -> Option<f32> {
        self.take().map(f32::from_le_bytes)
    }
}

impl HeadSet {
    /// `None` only if the embedded bytes are cut short.
    pub fn embedded(rate: u32) -> Option<Self> {
        Self::parse(PACKED, rate.max(1))
    }

    fn parse(bytes: &[u8], rate: u32) -> Option<Self> {
        let mut r = Reader(bytes);
        let (taps_in, rate_in) = (r.u32()?, r.u32()? as f64);
        let (responses, rings, scale) = (r.u32()?, r.u32()?, r.f32()?);
        let ratio = f64::from(rate) / rate_in;
        let wanted = (TAPS_AT_48K * f64::from(rate) / 48_000.0).round() as usize;
        let taps = wanted.clamp(2 * LANES, 1024).div_ceil(LANES) * LANES;
        let mut set = Self {
            taps,
            filters: Vec::with_capacity(responses * 2 * taps),
            delays: Vec::with_capacity(responses),
            max_delay: 0.0,
            rings: Vec::with_capacity(rings),
        };
        let resampler = Resampler::new(taps_in, ratio, taps, LANES);
        for _ in 0..responses {
            let delays = [r.f32()?, r.f32()?];
            let delays = delays.map(|d| d * ratio as f32);
            set.max_delay = delays.iter().fold(set.max_delay, |m, &d| m.max(d));
            set.delays.push(delays);
            for _ in 0..2 {
                let ear: Vec<f32> = (0..taps_in)
                    .map(|_| r.u16().map(|v| f32::from(v as i16) * scale))
                    .collect::<Option<_>>()?;
                resampler.push(&ear, &mut set.filters);
            }
        }
        for _ in 0..rings {
            let elevation = r.f32()?;
            let points = (0..r.u32()?)
                .map(|_| {
                    Some(Point {
                        azimuth: f32::from(r.u16()?),
                        response: usize::from(r.u16()?),
                        swapped: r.u16()? != 0,
                    })
                })
                .collect::<Option<_>>()?;
            set.rings.push(Ring { elevation, points });
        }
        Some(set)
    }

    pub fn taps(&self) -> usize {
        self.taps
    }

    pub fn max_delay(&self) -> f32 {
        self.max_delay
    }

    /// Three measurements around `direction`, weights summing to 1 and continuous:
    /// the rings under and over it, cut into triangles.
    fn around(&self, direction: Vec3) -> [(usize, bool, f32); 3] {
        let elevation = direction.y.clamp(-1.0, 1.0).asin().to_degrees();
        let azimuth = direction
            .x
            .atan2(direction.z)
            .to_degrees()
            .rem_euclid(360.0);
        let over = self.rings.partition_point(|r| r.elevation <= elevation);
        let over = over.clamp(1, self.rings.len().saturating_sub(1).max(1));
        let (Some(a), Some(b)) = (self.rings.get(over - 1), self.rings.get(over)) else {
            return [(0, false, 1.0), (0, false, 0.0), (0, false, 0.0)];
        };
        let t = ((elevation - a.elevation) / (b.elevation - a.elevation)).clamp(0.0, 1.0);
        let lerp = |i: usize, j: usize| a.at(i).0 + (b.at(j).0 - a.at(i).0) * t;
        let (mut i, mut j) = (0, 0);
        loop {
            let lower =
                j == b.points.len() || (i < a.points.len() && a.at(i + 1).0 <= b.at(j + 1).0);
            let (ni, nj) = if lower { (i + 1, j) } else { (i, j + 1) };
            let (d0, d1) = (lerp(i, j), lerp(ni, nj));
            let done = ni == a.points.len() && nj == b.points.len();
            if azimuth <= d1 || done {
                let u = match d1 - d0 {
                    w if w > 0.0 => ((azimuth - d0) / w).clamp(0.0, 1.0),
                    _ => 0.0,
                };
                let pick = |p: &Point, w: f32| (p.response, p.swapped, w);
                return if lower {
                    [
                        pick(a.at(i).1, (1.0 - t) * (1.0 - u)),
                        pick(a.at(ni).1, (1.0 - t) * u),
                        pick(b.at(j).1, t),
                    ]
                } else {
                    [
                        pick(a.at(i).1, 1.0 - t),
                        pick(b.at(j).1, t * (1.0 - u)),
                        pick(b.at(nj).1, t * u),
                    ]
                };
            }
            (i, j) = (ni, nj);
        }
    }

    /// `amount` 0 gives a unit impulse and no delay. Returns the delays.
    pub fn blend(
        &self,
        direction: Vec3,
        amount: f32,
        left: &mut [f32],
        right: &mut [f32],
    ) -> [f32; 2] {
        left.fill(0.0);
        right.fill(0.0);
        let mut delays = [0.0; 2];
        for (response, swapped, weight) in self.around(direction) {
            let weight = weight * amount;
            if weight <= 0.0 {
                continue;
            }
            for (ear, out) in [&mut *left, &mut *right].into_iter().enumerate() {
                let from = ear ^ usize::from(swapped);
                let at = (response * 2 + from) * self.taps;
                let filter = self.filters.get(at..at + self.taps).unwrap_or_default();
                for (o, f) in out.iter_mut().zip(filter) {
                    *o += weight * f;
                }
                let delay = self.delays.get(response).map_or(0.0, |d| d[from]);
                delays[ear] += weight * delay;
            }
        }
        for out in [left, right] {
            if let Some(first) = out.first_mut() {
                *first += 1.0 - amount;
            }
        }
        delays
    }
}
