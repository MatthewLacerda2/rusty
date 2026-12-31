use std::collections::BTreeSet;
use std::sync::{Arc, Weak};

use super::Residency;
use crate::draw::map_slots::material_maps;
use crate::render_texture::is_render_texture;
use crate::{MeshId, Renderer};
use rusty_asset::MapRef;
use rusty_scene::{Scene, SceneId};

pub(super) struct Warmed {
    pub token: Weak<()>,
    pub meshes: BTreeSet<MeshId>,
    pub maps: BTreeSet<MapRef>,
    pub lightmaps: Vec<Vec<String>>,
}

impl Warmed {
    pub(super) fn new(token: &Arc<()>) -> Self {
        Self {
            token: Arc::downgrade(token),
            meshes: BTreeSet::new(),
            maps: BTreeSet::new(),
            lightmaps: Vec::new(),
        }
    }
}

impl Residency {
    pub(crate) fn warmed_map(&mut self, token: &Arc<()>, map: &MapRef) {
        self.warmup(token).maps.insert(map.clone());
    }

    pub(crate) fn warmed_lightmaps(&mut self, token: &Arc<()>, lists: [&[String]; 3]) {
        let warmed = &mut self.warmup(token).lightmaps;
        for list in lists.into_iter().filter(|l| !l.is_empty()) {
            if !warmed.iter().any(|w| w == list) {
                warmed.push(list.to_vec());
            }
        }
    }
}

impl Renderer {
    pub(crate) fn note_map(&mut self, id: SceneId, map: &str) {
        super::notes::counted();
        let maps = self.retained.residency.maps.entry(id).or_default();
        if !maps.contains(map) {
            maps.insert(MapRef::from(map));
        }
    }

    pub(super) fn note_held_maps(&mut self, scene: &Scene) {
        let maps: Vec<MapRef> = scene_maps(scene).collect();
        for map in maps {
            self.note_map(scene.id(), map.as_str());
        }
    }

    pub(super) fn note_lightmaps(&mut self, id: SceneId, parts: &[[&[String]; 3]]) {
        super::notes::counted();
        let noted = &mut self.retained.residency.lightmaps;
        let same = |kept: &[Vec<String>; 3], part: &[&[String]; 3]| {
            kept.iter().zip(part).all(|(k, l)| k == l)
        };
        let all = |kept: &Vec<[Vec<String>; 3]>| {
            kept.len() == parts.len() && kept.iter().zip(parts).all(|(k, p)| same(k, p))
        };
        if !noted.get(&id).is_some_and(all) {
            noted.insert(id, parts.iter().map(|p| p.map(|l| l.to_vec())).collect());
        }
    }

    pub(crate) fn release_unused_textures(&mut self, scene: &Scene) -> usize {
        let used = self.used_maps(scene);
        let kept = |map: &MapRef| is_render_texture(map.as_str()) || used.contains(map.as_str());
        self.texture_fallbacks.retain(|map, _| kept(map));
        let gone: BTreeSet<String> = (self.gpu_textures.keys())
            .filter(|map| !kept(map))
            .map(|map| map.as_str().to_owned())
            .collect();
        if gone.is_empty() {
            return 0;
        }
        self.gpu_textures.retain(|map, _| kept(map));
        let is_gone = |key: &str| gone.contains(key);
        self.materials.forget_groups_binding(is_gone);
        self.ui_renderer.forget_textures(is_gone);
        gone.len()
    }

    /// Drops `map` unless something else in a kept scene draws it.
    pub(crate) fn release_map(&mut self, scene: &Scene, map: &str) {
        if let Some(noted) = self.retained.residency.maps.get_mut(&scene.id()) {
            noted.remove(map);
        }
        if self.gpu_textures.contains_key(map) && !self.used_maps(scene).contains(map) {
            self.gpu_textures.remove(map);
            self.texture_fallbacks
                .retain(|held, _| held.as_str() != map);
            self.materials.forget_groups_binding(|key| key == map);
            self.ui_renderer.forget_textures(|key| key == map);
        }
    }

    fn used_maps(&mut self, scene: &Scene) -> BTreeSet<String> {
        let retained = &mut self.retained;
        let objects = retained.scenes.iter().flat_map(|(_, s)| s.objects.values());
        let mut groups: BTreeSet<usize> = objects
            .flat_map(|o| o.slots.iter().map(|slot| slot.key.material))
            .collect();
        groups.extend(self.stand_ins.ghost_materials());
        let mut used = self.materials.maps_of(&groups);
        let noted = retained.residency.maps.values().flatten();
        used.extend(noted.map(|m| m.as_str().to_owned()));
        let warming = retained.residency.warming().iter();
        used.extend(warming.flat_map(|w| &w.maps).map(|m| m.as_str().to_owned()));
        used.extend(scene_maps(scene).map(|m| m.as_str().to_owned()));
        used.insert(self.skybox_path.clone());
        used
    }

    pub(crate) fn release_unused_lightmaps(&mut self) {
        let residency = &mut self.retained.residency;
        let mut used: BTreeSet<Vec<String>> = (residency.warming().iter())
            .flat_map(|w| w.lightmaps.iter().cloned())
            .collect();
        used.extend(residency.lightmaps.values().flatten().flatten().cloned());
        self.lightmaps.release(|list| used.contains(list));
    }
}

pub(crate) fn scene_maps(scene: &Scene) -> impl Iterator<Item = MapRef> + '_ {
    let world = &scene.world;
    let images = (world.ids_with_image().into_iter()).filter_map(|id| world.image(id));
    let images = images.flat_map(|i| [i.texture.clone(), i.override_texture.clone()]);
    let selectables = (world.ids_with_selectable().into_iter())
        .filter_map(|id| world.selectable(id))
        .flat_map(|s| s.sprites.clone());
    let emitters = world.ids_with_particles().into_iter();
    let emitters = emitters.filter_map(|id| world.particles(id)).flat_map(|e| {
        let material = (e.render.material.as_ref()).and_then(|m| scene.materials.get(m));
        let maps = material_maps(material).map(|(map, _)| Some(map));
        [e.texture.clone(), e.trails.style.texture.clone()]
            .into_iter()
            .chain(maps)
            .collect::<Vec<_>>()
    });
    let grown = world.ids_with_grass_renderer().into_iter();
    let grown = grown
        .filter_map(|id| world.grass_renderer(id))
        .flat_map(|g| {
            let material = g.material.as_ref().and_then(|m| scene.materials.get(m));
            let maps = material_maps(material).map(|(map, _)| Some(map));
            maps.collect::<Vec<_>>()
        });
    let trails = (world.ids_with_trail().into_iter()).filter_map(|id| world.trail(id));
    let trails = trails.map(|t| t.style.texture.clone());
    let lines = (world.ids_with_line().into_iter()).filter_map(|id| world.line(id));
    let lines = lines.map(|l| l.style.texture.clone());
    let skies = scene.drawn_skies().into_iter().map(|(sky, _)| sky.path);
    let skies = skies.chain([scene.skybox_path.clone()]);
    let skies = skies.filter(|p| !p.is_empty()).map(MapRef::from);
    (images
        .chain(selectables)
        .chain(emitters)
        .chain(grown)
        .chain(trails)
        .chain(lines))
    .flatten()
    .chain(skies)
}
