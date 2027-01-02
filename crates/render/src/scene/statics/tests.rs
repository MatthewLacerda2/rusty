use super::{keepable, Row, Statics};
use crate::draw::batch::{BatchKey, OpaqueOrder};
use crate::draw::resources::SolidResources;
use crate::lod::mesh_levels::{LevelEye, LevelPick};
use crate::lod::LodSelection;
use crate::scene::fixture::{eye, yard};
use crate::scene::{RenderObject, RenderScene};
use crate::{Frustum, InstanceData, Renderer};
use rusty_scene::{Camera, Scene};

/// What a row says of its object, its batches by key.
fn said(statics: &Statics, slot: u32) -> Option<(Row, Vec<BatchKey>, glam::Mat4)> {
    let row = statics.row(slot)?;
    let at = statics.rows[row as usize].clone();
    let batches = &statics.draws[at.draws.start as usize..at.draws.end as usize];
    let keys = batches.iter().map(|&(b, _)| statics.batches[b as usize]);
    let keys = keys.collect();
    let world = statics.poses.world(row as usize);
    Some((Row { draws: 0..0, ..at }, keys, world))
}

/// Every row says what a build from scratch says, and a keepable object without one is pending.
pub(in crate::scene) fn rows_equal_fresh(rs: &RenderScene) -> Result<(), String> {
    let mut fresh = Statics::default();
    fresh.build(&rs.objects);
    let check = |(id, o): (&u32, &RenderObject)| {
        let (kept, now) = (said(&rs.statics, o.slot), said(&fresh, o.slot));
        let waits = keepable(o).is_some() && rs.statics.pending.contains(id);
        match kept == now || kept.is_none() && waits {
            true => Ok(()),
            false => Err(format!("object {id}: kept {kept:?}, fresh {now:?}")),
        }
    };
    rs.objects.iter().try_for_each(check)
}

pub(super) fn solids(r: &mut Renderer, scene: &Scene, cam: &Camera) -> SolidResources {
    drawn_by(r, scene, cam, false)
}

/// With the selection ringed.
pub(super) fn solids_at(r: &mut Renderer, scene: &Scene, cam: &Camera) -> SolidResources {
    drawn_by(r, scene, cam, true)
}

/// Its levels picked for a frame 1080 pixels high.
fn drawn_by(r: &mut Renderer, scene: &Scene, cam: &Camera, rings: bool) -> SolidResources {
    let frustum = Frustum::from_view_proj(cam.build_view_projection(1.0));
    let lod = LodSelection::for_camera(scene, cam);
    let marks = (rings, None, OpaqueOrder::Unranked);
    let camera = (scene.id(), None, 0);
    let mut picks = LevelPick::new(LevelEye::new(cam, 1080, 1.0), (camera, Default::default()));
    r.precreate_solid_resources(scene, cam, (&frustum, &lod, &mut picks), marks)
}

type Draws = Vec<(BatchKey, Vec<InstanceData>)>;

/// Each batch with its instances by object; a run is ordered otherwise when kept.
fn drawn(solids: &SolidResources) -> Draws {
    let draws = &solids.draws;
    let of = |b: &crate::draw::batch::DrawBatch| {
        let run = b.instances.start as usize..b.instances.end as usize;
        let mut instances = draws.instances[run].to_vec();
        instances.sort_by_key(|i| i.object);
        (b.key, instances)
    };
    draws.batches().map(of).collect()
}

/// A camera draws, counts and tests with the rows what it does with every object item by item.
pub(in crate::scene) fn draws_as_items(r: &mut Renderer, scene: &Scene) -> Result<(), String> {
    let cam = eye();
    let told = |r: &mut Renderer| {
        let mut s = solids(r, scene, &cam);
        s.tested.sort_by_key(|t| t.0);
        (drawn(&s), s.visible, s.culls, s.tested)
    };
    let kept = told(r);
    let own = |r: &mut Renderer, statics: Statics| {
        let rs = r.retained.scene_mut(scene.id()).expect("extracted");
        std::mem::replace(&mut rs.statics, statics)
    };
    let statics = own(r, Statics::default());
    let items = told(r);
    own(r, statics);
    match kept == items {
        true => Ok(()),
        false => Err(format!("kept {kept:?}\nitem by item {items:?}")),
    }
}

/// Enough statics that one change rebuilds nothing.
pub(super) const PROPS: u32 = 40;

pub(super) fn statics() -> Scene {
    let mut scene = yard(PROPS);
    for id in scene.world.ids_with_mesh() {
        scene.world.set_static(id, true);
        scene.world.transform_mut(id).unwrap().position.x *= 0.1;
    }
    scene
}

/// The kept rows, by id, that still answer.
pub(super) fn rows(r: &Renderer, scene: &Scene) -> Vec<u32> {
    let rs = r.retained.scene(scene.id()).expect("extracted");
    let kept = rs
        .objects()
        .filter(|(_, o)| rs.statics.row(o.slot).is_some());
    kept.map(|(id, _)| id).collect()
}

pub(super) fn holds(r: &mut Renderer, scene: &Scene, why: &str) {
    rows_equal_fresh(r.retained.scene(scene.id()).unwrap())
        .unwrap_or_else(|e| panic!("{why}: {e}"));
    draws_as_items(r, scene).unwrap_or_else(|e| panic!("{why}: {e}"));
}
