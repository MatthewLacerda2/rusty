/// An instant, from an ISO 8601 text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moment {
    /// Days of universal time since 2000-01-01 12:00.
    days: f64,
}

/// Past these the planets' elements and the clock correction below drift out of their bounds.
const YEARS: std::ops::RangeInclusive<i64> = 1800..=2200;

impl Moment {
    /// `2026-06-21T18:30:00-03:00`; the seconds are optional, and `Z` is an offset of zero.
    pub fn parse(text: &str) -> Result<Self, String> {
        let refused = |why: &str| format!("datetime \"{text}\" {why}");
        let shape = || refused("is not ISO 8601, like 2026-06-21T18:30:00-03:00");
        let (date, rest) = text.split_once('T').ok_or_else(shape)?;
        let (clock, offset) = split_offset(rest).ok_or_else(|| {
            refused("has no offset from UTC: end it with Z, or with one like -03:00")
        })?;
        let offset = offset_minutes(offset).ok_or_else(shape)?;
        let (year, month, day) = read_date(date).ok_or_else(shape)?;
        let seconds = read_clock(clock).ok_or_else(shape)?;
        if !YEARS.contains(&year) {
            return Err(refused("is outside the years 1800 to 2200"));
        }
        if !(1..=12).contains(&month) || !(1..=days_in(year, month)).contains(&day) {
            return Err(refused("names a day that does not exist"));
        }
        let noon = days_from_civil(year, month, day) - days_from_civil(2000, 1, 1);
        let since_noon = seconds - 43_200.0 - offset as f64 * 60.0;
        Ok(Self {
            days: noon as f64 + since_noon / 86_400.0,
        })
    }

    pub(super) fn days_ut(&self) -> f64 {
        self.days
    }

    /// Julian centuries of dynamical time since J2000: the clock the bodies move by, ahead of
    /// the turning Earth's by Espenak and Meeus' polynomial.
    pub(super) fn centuries(&self) -> f64 {
        let years = self.days / 365.25;
        let ahead = 62.92 + 0.322_17 * years + 0.005_589 * years * years;
        (self.days + ahead / 86_400.0) / 36_525.0
    }
}

fn split_offset(rest: &str) -> Option<(&str, &str)> {
    let at = rest.rfind(['Z', '+', '-'])?;
    Some(rest.split_at(at))
}

fn offset_minutes(offset: &str) -> Option<i64> {
    if offset == "Z" {
        return Some(0);
    }
    let (sign, clock) = match offset.strip_prefix('-') {
        Some(clock) => (-1, clock),
        None => (1, offset.strip_prefix('+')?),
    };
    let (hours, minutes) = clock.split_once(':')?;
    let total = digits(hours, 2)? * 60 + digits(minutes, 2).filter(|m| *m < 60)?;
    (total <= 14 * 60).then_some(sign * total)
}

fn read_date(date: &str) -> Option<(i64, i64, i64)> {
    let (year, rest) = date.split_once('-')?;
    let (month, day) = rest.split_once('-')?;
    Some((digits(year, 4)?, digits(month, 2)?, digits(day, 2)?))
}

fn read_clock(clock: &str) -> Option<f64> {
    let (hours, rest) = clock.split_once(':')?;
    let (minutes, seconds) = rest.split_once(':').unwrap_or((rest, "00"));
    let (whole, fraction) = seconds.split_once('.').unwrap_or((seconds, "0"));
    let hours = digits(hours, 2).filter(|h| *h < 24)?;
    let minutes = digits(minutes, 2).filter(|m| *m < 60)?;
    digits(whole, 2).filter(|s| *s < 60)?;
    digits(fraction, fraction.len().clamp(1, 9))?;
    let seconds: f64 = format!("{whole}.{fraction}").parse().ok()?;
    Some((hours * 3600 + minutes * 60) as f64 + seconds)
}

fn digits(text: &str, count: usize) -> Option<i64> {
    let plain = text.len() == count && text.bytes().all(|b| b.is_ascii_digit());
    plain.then(|| text.parse().ok())?
}

fn days_in(year: i64, month: i64) -> i64 {
    let next = match month {
        12 => days_from_civil(year + 1, 1, 1),
        _ => days_from_civil(year, month + 1, 1),
    };
    next - days_from_civil(year, month, 1)
}

/// Gregorian day number, counted from the first of March so a leap day ends its year.
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let months = (month + 9) % 12;
    365 * year + year / 4 - year / 100 + year / 400 + (153 * months + 2) / 5 + day
}

#[cfg(test)]
#[path = "moment_tests.rs"]
mod tests;
