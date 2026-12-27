use crate::gpu::ops::CountedQueue as _;
use std::collections::{BTreeSet, HashMap};

use rusty_asset::MapRef;
use rusty_scene::revision::Revision;
use rusty_scene::SceneId;
use rusty_shadergen::params::PackedParams;

pub(crate) const MATERIAL_MAPS: usize = 11;

pub(crate) const MATERIAL_TEXTURES: usize = MATERIAL_MAPS + rusty_shadergen::textures::SLOTS.len();

/// Albedo, metallic, roughness, normal, emissive, detail, occlusion, specular, height, detail
/// mask and specular colour keys, then the extra shader texture slots (`mask`), in that order.
pub(crate) type MapSignature = [String; MATERIAL_TEXTURES];

pub(crate) type MapPaths = [Option<MapRef>; MATERIAL_TEXTURES];

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum ParamOwner {
    Material(SceneId, String),
    Entity(SceneId, u32, usize),
}

pub(crate) type GroupKey = (MapSignature, Option<ParamOwner>);

pub(crate) struct MaterialCache {
    index: HashMap<GroupKey, usize>,
    groups: Vec<Option<(wgpu::BindGroup, MapPaths)>>,
    free: Vec<usize>,
    /// Moves when a group index names other maps.
    revision: Revision,
    zero_params: wgpu::Buffer,
    params: HashMap<ParamOwner, (wgpu::Buffer, PackedParams)>,
}

impl MaterialCache {
    pub(crate) fn new(zero_params: wgpu::Buffer) -> Self {
        Self {
            index: HashMap::new(),
            groups: Vec::new(),
            free: Vec::new(),
            revision: Revision::default(),
            zero_params,
            params: HashMap::new(),
        }
    }

    pub(crate) fn lookup(&self, key: &GroupKey) -> Option<usize> {
        self.index.get(key).copied()
    }

    pub(crate) fn insert(
        &mut self,
        key: GroupKey,
        group: wgpu::BindGroup,
        paths: MapPaths,
    ) -> usize {
        let i = match self.free.pop() {
            Some(i) => i,
            None => {
                self.groups.push(None);
                self.groups.len() - 1
            }
        };
        self.groups[i] = Some((group, paths));
        self.revision = Revision::default();
        self.index.insert(key, i);
        i
    }

    pub(crate) fn group(&self, i: usize) -> &wgpu::BindGroup {
        let group = self.groups[i].as_ref();
        &group.expect("a released group is never drawn").0
    }

    pub(crate) fn values_of(&self, i: usize) -> Option<&PackedParams> {
        let ((_, owner), _) = self.index.iter().find(|(_, at)| **at == i)?;
        self.params.get(owner.as_ref()?).map(|(_, values)| values)
    }

    pub(crate) fn revision(&self) -> Revision {
        self.revision
    }

    pub(crate) fn paths_of(&self, i: usize) -> Option<&MapPaths> {
        self.groups.get(i)?.as_ref().map(|(_, paths)| paths)
    }

    pub(crate) fn binding(&self, map: &str) -> Vec<(usize, MapPaths, Option<ParamOwner>)> {
        let binds = |paths: &MapPaths| paths.iter().flatten().any(|p| p.as_str() == map);
        let live = self.index.iter().filter_map(|((_, owner), &i)| {
            let (_, paths) = self.groups[i].as_ref()?;
            binds(paths).then(|| (i, paths.clone(), owner.clone()))
        });
        live.collect()
    }

    /// A texture under it was re-made.
    pub(crate) fn replace(&mut self, i: usize, group: wgpu::BindGroup) {
        if let Some((bound, _)) = self.groups[i].as_mut() {
            *bound = group;
        }
    }

    /// Run before the frame resolves any index, so a freed slot is never one its batches name.
    pub(crate) fn release_entities(&mut self, scene: SceneId, overrides: impl Fn(u32) -> bool) {
        self.release(
            |o| matches!(o, ParamOwner::Entity(s, id, _) if *s == scene && !overrides(*id)),
        );
    }

    pub(crate) fn release_scene(&mut self, scene: SceneId) {
        self.release(|o| match o {
            ParamOwner::Material(s, _) | ParamOwner::Entity(s, ..) => *s == scene,
        });
    }

    fn release(&mut self, stale: impl Fn(&ParamOwner) -> bool) {
        self.params.retain(|owner, _| !stale(owner));
        self.free_groups(|(_, owner)| owner.as_ref().is_some_and(&stale));
    }

    /// The param buffer `owner` binds: its own, else the shared zero one.
    pub(crate) fn params_buffer(&self, owner: Option<&ParamOwner>) -> &wgpu::Buffer {
        owner
            .and_then(|o| self.params.get(o))
            .map_or(&self.zero_params, |(buffer, _)| buffer)
    }

    pub(crate) fn write_params(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        owner: &ParamOwner,
        values: PackedParams,
    ) {
        if let Some((buffer, last)) = self.params.get_mut(owner) {
            if *last != values {
                queue.counted_write_buffer(buffer, 0, bytemuck::cast_slice(&values));
                *last = values;
            }
            return;
        }
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Material Shader Params"),
            size: std::mem::size_of::<PackedParams>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.counted_write_buffer(&buffer, 0, bytemuck::cast_slice(&values));
        self.params.insert(owner.clone(), (buffer, values));
    }

    pub(crate) fn holds_params(&self, owner: &ParamOwner) -> bool {
        self.params.contains_key(owner)
    }

    /// Drops every group when a texture file is rewritten, before any draw resolves an index;
    /// param buffers stay.
    pub(crate) fn forget_groups(&mut self) {
        self.index.clear();
        self.revision = Revision::default();
        self.groups.clear();
        self.free.clear();
    }

    /// The map keys the groups at `used` bind (never the empty default's).
    pub(crate) fn maps_of(&self, used: &BTreeSet<usize>) -> BTreeSet<String> {
        let keys = self.index.iter().filter(|(_, i)| used.contains(i));
        let maps = keys.flat_map(|((maps, _), _)| maps.iter());
        maps.filter(|m| !m.is_empty()).cloned().collect()
    }

    pub(crate) fn forget_groups_binding(&mut self, gone: impl Fn(&str) -> bool) {
        self.free_groups(|(maps, _)| maps.iter().any(|m| gone(m)));
    }

    fn free_groups(&mut self, gone: impl Fn(&GroupKey) -> bool) {
        let (groups, free, revision) = (&mut self.groups, &mut self.free, &mut self.revision);
        self.index.retain(|key, i| {
            let keep = !gone(key);
            if !keep {
                groups[*i] = None;
                free.push(*i);
                *revision = Revision::default();
            }
            keep
        });
    }

    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.groups.iter().flatten().count()
    }

    #[cfg(test)]
    pub(crate) fn params_of(&self, owner: &ParamOwner) -> Option<&PackedParams> {
        self.params.get(owner).map(|(_, values)| values)
    }

    #[cfg(test)]
    pub(crate) fn params_len(&self) -> usize {
        self.params.len()
    }
}
