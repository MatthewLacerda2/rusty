mod alloc;
mod blit;
mod cache;
mod capture;
mod hysteresis;
mod plan;
mod share;
mod slot;
mod slots;
mod sweep;
mod view;
use crate::gpu::ops::{CountedDevice as _, CountedQueue as _};
pub(crate) use capture::{Around, CaptureTiles, Held};
pub(crate) use plan::{plan, wanted_texels, AtlasPlan, Tile, MAX_TILES};
pub(crate) use slots::ShadowSlots;
pub(crate) use view::{Frame, Reach};

use super::casters::CasterBuffer;
use super::LIGHT_SPACE_STRIDE;
use blit::TileBlit;
use cache::StaticTiles;
use rusty_core::settings::quality::ShadowQuality;
use rusty_scene::Scene;

/// Both atlases'.
pub(crate) fn bytes(side: u32) -> u64 {
    texel_bytes(u64::from(side).pow(2))
}

pub(super) fn texel_bytes(texels: u64) -> u64 {
    // `Depth32Float`.
    texels * 2 * 4
}

/// Texels a side of the atlas while no lamp needs it.
const STAND_IN: u32 = 1;

#[repr(C)]
#[derive(Copy, Clone, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct ShadowTile {
    pub view_proj: [f32; 16],
    /// In atlas UVs: xy the top-left, zw the size.
    pub rect: [f32; 4],
    /// x: the world size of a texel one metre from the light.
    pub params: [f32; 4],
}

impl ShadowTile {
    fn new(tile: &Tile, side: u32) -> Self {
        let atlas = side as f32;
        let [x, y] = tile.origin.map(|v| v as f32 / atlas);
        let size = tile.size as f32 / atlas;
        Self {
            view_proj: tile.view_proj.to_cols_array(),
            rect: [x, y, size, size],
            params: [tile.texel, 0.0, 0.0, 0.0],
        }
    }
}

pub(crate) struct ShadowAtlas {
    device: wgpu::Device,
    /// Texels a side once made.
    side: u32,
    pub(super) texture: wgpu::Texture,
    pub view: wgpu::TextureView,
    _static_texture: wgpu::Texture,
    static_view: wgpu::TextureView,
    static_tiles: StaticTiles,
    clean_tiles: StaticTiles,
    fresh: bool,
    pub(crate) slots: ShadowSlots,
    pub(crate) capture: CaptureTiles,
    pub(super) blit: TileBlit,
    pub tiles: wgpu::Buffer,
    light_space: wgpu::Buffer,
    pub(super) global: wgpu::BindGroup,
    pub(super) static_casters: CasterBuffer,
    pub(super) dynamic_casters: CasterBuffer,
    frame_tiles: Vec<Tile>,
    /// Bytes.
    pub(crate) wanted: u64,
}

impl ShadowAtlas {
    pub(super) fn new(
        device: &wgpu::Device,
        [global_layout, entity_layout]: [&wgpu::BindGroupLayout; 2],
        time_buffer: &wgpu::Buffer,
        blit_shader: &wgpu::ShaderModule,
    ) -> Self {
        let ([texture, static_texture], [view, static_view]) = depth_textures(device, STAND_IN);
        let blit = TileBlit::new(device, blit_shader, &static_view);
        let buffer = |label, size, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let tile_bytes = std::mem::size_of::<ShadowTile>() as u64;
        // `MAX_TILES` long, so the forward group never rebuilds.
        let tiles = buffer(
            "Shadow Atlas Tiles",
            tile_bytes * MAX_TILES as u64,
            wgpu::BufferUsages::STORAGE,
        );
        let light_space = buffer(
            "Shadow Atlas Light Space",
            LIGHT_SPACE_STRIDE * MAX_TILES as u64,
            wgpu::BufferUsages::UNIFORM,
        );
        let global = super::layouts::global_group(device, global_layout, &light_space, time_buffer);
        Self {
            device: device.clone(),
            side: ShadowQuality::default().lamp_atlas_resolution,
            texture,
            view,
            _static_texture: static_texture,
            static_view,
            static_tiles: StaticTiles::default(),
            clean_tiles: StaticTiles::default(),
            fresh: true,
            slots: ShadowSlots::default(),
            capture: CaptureTiles::default(),
            blit,
            tiles,
            light_space,
            global,
            static_casters: CasterBuffer::new(device, entity_layout),
            dynamic_casters: CasterBuffer::new(device, entity_layout),
            frame_tiles: Vec::new(),
            wanted: 0,
        }
    }

    /// A made atlas of another size is made again, empty.
    pub(super) fn resize(&mut self, side: u32) {
        self.side = side;
        self.hold(self.is_made());
    }

    /// Makes the atlas, or lets it go for a stand-in of one texel.
    pub(super) fn hold(&mut self, made: bool) {
        let side = if made { self.side } else { STAND_IN };
        if self.texture.width() == side {
            return;
        }
        let ([texture, static_texture], views) = depth_textures(&self.device, side);
        (self.texture, self._static_texture) = (texture, static_texture);
        [self.view, self.static_view] = views;
        self.blit.read(&self.device, &self.static_view);
        self.invalidate();
        self.fresh = true;
    }

    pub(super) fn is_made(&self) -> bool {
        self.texture.width() != STAND_IN
    }

    /// `around` for a realtime probe's face, `None` for the player's view.
    pub(super) fn plan_live(
        &mut self,
        scene: &Scene,
        frame: &Frame,
        around: Option<Around>,
    ) -> AtlasPlan {
        let alive = |id| scene.world.contains(id);
        let Some(around) = around else {
            return self.slots.plan(Some(scene.id()), frame, alive);
        };
        let held = Held::of(&self.slots, scene, frame.side);
        self.capture.plan(held, frame, around, alive)
    }

    pub(crate) fn update(&mut self, queue: &wgpu::Queue, tiles: Vec<Tile>) {
        if !tiles.is_empty() {
            self.hold(true);
            let gpu: Vec<ShadowTile> = (tiles.iter())
                .map(|t| ShadowTile::new(t, self.side))
                .collect();
            queue.counted_write_buffer(&self.tiles, 0, bytemuck::cast_slice(&gpu));
            queue.counted_write_buffer(&self.light_space, 0, &light_space_bytes(&tiles));
        }
        self.frame_tiles = tiles;
    }

    pub(super) fn invalidate(&mut self) {
        self.static_tiles.clear();
        self.clean_tiles.clear();
    }
}

fn light_space_bytes(tiles: &[Tile]) -> Vec<u8> {
    let stride = LIGHT_SPACE_STRIDE as usize;
    let mut bytes = vec![0u8; stride * tiles.len()];
    for (chunk, tile) in bytes.chunks_exact_mut(stride).zip(tiles) {
        let matrix = tile.view_proj.to_cols_array();
        // 64 bytes: one `mat4x4<f32>`.
        chunk[..64].copy_from_slice(bytemuck::bytes_of(&matrix));
    }
    bytes
}

/// The active atlas and the static one.
fn depth_textures(
    device: &wgpu::Device,
    side: u32,
) -> ([wgpu::Texture; 2], [wgpu::TextureView; 2]) {
    let textures = ["Shadow Atlas", "Shadow Atlas Static"].map(|l| depth_texture(device, l, side));
    let view = |t: &wgpu::Texture| t.create_view(&wgpu::TextureViewDescriptor::default());
    let views = [view(&textures[0]), view(&textures[1])];
    (textures, views)
}

fn depth_texture(device: &wgpu::Device, label: &str, side: u32) -> wgpu::Texture {
    device.counted_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: side,
            height: side,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Depth32Float,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}

#[cfg(test)]
#[path = "clip_tests.rs"]
mod clip_tests;
#[cfg(test)]
#[path = "gpu_fixture.rs"]
mod gpu_fixture;
#[cfg(test)]
#[path = "gpu_tests.rs"]
mod gpu_tests;
#[cfg(test)]
mod idle_tests;
#[cfg(test)]
#[path = "plan_tests.rs"]
mod plan_tests;
#[cfg(test)]
#[path = "static_tests.rs"]
mod static_tests;

#[cfg(test)]
#[path = "active_tests.rs"]
mod active_tests;
#[cfg(test)]
#[path = "budget_tests.rs"]
mod budget_tests;
#[cfg(test)]
mod contact_tests;
#[cfg(all(test, feature = "dev"))]
mod index_gpu_tests;
#[cfg(test)]
#[path = "persist_tests.rs"]
mod persist_tests;
#[cfg(all(test, feature = "dev"))]
mod pvs_cost_tests;
#[cfg(test)]
mod pvs_gpu_tests;
#[cfg(test)]
mod reach_tests;
#[cfg(test)]
#[path = "settle_tests.rs"]
mod settle_tests;
#[cfg(test)]
mod share_gpu_tests;
#[cfg(test)]
mod steady_tests;
#[cfg(test)]
mod sweep_tests;
