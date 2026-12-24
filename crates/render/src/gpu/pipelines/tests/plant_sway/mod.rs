mod cull_tests;
mod draw_tests;
mod motion_tests;
mod origin_tests;
mod pvs_tests;

use glam::{Quat, Vec3};

use rusty_components::MaterialAsset;
use rusty_scene::create::{create_entity, create_live_light, Primitive};
use rusty_scene::Scene;
use rusty_shadergen::recipe::{BlockSel, PassKind, ShaderRecipe};
use rusty_shadergen::{bake_recipe, engine_shader_dir, DEFAULT_OUT_DIR};

/// Game time a pole at the origin leans furthest: a quarter of a sway at the default speed.
const FURTHEST: f32 = 0.25 / 0.3;
const TALL: f32 = 4.0;

pub(crate) struct Sway(pub(crate) String);

impl Sway {
    pub(crate) fn bake(tag: &str) -> Self {
        let name = format!("test_plant_sway_{tag}_{}", std::process::id());
        let recipe = ShaderRecipe {
            pass: PassKind::Surface,
            name: name.clone(),
            blocks: vec![BlockSel {
                id: "plant_sway".into(),
                params: Default::default(),
            }],
        };
        bake_recipe(&recipe, engine_shader_dir(), DEFAULT_OUT_DIR).expect("bakes");
        Self(name)
    }
}

impl Drop for Sway {
    fn drop(&mut self) {
        for ext in ["wgsl", "params.json", "recipe.json"] {
            let _ = std::fs::remove_file(format!("{DEFAULT_OUT_DIR}/{}.{ext}", self.0));
        }
    }
}

/// How far to +X a point `height` up a pole at the origin stands at [`FURTHEST`].
fn leant(strength: f32, height: f32) -> Vec3 {
    Vec3::new(1.0, 0.0, 0.3).normalize() * strength * height
}

fn sunlit(at: f32) -> Scene {
    let mut scene = Scene::new();
    (scene.skybox_path, scene.shader_time) = (String::new(), at);
    let sun = create_live_light(&mut scene, "Sun", Primitive::DirectionalLight);
    scene.world.transform_mut(sun).unwrap().rotation = Quat::from_rotation_x(-1.0);
    scene
}

/// A box whose origin is at its foot, drawn by the material `plant`.
fn pole(scene: &mut Scene, at: Vec3, shader: Option<&str>) -> u32 {
    let id = create_entity(scene, "Pole", Some(Primitive::Box));
    let mut mesh = scene.world.mesh_mut(id).unwrap();
    (mesh.vertices_mut().iter_mut()).for_each(|v| v.position[1] += 0.5);
    drop(mesh);
    let mut t = scene.world.transform_mut(id).unwrap();
    (t.position, t.scale) = (at, Vec3::new(0.4, TALL, 0.4));
    drop(t);
    let plant = MaterialAsset {
        shader: shader.map(str::to_owned),
        ..MaterialAsset::default()
    };
    scene.materials.insert("plant".into(), plant);
    let worn = rusty_components::MaterialComponent::new("plant");
    scene.world.set_material(id, Some(worn));
    id
}

fn set_strength(scene: &mut Scene, strength: f32) {
    let plant = scene.materials.get_mut("plant").unwrap();
    let name = "plant_sway.strength".to_owned();
    plant.shader_params.insert(name, vec![strength]);
}
