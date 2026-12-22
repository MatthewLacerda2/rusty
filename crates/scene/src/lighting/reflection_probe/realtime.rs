//! Unity's probe modes, and `Reflection.Render`'s ledger.

use std::cell::RefCell;

use serde::{Deserialize, Serialize};

use super::ReflectionProbeSet;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProbeMode {
    #[default]
    Baked,
    Realtime,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RefreshMode {
    OnAwake,
    #[default]
    EveryFrame,
    ViaScripting,
}

/// Unity's name.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TimeSlicing {
    #[default]
    AllFacesAtOnce,
    IndividualFaces,
    NoTimeSlicing,
}

impl TimeSlicing {
    pub const ALL: [Self; 3] = [
        Self::AllFacesAtOnce,
        Self::IndividualFaces,
        Self::NoTimeSlicing,
    ];

    /// Case-insensitive.
    pub fn named(name: &str) -> Option<Self> {
        named(&Self::ALL, name)
    }
}

impl ProbeMode {
    pub const ALL: [Self; 2] = [Self::Baked, Self::Realtime];

    pub fn named(name: &str) -> Option<Self> {
        named(&Self::ALL, name)
    }
}

impl RefreshMode {
    pub const ALL: [Self; 3] = [Self::OnAwake, Self::EveryFrame, Self::ViaScripting];

    /// Case-insensitive.
    pub fn named(name: &str) -> Option<Self> {
        named(&Self::ALL, name)
    }
}

fn named<T: Copy + std::fmt::Debug>(all: &[T], name: &str) -> Option<T> {
    all.iter()
        .copied()
        .find(|v| format!("{v:?}").eq_ignore_ascii_case(name))
}

/// `"A"`, `"B"` or `"C"`.
pub fn listed<T: std::fmt::Debug>(all: &[T]) -> String {
    let names: Vec<String> = all.iter().map(|v| format!("\"{v:?}\"")).collect();
    match names.split_last() {
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} or {last}", rest.join(", ")),
        None => String::new(),
    }
}

/// Ids count from 1; one is finished once issued and no longer pending. A `RefCell`: the
/// renderer answers through `&Scene`.
#[derive(Clone, Debug, Default)]
pub struct ProbeRenders(RefCell<Renders>);

#[derive(Clone, Debug, Default)]
struct Renders {
    issued: u32,
    pending: Vec<(u32, usize)>,
}

impl ProbeRenders {
    pub fn request(&self, index: usize) -> u32 {
        let mut r = self.0.borrow_mut();
        r.issued += 1;
        let id = r.issued;
        r.pending.push((id, index));
        id
    }

    pub fn is_finished(&self, id: u32) -> bool {
        let r = self.0.borrow();
        id >= 1 && id <= r.issued && !r.pending.iter().any(|&(p, _)| p == id)
    }

    /// The newest id.
    pub fn issued(&self) -> u32 {
        self.0.borrow().issued
    }

    /// Later requests wait.
    pub fn finish_through(&self, index: usize, id: u32) {
        (self.0.borrow_mut().pending).retain(|&(p, i)| i != index || p > id);
    }

    /// Each probe once, oldest request first.
    pub fn waiting(&self) -> Vec<usize> {
        let mut out: Vec<usize> = Vec::new();
        for &(_, index) in &self.0.borrow().pending {
            if !out.contains(&index) {
                out.push(index);
            }
        }
        out
    }

    /// Done, or dropped: the probe is gone or baked.
    pub fn finish(&self, index: usize) {
        self.0.borrow_mut().pending.retain(|&(_, i)| i != index);
    }

    /// Its renders are dropped; the probes after it move down.
    pub(super) fn removed(&self, index: usize) {
        self.finish(index);
        for (_, i) in &mut self.0.borrow_mut().pending {
            *i -= usize::from(*i > index);
        }
    }

    pub(super) fn clear(&self) {
        self.0.borrow_mut().pending.clear();
    }
}

impl ReflectionProbeSet {
    /// Unity's `RenderProbe()`.
    pub fn request_render(&self, index: usize) -> Option<u32> {
        let probe = self.probes.get(index)?;
        (probe.mode == ProbeMode::Realtime).then(|| self.renders.request(index))
    }
}
