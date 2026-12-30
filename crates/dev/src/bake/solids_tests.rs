use glam::Vec3;

use super::{auto_place_light, static_solids, survey};
use rusty_edit::authoring::{create_entity, Primitive};
use rusty_lighting::placement::{
    plan_reflection_probes, Layout, ReflectionPlacement, Solid, PROBE_CLEARANCE,
};
use rusty_scene::lighting::probe::ProbeVolume;
use rusty_scene::Scene;

fn room_under_a_mesh_ceiling() -> Scene {
    let mut scene = Scene::new();
    let block = rusty_lighting::placement::test_level::block;
    let (r, h) = (6.0, 4.0);
    block(&mut scene, Vec3::new(-r, -0.2, -r), Vec3::new(r, 0.0, r));
    block(
        &mut scene,
        Vec3::new(-r, 0.0, -r),
        Vec3::new(r, h, -r + 0.3),
    );
    block(&mut scene, Vec3::new(-r, 0.0, r - 0.3), Vec3::new(r, h, r));
    block(
        &mut scene,
        Vec3::new(-r, 0.0, -r),
        Vec3::new(-r + 0.3, h, r),
    );
    block(&mut scene, Vec3::new(r - 0.3, 0.0, -r), Vec3::new(r, h, r));
    let ceiling = create_entity(&mut scene, "Ceiling", Some(Primitive::Box));
    scene.world.set_static(ceiling, true);
    scene.world.set_collider(ceiling, None);
    if let Some(mut t) = scene.world.transform_mut(ceiling) {
        t.position = Vec3::new(0.0, h + 0.1, 0.0);
        t.scale = Vec3::new(2.0 * r, 0.2, 2.0 * r);
    }
    scene
}

#[test]
fn a_mesh_ceiling_roofs_its_room() {
    let scene = room_under_a_mesh_ceiling();
    let solids = static_solids(&scene);
    let layout = Layout::of(&solids);
    let floor = survey(&scene, None, 0.5);
    let plans = plan_reflection_probes(
        &scene,
        &layout,
        floor.as_ref().map(|f| &f.grid),
        &ReflectionPlacement::default(),
        &[],
    );
    assert!(!plans.is_empty());
    assert!(
        plans.iter().any(|p| p.box_projection && p.box_max.y == 4.0),
        "roofed, not open air: {plans:?}"
    );
    let mut light = ProbeVolume::new();
    assert!(auto_place_light(
        &mut light,
        (&scene, &layout, floor.as_ref()),
        4.0
    ));
    let in_ceiling = |y: f32| y > 4.0 - PROBE_CLEARANCE && y < 4.2 + PROBE_CLEARANCE;
    let at = light.probes().iter().map(|p| p.position);
    assert!(at.clone().any(|p| p.y < 4.0 && p.abs().max_element() < 6.0));
    assert!(
        !at.clone()
            .any(|p| in_ceiling(p.y) && p.x.abs() < 6.0 && p.z.abs() < 6.0),
        "a light probe in the ceiling"
    );
}

#[test]
fn a_transparent_mesh_is_not_solid() {
    use rusty_components::{MaterialAsset, MaterialComponent, RenderMode};
    let mut scene = room_under_a_mesh_ceiling();
    let ceiling = scene.world.ids_with_mesh()[0];
    let glass = MaterialAsset {
        render_mode: RenderMode::Transparent,
        ..MaterialAsset::default()
    };
    scene.materials.insert("glass".into(), glass);
    scene
        .world
        .set_material(ceiling, Some(MaterialComponent::new("glass")));
    let solids: Vec<Solid> = static_solids(&scene);
    let triangles: usize = solids
        .iter()
        .filter(|s| !s.convex)
        .map(|s| s.triangles.len())
        .sum();
    assert_eq!(triangles, 0, "the glass's triangles are left out");
}

#[test]
// lint: allow(skip) a timing measurement in a release build, run by hand, never a gate
#[ignore = "a release-build measurement, run by hand"]
fn spaces_cost_at_dust2_scale() {
    use rusty_lighting::placement::spaces::{Spaces, CELL};
    let solids = static_solids(&rusty_scene::test_levels::rooms::rooms(20));
    let start = std::time::Instant::now();
    let found = Spaces::find(&solids, CELL).expect("rooms");
    println!(
        "{} spaces, {} openings in {:.1?}",
        found.spaces.len(),
        found.openings.len(),
        start.elapsed()
    );
}
