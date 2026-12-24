use glam::Vec3;
use wgpu::util::DeviceExt;

use crate::gpu::ops::{CountedDevice as _, CountedQueue as _};
use crate::gpu::textures::compressed::{gpu_bytes, FEATURE};
use crate::Renderer;
use rusty_scene::streaming::StandIn;

/// Position, normal and uv, as `stand_in.wgsl`'s `VertexIn` reads them.
pub(super) const VERTEX_LEN: u64 = 32;

pub(super) struct StandInObject {
    pub vertices: wgpu::Buffer,
    pub indices: wgpu::Buffer,
    pub count: u32,
    /// Authored space.
    pub bounds: (Vec3, Vec3),
    pub textures: Vec<wgpu::Texture>,
    pub group: wgpu::BindGroup,
}

impl StandInObject {
    pub fn mesh_bytes(&self) -> u64 {
        self.vertices.size() + self.indices.size()
    }

    pub fn bytes(&self) -> u64 {
        self.mesh_bytes() + self.textures.iter().map(gpu_bytes).sum::<u64>()
    }
}

/// Past the device's limits a create panics in wgpu's error handler.
pub(super) fn fits(limits: &wgpu::Limits, s: &StandIn) -> Result<(), String> {
    let largest = (s.vertices().len() as u64 * VERTEX_LEN).max(s.indices().len() as u64 * 4);
    if largest > limits.max_buffer_size {
        let most = limits.max_buffer_size;
        return Err(format!(
            "a buffer of {largest} bytes, over this GPU's {most}"
        ));
    }
    let (edge, most) = (s.atlas().edge, limits.max_texture_dimension_2d);
    if edge > most {
        return Err(format!("an atlas of {edge}², over this GPU's {most}²"));
    }
    Ok(())
}

impl Renderer {
    pub(super) fn stand_in_object(&self, s: &StandIn, path: &str) -> Result<StandInObject, String> {
        let refused = |why: String| format!("stand-in {path}: {why}");
        if !self.device.features().contains(FEATURE) {
            return Err(refused("this GPU has no BC texture compression".into()));
        }
        fits(&self.device.limits(), s).map_err(refused)?;
        let rows: Vec<[f32; 8]> = (s.vertices().iter())
            .map(|v| {
                let ([x, y, z], [nx, ny, nz]) = (v.position.to_array(), v.normal.to_array());
                [x, y, z, nx, ny, nz, v.uv.x, v.uv.y]
            })
            .collect();
        let buffer = |label, contents, usage| {
            let desc = wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents,
                usage,
            };
            self.device.create_buffer_init(&desc)
        };
        let atlas = s.atlas();
        let pages = [
            (Some(&atlas.base), wgpu::TextureFormat::Bc7RgbaUnormSrgb),
            (atlas.emission.as_ref(), wgpu::TextureFormat::Bc6hRgbUfloat),
        ];
        let textures: Vec<_> = (pages.into_iter())
            .filter_map(|(page, format)| Some(self.stand_in_page(atlas.edge, page?, format)))
            .collect();
        let group = self.stand_in_group(&textures);
        let index_bytes = bytemuck::cast_slice(s.indices());
        Ok(StandInObject {
            vertices: buffer(
                "Stand-in Vertices",
                bytemuck::cast_slice(&rows),
                wgpu::BufferUsages::VERTEX,
            ),
            indices: buffer("Stand-in Indices", index_bytes, wgpu::BufferUsages::INDEX),
            count: s.indices().len() as u32,
            bounds: s.bounds(),
            textures,
            group,
        })
    }

    fn stand_in_group(&self, textures: &[wgpu::Texture]) -> wgpu::BindGroup {
        let views: Vec<_> = (textures.iter())
            .map(|t| t.create_view(&Default::default()))
            .collect();
        let emission = views.get(1).unwrap_or(&self.stand_ins.dark);
        let bound = [
            wgpu::BindingResource::TextureView(&views[0]),
            wgpu::BindingResource::TextureView(emission),
            wgpu::BindingResource::Sampler(&self.linear_clamp),
        ];
        let entries: Vec<_> = (0..)
            .zip(bound)
            .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
            .collect();
        self.device.counted_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Stand-in Atlas"),
            layout: &self.stand_ins.layout,
            entries: &entries,
        })
    }

    fn stand_in_page(
        &self,
        edge: u32,
        levels: &[Vec<u8>],
        format: wgpu::TextureFormat,
    ) -> wgpu::Texture {
        let size = wgpu::Extent3d {
            width: edge,
            height: edge,
            depth_or_array_layers: 1,
        };
        let texture = self.device.counted_texture(&wgpu::TextureDescriptor {
            label: Some("Stand-in Atlas"),
            size,
            mip_level_count: levels.len() as u32,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        for (mip_level, blocks) in (0..).zip(levels) {
            let level = size.mip_level_size(mip_level, wgpu::TextureDimension::D2);
            let physical = level.physical_size(format);
            self.queue.counted_write_texture(
                &self.staging,
                wgpu::TexelCopyTextureInfo {
                    mip_level,
                    ..texture.as_image_copy()
                },
                blocks,
                // Both formats hold a 4×4 block in 16 bytes.
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(physical.width / 4 * 16),
                    rows_per_image: Some(physical.height / 4),
                },
                physical,
            );
        }
        texture
    }
}
