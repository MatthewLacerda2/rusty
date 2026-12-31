use std::sync::atomic::{AtomicU32, AtomicU8, Ordering};
use std::sync::Arc;
use std::time::Duration;

use kira::effect::compressor::{CompressorBuilder, CompressorHandle};
use kira::effect::{Effect, EffectBuilder};
use kira::info::Info;
use kira::track::MainTrackBuilder;
use kira::{Decibels, Frame, Mix, Tween};

use super::gate::{Gated, Wake};
use super::voice::SMOOTHING;
use crate::SpeakerMode;

/// Fraction of each channel headphones mode bleeds into the other.
pub const CROSSFEED: f32 = 0.15;

// TV compressor: threshold (dBFS), ratio, makeup (dB), attack / release.
const THRESHOLD_DB: f64 = -24.0;
const RATIO: f64 = 4.0;
const MAKEUP_DB: f32 = 9.0;
const ATTACK: Duration = Duration::from_millis(5);
const RELEASE: Duration = Duration::from_millis(200);
/// The soft limiter is linear up to here, then eases toward (never past) 1.0.
const LIMIT_KNEE: f32 = 0.9;

/// Shared with the audio thread.
#[derive(Debug)]
pub struct OutputControl(AtomicU8);

impl OutputControl {
    pub fn new(mode: SpeakerMode) -> Arc<Self> {
        let control = Arc::new(Self(AtomicU8::new(0)));
        control.set(mode);
        control
    }

    pub fn set(&self, mode: SpeakerMode) {
        let index = SpeakerMode::ALL.iter().position(|m| *m == mode);
        self.0
            .store(index.unwrap_or_default() as u8, Ordering::Relaxed);
    }

    pub fn get(&self) -> SpeakerMode {
        let index = usize::from(self.0.load(Ordering::Relaxed));
        SpeakerMode::ALL.get(index).copied().unwrap_or_default()
    }
}

/// Never passes 1.
pub fn limit(x: f32) -> f32 {
    let a = x.abs();
    if a <= LIMIT_KNEE {
        return x;
    }
    let room = 1.0 - LIMIT_KNEE;
    (LIMIT_KNEE + room * ((a - LIMIT_KNEE) / room).tanh()).copysign(x)
}

pub fn shape_frame(mode: SpeakerMode, l: f32, r: f32) -> (f32, f32) {
    match mode {
        SpeakerMode::HomeTheater => (l, r),
        SpeakerMode::Headphones => (
            l * (1.0 - CROSSFEED) + r * CROSSFEED,
            r * (1.0 - CROSSFEED) + l * CROSSFEED,
        ),
        // The ears' filters boost some directions.
        SpeakerMode::Headphones3d | SpeakerMode::Tv => (limit(l), limit(r)),
    }
}

const FADED: f32 = 1e-4;

/// Crossfades between modes.
pub struct Shaper {
    control: Arc<OutputControl>,
    /// `None` before the first block, which starts on its mode.
    shares: Option<[f32; SpeakerMode::ALL.len()]>,
    rate: Arc<AtomicU32>,
}

impl Shaper {
    fn new(control: Arc<OutputControl>, rate: Arc<AtomicU32>) -> Self {
        Self {
            control,
            shares: None,
            rate,
        }
    }
}

impl Effect for Shaper {
    fn init(&mut self, sample_rate: u32, _internal_buffer_size: usize) {
        self.rate.store(sample_rate, Ordering::Relaxed);
    }

    fn process(&mut self, input: &mut [Frame], dt: f64, _info: &Info) {
        let mode = self.control.get();
        let goal = SpeakerMode::ALL.map(|m| f32::from(u8::from(m == mode)));
        let shares = self.shares.get_or_insert(goal);
        if *shares == goal {
            if mode == SpeakerMode::HomeTheater {
                return;
            }
            for frame in input {
                let (l, r) = shape_frame(mode, frame.left, frame.right);
                *frame = Frame::new(l, r);
            }
            return;
        }
        let k = (1.0 - (-dt / SMOOTHING).exp()) as f32;
        for frame in input {
            let mut sum = (0.0, 0.0);
            for ((share, goal), mode) in shares.iter_mut().zip(goal).zip(SpeakerMode::ALL) {
                *share += k * (goal - *share);
                if (goal - *share).abs() < FADED {
                    *share = goal;
                }
                let (l, r) = shape_frame(mode, frame.left, frame.right);
                sum = (sum.0 + l * *share, sum.1 + r * *share);
            }
            *frame = Frame::new(sum.0, sum.1);
        }
    }
}

impl EffectBuilder for Shaper {
    type Handle = ();
    fn build(self) -> (Box<dyn Effect>, ()) {
        (Box::new(self), ())
    }
}

pub struct OutputStage {
    control: Arc<OutputControl>,
    compressor: CompressorHandle,
    wake: Wake,
    rate: Arc<AtomicU32>,
}

impl OutputStage {
    pub fn build(main: &mut MainTrackBuilder, mode: SpeakerMode) -> Self {
        let wake = Wake::default();
        let compressor = main.add_effect(Gated(
            CompressorBuilder::new()
                .threshold(THRESHOLD_DB)
                .ratio(RATIO)
                .attack_duration(ATTACK)
                .release_duration(RELEASE)
                .makeup_gain(Decibels(MAKEUP_DB))
                .mix(compressor_mix(mode)),
            wake.clone(),
            None,
        ));
        let control = OutputControl::new(mode);
        let rate = Arc::new(AtomicU32::new(0));
        main.add_effect(Shaper::new(Arc::clone(&control), Arc::clone(&rate)));
        Self {
            rate,
            control,
            compressor,
            wake,
        }
    }

    pub fn mode(&self) -> SpeakerMode {
        self.control.get()
    }

    /// Known once the manager is built.
    pub fn rate(&self) -> u32 {
        self.rate.load(Ordering::Relaxed)
    }

    pub fn set(&mut self, mode: SpeakerMode) {
        self.control.set(mode);
        self.compressor
            .set_mix(compressor_mix(mode), Tween::default());
        self.wake.ring();
    }
}

/// Fully wet in TV mode, fully dry (bit-transparent) otherwise.
fn compressor_mix(mode: SpeakerMode) -> Mix {
    if mode == SpeakerMode::Tv {
        Mix::WET
    } else {
        Mix::DRY
    }
}

#[cfg(test)]
#[path = "output_tests.rs"]
mod output_tests;
