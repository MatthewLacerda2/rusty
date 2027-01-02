//! The GPU objects each resource lives in as a stage starts; one with none (CPU state)
//! rests on its declarations.

use super::written::Object;
use super::FrameResource::{self, *};
use crate::draw::camera::CameraCtx;
use crate::{RenderView, Renderer};

impl Renderer {
    /// What a frame stage may touch: the renderer's shared objects and the screen
    /// view's targets.
    pub(crate) fn frame_tags(&self, view: &RenderView) -> Vec<(Object, FrameResource)> {
        let mut tags = Vec::new();
        let mut buffer = |b: &wgpu::Buffer, r| tags.push((Object::Buffer(b.clone()), r));
        buffer(&self.camera_buffer.uniform, CameraUniform);
        let [lights, ranges, indices] = self.clusters.buffers();
        buffer(lights, Lights);
        buffer(&self.lighting_buffer, Lights);
        buffer(&self.shadow_uniform_buffer, Shadows);
        buffer(ranges, ClusterLists);
        buffer(indices, ClusterLists);
        for b in self.draw_buffers.tagged() {
            buffer(b, SolidDraws);
        }
        buffer(self.grass.buffer(), SolidDraws);
        let mut texture = |t: &wgpu::Texture, r| tags.push((Object::Texture(t.clone()), r));
        texture(self.fog_volume.texture(), FogVolume);
        for front in view.render_textures.fronts() {
            texture(front, RenderTextures);
        }
        let pfx = &view.post_fx;
        texture(&pfx.scene_hdr.texture, SceneColor);
        texture(&view.depth_texture, SceneDepth);
        if let Some(t) = view.particle_depth.as_ref().and_then(|k| k.texture()) {
            texture(t, ParticleDepth);
        }
        let views = [
            (view.motion.target_view(), Velocity),
            (crate::postfx::effects::taa::reactive_view(pfx), TaaReactive),
            (crate::postfx::effects::ssil::source_view(pfx), SsilSource),
            (crate::postfx::effects::ssil::response_view(pfx), SsilSource),
            (
                crate::passes::transparent::opaque_copy::view(pfx),
                OpaqueCopy,
            ),
            (view.gizmo_depth.as_ref().map(|(_, v)| v), GizmoDepth),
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

    /// What a camera stage may touch: the frame's objects, this camera's cull and its
    /// stack's output.
    pub(crate) fn camera_tags(
        &self,
        view: &RenderView,
        ctx: &CameraCtx,
    ) -> Vec<(Object, FrameResource)> {
        let mut tags = self.frame_tags(view);
        let idx = ctx.uniform.stack[0] as usize;
        let culled = view.hiz.cameras.get(idx).into_iter();
        let grass = view.grass.get(idx).into_iter();
        let grass = grass.flat_map(|c| c.culled_buffers());
        for b in culled.flat_map(|c| c.culled_buffers()).chain(grass) {
            tags.push((Object::Buffer(b.clone()), Culled));
        }
        if let Some(output) = ctx.stack.output {
            tags.push((Object::Texture(output.texture().clone()), ChainOutput));
        }
        tags
    }
}
