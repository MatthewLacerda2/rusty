use crate::bake::report::lightmaps;
use crate::bake::report::probes::scene_fingerprint;
use rusty_components::{MeshRevision, ShadowCasting};
use rusty_edit::authoring::{create_entity, Primitive};
use rusty_lighting::lightmap::BakeScene;
use rusty_scene::Scene;

fn wall() -> (Scene, u32) {
    let mut scene = Scene::new();
    let wall = create_entity(&mut scene, "Wall", Some(Primitive::Box));
    scene.world.set_static(wall, true);
    (scene, wall)
}

fn paint(scene: &mut Scene, id: u32, color: [u8; 4]) {
    let mut mesh = scene.world.mesh_mut(id).expect("a box");
    let painted: Vec<_> = mesh.vertices.iter().map(|v| v.with_color(color)).collect();
    mesh.vertices = painted.into();
    mesh.revision = MeshRevision::next();
}

fn lightmaps_print(scene: &Scene) -> u64 {
    let input = BakeScene::gather(scene, &|_, _| None);
    assert_eq!(input.meshes.len(), 1, "the wall is baked");
    lightmaps::fingerprint(&input, &Default::default())
}

#[test]
fn a_repainted_wall_moves_the_lightmap_reports_fingerprint_and_its_alpha_does_not() {
    let (mut scene, wall) = wall();
    let white = lightmaps_print(&scene);
    paint(&mut scene, wall, [255, 0, 0, 255]);
    let red = lightmaps_print(&scene);
    assert_ne!(red, white);
    paint(&mut scene, wall, [255, 0, 0, 9]);
    assert_eq!(lightmaps_print(&scene), red, "the bake reads no alpha");
}

/// `ShadowsOnly` takes no part in the occlusion bake, so it is hashed by the other path.
#[test]
fn a_repainted_wall_moves_the_probe_reports_fingerprint_on_both_geometry_paths() {
    for cast in [ShadowCasting::On, ShadowCasting::ShadowsOnly] {
        let (mut scene, wall) = wall();
        scene.world.mesh_mut(wall).expect("a box").cast_shadows = cast;
        let white = scene_fingerprint(&scene);
        paint(&mut scene, wall, [255, 0, 0, 255]);
        let red = scene_fingerprint(&scene);
        assert_ne!(red, white, "{cast:?}");
        paint(&mut scene, wall, [255, 0, 0, 0]);
        assert_ne!(scene_fingerprint(&scene), red, "alpha cuts, {cast:?}");
    }
}
