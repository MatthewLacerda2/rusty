use super::super::casters::{CasterFrame, Gather, LightVolume, Sweep};
use super::super::sweeps::depth_pass;
use super::super::ShadowRenderer;
use super::Tile;
use crate::gpu::ops::{remade, KeptList};
use crate::lod::LodSelection;
use crate::scene::OcclusionBinding;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::passes::shadows) struct AtlasBake {
    pub cached: u32,
    pub rebaked: u32,
}

impl ShadowRenderer {
    pub(in crate::passes::shadows) fn render_atlas(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        frame: &CasterFrame,
        lod: &LodSelection,
    ) -> AtlasBake {
        let tiles = std::mem::take(&mut self.atlas.frame_tiles);
        let bake = self.bake_static_tiles(encoder, frame, lod, &tiles);
        if !tiles.is_empty() {
            // With nothing casting per frame, no tile has a batch to find.
            let batches = match frame.objects.any_per_frame_caster() {
                true => {
                    remade(KeptList::AtlasCasters);
                    let pvs = &frame.objects.occlusion;
                    let volumes: Vec<LightVolume> = tiles.iter().map(|t| volume(pvs, t)).collect();
                    self.prepare_casters(frame, Gather::new(Sweep::AtlasDynamic, lod), &volumes)
                }
                false => tiles.iter().map(|_| Vec::new()).collect(),
            };
            let scene = frame.statics;
            let clean = &self.atlas.clean_tiles;
            let fresh = self.atlas.fresh;
            // A tile no dynamic caster reaches, whose active texels hold its bake, is left as
            // it is.
            let work: Vec<usize> = (0..tiles.len())
                .filter(|&i| fresh || !batches[i].is_empty() || !clean.holds(scene, &tiles[i]))
                .collect();
            if !work.is_empty() {
                let view = &self.atlas.view;
                let mut pass = depth_pass(encoder, frame, "Shadow Atlas Pass", view, fresh);
                for &i in &work {
                    focus(&mut pass, &tiles[i]);
                    self.atlas.blit.copy(&mut pass);
                    self.draw_casters(&mut pass, frame, &batches[i], Sweep::AtlasDynamic, i);
                }
            }
            self.atlas.fresh &= work.is_empty();
            // Drawn over: clean again only when nothing dynamic was drawn.
            for &i in &work {
                self.atlas.clean_tiles.forget(&tiles[i]);
                if batches[i].is_empty() {
                    self.atlas.clean_tiles.commit(scene, [tiles[i]]);
                }
            }
        }
        self.atlas.frame_tiles = tiles;
        bake
    }

    fn bake_static_tiles(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        frame: &CasterFrame,
        lod: &LodSelection,
        tiles: &[Tile],
    ) -> AtlasBake {
        let scene = frame.statics;
        let stale = self.atlas.static_tiles.stale(scene, tiles);
        let bake = AtlasBake {
            cached: (tiles.len() - stale.len()) as u32,
            rebaked: stale.len() as u32,
        };
        if stale.is_empty() {
            return bake;
        }
        let drawn: Vec<usize> = stale
            .iter()
            .copied()
            .filter(|&i| tiles[i].statics)
            .collect();
        let pvs = &frame.objects.occlusion;
        let volumes: Vec<LightVolume> = drawn.iter().map(|&i| volume(pvs, &tiles[i])).collect();
        let batches = match volumes.is_empty() {
            true => Vec::new(),
            false => self.prepare_casters(frame, Gather::new(Sweep::AtlasStatic, lod), &volumes),
        };
        let mut drawn_batches = batches.iter().flatten();
        self.atlas.coarse |= drawn_batches.any(|batch| batch.coarser(frame));
        {
            let view = &self.atlas.static_view;
            let mut pass = depth_pass(encoder, frame, "Shadow Atlas Static Pass", view, false);
            for &i in &stale {
                focus(&mut pass, &tiles[i]);
                self.atlas.blit.clear(&mut pass);
            }
            for (&i, batches) in drawn.iter().zip(&batches) {
                focus(&mut pass, &tiles[i]);
                self.draw_casters(&mut pass, frame, batches, Sweep::AtlasStatic, i);
            }
        }
        let rebaked = stale.iter().map(|&i| tiles[i]);
        self.atlas.static_tiles.commit(scene, rebaked);
        // The active atlas's copy of a re-baked tile is the old bake's.
        stale
            .iter()
            .for_each(|&i| self.atlas.clean_tiles.forget(&tiles[i]));
        bake
    }
}

pub(super) fn volume(pvs: &OcclusionBinding, tile: &Tile) -> LightVolume {
    LightVolume {
        view_proj: tile.view_proj,
        row: tile.statics.then(|| pvs.shadow_row(tile.light)).flatten(),
    }
}

fn focus(pass: &mut wgpu::RenderPass, tile: &Tile) {
    let [x, y] = tile.origin;
    let size = tile.size as f32;
    pass.set_viewport(x as f32, y as f32, size, size, 0.0, 1.0);
    pass.set_scissor_rect(x, y, tile.size, tile.size);
}
