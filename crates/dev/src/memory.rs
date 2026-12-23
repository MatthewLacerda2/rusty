pub fn rss_peak_bytes() -> Option<u64> {
    peak()
}

/// Starts the peak over at what is resident now, so [`rss_peak_bytes`] is what came after.
/// `false` where the system refuses (and off Linux): the peak then keeps its history.
pub fn reset_rss_peak() -> bool {
    reset_peak()
}

pub fn rss_now_bytes() -> Option<u64> {
    now()
}

#[cfg(test)]
mod decoded_gpu_tests;
mod heap;
#[cfg(test)]
mod lightmaps_gpu_tests;
#[cfg(test)]
mod streamed_gpu_tests;
#[cfg(test)]
mod textures_gpu_tests;
pub use heap::{heap, Heap};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Machine {
    pub available: u64,
    pub total: u64,
}

pub fn machine() -> Option<Machine> {
    machine_now()
}

#[cfg(target_os = "linux")]
fn peak() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    kb_line(&status, "VmHWM:")
}

#[cfg(target_os = "linux")]
fn reset_peak() -> bool {
    // lint: allow(asset-write) the kernel's own control file: 5 resets the peak resident size
    std::fs::write("/proc/self/clear_refs", "5").is_ok()
}

#[cfg(target_os = "linux")]
fn now() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    kb_line(&status, "VmRSS:")
}

#[cfg(target_os = "linux")]
fn machine_now() -> Option<Machine> {
    let info = std::fs::read_to_string("/proc/meminfo").ok()?;
    let host = Machine {
        available: kb_line(&info, "MemAvailable:")?,
        total: kb_line(&info, "MemTotal:")?,
    };
    let own = std::fs::read_to_string("/proc/self/cgroup").unwrap_or_default();
    let capped = cgroup::own_path(&own).and_then(|p| cgroup::bound(cgroup::ROOT.as_ref(), p));
    Some(capped.map_or(host, |cap| host.within(cap)))
}

impl Machine {
    pub fn within(self, cap: Machine) -> Machine {
        Machine {
            available: self.available.min(cap.available),
            total: self.total.min(cap.total),
        }
    }
}

#[cfg(any(target_os = "linux", test))]
fn kb_line(text: &str, key: &str) -> Option<u64> {
    let line = text.lines().find(|l| l.starts_with(key))?;
    let kb: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(kb * 1024)
}

#[cfg(any(target_os = "linux", test))]
mod cgroup;

#[cfg(not(target_os = "linux"))]
fn peak() -> Option<u64> {
    None
}

#[cfg(not(target_os = "linux"))]
fn reset_peak() -> bool {
    false
}

#[cfg(not(target_os = "linux"))]
fn now() -> Option<u64> {
    None
}

#[cfg(not(target_os = "linux"))]
fn machine_now() -> Option<Machine> {
    None
}

#[cfg(test)]
mod tests;
