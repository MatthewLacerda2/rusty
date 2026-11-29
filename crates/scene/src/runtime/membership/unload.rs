//! Unity's `SceneManager.UnloadSceneAsync`: a loaded scene's roots leave the World.

use super::Member;
use crate::Scene;

impl Scene {
    /// Play queues the members' destroys; edit mode despawns them and clears Undo.
    pub fn unload_scene(&mut self, handle: u32) -> Result<Option<String>, String> {
        if self.loaded.scenes.len() < 2 {
            return Err("the last loaded scene cannot be unloaded".to_string());
        }
        if self.loaded.entry(handle).is_none() {
            return Err("that scene is not loaded".to_string());
        }
        self.freeze_roots();
        self.leave_lightmaps(handle);
        let members: Vec<u32> = self.roots_where(|m| m == Member::Scene(Some(handle)));
        let world = &self.world;
        self.loaded.leaving.retain(|&id| world.contains(id));
        self.loaded.leaving.extend(&members);
        if !self.playing {
            self.unload_now(&members);
        }
        for &id in &members {
            if self.playing {
                self.request_destroy(id);
            }
            self.loaded.roots.remove(&id);
        }
        if handle == self.loaded.active {
            let next = self.loaded.scenes.iter().find(|s| s.handle != handle);
            let next = next.map(|s| s.handle).unwrap_or_default();
            self.set_active_scene(next);
        }
        self.loaded.scenes.retain(|s| s.handle != handle);
        self.loaded.unloads += 1;
        Ok(self.loaded.path_of(self.loaded.active).map(str::to_string))
    }

    pub fn unload_settled(&self) -> bool {
        let mut leaving = self.loaded.leaving.iter();
        !leaving.any(|&id| self.world.contains(id))
    }
}
