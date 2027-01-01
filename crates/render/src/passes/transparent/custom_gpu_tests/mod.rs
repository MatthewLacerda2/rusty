//! A `custom` block's colour, its opacity under each blend, and what it shows of the scene behind.

mod behind;
mod blends;

use glam::Vec3;

use crate::{readback, RenderView, Renderer, OFFSCREEN_FORMAT};
use rusty_components::{MaterialAsset, MaterialComponent, RenderMode};
use rusty_scene::create::{create_entity, default_light, Primitive};
use rusty_scene::{Camera, Scene};
use rusty_shadergen::recipe::{BlockSel, ParamValue, PassKind, ShaderRecipe};
use rusty_shadergen::{bake_recipe, engine_shader_dir};

const RES: u32 = 32;
const PLAIN: &str = "fn custom(c: vec4<f32>, in: VertexOutput) -> vec4<f32> { return c; }";
const PAINT: &str = "fn custom(c: vec4<f32>, in: VertexOutput, paint: vec4<f32>) -> vec4<f32> {
    return paint;
}";
const SHIFT: &str = "fn custom(c: vec4<f32>, in: VertexOutput, dim: f32) -> vec4<f32> {
    return vec4<f32>(scene_behind(vec2<f32>(0.5, 0.0)) * dim, 1.0);
}";

pub(super) fn renderer(tag: &str) -> Option<Renderer> {
    let mut r = crate::test_gpu::headless_or_skip(RES, RES)?;
    let dir = rusty_test_support::temp::dir().join(format!("rusty_custom_{tag}"));
    let dir = dir.to_str().unwrap().to_owned();
    let one = ParamValue::Scalar(1.0);
    let red = ParamValue::Vector(vec![1.0, 0.0, 0.0, 1.0]);
    for (name, code, param) in [
        ("plain", PLAIN, None),
        ("paint", PAINT, Some(("paint", red))),
        ("shift", SHIFT, Some(("dim", one))),
    ] {
        let block = BlockSel {
            id: "custom".into(),
            params: (param.into_iter())
                .map(|(k, v)| (k.to_owned(), v))
                .collect(),
        };
        let recipe = ShaderRecipe {
            pass: PassKind::Surface,
            name: name.into(),
            blocks: vec![block.with_code(code)],
        };
        bake_recipe(&recipe, engine_shader_dir(), &dir).expect("bake succeeds");
    }
    r.surface_shaders.set_dirs(vec![dir]);
    Some(r)
}

pub(super) fn slab(
    scene: &mut Scene,
    name: &str,
    (at, size): (Vec3, Vec3),
    look: MaterialAsset,
) -> u32 {
    let id = create_entity(scene, name, Some(Primitive::Box));
    let mut t = scene.world.transform_mut(id).unwrap();
    (t.position, t.scale) = (at, size);
    drop(t);
    let worn = MaterialComponent::new(name.to_owned());
    scene.world.set_material(id, Some(worn));
    scene.materials.insert(name.into(), look);
    id
}

/// A pane over a wall that glows red on the left and green on the right.
pub(super) fn paned(pane: MaterialAsset) -> (Scene, u32) {
    let mut scene = Scene::new();
    scene.skybox_path = String::new();
    crate::test_gpu::black_sky(&mut scene);
    for (name, x, emissive) in [
        ("Red", -5.0, [1.0, 0.0, 0.0]),
        ("Green", 5.0, [0.0, 1.0, 0.0]),
    ] {
        let look = MaterialAsset {
            base_color: [0.0; 3],
            emissive,
            ..MaterialAsset::default()
        };
        slab(
            &mut scene,
            name,
            (Vec3::new(x, 0.0, -2.0), Vec3::new(10.0, 20.0, 0.1)),
            look,
        );
    }
    let front = (Vec3::ZERO, Vec3::new(20.0, 20.0, 0.1));
    let id = slab(&mut scene, "Pane", front, pane);
    (scene, id)
}

pub(super) fn worn(shader: Option<&str>, render_mode: RenderMode) -> MaterialAsset {
    MaterialAsset {
        shader: shader.map(str::to_owned),
        render_mode,
        ..MaterialAsset::default()
    }
}

/// The frame, and how many opaque copies it made.
pub(super) fn shot(r: &mut Renderer, scene: &Scene) -> (Vec<u8>, u32) {
    let mut view = RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, RES, RES);
    let out = view.color_target_view().unwrap();
    let cam = Camera::new(Vec3::new(0.0, 0.0, 5.0), -90.0, 0.0);
    r.render(&mut view, scene, &cam, &out, false);
    let copies = r.frame_counters.opaque_copies;
    let target = view.color_target().unwrap();
    let px = readback::read_texture_rgba8(&r.device, &r.queue, target, RES, RES);
    (px, copies)
}

/// A quarter in from the left, or from the right.
pub(super) fn side(px: &[u8], right: bool) -> [i32; 3] {
    let x = if right { RES * 3 / 4 } else { RES / 4 };
    let at = ((RES / 2 * RES + x) * 4) as usize;
    [0, 1, 2].map(|c| i32::from(px[at + c]))
}

pub(super) fn unlit(scene: &mut Scene, id: u32) {
    let light = rusty_components::LightComponent {
        cast_shadows: false,
        intensity: 0.0,
        ..default_light()
    };
    scene.world.set_light(id, Some(light));
}

#[test]
fn gpu_the_function_replaces_the_colour_lit_and_unlit_and_a_live_param_changes_it() {
    let Some(mut r) = renderer("paint") else {
        return;
    };
    for mode in [RenderMode::Opaque, RenderMode::Transparent] {
        for lit in [true, false] {
            let (mut scene, id) = paned(worn(Some("paint"), mode));
            if !lit {
                unlit(&mut scene, id);
            }
            let [red, green, blue] = side(&shot(&mut r, &scene).0, true);
            assert!(
                red > 100 && green + blue < red / 2,
                "{mode:?} lit {lit}: {red} {green}"
            );
            let pane = scene.materials.get_mut("Pane").unwrap();
            pane.shader_params = [("custom.paint".to_owned(), vec![0.0, 0.0, 1.0, 1.0])].into();
            let [red, green, blue] = side(&shot(&mut r, &scene).0, true);
            assert!(
                blue > 100 && red + green < blue / 2,
                "{mode:?} lit {lit}: {blue} {red}"
            );
        }
    }
}
