use glam::Vec3;

use crate::motion::gpu_fixture::{cube, project, render, renderer, scene, view};
use rusty_components::MaterialAsset;
use rusty_scene::Camera;
use rusty_shadergen::recipe::{BlockSel, PassKind, ShaderRecipe};
use rusty_shadergen::{bake_recipe, engine_shader_dir, DEFAULT_OUT_DIR};

/// 3 m from the origin, `degrees` round from +Z, looking at it.
fn from(degrees: f32) -> (Camera, Vec3) {
    let turn = degrees.to_radians();
    let toward = Vec3::new(turn.sin(), 0.0, turn.cos());
    (Camera::new(toward * 3.0, -90.0 - degrees, 0.0), toward)
}

/// The box's side nearest the camera stands in for a picture: it alone draws, turned to face it.
#[test]
fn gpu_a_still_picture_s_motion_is_the_camera_s_alone_past_a_change_of_picture() {
    let name = format!("test_impostor_motion_{}", std::process::id());
    let recipe = ShaderRecipe {
        pass: PassKind::Surface,
        name: name.clone(),
        blocks: vec![BlockSel {
            id: "impostor".into(),
            params: Default::default(),
        }],
    };
    bake_recipe(&recipe, engine_shader_dir(), DEFAULT_OUT_DIR).expect("bakes");
    let drawn = renderer().map(|mut r| {
        let mut view = view(&r);
        let (mut scene, _) = scene(true);
        let id = cube(&mut scene, Vec3::ZERO);
        let worn = MaterialAsset {
            shader: Some(name.clone()),
            ..MaterialAsset::default()
        };
        scene.materials.insert("card".into(), worn);
        let worn = rusty_components::MaterialComponent::new("card");
        scene.world.set_material(id, Some(worn));
        // Each side draws within 22.5 degrees of it, so none did where the first two came from.
        [(-30.0, 5.0), (60.0, 75.0), (-15.0, 10.0)].map(|(before, now)| {
            let ((was, _), (cam, toward)) = (from(before), from(now));
            render(&mut r, &mut view, &scene, &was).expect("motion blur on");
            let moved = render(&mut r, &mut view, &scene, &cam).unwrap();
            let right = toward.cross(Vec3::Y);
            [-0.3, 0.0, 0.3].map(|side| {
                let at = toward * 0.5 + right * side;
                let expected = project(&cam, at) - project(&was, at);
                (moved.at_ndc(project(&cam, at)), expected)
            })
        })
    });
    for ext in ["wgsl", "params.json", "recipe.json"] {
        let _ = std::fs::remove_file(format!("{DEFAULT_OUT_DIR}/{name}.{ext}"));
    }
    for (got, expected) in drawn.into_iter().flatten().flatten() {
        assert!(expected.length() > 0.03, "control: {expected}");
        assert!((got - expected).length() < 0.02, "{got}, not {expected}");
    }
}
