use super::cascades::MAX_CASCADES;
use super::casters::{CasterFrame, Gather, LightVolume, Sweep};
use super::kept::{self, Patch};
use super::ShadowRenderer;
use crate::gpu::ops::CountedEncoder as _;
use crate::lod::LodSelection;
use crate::timing::GpuPass;

/// A cascade whose static casters are drawn again: all of them, or those of some patches.
struct Redraw {
    cascade: usize,
    patches: Option<Vec<Patch>>,
}

impl Redraw {
    fn whole(cascade: usize) -> Self {
        Self {
            cascade,
            patches: None,
        }
    }
}

impl ShadowRenderer {
    pub(super) fn render_cascades(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        frame: &CasterFrame,
        lod: &LodSelection,
    ) {
        if self.cascades.is_empty() {
            return;
        }
        let keeps = self.keeps_by_view;
        let redraws = self.stale_layers(frame, lod);
        for redraw in &redraws {
            self.copied[redraw.cascade] = false;
        }
        self.draw_statics(
            encoder,
            (frame, lod),
            &redraws,
            (keeps, |s| &s.static_layers),
        );
        self.copy_static_layers(encoder);
        self.draw_dynamics(encoder, (frame, lod), keeps);
        self.draw_grass(encoder, frame);
    }

    /// What the static layers must draw to hold this frame's shadows, noted as drawn.
    fn stale_layers(&mut self, frame: &CasterFrame, lod: &LodSelection) -> Vec<Redraw> {
        let changed = self.kept.follow(frame, lod);
        if !changed.nothing() {
            // A layer no cascade uses now misses the change.
            self.static_cache[self.cascades.len()..MAX_CASCADES].fill(None);
        }
        let mut redraws = Vec::new();
        for (cascade, c) in self.cascades.iter().enumerate() {
            let key = Some((frame.statics, c.light_space, self.sun_statics));
            let patches = match self.static_cache[cascade] == key {
                true => kept::patches(&changed, c.light_space, self.cascade_size),
                false => None,
            };
            self.static_cache[cascade] = key;
            if patches.as_ref().is_none_or(|p| !p.is_empty()) {
                redraws.push(Redraw { cascade, patches });
            }
        }
        redraws
    }

    /// A capture fits its cascades to a face no later frame looks through, so its statics go
    /// straight into the active layers: the frame's kept bakes stay the camera's.
    pub(super) fn render_capture_cascades(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        frame: &CasterFrame,
        lod: &LodSelection,
    ) {
        if self.cascades.is_empty() {
            return;
        }
        let all: Vec<Redraw> = (0..self.cascades.len()).map(Redraw::whole).collect();
        self.copied[..all.len()].fill(false);
        self.draw_statics(encoder, (frame, lod), &all, (false, |s| &s.active_layers));
        self.draw_dynamics(encoder, (frame, lod), false);
    }

    /// Clears what `redraws` names in `layers` and draws the static casters into it: the baked
    /// ones and, when it `keeps` them, those that follow the camera.
    fn draw_statics(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        (frame, lod): (&CasterFrame, &LodSelection),
        redraws: &[Redraw],
        (keeps, layers): (bool, fn(&Self) -> &[wgpu::TextureView]),
    ) {
        if redraws.is_empty() {
            return;
        }
        let light_space = |r: &Redraw| self.cascades[r.cascade].light_space;
        let volumes = redraws.iter().flat_map(|r| match &r.patches {
            None => vec![LightVolume::open(light_space(r))],
            Some(patches) => {
                let part = |p: &Patch| p.volume(light_space(r), self.cascade_size);
                patches.iter().map(|p| LightVolume::open(part(p))).collect()
            }
        });
        let volumes: Vec<LightVolume> = volumes.collect();
        let gather = Gather {
            baked: self.sun_statics,
            unkept: keeps.then_some(&[]),
            ..Gather::new(Sweep::Static, lod)
        };
        let batches = match self.sun_statics || keeps {
            true => self.prepare_casters(frame, gather, &volumes),
            false => volumes.iter().map(|_| Vec::new()).collect(),
        };
        let mut batches = batches.iter();
        for Redraw { cascade, patches } in redraws {
            let whole = patches.is_none();
            let view = &layers(self)[*cascade];
            let mut pass = depth_pass(encoder, frame, "Shadow Static Pass", view, whole);
            let count = patches.as_ref().map_or(1, Vec::len);
            for (i, batches) in batches.by_ref().take(count).enumerate() {
                if let Some(Patch { from, to }) = patches.as_ref().map(|p| p[i]) {
                    let [w, h] = [to[0] - from[0], to[1] - from[1]];
                    pass.set_scissor_rect(from[0], from[1], w, h);
                    self.atlas.blit.clear(&mut pass);
                }
                self.draw_casters(&mut pass, frame, batches, Sweep::Static, *cascade);
            }
        }
    }

    fn draw_dynamics(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        (frame, lod): (&CasterFrame, &LodSelection),
        keeps: bool,
    ) {
        let all = self.cascades.iter();
        let all: Vec<LightVolume> = all.map(|c| LightVolume::open(c.light_space)).collect();
        let each_frame = self.kept.each_frame().to_vec();
        let gather = Gather {
            unkept: keeps.then_some(&each_frame),
            ..Gather::new(Sweep::Dynamic, lod)
        };
        let batches = self.prepare_casters(frame, gather, &all);
        for (i, batches) in batches.iter().enumerate() {
            if batches.is_empty() {
                continue;
            }
            self.copied[i] = false;
            let view = &self.active_layers[i];
            let mut pass = depth_pass(encoder, frame, "Shadow Dynamic Pass", view, false);
            self.draw_casters(&mut pass, frame, batches, Sweep::Dynamic, i);
        }
    }

    /// Neighbours go in one copy.
    fn copy_static_layers(&mut self, encoder: &mut wgpu::CommandEncoder) {
        let count = self.cascades.len();
        let mut first = 0;
        for run in self.copied[..count].chunk_by(|a, b| a == b) {
            if !run[0] {
                self.copy_layers(encoder, first, run.len());
            }
            first += run.len();
        }
        self.copied[..count].fill(true);
    }

    fn copy_layers(&self, encoder: &mut wgpu::CommandEncoder, first: usize, count: usize) {
        let layers = |texture| wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d {
                z: first as u32,
                ..wgpu::Origin3d::ZERO
            },
            aspect: wgpu::TextureAspect::All,
        };
        encoder.counted_copy_texture_to_texture(
            layers(&self.static_texture),
            layers(&self.active_texture),
            wgpu::Extent3d {
                width: self.cascade_size,
                height: self.cascade_size,
                depth_or_array_layers: count as u32,
            },
        );
    }
}

pub(super) fn depth_pass<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    frame: &CasterFrame,
    label: &str,
    view: &'a wgpu::TextureView,
    clear: bool,
) -> wgpu::RenderPass<'a> {
    let load = if clear {
        // lint: allow(depth-direction) a shadow map keeps ordinary depth, its own short range
        wgpu::LoadOp::Clear(1.0)
    } else {
        wgpu::LoadOp::Load
    };
    encoder.counted_render_pass(&wgpu::RenderPassDescriptor {
        multiview_mask: None,
        label: Some(label),
        color_attachments: &[],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view,
            depth_ops: Some(wgpu::Operations {
                load,
                store: wgpu::StoreOp::Store,
            }),
            stencil_ops: None,
        }),
        timestamp_writes: frame.timer.writes(GpuPass::Shadows),
        occlusion_query_set: None,
    })
}
