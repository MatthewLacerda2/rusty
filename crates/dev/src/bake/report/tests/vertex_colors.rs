use crate::bake::report::lightmaps;
use crate::bake::report::probes::scene_fingerprint;
use rusty_components::{MaterialAsset, MaterialComponent, MeshRevision, RenderMode, ShadowCasting};
use rusty_edit::authoring::{create_entity, Primitive};
use rusty_lighting::lightmap::BakeScene;
use rusty_scene::Scene;

fn wall() -> (Scene, u32) {
    let mut scene = Scene::new();
    let wall = create_entity(&mut scene, "Wall", Some(Primitive::Box));
    scene.world.set_static(wall, true);
    let key = scene.ensure_material_key(wall).expect("a material");
    scene
        .materials
        .get_mut(&key)
        .expect("its own")
        .vertex_colors = true;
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

#[test]
fn colours_no_material_asks_for_move_neither_report() {
    let (mut scene, wall) = wall();
    let key = scene.ensure_material_key(wall).expect("a material");
    scene
        .materials
        .get_mut(&key)
        .expect("its own")
        .vertex_colors = false;
    let white = (lightmaps_print(&scene), scene_fingerprint(&scene));
    paint(&mut scene, wall, [255, 0, 0, 9]);
    assert_eq!((lightmaps_print(&scene), scene_fingerprint(&scene)), white);
}

/// Vertex alpha fades a pane and clips a Cutout, whose map reads the vertices' UVs.
#[test]
fn a_see_through_walls_alpha_and_uvs_move_the_reports_that_read_them() {
    for mode in RenderMode::ALL {
        let (mut scene, wall) = wall();
        let m = MaterialAsset {
            render_mode: mode,
            vertex_colors: true,
            ..MaterialAsset::default()
        };
        scene.materials.insert("m".into(), m);
        let worn = MaterialComponent::new("m");
        scene.world.set_material(wall, Some(worn));
        paint(&mut scene, wall, [255, 255, 255, 200]);
        let fainter = lightmaps_print(&scene);
        paint(&mut scene, wall, [255, 255, 255, 9]);
        let faded = (lightmaps_print(&scene), scene_fingerprint(&scene));
        assert_eq!(faded.0 != fainter, mode != RenderMode::Opaque, "{mode:?}");
        let mut mesh = scene.world.mesh_mut(wall).expect("a box");
        let mut vertices = mesh.vertices.to_vec();
        vertices.iter_mut().for_each(|v| v.tex_coords[0] += 0.5);
        mesh.vertices = vertices.into();
        drop(mesh);
        let moved = (lightmaps_print(&scene), scene_fingerprint(&scene));
        let cut = mode == RenderMode::Cutout;
        assert_eq!((moved.0 != faded.0, moved.1 != faded.1), (cut, cut));
    }
}
