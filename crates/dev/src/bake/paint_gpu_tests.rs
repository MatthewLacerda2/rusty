//! A scene's surface shader reaches both bakes: a wall it makes glow lights the floor and the
//! probe before it.

use std::collections::BTreeMap;

use glam::Vec3;

use crate::bake::lightmap::gather_bake_input;
use crate::bake::probe::bake_scene_probes;
use crate::bake::progress::BakeLog;
use rusty_components::{MaterialAsset, MaterialComponent};
use rusty_scene::create::{primitive_mesh_component, Primitive};
use rusty_scene::Scene;
use rusty_shadergen::recipe::{BlockSel, ParamValue, PassKind, ShaderRecipe};
use rusty_shadergen::{bake_recipe, engine_shader_dir, DEFAULT_OUT_DIR};

/// A project of the test's own, holding `neon`: a glow by world height, none under 1 m.
fn project() {
    let dir = rusty_test_support::temp::dir();
    // lint: allow(statement-opt-out) the working-directory move, not a clock read
    #[expect(
        clippy::disallowed_methods,
        reason = "a process of its own (`alone!`), so no other test sees the move"
    )]
    std::env::set_current_dir(dir).unwrap();
    let blue = [0.0, 0.0, 8.0].to_vec();
    let params = BTreeMap::from([
        ("color".to_string(), ParamValue::Vector(blue)),
        ("top".to_string(), ParamValue::Scalar(1.0)),
        ("bottom".to_string(), ParamValue::Scalar(0.99)),
    ]);
    let recipe = ShaderRecipe {
        pass: PassKind::Surface,
        name: "neon".into(),
        blocks: vec![BlockSel {
            id: "height_fog".into(),
            params,
        }],
    };
    bake_recipe(&recipe, engine_shader_dir(), DEFAULT_OUT_DIR).unwrap();
}

/// A black wall 2 m high over the origin, a probe before its lower half and one its upper.
fn wall(shader: Option<&str>) -> Scene {
    let mut scene = Scene::new();
    scene.ambient_intensity = 0.0;
    let black = MaterialAsset {
        base_color: [0.0; 3],
        shader: shader.map(str::to_owned),
        ..MaterialAsset::default()
    };
    scene.materials.insert("wall".into(), black);
    let id = scene.add_entity("Wall".into());
    let mesh = primitive_mesh_component(Primitive::Box);
    scene.world.set_mesh(id, mesh);
    scene.world.set_static(id, true);
    let material = MaterialComponent::new("wall");
    scene.world.set_material(id, Some(material));
    let mut t = scene.world.transform_mut(id).unwrap();
    (t.position, t.scale) = (Vec3::Y, Vec3::new(4.0, 2.0, 0.2));
    drop(t);
    scene.probes.add_probe(Vec3::new(0.0, 0.5, 0.4));
    scene.probes.add_probe(Vec3::new(0.0, 1.5, 0.4));
    scene
}

fn lit(scene: &mut Scene) -> [Vec3; 2] {
    bake_scene_probes(scene, &mut BakeLog::off()).unwrap();
    let probes = scene.probes.probes();
    [0, 1].map(|i| probes[i].sh.eval(Vec3::NEG_Z))
}

#[test]
fn gpu_a_wall_its_shader_makes_glow_lights_a_probe_where_it_glows() {
    rusty_test_support::alone!(a_wall_its_shader_makes_glow);
}

fn a_wall_its_shader_makes_glow() {
    if rusty_render::test_gpu::headless_or_skip(8, 8).is_none() {
        return;
    }
    project();
    assert_eq!(lit(&mut wall(None)), [Vec3::ZERO; 2]);
    let [low, high] = lit(&mut wall(Some("neon")));
    assert!(low.z > 5.0 && low.z > 3.0 * high.z, "{low} {high}");
    assert!(low.x < 0.01 * low.z, "blue alone: {low}");

    let painted = |scene| gather_bake_input(&scene).meshes[0].runs[0].paint.is_some();
    assert!(painted(wall(Some("neon"))) && !painted(wall(None)));
}
