pub(crate) mod batch;
pub(crate) mod camera;
mod debris;
pub(crate) mod detail;
pub(crate) mod frame;
pub(crate) mod graph;
mod lighting;
pub(crate) mod map_slots;
pub(crate) use map_slots::material_map_paths;
pub(crate) mod materials;
mod overlays;
pub(crate) mod pass;
pub(crate) mod proxy_volume;
pub(crate) mod record;
pub(crate) mod resources;
pub(crate) mod solid_key;
pub(crate) mod stack;
pub(crate) mod uniforms;
pub(crate) mod visibility;

#[cfg(test)]
mod inactive_parent_tests;
#[cfg(test)]
mod normal_scale_gpu_tests;

#[cfg(test)]
pub(crate) use lighting::scene_ambient;
pub(crate) use overlays::{ball_pipeline, NavMeshGizmo};
pub use overlays::{NavMeshPatch, NavMeshRevision, NavMeshSource};

use self::frame::{FrameCtx, CAPTURE_PASSES, FRAME_PASSES};
use crate::gpu::commands::Commands;
use crate::{texture_cameras, GpuTexture, RenderView, Renderer};
use rusty_scene::{Camera, Scene};

impl Renderer {
    pub fn render(
        &mut self,
        view: &mut RenderView,
        scene: &Scene,
        camera: &Camera,
        output: &wgpu::TextureView,
        editor_mode: bool,
    ) {
        self.begin_frame_clocks(self.retained.residency.changes_level(scene));
        let main = rusty_scene::camera::main_camera(scene).filter(|_| !editor_mode);
        let mut blended = camera.clone();
        if let Some(id) = main {
            self.draw_poses.pose_camera(&mut blended, scene, id);
        }
        let textures = match editor_mode {
            true => Vec::new(),
            false => texture_cameras(&blended, scene, &self.draw_poses),
        };
        self.sync_render_textures(view, &textures);
        let mut ctx = FrameCtx::new(scene, blended, output, (editor_mode, textures));
        self.run_frame(view, &mut ctx, ("FRAME_PASSES", FRAME_PASSES));
        self.gpu_timer.end_frame(&self.device, &self.queue);
        if let Some(keeper) = &mut self.pipeline_keeper {
            keeper.frame();
        }
    }

    fn finish_screen(
        &mut self,
        mut commands: Commands,
        view: &mut RenderView,
        (scaled, output): (Option<&wgpu::TextureView>, &wgpu::TextureView),
        editor_mode: bool,
    ) {
        if let Some(scaled) = scaled {
            self.upscale_scene(commands.encoder(), view, scaled, output);
            self.lap("upscale");
        }
        if !editor_mode || view.ui.screen_in_editor {
            self.draw_ui(&mut commands, view);
            self.lap("ui");
        }
        commands.send();
        self.lap("submit");
    }

    /// Its recording, for the caller to add to and send: a face goes out in one submit.
    pub(crate) fn render_capture_face(
        &mut self,
        view: &mut RenderView,
        scene: &Scene,
        camera: &Camera,
    ) -> Commands {
        self.begin_frame_clocks(false);
        let mut ctx = FrameCtx::capture(scene, camera);
        self.run_frame(view, &mut ctx, ("CAPTURE_PASSES", CAPTURE_PASSES));
        self.gpu_timer.end_frame(&self.device, &self.queue);
        ctx.take()
    }

    fn upload_scene_assets(&mut self, scene: &Scene) {
        self.refresh_textures();
        self.grade_bake.luts.refresh();
        self.load_lens_dirt(scene);
        if self.surface_shaders.refresh() {
            self.retained.touch(); // a rebuilt shader slot may change its pipeline id
        }
        let overrides = &scene.shader_overrides;
        // A piece's member despawned this tick may fade out on the group it drew with.
        let held = |id| !scene.world.contains(id) && self.stand_ins.holds(scene.id(), id);
        self.materials
            .release_entities(scene.id(), |id| overrides.has(id) || held(id));

        if self.follow_sky_fade(scene) {
            return;
        }
        if !scene.skybox_path.is_empty() && self.skybox_path != scene.skybox_path {
            self.note_map(scene.id(), &scene.skybox_path);
            let path = scene.skybox_path.clone();
            self.skybox_path = path.clone();
            self.skybox_texture = Some(self.load_panorama(&path));
            self.global_bind_group_dirty = true;
        } else if scene.skybox_path.is_empty() && self.skybox_texture.is_some() {
            self.skybox_path = "".to_string();
            self.skybox_texture = None;
            self.global_bind_group_dirty = true;
        } else if !scene.skybox_path.is_empty() && self.notes_due() {
            self.note_map(scene.id(), &scene.skybox_path);
        }
        self.drop_faded_skies(scene);
    }

    pub(crate) fn sky_panorama(&self) -> &GpuTexture {
        self.skybox_texture
            .as_deref()
            .unwrap_or(&self.default_texture)
    }
}
