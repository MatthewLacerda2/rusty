//! `<name>.wgsl` resolves in `assets/shaders`, else `engine/shaders`.
//! [`STANDARD`] (0) is the renderer's own pair; `n > 0` is cache slot `n - 1`.
//! A module that is missing, lacks entries or fails validation is logged once and draws with the
//! standard pipeline. [`SurfaceShaders::refresh`] drains the write log once per render; a written
//! slot goes stale and rebuilds on its next draw. A variant that discards, moves UVs or vertices
//! builds [`CutPipelines`] reading the same params, so a dissolved fragment casts no shadow and
//! fills no SSAO depth.

mod ahead;
mod build;
#[cfg(any(test, feature = "dev"))]
mod meta;
mod pass;
mod ssil_twins;
mod upkeep;

use std::collections::HashMap;
use std::sync::Arc;

use rusty_core::fs::written::written_since;
use rusty_shadergen::params::ParamLayout;

pub(crate) const STANDARD: usize = 0;

pub(crate) use pass::{Flipped, SolidPass};

pub(crate) use ahead::Compiling;
use build::{Builder, Built};

pub(crate) struct SurfacePipelines {
    pub forward: super::FacedPipeline,
    pub velocity: super::VelocityPipelines,
    pub primed: super::PrimedPipelines,
    pub ssil: super::SsilPipelines,
    pub asked: ssil_twins::Asked,
    pub transparent: super::TransparentPipelines,
    pub depth_postpass: super::DepthPostpassPipelines,
    /// `"Overdraw"`'s count: built on first use, `None` without a baked `fs_overdraw`.
    pub overdraw: Option<crate::passes::overdraw::Counting>,
    pub cut: Option<CutPipelines>,
    /// With a `dissolve` block.
    pub dust: Option<super::FacedPipeline>,
}

pub(crate) struct CutPipelines {
    pub prepass: super::FacedPipeline,
    pub shadow: wgpu::RenderPipeline,
    pub mirrored_shadow: wgpu::RenderPipeline,
    pub two_sided_shadow: super::LazyPipeline,
}

struct Slot {
    name: String,
    pipelines: Option<Arc<SurfacePipelines>>,
    params: ParamLayout,
    animated: bool,
    casts_still: bool,
    stale: bool,
}

pub(crate) struct SurfaceShaders {
    builder: Builder,
    index: HashMap<String, usize>,
    slots: Vec<Slot>,
    builds: usize,
    seen: u64,
    warm: bool,
    ssil_twins: ssil_twins::SsilTwins,
}

impl SurfaceShaders {
    pub(crate) fn new(layouts: [wgpu::PipelineLayout; 3], format: wgpu::TextureFormat) -> Self {
        Self {
            builder: Builder::new(layouts, format),
            index: HashMap::new(),
            slots: Vec::new(),
            builds: 0,
            seen: written_since(u64::MAX).0,
            warm: false,
            ssil_twins: Default::default(),
        }
    }

    #[cfg(test)]
    pub(crate) fn set_dirs(&mut self, dirs: Vec<String>) {
        self.builder.dirs = dirs;
    }

    pub(crate) fn pipeline_id(&mut self, device: &wgpu::Device, shader: Option<&str>) -> usize {
        let Some(name) = shader else {
            return STANDARD;
        };
        let slot = self.slot_of(name);
        if self.slots[slot].stale {
            self.rebuild(device, slot);
        }
        match self.slots[slot].pipelines {
            Some(_) => slot + 1,
            None => STANDARD,
        }
    }

    fn slot_of(&mut self, name: &str) -> usize {
        if let Some(&i) = self.index.get(name) {
            return i;
        }
        self.slots.push(Slot {
            name: name.to_owned(),
            pipelines: None,
            params: ParamLayout::default(),
            animated: false,
            casts_still: false,
            stale: true,
        });
        self.index.insert(name.to_owned(), self.slots.len() - 1);
        self.slots.len() - 1
    }

    pub(crate) fn params(&self, id: usize) -> Option<&ParamLayout> {
        let slot = self.slots.get(id.checked_sub(1)?)?;
        (!slot.params.params.is_empty()).then_some(&slot.params)
    }

    pub(crate) fn built_params(&self, shader: &str) -> Option<&ParamLayout> {
        self.params(self.index.get(shader)? + 1)
    }

    #[cfg(test)]
    pub(crate) fn builds(&self) -> usize {
        self.builds
    }

    fn get(&self, id: usize) -> Option<&Arc<SurfacePipelines>> {
        self.slots.get(id.checked_sub(1)?)?.pipelines.as_ref()
    }

    pub(crate) fn cut(&self, id: usize) -> Option<&CutPipelines> {
        self.get(id)?.cut.as_ref()
    }

    pub(crate) fn dust(&self, id: usize) -> Option<&super::FacedPipeline> {
        self.get(id)?.dust.as_ref()
    }

    pub(crate) fn animated(&self, id: usize) -> bool {
        let slot = id.checked_sub(1).and_then(|i| self.slots.get(i));
        slot.is_some_and(|s| s.animated)
    }

    pub(crate) fn casts_still(&self, id: usize) -> bool {
        let slot = id.checked_sub(1).and_then(|i| self.slots.get(i));
        slot.is_some_and(|s| s.casts_still)
    }

    #[cfg(all(test, feature = "dev"))]
    pub(crate) fn overdraw_counted(&self, id: usize) -> Option<bool> {
        self.get(id).map(|p| p.overdraw.is_some())
    }

    fn rebuild(&mut self, device: &wgpu::Device, i: usize) {
        self.builds += 1;
        crate::gpu::ops::pipeline_built();
        let built = self.builder.build(device, &self.slots[i].name);
        self.install(i, built);
        if self.warm {
            self.warm_slot(i);
        }
    }

    fn install(&mut self, i: usize, built: Result<Built, String>) {
        let slot = &mut self.slots[i];
        let built = built
            .map_err(|e| {
                log::warn!(
                    "[Render] surface shader {:?}: {e}; using the standard shader",
                    slot.name
                );
            })
            .ok();
        let (pipelines, params, clock) = match built {
            Some((pipelines, params, clock)) => (Some(Arc::new(pipelines)), params, clock),
            None => (None, ParamLayout::default(), [false; 2]),
        };
        (slot.pipelines, slot.params) = (pipelines, params);
        [slot.animated, slot.casts_still] = clock;
        slot.stale = false;
    }
}

#[cfg(test)]
mod ahead_gpu_tests;
#[cfg(test)]
#[path = "../tests/cut_depth_tests.rs"]
pub(crate) mod cut_depth_tests;
#[cfg(test)]
#[path = "../tests/gameplay_blocks_tests.rs"]
mod gameplay_blocks_tests;
#[cfg(test)]
#[path = "../tests/mask_tests.rs"]
pub(crate) mod mask_tests;
#[cfg(test)]
#[path = "../tests/params_tests.rs"]
mod params_tests;
#[cfg(test)]
#[path = "../tests/priming/rank_tests.rs"]
mod priming_rank_tests;
#[cfg(test)]
#[path = "../tests/priming/scroll_tests.rs"]
mod priming_scroll_tests;
#[cfg(test)]
#[path = "../tests/priming/walls_tests.rs"]
mod priming_tests;
#[cfg(test)]
#[path = "../tests/rebake_tests.rs"]
mod rebake_tests;
#[cfg(test)]
mod ssil_twins_gpu_tests;
#[cfg(test)]
#[path = "../tests/surface_tests.rs"]
mod surface_tests;
