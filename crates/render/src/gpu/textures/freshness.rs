use super::Uploaded;
use crate::Renderer;
use rusty_asset::convert::texture_ref;
use rusty_asset::sidecar::meta_path;
use rusty_asset::MapRef;
use rusty_core::fs::written::Stale;

impl Renderer {
    /// Once per frame, before any texture is resolved: drops uploads whose file or `.meta`
    /// was re-written, and retries misses whose file appeared.
    pub(crate) fn refresh_textures(&mut self) {
        let changes = self.texture_freshness.poll_with(texture_ref::exists);
        if changes.retried {
            self.retry_particle_meshes();
            self.retained.reread_ray_meshes(None);
            self.grass.retry_masks();
        }
        if !changes.stale.is_empty() {
            self.invalidate_textures(&changes.stale);
        }
    }

    pub(crate) fn invalidate_textures(&mut self, paths: &[String]) {
        let stale = Stale::new(paths.to_vec());
        let is_stale = |key: &str| texture_written(&stale, key);
        self.reflection_probes.forget(is_stale);
        self.forget_particle_meshes(&stale);
        self.retained.reread_ray_meshes(Some(&stale));
        self.grass.forget_masks(is_stale);
        self.decals.atlas.forget(is_stale);
        let dropped_uploads = drop_stale(&mut self.gpu_textures, is_stale);
        drop_stale(&mut self.texture_fallbacks, is_stale);
        let missed = self.texture_freshness.forget_misses_where(is_stale);
        let dropped = dropped_uploads || missed;
        if !dropped {
            return;
        }
        self.materials.forget_groups();
        self.retained.touch();
        if is_stale(&self.skybox_path) {
            self.skybox_path.clear();
        }
    }
}

/// Whether any went. A map with nothing stale is not borrowed `&mut`, which would move its
/// revision and remake the lists read from it.
fn drop_stale(uploads: &mut Uploaded, is_stale: impl Fn(&str) -> bool) -> bool {
    let stale: Vec<MapRef> = (uploads.keys())
        .filter(|key| is_stale(key.as_str()))
        .cloned()
        .collect();
    for key in &stale {
        uploads.remove(key);
    }
    !stale.is_empty()
}

pub(crate) fn texture_written(stale: &Stale, key: &str) -> bool {
    texture_ref::is_written(stale, key) || settings_written(stale, key)
}

fn settings_written(stale: &Stale, key: &str) -> bool {
    let file = texture_ref::file(key);
    file.is_some_and(|f| stale.matches(&meta_path(&f).to_string_lossy()))
}
