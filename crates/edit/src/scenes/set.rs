//! The loaded set kept across a World that stood for another file (a bake queue), as Unity
//! keeps the scene setup.

use super::load_additive;
use rusty_scene::Scene;

/// The first one first, the active one marked.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LoadedSet {
    files: Vec<(bool, String)>,
}

impl LoadedSet {
    pub fn of(scene: &Scene) -> Self {
        let active = scene.loaded.active();
        let files = (scene.loaded.handles().into_iter())
            .filter_map(|h| Some((h == active, scene.loaded.path_of(h)?.to_string())))
            .collect();
        Self { files }
    }

    /// Opened first (a Single load); `None` with no loaded set. A set with one scene left
    /// in it (after an unload) has that one.
    pub fn base(&self) -> Option<&str> {
        self.files.first().map(|(_, path)| path.as_str())
    }
}

/// With `set`'s base open: the active path, and a warning per file that could not join.
pub fn rejoin(scene: &mut Scene, set: &LoadedSet) -> (Option<String>, Vec<String>) {
    let Some(base) = set.base() else {
        return (None, vec![]);
    };
    let mut warnings = Vec::new();
    for (_, path) in &set.files[1..] {
        if let Err(why) = load_additive(scene, Some(base.to_string()), path) {
            warnings.push(format!("{path}: {why}"));
        }
    }
    let active = set.files.iter().find(|(active, _)| *active);
    let handle = active.and_then(|(_, path)| scene.loaded.handle_of(path));
    let now = handle.and_then(|h| scene.set_active_scene(h));
    (now.or(Some(base.to_string())), warnings)
}

/// `Ok` holds warnings.
pub fn reopen_loaded(scene: &mut Scene) -> Result<Vec<String>, String> {
    let set = LoadedSet::of(scene);
    let Some(base) = set.base().map(str::to_string) else {
        return Ok(vec![]);
    };
    let mut warnings = Vec::new();
    match crate::io::load_from_file(scene, &base) {
        Ok(()) => {}
        Err(e) if e.replaced_world() => warnings.push(format!("{base}: {e}")),
        Err(e) => return Err(format!("reopening {base}: {e}")),
    }
    warnings.extend(rejoin(scene, &set).1);
    Ok(warnings)
}
