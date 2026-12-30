use std::path::{Path, PathBuf};
// lint: allow(subprocess) the bench attaches `perf` to itself
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use super::counts::{Counts, INSTRUCTIONS, MISSES};
use super::folded::Folded;
use super::trust::{self, Tally};
use super::window::{self, Window};

/// Samples a second, per event.
pub const HZ: u32 = 499;
/// `perf` refuses a whole set for one event.
const SETS: [&[&str]; 5] = [
    &["cycles:u", INSTRUCTIONS, MISSES],
    &["cycles:u", INSTRUCTIONS],
    &["cycles:u", MISSES],
    &["cycles:u"],
    &["cpu-clock:u"],
];

pub struct Recording {
    perf: PathBuf,
    child: Child,
    data: PathBuf,
    log: PathBuf,
    pub event: &'static str,
    asked: &'static [&'static str],
    refused: Vec<Refused>,
}

type Refused = (&'static [&'static str], String);

pub fn start(perf: &Path, data: &Path) -> Result<Recording, String> {
    let log = data.with_extension("log");
    let mut refused: Vec<Refused> = Vec::new();
    for asked in SETS {
        let pid = std::process::id().to_string();
        // lint: allow(asset-write) perf's own log, read back and deleted by this module
        let stderr = std::fs::File::create(&log).map_err(|e| format!("{}: {e}", log.display()))?;
        let child = Command::new(perf)
            .args(["record", "-e", &asked.join(","), "-F", &HZ.to_string()])
            .args(["--call-graph", "fp", "-k", "CLOCK_MONOTONIC"])
            .args(["-p", &pid, "-o"])
            .arg(data)
            .stdout(Stdio::null())
            // An unread pipe could stall perf.
            .stderr(stderr)
            .spawn()
            .map_err(|e| format!("cannot run {}: {e}", perf.display()))?;
        let mut child = child;
        // Time to attach or fail.
        std::thread::sleep(Duration::from_millis(500));
        match child.try_wait() {
            Ok(None) => {
                let (perf, data) = (perf.to_path_buf(), data.to_path_buf());
                return Ok(Recording {
                    perf,
                    child,
                    data,
                    log,
                    event: asked[0],
                    asked,
                    refused,
                });
            }
            _ => refused.push((asked, std::fs::read_to_string(&log).unwrap_or_default())),
        }
    }
    Err(refusal(refused.last().map_or("", |(_, said)| said)))
}

impl Recording {
    pub fn stop(
        mut self,
        windows: &[Window],
        own: &str,
    ) -> Result<(Folded, Tally, Counts), String> {
        // lint: allow(subprocess) SIGINT is how perf record is told to finish its file
        let sent = Command::new("kill")
            .args(["-INT", &self.child.id().to_string()])
            .status();
        if !sent.is_ok_and(|s| s.success()) {
            let _ = self.child.kill();
        }
        let _ = self.child.wait();
        let script = Command::new(&self.perf)
            .args([
                "script",
                "-F",
                "time,event,period,ip,sym,dso",
                "--no-inline",
                "-i",
            ])
            .arg(&self.data)
            .output()
            .map_err(|e| format!("perf script: {e}"))?;
        // Newer perfs drop events.
        let listed = Command::new(&self.perf)
            .args(["evlist", "-i"])
            .arg(&self.data)
            .output();
        let listed = match listed {
            Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
            _ => self.asked.join("\n"),
        };
        let recorded = std::fs::read_to_string(&self.log).unwrap_or_default();
        let _ = std::fs::remove_file(&self.data);
        let _ = std::fs::remove_file(&self.log);
        if !script.status.success() {
            let said = String::from_utf8_lossy(&script.stderr);
            return Err(format!(
                "perf script could not read the recording: {}",
                said.trim()
            ));
        }
        let (folded, mut tally, mut counts) =
            parse(&String::from_utf8_lossy(&script.stdout), windows, own);
        let said = format!("{recorded}\n{}", String::from_utf8_lossy(&script.stderr));
        tally.warnings.extend(warnings(&said));
        counts.no_instructions = uncounted(INSTRUCTIONS, &listed, &self.refused, &said);
        counts.no_misses = uncounted(MISSES, &listed, &self.refused, &said);
        Ok((folded, tally, counts))
    }
}

/// `None` when `event` is listed.
fn uncounted(event: &str, listed: &str, refused: &[Refused], said: &str) -> Option<String> {
    if listed.lines().any(|l| l.trim().starts_with(event)) {
        return None;
    }
    let lines = |text: &str| -> Vec<String> {
        let kept = text.lines().map(str::trim);
        kept.filter(|l| !l.is_empty() && *l != "Error:")
            .map(String::from)
            .collect()
    };
    let tried = || refused.iter().filter(|(set, _)| set.contains(&event));
    let naming = tried()
        .map(|(_, said)| said.as_str())
        .chain([said])
        .find_map(|text| lines(text).into_iter().find(|l| l.contains(event)));
    let first = || tried().find_map(|(_, said)| lines(said).into_iter().next());
    Some(
        naming
            .or_else(first)
            .unwrap_or_else(|| format!("perf recorded no {event}")),
    )
}

fn warnings(said: &str) -> Vec<String> {
    let lost = |l: &&str| l.contains("lost") || l.contains("LOST");
    let mut out: Vec<String> = said
        .lines()
        .filter(lost)
        .map(|l| format!("perf: {}", l.trim()))
        .collect();
    out.dedup();
    out
}

fn refusal(stderr: &str) -> String {
    let paranoid = std::fs::read_to_string("/proc/sys/kernel/perf_event_paranoid");
    let level = paranoid.as_deref().map_or("unknown", str::trim);
    let mut out = format!("perf would not record this process: {}", stderr.trim());
    if stderr.contains("paranoid") || stderr.contains("ermission") {
        out.push_str(&format!(
            "\nkernel.perf_event_paranoid is {level}; user-space sampling of your own \
             process needs 2 or lower: sudo sysctl kernel.perf_event_paranoid=2"
        ));
    }
    if stderr.contains("not found for kernel") {
        out.push_str(
            "\nthis perf is a wrapper without the tools for the running kernel: \
                      install linux-tools-$(uname -r) (Ubuntu) or linux-perf (Debian)",
        );
    }
    out
}

pub fn parse(text: &str, windows: &[Window], own: &str) -> (Folded, Tally, Counts) {
    let mut folded = Folded::default();
    let mut tally = Tally::default();
    let mut counts = Counts::default();
    let mut sample: Option<(&str, u64)> = None;
    let mut frames: Vec<(String, String)> = Vec::new();
    let mut flush = |sample: Option<(&str, u64)>, frames: &mut Vec<(String, String)>| {
        if let Some((event, period)) = sample {
            let names: Vec<String> = (frames.iter().rev())
                .map(|(s, image)| trust::frame_name(s, image))
                .collect();
            let counted = counts.count(event, period, names.last().map(String::as_str));
            // Samples, not periods.
            if let (false, Some((sym, image))) = (counted, frames.first()) {
                tally.count(image, sym, own, 1);
                folded.add(&names, 1);
            }
        }
        frames.clear();
    };
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            flush(sample.take(), &mut frames);
            continue;
        }
        let frame = match stamp(line) {
            Some((t, rest)) => {
                flush(sample.take(), &mut frames);
                let Some((period, event, frame)) = header(rest) else {
                    continue;
                };
                sample = window::inside(windows, t).then_some((event, period));
                frame
            }
            None => line,
        };
        frames.extend(parse_frame(frame));
    }
    flush(sample.take(), &mut frames);
    (folded, tally, counts)
}

/// No frame line parses as a stamp.
fn stamp(line: &str) -> Option<(u64, &str)> {
    let (head, rest) = line.split_once(':')?;
    let t = window::parse_stamp(head.trim())?;
    Some((t, rest.trim()))
}

/// `period event: [frame]`
fn header(rest: &str) -> Option<(u64, &str, &str)> {
    let (period, rest) = rest.split_once(char::is_whitespace)?;
    let rest = rest.trim_start();
    let (event, frame) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
    Some((period.parse().ok()?, event.strip_suffix(':')?, frame.trim()))
}

fn parse_frame(line: &str) -> Option<(String, String)> {
    let (ip, rest) = line.split_once(char::is_whitespace)?;
    u64::from_str_radix(ip, 16).ok()?;
    let rest = rest.trim();
    let (sym, image) = match rest.rfind(" (") {
        Some(at) if rest.ends_with(')') => (&rest[..at], &rest[at + 2..rest.len() - 1]),
        _ => (rest, ""),
    };
    Some((sym.trim().to_string(), image.to_string()))
}

#[cfg(test)]
#[path = "perf_tests.rs"]
mod tests;
