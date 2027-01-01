//! What a picture shows: the object's finest level alone, upright at the origin, in scenes of
//! their own that draw one channel each.

use std::collections::BTreeMap;

use glam::{Mat4, Vec3};

use rusty_components::{LodGroupComponent, MaterialAsset, TransformComponent};
use rusty_scene::view_mode::ViewMode;
use rusty_scene::Scene;

use super::level::{is_picture, Holder};
use super::Frame;

pub(in crate::bake) struct Subject {
    pub colour: Scene,
    pub normal: Scene,
    pub metallic: Scene,
    pub roughness: Scene,
    pub(super) holder: Holder,
    /// The drawn entities in the source scene.
    pub drawn: Vec<u32>,
    /// Each run's material and its area in square metres.
    pub worn: Vec<(MaterialAsset, f32)>,
    /// Whether most of its area casts a shadow, or a stand-in does.
    pub casts: bool,
    radius: f32,
    bottom: f32,
    top: f32,
}

impl Subject {
    pub(in crate::bake) fn of(scene: &Scene, root: u32) -> Result<Self, String> {
        if !scene.world.contains(root) {
            return Err(format!("no entity {root}"));
        }
        let holder = Holder::of(scene, root)?;
        let listed = finest(scene, root, holder.id);
        let shown = listed.iter().copied().filter(|&id| is_shown(scene, id));
        let drawn: Vec<u32> = shown.collect();
        if drawn.is_empty() {
            return Err("it shows no mesh".into());
        }
        let skinned = |&id: &u32| scene.world.mesh(id).is_some_and(|m| m.is_skinned());
        if drawn.iter().any(skinned) {
            return Err("a skinned mesh has no one shape".into());
        }
        let channel = |mode: &str| alone(scene, (root, holder.at), &drawn, mode);
        let mut out = Self {
            colour: channel("Albedo")?,
            normal: channel("Normals")?,
            metallic: channel("Metallic")?,
            roughness: channel("Roughness")?,
            // One in no level is never hidden.
            casts: scene.world.has_lod_group(holder.id)
                && listed.iter().any(|&id| is_shadow_stand_in(scene, id)),
            holder,
            worn: Vec::new(),
            drawn,
            radius: 0.0,
            bottom: f32::INFINITY,
            top: f32::NEG_INFINITY,
        };
        out.measure()?;
        Ok(out)
    }

    /// The channels' entities, each with its source.
    pub(in crate::bake) fn copies(&self) -> impl Iterator<Item = (u32, u32)> + '_ {
        let copies = self.colour.world.ids_with_mesh().into_iter();
        copies.zip(self.drawn.iter().copied())
    }

    pub(in crate::bake) fn at_every_level(&self, scene: &Scene, root: u32) -> Vec<u32> {
        let below = scene.world.self_and_descendants(root);
        let group = scene.world.lod_group(self.holder.id);
        let holds = |g: &LodGroupComponent, id: u32| g.renderers().any(|r| r == id);
        let listed = |id: &u32| group.as_deref().is_none_or(|g| holds(g, *id));
        below.filter(listed).collect()
    }

    pub(in crate::bake) fn holder(&self) -> u32 {
        self.holder.id
    }

    pub(super) fn frame(&self, edge: u32) -> Frame {
        Frame::around(self.radius, self.bottom, self.top, edge)
    }

    /// Metres, as an `LODGroup`'s size.
    pub(super) fn size(&self) -> f32 {
        (self.radius * 2.0).max(self.top - self.bottom)
    }

    fn measure(&mut self) -> Result<(), String> {
        let scene = &self.colour;
        let mut casting = 0.0;
        for id in scene.world.ids_with_mesh() {
            let to_root = scene.world.local_to_world(id);
            let mesh = scene.world.mesh(id).expect("an id with a mesh");
            let at = |i: u32| to_root.transform_point3(mesh.vertices[i as usize].position.into());
            for &i in &mesh.indices {
                let p = at(i);
                self.radius = self.radius.max(p.x.hypot(p.z));
                (self.bottom, self.top) = (self.bottom.min(p.y), self.top.max(p.y));
            }
            let slots = scene.world.material(id).map(|m| m.materials.len());
            let runs =
                rusty_components::mesh::clip_runs(mesh.index_ranges(), mesh.indices.len() as u32);
            for (slot, run) in rusty_components::mesh::material_runs(runs, slots) {
                let corners = &mesh.indices[run.start as usize..run.end as usize];
                let area = corners.chunks_exact(3).map(|t| {
                    let [a, b, c] = [at(t[0]), at(t[1]), at(t[2])];
                    (b - a).cross(c - a).length() * 0.5
                });
                let material = scene.material_entry_at(id, slot).map(|(_, m)| m.clone());
                let area = area.sum::<f32>();
                casting += if mesh.cast_shadows.casts() {
                    area
                } else {
                    -area
                };
                self.worn.push((material.unwrap_or_default(), area));
            }
        }
        self.casts |= casting >= 0.0;
        let size = self.size();
        match size.is_finite() && size > 0.0 {
            true => Ok(()),
            false => Err("its meshes have no size".into()),
        }
    }
}

pub(super) fn is_shown(scene: &Scene, id: u32) -> bool {
    in_use(scene, id, true) && !is_picture(scene, id)
}

fn is_shadow_stand_in(scene: &Scene, id: u32) -> bool {
    in_use(scene, id, false)
}

fn in_use(scene: &Scene, id: u32, visible: bool) -> bool {
    let mesh = scene.world.mesh(id);
    let has = mesh.is_some_and(|m| m.cast_shadows.is_visible() == visible && !m.indices.is_empty());
    has && scene.world.is_active_in_hierarchy(id)
}

fn finest(scene: &Scene, root: u32, holder: u32) -> Vec<u32> {
    let below = scene.world.self_and_descendants(root);
    let group = scene.world.lod_group(holder);
    let finest = group.as_ref().and_then(|g| g.levels.first());
    let listed = |id: &u32| finest.is_none_or(|l| l.renderers.contains(id));
    below.filter(listed).collect()
}

/// `at`, in `root`'s space, comes to the origin.
fn alone(
    scene: &Scene,
    (root, at): (u32, Vec3),
    drawn: &[u32],
    mode: &str,
) -> Result<Scene, String> {
    let mut out = Scene::new();
    out.skybox_path = String::new();
    out.materials = scene.materials.clone();
    out.cameras.view_modes.set(None, ViewMode::parse(mode)?);
    let mut copies = BTreeMap::new();
    for &id in drawn {
        let copy = copied(scene, &mut out, (root, at, id), &mut copies)?;
        let mut mesh = scene.world.mesh(id).expect("it is drawn").clone();
        // Neither may leave it out of a picture.
        (mesh.max_draw_distance, mesh.min_screen_size) = (0.0, 0.0);
        out.world.set_mesh(copy, Some(mesh));
        let material = scene.world.material(id).map(|m| m.clone());
        out.world.set_material(copy, material);
        for (name, value) in scene.shader_overrides.of(id).into_iter().flatten() {
            out.shader_overrides.set(copy, name.clone(), value.clone());
        }
    }
    Ok(out)
}

/// `id` and what it hangs from, up to `root`, which stands unturned.
fn copied(
    scene: &Scene,
    out: &mut Scene,
    (root, at, id): (u32, Vec3, u32),
    copies: &mut BTreeMap<u32, u32>,
) -> Result<u32, String> {
    if let Some(&copy) = copies.get(&id) {
        return Ok(copy);
    }
    let parent = scene.world.parent_id(id).filter(|_| id != root);
    let parent = parent
        .map(|p| copied(scene, out, (root, at, p), copies))
        .transpose()?;
    let copy = out.add_entity(String::new());
    let own = scene.world.transform(id).filter(|_| id != root);
    let own = own.map(|t| t.clone());
    let own = own.unwrap_or_else(|| TransformComponent::from_matrix(Mat4::from_translation(-at)));
    if let Some(mut transform) = out.world.transform_mut(copy) {
        *transform = own;
    }
    out.set_parent(copy, parent)?;
    copies.insert(id, copy);
    Ok(copy)
}

/// By area.
pub(super) fn mean(worn: &[(MaterialAsset, f32)], of: impl Fn(&MaterialAsset) -> Vec3) -> Vec3 {
    let whole: f32 = worn.iter().map(|(_, area)| area).sum();
    let sum: Vec3 = worn.iter().map(|(m, area)| of(m) * *area).sum();
    match whole > 0.0 {
        true => sum / whole,
        false => Vec3::ZERO,
    }
}
