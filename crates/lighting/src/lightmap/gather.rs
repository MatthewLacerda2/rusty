use std::borrow::Borrow;
use std::sync::Arc;

use glam::Vec3;

use super::input::{BakeMesh, BakeRun, BakeScene, Unlit};
use super::maps::{once, Clip, MapAverage, MapEncoding, MapReads};
use super::paint::Coat;
use super::progress::BakeProgress;
use super::skin::{Cutout, Skin};
use rusty_asset::MapRef;
use rusty_components::mesh::{clip_runs, material_runs};
use rusty_components::{BlendMode, MaterialAsset, MeshComponent, RenderFace, RenderMode};
use rusty_scene::Scene;

impl BakeScene {
    /// A mapped Cutout is solid.
    pub fn gather(scene: &Scene, map_average: &MapAverage<'_>) -> Self {
        Self::gather_with(scene, MapReads::averages(map_average))
    }

    pub fn gather_with(scene: &Scene, maps: MapReads<'_>) -> Self {
        let read = UnreadScene::for_lightmaps(scene).read(maps, &BakeProgress::default());
        read.expect("nothing cancels it")
    }
}

/// A frame's copy of the scene; a worker averages its maps.
pub struct UnreadScene {
    pub(super) scene: BakeScene,
    pub(super) draws: Vec<Vec<Draw<MaterialAsset>>>,
}

impl UnreadScene {
    /// A coarser LOD level lit by the probes would only stand in the finest one's light.
    pub fn for_lightmaps(scene: &Scene) -> Self {
        let coarser = super::probe::coarser_levels(scene);
        let probe_lit = |id| scene.world.mesh(id).is_some_and(|m| m.reads_probes());
        Self::gather(scene, &|id| !(coarser.contains(&id) && probe_lit(id)))
    }

    /// A coarser LOD hull blacks out a probe inside it.
    pub fn for_probes(scene: &Scene) -> Self {
        let coarser = super::probe::coarser_levels(scene);
        let mut out = Self::gather(scene, &|id| !coarser.contains(&id));
        // The channels the frame masks by, never freshly assigned ones.
        out.scene.use_recorded_channels(scene);
        out
    }

    fn gather(scene: &Scene, keep: &dyn Fn(u32) -> bool) -> Self {
        let mut out = BakeScene {
            sky: scene.drawn_ambient().radiance(),
            diffuse: scene.lighting_settings.diffuse_model,
            ..Default::default()
        };
        let mut draws = Vec::new();
        for id in scene.world.ids_with_mesh() {
            if !BakeScene::takes_mesh(scene, id) || !keep(id) {
                continue;
            }
            let mesh = scene.world.mesh(id).expect("id came from ids_with_mesh");
            let (indices, drawn) = draws_of(scene, id, &mesh);
            if indices.is_empty() {
                continue;
            }
            let mut baked = BakeMesh::of_entity(scene, id, &mesh, indices, Vec::new());
            let mirrored = scene.world.local_to_world(id).determinant() < 0.0;
            let asking = drawn.iter().filter(|d| d.vertex_colors());
            baked.colors = super::density::read_colors(&mesh, asking.map(Draw::mode));
            if (drawn.iter()).any(|d| d.mode() == RenderMode::Cutout || d.shaded) {
                baked.uvs = mesh.vertices.iter().map(|v| v.tex_coords.into()).collect();
            }
            baked.turn_to_drawn_side(&drawn_faces(&drawn), mirrored);
            out.meshes.push(baked);
            draws.push(drawn.into_iter().map(Draw::owned).collect());
        }
        out.gather_lights(scene);
        Self { scene: out, draws }
    }

    /// `None` once cancelled, noticed between two maps.
    pub fn read(mut self, maps: MapReads<'_>, progress: &BakeProgress) -> Option<BakeScene> {
        let average = once(|(map, encoding): &(MapRef, MapEncoding)| {
            (!progress.is_cancelled()).then(|| (maps.average)(map, *encoding))?
        });
        let alpha = once(|map: &MapRef| (!progress.is_cancelled()).then(|| (maps.alpha)(map))?);
        let kept = once(|(map, encoding, clip): &(MapRef, MapEncoding, Clip)| {
            (!progress.is_cancelled()).then(|| (maps.kept)(map, *encoding, clip))?
        });
        let maps = MapReads {
            average: &|map, encoding| average(&(map.clone(), encoding)),
            alpha: &alpha,
            kept: &|map, encoding, clip| kept(&(map.clone(), encoding, clip.clone())),
        };
        for (mesh, draws) in self.scene.meshes.iter_mut().zip(&self.draws) {
            let mut runs = runs_of(draws, maps);
            for run in &mut runs {
                if matches!(&run.skin, Skin::Cut(cut) if !cut.opens(mesh, run.vertex_colors)) {
                    run.skin = Skin::Solid;
                }
            }
            mesh.runs = runs;
            mesh.settle_paints();
        }
        (!progress.is_cancelled()).then_some(self.scene)
    }
}

fn drawn_faces<M: Borrow<MaterialAsset>>(draws: &[Draw<M>]) -> Vec<(u32, RenderFace)> {
    let of = |d: &Draw<M>| match d.material.as_ref().map(M::borrow) {
        Some(m) => (m.render_face, !m.is_transparent()),
        None => (RenderFace::Front, true),
    };
    let mut runs: Vec<(u32, RenderFace, bool)> = Vec::new();
    for draw in draws {
        let (face, opaque) = of(draw);
        match runs.last_mut().filter(|_| draw.layered) {
            Some(last) if opaque && !last.2 => (last.1, last.2) = (face, true),
            Some(_) => {}
            None => runs.push((draw.end, face, opaque)),
        }
    }
    runs.into_iter().map(|(end, face, _)| (end, face)).collect()
}

pub(super) struct Draw<M> {
    pub slot: usize,
    pub end: u32,
    /// A slot past the last run layers over it.
    pub layered: bool,
    /// Not a bulb.
    pub shaded: bool,
    pub unlit: bool,
    pub material: Option<M>,
    pub coat: Option<Coat>,
}

impl Draw<&MaterialAsset> {
    fn mode(&self) -> RenderMode {
        self.material.map(|m| m.render_mode).unwrap_or_default()
    }

    fn vertex_colors(&self) -> bool {
        self.material.is_some_and(|m| m.vertex_colors)
    }

    fn owned(self) -> Draw<MaterialAsset> {
        Draw {
            slot: self.slot,
            end: self.end,
            layered: self.layered,
            shaded: self.shaded,
            unlit: self.unlit,
            material: self.material.cloned(),
            coat: self.coat,
        }
    }
}

pub(super) fn drawn_runs(
    scene: &Scene,
    id: u32,
    mesh: &MeshComponent,
    map_average: &MapAverage<'_>,
) -> (Vec<u32>, Vec<BakeRun>) {
    let (indices, draws) = draws_of(scene, id, mesh);
    (indices, runs_of(&draws, MapReads::averages(map_average)))
}

fn draws_of<'a>(
    scene: &'a Scene,
    id: u32,
    mesh: &MeshComponent,
) -> (Vec<u32>, Vec<Draw<&'a MaterialAsset>>) {
    let ranges = clip_runs(mesh.index_ranges(), mesh.indices.len() as u32);
    let slots = scene.world.material(id).map(|m| m.materials.len());
    let unlit = scene.world.has_light(id);
    let (mut indices, mut draws) = (Vec::new(), Vec::new());
    let mut previous = None;
    for (slot, range) in material_runs(ranges, slots) {
        let layered = previous.as_ref() == Some(&range);
        if !layered {
            indices.extend_from_slice(&mesh.indices[range.start as usize..range.end as usize]);
        }
        let material = slots.and_then(|_| scene.material_entry_at(id, slot).map(|(_, m)| m));
        draws.push(Draw {
            slot,
            end: indices.len() as u32,
            layered,
            shaded: material.is_some_and(|m| m.shader.is_some()) && !unlit,
            unlit,
            material,
            coat: None,
        });
        previous = Some(range);
    }
    (indices, draws)
}

fn runs_of<M: Borrow<MaterialAsset>>(draws: &[Draw<M>], maps: MapReads<'_>) -> Vec<BakeRun> {
    let (mut runs, mut coats) = (Vec::<BakeRun>::new(), Vec::<Option<Coat>>::new());
    for draw in draws {
        let material = draw.material.as_ref().map(M::borrow);
        let run = surface(material, maps, draw.unlit);
        let share = material.map_or(1.0, MaterialAsset::emission_share);
        let coat = draw.coat.as_ref().map(|c| c.thinned(share));
        if !draw.layered {
            coats.push(coat);
            runs.push(BakeRun {
                end: draw.end,
                ..run
            });
            continue;
        }
        let last = runs
            .last_mut()
            .expect("a layered draw follows its run's first");
        let (under, over) = (last.skin.left(), run.skin.left());
        let more = run.skin.opacity() > last.skin.opacity();
        let covers = !last.occludes && (run.occludes || more);
        match (last.occludes, run.occludes) {
            (false, solid) if covers => {
                (last.occludes, last.albedo, last.skin) = (solid, run.albedo, run.skin);
                (last.unlit, last.vertex_colors) = (run.unlit, run.vertex_colors);
            }
            (true, true) if matches!(run.skin, Skin::Solid) => last.skin = Skin::Solid,
            _ => {}
        }
        // Without holes, a Cutout layer's emission thins.
        let shares = match last.skin {
            Skin::Cut(_) => (1.0, 1.0),
            Skin::Solid | Skin::Pane { .. } => (under, over),
        };
        last.emissive = last.emissive * shares.0 + run.emissive * shares.1;
        if let (Some(Some(under)), Some(over)) = (coats.last_mut(), coat) {
            under.layer(&over, covers, shares);
        }
    }
    for (run, coat) in runs.iter_mut().zip(coats) {
        run.paint = coat.map(|c| Arc::new(c.paint()));
    }
    for (run, (_, face)) in runs.iter_mut().zip(drawn_faces(draws)) {
        run.two_sided = face == RenderFace::Both;
    }
    runs
}

/// Mirrors the forward shader: no material is white, unlit, opaque.
fn surface(material: Option<&MaterialAsset>, maps: MapReads<'_>, unlit: bool) -> BakeRun {
    let Some(m) = material else {
        return BakeRun {
            unlit: unlit.then_some(Unlit {
                colour: Vec3::ONE,
                added: 1.0,
            }),
            ..Default::default()
        };
    };
    let cut = (m.render_mode == RenderMode::Cutout)
        .then(|| Cutout::of(m, m.base_color_map.as_ref().and_then(maps.alpha)));
    let clip = cut.as_ref().and_then(Cutout::clip);
    let average = |map: &Option<MapRef>, encoding| {
        let read = |map: &MapRef| {
            let kept = clip.as_ref().and_then(|c| (maps.kept)(map, encoding, c));
            kept.or_else(|| (maps.average)(map, encoding))
        };
        map.as_ref().and_then(read).unwrap_or(Vec3::ONE)
    };
    let colour = |map: &Option<MapRef>| average(map, MapEncoding::Colour);
    // Its `mapping::occlusion` lerp, on the map's average red.
    let red = average(&m.occlusion_map, MapEncoding::Data).x;
    let occlusion = 1.0 + m.occlusion_amount() * (red - 1.0);
    let base = Vec3::from(m.base_color) * colour(&m.base_color_map);
    let emissive = Vec3::from(m.emissive) * colour(&m.emissive_map);
    let alpha = || average(&m.base_color_map, MapEncoding::Alpha).x;
    let skin = match cut {
        Some(cut) => Skin::Cut(cut),
        None if m.is_transparent() => Skin::pane(m, alpha()),
        None => Skin::Solid,
    };
    let added = || match m.blend_mode {
        _ if !m.is_transparent() => 1.0,
        BlendMode::Premultiply => 1.0,
        BlendMode::Multiply => 0.0,
        BlendMode::Alpha | BlendMode::Additive => (m.alpha * alpha()).clamp(0.0, 1.0),
    };
    BakeRun {
        albedo: (base * occlusion).clamp(Vec3::ZERO, Vec3::ONE),
        vertex_colors: m.vertex_colors,
        emissive: emissive * m.emission_share(),
        unlit: unlit.then(|| Unlit {
            colour: base,
            added: added(),
        }),
        occludes: !m.is_transparent(),
        skin,
        ..Default::default()
    }
}
