//! The GPU objects each resource lives in as a stage starts; one with none (CPU state)
//! rests on its declarations.

use super::written::Object;
use super::FrameResource::{self, *};
use crate::draw::camera::CameraCtx;
use crate::{RenderView, Renderer};

impl Renderer {
    pub(crate) fn frame_tags(
        &self,
        view: &RenderView,
        ctx: &CameraCtx,
    ) -> Vec<(Object, FrameResource)> {
        let mut tags = Vec::new();
        let mut buffer = |b: &wgpu::Buffer, r| tags.push((Object::Buffer(b.clone()), r));
        buffer(&self.camera_buffer.uniform, CameraUniform);
        let [lights, ranges, indices] = self.clusters.buffers();
        buffer(lights, Lights);
        buffer(&self.lighting_buffer, Lights);
        buffer(&self.shadow_uniform_buffer, Lights);
        buffer(ranges, ClusterLists);
        buffer(indices, ClusterLists);
        for b in self.draw_buffers.tagged() {
            buffer(b, SolidDraws);
        }
        let idx = ctx.uniform.stack[0] as usize;
        for b in view
            .hiz
            .cameras
            .get(idx)
            .into_iter()
            .flat_map(|c| c.culled_buffers())
        {
            buffer(b, Culled);
        }
        let mut texture = |t: &wgpu::Texture, r| tags.push((Object::Texture(t.clone()), r));
        texture(self.fog_volume.texture(), FogVolume);
        let pfx = &view.post_fx;
        texture(&pfx.scene_hdr.texture, SceneColor);
        texture(&view.depth_texture, SceneDepth);
        let views = [
            (pfx.motion.target_view(), Velocity),
            (pfx.taa_reactive(), TaaReactive),
            (crate::postfx::effects::ssil::source_view(pfx), SsilSource),
            (
                crate::passes::transparent::opaque_copy::view(pfx),
                OpaqueCopy,
            ),
            (view.gizmo_depth.as_ref().map(|(_, v)| v), GizmoDepth),
            (Some(ctx.stack.output), ChainOutput),
        ];
        for (v, r) in views {
            if let Some(v) = v {
                texture(v.texture(), r);
            }
        }
        for v in crate::postfx::effects::ssr::surface::views(pfx)
            .into_iter()
            .flatten()
        {
            texture(v.texture(), SsrSurface);
        }
        tags
    }
}
