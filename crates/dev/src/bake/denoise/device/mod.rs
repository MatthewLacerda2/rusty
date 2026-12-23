//! OIDN's GPU device, one shared by a GPU bake's workers, given up for good when it fails.

use std::ffi::c_int;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use super::ffi::{self, Api};

/// The driver's context and the filter's weights, erring high.
const DEVICE: u64 = 256 << 20;

/// The two FLOAT3 images of `Device::run_copied`.
const PER_TEXEL: u64 = 2 * std::mem::size_of::<[f32; 3]>() as u64;

/// The VRAM estimate's row, charts up to `side`² texels: 0 where no device of `kinds` opens.
pub fn vram(api: Option<&'static Api>, kinds: &[DeviceKind], side: u32) -> u64 {
    if api.and_then(|api| open(api, kinds).ok()).is_none() {
        return 0;
    }
    let texels = (side as usize).pow(2);
    DEVICE + texels as u64 * PER_TEXEL + super::budget::scratch(texels)
}

rusty_core::named_enum! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum DeviceKind {
        Cpu = "CPU",
        Cuda = "CUDA",
        Hip = "HIP",
        Sycl = "SYCL",
    }
}

impl DeviceKind {
    pub const GPUS: [Self; 3] = [Self::Cuda, Self::Hip, Self::Sycl];

    /// `oidn.h`'s `OIDNDeviceType`.
    pub(super) fn code(self) -> c_int {
        match self {
            Self::Cpu => 1,
            Self::Sycl => 2,
            Self::Cuda => 3,
            Self::Hip => 4,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Used {
    pub gpu: bool,
    /// Why a bake on the GPU denoised on the CPU.
    pub fallback: Option<String>,
}

#[derive(Default)]
enum State {
    #[default]
    Off,
    Wanted(Vec<DeviceKind>),
    Open(ffi::Device),
    Failed(String),
}

#[derive(Default)]
pub struct Gpu(Mutex<State>);

impl Gpu {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The device opens with the first chart, the first of `kinds` that does.
    pub fn want(&self, kinds: &[DeviceKind]) {
        *self.state() = State::Wanted(kinds.to_vec());
    }

    pub fn leave(&self) {
        *self.state() = State::Off;
    }

    pub fn used(&self) -> Used {
        match &*self.state() {
            State::Off => Used::default(),
            State::Wanted(_) | State::Open(_) => Used {
                gpu: true,
                fallback: None,
            },
            State::Failed(why) => Used {
                gpu: false,
                fallback: Some(why.clone()),
            },
        }
    }

    /// The run's time, a wait for the device not in it; `None`: the CPU's cleans this one.
    pub fn lightmap(
        &self,
        api: &'static Api,
        color: &mut [[f32; 3]],
        output: &mut [[f32; 3]],
        size: u32,
        directional: bool,
    ) -> Option<Duration> {
        let mut state = self.state();
        if let State::Wanted(kinds) = &*state {
            *state = match open(api, kinds) {
                Ok(device) => State::Open(device),
                Err(why) => give_up(why),
            };
        }
        let State::Open(device) = &mut *state else {
            return None;
        };
        let from = Instant::now();
        match device.lightmap(color, output, size, directional) {
            Ok(()) => Some(from.elapsed()),
            Err(why) => {
                *state = give_up(why);
                None
            }
        }
    }
}

fn open(api: &'static Api, kinds: &[DeviceKind]) -> Result<ffi::Device, String> {
    let mut failed = Vec::new();
    for &kind in kinds {
        match api.gpu(kind) {
            Ok(device) => return Ok(device),
            Err(why) => failed.push(format!("{kind}: {why}")),
        }
    }
    Err(format!("no GPU device opened ({})", failed.join("; ")))
}

fn give_up(why: String) -> State {
    log::warn!("[LightmapBake] OIDN runs on the CPU, not the GPU: {why}");
    State::Failed(why)
}

#[cfg(test)]
mod tests;
