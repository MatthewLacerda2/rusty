//! The World's set across its loaded scenes, as Unity's `LightmapSettings.lightmaps`: an
//! additive load appends its pages and offsets its entries, an unload takes them out.

use std::collections::BTreeSet;

use super::LightmapSet;
use crate::lighting::out_of_date::SceneInputs;

/// One loaded scene's pages, in load order; never saved.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LightmapPart {
    pub handle: u32,
    pub pages: usize,
    pub directions: usize,
    pub masks: usize,
    /// Its own bake's settings.
    pub inputs: Option<SceneInputs>,
}

pub type PartLists<'a> = [&'a [String]; 3];

impl LightmapSet {
    fn whole(&self, handle: u32) -> LightmapPart {
        LightmapPart {
            handle,
            pages: self.pages.len(),
            directions: self.directions.len(),
            masks: self.masks.len(),
            inputs: self.inputs.scene,
        }
    }

    pub fn baked_scene(&self, active: Option<u32>) -> Option<SceneInputs> {
        let set = self.saved();
        if set.parts.is_empty() {
            return set.inputs.scene;
        }
        let part = set.parts.iter().find(|p| Some(p.handle) == active);
        part.and_then(|p| p.inputs)
    }

    pub fn has_record(&self) -> bool {
        let set = self.saved();
        set.inputs.scene.is_some() || set.parts.iter().any(|p| p.inputs.is_some())
    }

    pub fn parts(&self) -> Vec<LightmapPart> {
        match self.parts.is_empty() {
            true => vec![self.whole(0)],
            false => self.parts.clone(),
        }
    }

    /// Colour, direction and mask lists; a part starts past the pages before it.
    pub fn part_lists(&self) -> Vec<PartLists<'_>> {
        let mut at = [0; 3];
        let lists = [&self.pages, &self.directions, &self.masks];
        let mut out = Vec::new();
        for part in self.parts() {
            let counts = [part.pages, part.directions, part.masks];
            out.push([0, 1, 2].map(|k| {
                let range = at[k]..(at[k] + counts[k]).min(lists[k].len());
                at[k] += counts[k];
                lists[k].get(range).unwrap_or_default()
            }));
        }
        out
    }

    pub fn part_of_page(&self, page: u32) -> Option<u32> {
        let mut first = 0;
        for part in self.parts() {
            if (page as usize) < first + part.pages {
                return Some(part.handle);
            }
            first += part.pages;
        }
        None
    }

    /// `incoming`'s ids are the World's already; `own` names the scene held until now.
    pub fn join(&mut self, own: u32, incoming: LightmapSet, handle: u32) {
        let mut incoming = incoming;
        if let Some(own) = incoming.shown_over.take() {
            incoming = *own;
        }
        self.end_preview();
        if self.parts.is_empty() {
            self.parts = vec![self.whole(own)];
        }
        let offset = self.pages.len() as u32;
        self.parts.push(incoming.whole(handle));
        self.pages.extend(incoming.pages);
        self.directions.extend(incoming.directions);
        self.masks.extend(incoming.masks);
        for mut entry in incoming.entries.into_values() {
            entry.page += offset;
            self.entries.insert(entry.entity, entry);
        }
        self.lights.extend(incoming.lights);
        self.baked_as.extend(incoming.baked_as);
        self.channels.extend(incoming.channels);
        self.fell_back.extend(incoming.fell_back);
        self.inputs.join(incoming.inputs);
        self.inputs.scene = None;
    }

    pub fn leave(&mut self, handle: u32, members: &BTreeSet<u32>) {
        self.end_preview();
        self.forget(members);
        let Some(index) = self.parts.iter().position(|p| p.handle == handle) else {
            return;
        };
        let before = |k: fn(&LightmapPart) -> usize| self.parts[..index].iter().map(k).sum();
        let starts: [usize; 3] = [
            before(|p| p.pages),
            before(|p| p.directions),
            before(|p| p.masks),
        ];
        let part = self.parts.remove(index);
        let cut = |list: &mut Vec<String>, at: usize, n: usize| {
            let end = (at + n).min(list.len());
            list.drain(at.min(end)..end);
        };
        cut(&mut self.pages, starts[0], part.pages);
        cut(&mut self.directions, starts[1], part.directions);
        cut(&mut self.masks, starts[2], part.masks);
        let (first, gone) = (starts[0] as u32, part.pages as u32);
        self.entries
            .retain(|_, e| !(first..first + gone).contains(&e.page));
        for entry in self.entries.values_mut().filter(|e| e.page >= first + gone) {
            entry.page -= gone;
        }
        if self.parts.len() < 2 {
            self.inputs.scene = self.parts.first().and_then(|p| p.inputs);
            self.parts.clear();
        }
    }

    /// What a document holding `ids` saves: the parts their entries are on, and `scene`'s own.
    pub fn for_document(&self, ids: &BTreeSet<u32>, scene: Option<u32>) -> LightmapSet {
        let set = self.saved();
        let held = |id: u32| ids.contains(&id);
        if set.parts.is_empty() {
            return self.part(0, held);
        }
        let on = set.entries().filter(|e| held(e.entity));
        let mut handles: BTreeSet<u32> = on.filter_map(|e| set.part_of_page(e.page)).collect();
        handles.extend(scene);
        let parts = set
            .parts()
            .into_iter()
            .filter(|p| handles.contains(&p.handle));
        let own = parts
            .map(|p| (p.handle, self.part(p.handle, held)))
            .collect::<Vec<_>>();
        match own.is_empty() {
            true => self.part(u32::MAX, held),
            false => LightmapSet::joined(own),
        }
    }

    /// `handle`'s set as its file holds it, pages from 0, a clash's channels given back.
    pub fn part(&self, handle: u32, members: impl Fn(u32) -> bool) -> LightmapSet {
        let set = self.saved();
        let mut own = LightmapSet {
            shown_over: None,
            parts: Vec::new(),
            ..set.clone()
        };
        own.channels.append(&mut own.clashed);
        own.retain(&members);
        own.lights.retain(|&id| members(id));
        own.baked_as.retain(|&id, _| members(id));
        own.channels.retain(|&id, _| members(id));
        own.fell_back.retain(|&id| members(id));
        if set.parts.is_empty() {
            return own;
        }
        own.inputs.retain(&members);
        let parts = set.parts();
        let Some(index) = parts.iter().position(|p| p.handle == handle) else {
            own.inputs.scene = None;
            own.pages.clear();
            own.directions.clear();
            own.masks.clear();
            own.entries.clear();
            return own;
        };
        own.inputs.scene = parts[index].inputs;
        let [pages, directions, masks] = set.part_lists()[index];
        let first = parts[..index].iter().map(|p| p.pages).sum::<usize>() as u32;
        let range = first..first + pages.len() as u32;
        own.entries.retain(|_, e| range.contains(&e.page));
        own.entries.values_mut().for_each(|e| e.page -= first);
        (own.pages, own.directions, own.masks) =
            (pages.to_vec(), directions.to_vec(), masks.to_vec());
        own
    }

    fn end_preview(&mut self) {
        if let Some(own) = self.shown_over.take() {
            log::warn!("[Lighting] the loaded scenes changed under a lightmap preview: it ends");
            *self = *own;
        }
    }

    pub fn joined(mut parts: Vec<(u32, LightmapSet)>) -> LightmapSet {
        if parts.len() == 1 {
            return parts.pop().map(|(_, s)| s).unwrap_or_default();
        }
        let mut set = LightmapSet::default();
        let mut parts = parts.into_iter();
        if let Some((handle, first)) = parts.next() {
            set = first;
            set.parts = vec![set.whole(handle)];
        }
        for (handle, part) in parts {
            let own = set.parts[0].handle;
            set.join(own, part, handle);
        }
        set
    }
}

#[cfg(test)]
#[path = "parts_tests.rs"]
mod tests;
