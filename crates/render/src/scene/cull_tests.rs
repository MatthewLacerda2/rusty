//! The camera's cull through the static tree against the walk over every object it replaced.

use glam::Vec3;

use super::{Bounds, RenderScene};
use crate::draw::visibility::{CameraCulls, ViewCull};
use crate::lod::LodSelection;
use crate::{Frustum, Renderer};
use rusty_scene::{Camera, Scene};

/// The walk the tree replaced: every object in `objects()` order, tested one by one.
fn walk(r: &Renderer, scene: &Scene, rs: &RenderScene, view: &ViewCull) -> (Vec<u32>, CameraCulls) {
    let mut culls = CameraCulls::default();
    let row = view
        .occlusion
        .and_then(|eye| rs.occlusion.row(eye, view.mask));
    let mut kept = Vec::new();
    for (id, object) in rs.objects() {
        if !r.camera_draws(object, view.mask) {
            continue;
        }
        if view.lod.hides(id) {
            culls.lod_hidden += 1;
            continue;
        }
        culls.tested += 1;
        let bounds: Bounds = r.object_bounds(scene, id, object);
        if bounds.is_some_and(|(min, max)| !view.frustum.intersects_aabb(min, max)) {
            culls.culled += 1;
            continue;
        }
        let small = |(min, max): (Vec3, Vec3)| {
            let centre = (min + max) * 0.5;
            (view.small).culls_by(object.small, centre, object.local_aabb, object.world)
        };
        if bounds.is_some_and(small) {
            culls.size_culled += 1;
            continue;
        }
        let hides = |row| rs.occlusion.hides(row, id) && !object.outside_pvs();
        if row.as_ref().is_some_and(hides) {
            culls.occluded += 1;
            continue;
        }
        if object.resident && !object.slots.is_empty() {
            kept.push(id);
        }
    }
    (kept, culls)
}

/// Cameras that see all, part and none of a yard laid along x at z = -4.
fn cameras() -> [Camera; 4] {
    [
        Camera::new(Vec3::new(0.0, 1.0, 3.0), -90.0, -10.0),
        Camera::new(Vec3::new(-3.0, 1.0, -4.0), 0.0, 0.0),
        Camera::new(Vec3::new(0.0, 1.0, 3.0), 90.0, 0.0),
        Camera::new(Vec3::new(0.0, 40.0, -4.0), -90.0, -89.0),
    ]
}

/// The ids the tree's cull keeps, by its rows and item by item.
fn culled(r: &Renderer, scene: &Scene, view: &ViewCull) -> (Vec<u32>, CameraCulls) {
    let rs = r.retained.scene(scene.id()).expect("extracted");
    let mut culls = CameraCulls::default();
    let of = (rs, &rs.statics);
    let kept = r.cull_scene(scene, of, (view, &[], None), &mut culls);
    let rows = kept.rows.rows().map(|row| rs.statics.id(row));
    let mut ids: Vec<u32> = rows.chain(kept.items.iter().map(|i| i.0)).collect();
    ids.sort_unstable();
    (ids, culls)
}

/// The tree's cull keeps what the walk keeps, and counts what it counts, for
/// each camera and a few culling masks.
pub(in crate::scene) fn tree_equals_walk(r: &Renderer, scene: &Scene) -> Result<(), String> {
    let rs = r
        .retained
        .scene(scene.id())
        .ok_or("the scene is not kept")?;
    for cam in cameras() {
        let frustum = Frustum::from_view_proj(cam.projection_matrix(1.0) * cam.view_matrix());
        let lod = LodSelection::for_camera(scene, &cam);
        for mask in [u32::MAX, 1, !1] {
            let view = ViewCull {
                mask,
                lod: &lod,
                frustum: &frustum,
                small: r.small_object_cull(&cam),
                near: None,
                occlusion: r.occlusion_eye(&cam),
            };
            let tree = culled(r, scene, &view);
            let mut walked = walk(r, scene, rs, &view);
            walked.0.sort_unstable();
            if tree != walked {
                let at = (cam.position, mask);
                return Err(format!("{at:?}: tree {tree:?}, walk {walked:?}"));
            }
        }
    }
    Ok(())
}

#[test]
fn gpu_a_static_prop_moved_out_of_view_or_hidden_by_its_lod_is_culled_as_the_walk_culls_it() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(super::super::fixture::RES, 32) else {
        return;
    };
    let mut scene = super::super::fixture::yard(6);
    let ids = scene.world.ids_with_mesh();
    for &id in &ids {
        scene.world.set_static(id, true);
    }
    let (moved, grouped) = (ids[1], ids[2]);
    let group = scene.add_entity("Group".to_string());
    scene.set_parent(grouped, Some(group)).unwrap();
    let level = |screen_height, renderers| rusty_components::LodLevel {
        screen_height,
        renderers,
        ..Default::default()
    };
    let levels = vec![level(2.0, vec![grouped]), level(0.0, vec![])];
    let lod = rusty_components::LodGroupComponent {
        levels,
        size: 1.0,
        ..Default::default()
    };
    scene.world.set_lod_group(group, Some(lod));
    r.extract_scene(&scene);
    tree_equals_walk(&r, &scene).unwrap();
    scene.world.transform_mut(moved).unwrap().position = Vec3::new(500.0, 0.0, -4.0);
    r.extract_scene(&scene);
    let rs = r.retained.scene(scene.id()).unwrap();
    assert_eq!(
        rs.caster_index().strays(),
        1,
        "the tree is not rebuilt for one move"
    );
    tree_equals_walk(&r, &scene).unwrap();
    let cam = cameras()[0].clone();
    let frustum = Frustum::from_view_proj(cam.projection_matrix(1.0) * cam.view_matrix());
    let lod = LodSelection::for_camera(&scene, &cam);
    let view = ViewCull {
        mask: u32::MAX,
        lod: &lod,
        frustum: &frustum,
        small: r.small_object_cull(&cam),
        near: None,
        occlusion: None,
    };
    let (kept, culls) = culled(&r, &scene, &view);
    assert!(
        !kept.contains(&moved) && !kept.contains(&grouped),
        "{kept:?}"
    );
    assert_eq!((culls.lod_hidden, culls.culled), (1, 1), "{culls:?}");
}
