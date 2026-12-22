use rusty_time::{FIXED_DELTA_TIME, MAXIMUM_DELTA_TIME};

/// How close to a whole tick counts as one, in ticks (in f32, 1/3 s over 1/60 s is 19.9999996).
const TICK_SLACK: f64 = 1e-6;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FixedTicks {
    /// `f64` so a long session's remainder never drifts off the tick. Negative: lent.
    owed: f64,
    restart: bool,
    extra: u32,
}

impl FixedTicks {
    /// Add a frame of `raw` wall-clock seconds (negative or NaN as zero, at most
    /// [`MAXIMUM_DELTA_TIME`]) and take the whole ticks now owed.
    pub fn owe(&mut self, raw: f32) -> u32 {
        if std::mem::take(&mut self.restart) {
            return 0;
        }
        let frame = if raw > 0.0 {
            raw.min(MAXIMUM_DELTA_TIME)
        } else {
            0.0
        };
        self.owed += f64::from(frame);
        let tick = f64::from(FIXED_DELTA_TIME);
        let whole = (self.owed / tick + TICK_SLACK).floor().max(0.0);
        if whole > 0.0 {
            self.owed = (self.owed - whole * tick).max(0.0);
        }
        whole as u32
    }

    /// `ticks` ran early: later frames wait them out.
    pub fn lend(&mut self, ticks: u32) {
        self.owed -= f64::from(ticks) * f64::from(FIXED_DELTA_TIME);
    }

    /// How far apart are the poses a frame blends (`render::interpolate`).
    pub fn blend_over(&mut self, ticks: u32) {
        self.extra = ticks.saturating_sub(1);
    }

    /// The frame's place between those poses, `0..=1`.
    pub fn alpha(&self) -> f32 {
        let extra = f64::from(self.extra);
        let into = extra + self.owed / f64::from(FIXED_DELTA_TIME);
        (into / (extra + 1.0)).clamp(0.0, 1.0) as f32
    }

    /// Drop the remainder and the next frame's time: the sim was off the tick.
    pub fn clear(&mut self) {
        *self = Self {
            restart: true,
            ..Default::default()
        };
    }
}

#[cfg(test)]
#[path = "ticks_tests.rs"]
mod ticks_tests;
