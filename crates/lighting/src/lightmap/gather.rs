use std::borrow::Borrow;

use glam::Vec3;

use super::input::{BakeMesh, BakeRun, BakeScene};
use super::maps::{once, Clip, MapAverage, MapEncoding, MapReads};
use super::progress::BakeProgress;
use super::skin::{Cutout, Skin};
use rusty_asset::MapRef;
use rusty_components::mesh::{clip_runs, material_runs};
use rusty_components::{MaterialAsset, MeshComponent, RenderFace, RenderMode};
use rusty_scene::Scene;

impl BakeScene {
    /// A mapped Cutout is solid.
    pub fn gather(scene: &Scene, map_average: &MapAverage<'_>) -> Self {
        Self::gather_with(scene, MapReads::averages(map_average))
    }

    pub fn gather_with(scene: &Scene, maps: MapReads<'_>) -> Self {
        let unread = UnreadScene::gather(scene, &|_| true);
        let read = unread.read(maps, &BakeProgress::default());
        read.expect("nothing cancels it")
    }
}

/// A copy of the scene, a frame's work; its maps' averages are a worker's.
pub struct UnreadScene {
    scene: BakeScene,
    /// One per mesh of `scene`.
    draws: Vec<Vec<Draw<MaterialAsset>>>,
}

impl UnreadScene {
    /// Each LOD Group at its finest baked level: a coarser hull blacks out a probe inside it.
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
            let fades = mesh.vertices.iter().any(|v| v.color[3] != u8::MAX);
            if fades && drawn.iter().any(|d| d.mode() != RenderMode::Opaque) {
                baked.colors = mesh.vertices.iter().map(|v| v.color).collect();
            }
            if drawn.iter().any(|d| d.mode() == RenderMode::Cutout) {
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
                if matches!(&run.skin, Skin::Cut(cut) if !cut.opens(mesh)) {
                    run.skin = Skin::Solid;
                }
            }
            mesh.runs = runs;
        }
        (!progress.is_cancelled()).then_some(self.scene)
    }
}

/// Its opaque layer's.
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

struct Draw<M> {
    end: u32,
    /// A slot past the last run layers over it, judged by its own material.
    layered: bool,
    material: Option<M>,
}

impl Draw<&MaterialAsset> {
    fn mode(&self) -> RenderMode {
        self.material.map(|m| m.render_mode).unwrap_or_default()
    }

    fn owned(self) -> Draw<MaterialAsset> {
        Draw {
            end: self.end,
            layered: self.layered,
            material: self.material.cloned(),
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
    let (mut indices, mut draws) = (Vec::new(), Vec::new());
    let mut previous = None;
    for (slot, range) in material_runs(ranges, slots) {
        let layered = previous.as_ref() == Some(&range);
        if !layered {
            indices.extend_from_slice(&mesh.indices[range.start as usize..range.end as usize]);
        }
        draws.push(Draw {
            end: indices.len() as u32,
            layered,
            material: slots.and_then(|_| scene.material_entry_at(id, slot).map(|(_, m)| m)),
        });
        previous = Some(range);
    }
    (indices, draws)
}

fn runs_of<M: Borrow<MaterialAsset>>(draws: &[Draw<M>], maps: MapReads<'_>) -> Vec<BakeRun> {
    let mut runs = Vec::<BakeRun>::new();
    for draw in draws {
        let run = surface(draw.material.as_ref().map(M::borrow), maps);
        if !draw.layered {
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
        match (last.occludes, run.occludes) {
            (false, solid) if solid || more => {
                (last.occludes, last.albedo, last.skin) = (solid, run.albedo, run.skin);
            }
            (true, true) if matches!(run.skin, Skin::Solid) => last.skin = Skin::Solid,
            _ => {}
        }
        // Without holes, a Cutout layer's emission thins.
        last.emissive = match last.skin {
            Skin::Cut(_) => last.emissive + run.emissive,
            Skin::Solid | Skin::Pane { .. } => last.emissive * under + run.emissive * over,
        };
    }
    for (run, (_, face)) in runs.iter_mut().zip(drawn_faces(draws)) {
        run.two_sided = face == RenderFace::Both;
    }
    runs
}

/// Mirrors the forward shader: no material is white, unlit, opaque.
fn surface(material: Option<&MaterialAsset>, maps: MapReads<'_>) -> BakeRun {
    let Some(m) = material else {
        return BakeRun::default();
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
    let albedo = Vec3::from(m.base_color) * colour(&m.base_color_map) * occlusion;
    let emissive = Vec3::from(m.emissive) * colour(&m.emissive_map);
    let skin = match cut {
        Some(cut) => Skin::Cut(cut),
        None if m.is_transparent() => {
            Skin::pane(m, average(&m.base_color_map, MapEncoding::Alpha).x)
        }
        None => Skin::Solid,
    };
    BakeRun {
        albedo: albedo.clamp(Vec3::ZERO, Vec3::ONE),
        emissive: emissive * m.emission_share(),
        occludes: !m.is_transparent(),
        skin,
        ..Default::default()
    }
}
