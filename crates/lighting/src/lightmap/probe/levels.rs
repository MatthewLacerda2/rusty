use rusty_components::LodGroupComponent;
use rusty_core::collections::Set;
use rusty_scene::Scene;

use super::BakeScene;

/// The LOD Group renderers a probe's rays pass over: all but each group's finest level with a
/// baked mesh. A group switched off manages nothing, as when it is drawn.
pub(in crate::lightmap) fn coarser_levels(scene: &Scene) -> Set<u32> {
    let mut coarser = Set::default();
    for id in scene.world.ids_with_lod_group() {
        if !scene.world.is_active_in_hierarchy(id) {
            continue;
        }
        if let Some(group) = scene.world.lod_group(id) {
            coarser.extend(past_the_finest(scene, &group));
        }
    }
    coarser
}

fn past_the_finest(scene: &Scene, group: &LodGroupComponent) -> Vec<u32> {
    let baked = |r: &u32| BakeScene::takes_mesh(scene, *r);
    let finest = group.levels.iter().find(|l| l.renderers.iter().any(baked));
    let shown = finest.map_or(&[][..], |l| &l.renderers);
    group.renderers().filter(|r| !shown.contains(r)).collect()
}
