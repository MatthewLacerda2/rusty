//! The rule: the scene's Lightmapper, the adapter found and its video memory give one tracer,
//! or a refusal.

use std::fmt;

use crate::bake::progress::format;
use rusty_render::rays::bake::backend::{GpuFacts, VramEstimate};
use rusty_scene::lighting::bake_status::BakeAsk;
use rusty_scene::lighting::settings::{BakeSettings, Lightmapper};

/// Which tracer a bake runs on, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ran {
    /// The adapter's name; `None` on the CPU.
    pub gpu: Option<String>,
    pub why: String,
}

impl Ran {
    pub fn cpu(why: impl Into<String>) -> Self {
        Self {
            gpu: None,
            why: why.into(),
        }
    }
}

impl fmt::Display for Ran {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.gpu {
            Some(name) => write!(f, "lightmapper GPU, {name} ({})", self.why),
            None => write!(f, "lightmapper CPU ({})", self.why),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub ran: Ran,
    pub warning: Option<String>,
}

impl From<Ran> for Choice {
    fn from(ran: Ran) -> Self {
        Self { ran, warning: None }
    }
}

/// What a bake on the GPU takes.
#[derive(Clone, Copy, Debug)]
pub struct Needs {
    pub vram: VramEstimate,
    /// Its peak in the machine's RAM, beside the machine's total.
    pub ram: u64,
    pub machine: Option<u64>,
}

const NO_GPU: &str = "lightmapper is \"GPU\" and no GPU was found, not even a software one: \
    install its Vulkan driver, or set lightmapper = \"Auto\" or \"CPU\"";

pub fn choose(
    settings: &BakeSettings,
    gpu: Option<&GpuFacts>,
    needs: Needs,
    ask: BakeAsk,
) -> Result<Choice, String> {
    let auto = match settings.lightmapper {
        Lightmapper::Cpu => return Ok(Ran::cpu("the scene's setting").into()),
        Lightmapper::Auto => true,
        Lightmapper::Gpu => false,
    };
    let gpu = match gpu {
        None if auto => return Ok(Ran::cpu("Auto: there is no GPU").into()),
        None => return Err(NO_GPU.into()),
        Some(g) if auto && g.software => {
            let why = format!("Auto: only a software adapter, {}", g.name);
            return Ok(Ran::cpu(why).into());
        }
        Some(g) => g,
    };
    if let Some(why) = never(gpu, needs) {
        if auto {
            return Ok(Ran::cpu(format!("Auto: {why}")).into());
        }
        return Err(format!(
            "lightmapper is \"GPU\" and {why}: bake fewer static triangles, or set \
             lightmapper = \"CPU\""
        ));
    }
    if let Some(total) = needs.machine.filter(|&total| auto && needs.ram > total) {
        let (ram, total) = (gb(needs.ram), gb(total));
        let why = format!("Auto: the GPU bake holds {ram} of RAM, past the {total} there is");
        return Ok(Ran::cpu(why).into());
    }
    fits(gpu, auto, needs.vram, ask)
}

/// Why `gpu` cannot hold the scene, whatever memory is free.
fn never(gpu: &GpuFacts, needs: Needs) -> Option<String> {
    let (what, bytes) = needs.vram.largest;
    (bytes > gpu.buffer).then(|| {
        let (bytes, most) = (gb(bytes), gb(gpu.buffer));
        format!(
            "the scene's {what} take {bytes}, past the {most} {} holds in one buffer",
            gpu.name
        )
    })
}

/// `gpu`'s memory checked against the estimate.
fn fits(gpu: &GpuFacts, auto: bool, needs: VramEstimate, ask: BakeAsk) -> Result<Choice, String> {
    let why = match auto {
        true => "Auto: a GPU was found",
        false => "the scene's setting",
    };
    let on_gpu = |warning| Choice {
        ran: Ran {
            gpu: Some(gpu.name.clone()),
            why: why.into(),
        },
        warning,
    };
    let Some(vram) = gpu.vram else {
        return Ok(on_gpu(None));
    };
    let (peak, name) = (needs.peak(), &gpu.name);
    let total = format!("{} {name} has in all", gb(vram.total));
    match vram.free {
        _ if peak > vram.total => {
            let has = total + if vram.free.is_none() { UNKNOWN } else { "" };
            if auto {
                let why = format!("Auto: the GPU bake needs {}, past the {has}", gb(peak));
                return Ok(Ran::cpu(why).into());
            }
            Err(past(needs, &has, ""))
        }
        None => Ok(on_gpu(Some(format!(
            "this lightmap bake needs about {} of GPU memory of the {total}{UNKNOWN}",
            gb(peak)
        )))),
        Some(free) if peak <= free => Ok(on_gpu(None)),
        Some(free) => {
            let has = format!("{} {name} has free", gb(free));
            match ask.ignore_vram_warning {
                true => Ok(on_gpu(Some(past(needs, &has, "")))),
                false => Err(past(needs, &has, ANYWAY)),
            }
        }
    }
}

const UNKNOWN: &str = " (how much is free is unknown: the driver does not say)";
const ANYWAY: &str = ", or ask again with { ignoreVramWarning = true } to bake on the GPU anyway";

/// In MB under a gigabyte, where a small bake's parts would all read 0.0 GB.
fn gb(bytes: u64) -> String {
    match bytes < 1 << 30 {
        true => format!("{} MB", bytes.div_ceil(1 << 20)),
        false => format::gb(bytes),
    }
}

/// Names no density: texels go up a chunk at a time, so `texelsPerUnit` changes nothing here.
fn past(needs: VramEstimate, has: &str, more: &str) -> String {
    let rows = needs.rows().into_iter();
    let rows = rows.filter(|r| r.1 > 0 || r.0 != "the denoiser");
    let rows: Vec<String> = rows.map(|(what, b)| format!("{what} {}", gb(b))).collect();
    format!(
        "this lightmap bake needs about {} of GPU memory at its peak ({}), more than the {has}: \
         free some (another program's, or fewer static triangles), set lightmapper = \"CPU\"{more}",
        gb(needs.peak()),
        rows.join(", "),
    )
}

#[cfg(test)]
#[path = "choose_never_tests.rs"]
mod never_tests;
#[cfg(test)]
#[path = "choose_tests.rs"]
mod tests;
