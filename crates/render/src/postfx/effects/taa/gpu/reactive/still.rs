use glam::{Quat, Vec3};

use super::super::fixture::{frame, renderer, taa_scene, view};
use super::super::wall::{grey_crate, noise, noisy_wall};
use crate::Renderer;
use rusty_components::particle::{Particle, ParticleEmitterComponent};
use rusty_components::{MaterialAsset, MaterialComponent, ParticleRenderMode, RefractionModel};
use rusty_components::{RenderMode, TaaReactive};
use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::{Camera, Scene};
use rusty_shadergen::recipe::{BlockSel, PassKind, ShaderRecipe};
use rusty_shadergen::{bake_recipe, engine_shader_dir, DEFAULT_OUT_DIR};

const FRAMES: u32 = 10;

/// What it draws with: `Auto`, `Off`, or `Auto` as if nothing ever stood still.
#[derive(Clone, Copy, PartialEq)]
enum Mask {
    Auto,
    Off,
    Moving,
}

pub(super) struct Pane {
    pub scene: Scene,
    pub pane: u32,
    pub crate_: u32,
    pub cam: Camera,
}

impl Pane {
    pub fn material(&mut self) -> &mut MaterialAsset {
        self.scene.materials.get_mut("pane").unwrap()
    }

    pub fn shift(&mut self, id: u32, by: f32) {
        self.scene.world.transform_mut(id).unwrap().position.x += by;
    }
}

pub(super) type Edit = dyn Fn(&mut Pane, u32);

pub(super) fn pane(look: MaterialAsset) -> Pane {
    let (mut scene, _) = taa_scene(true, false);
    noisy_wall(&mut scene, -9.0);
    let crate_ = grey_crate(&mut scene, Vec3::new(0.4, 0.0, -6.5));
    scene.materials.insert("pane".into(), look);
    let pane = create_entity(&mut scene, "pane", Some(Primitive::Box));
    let mut t = scene.world.transform_mut(pane).unwrap();
    (t.position, t.scale) = (Vec3::new(0.0, 0.0, -4.0), Vec3::new(2.5, 2.0, 0.1));
    t.rotation = Quat::from_rotation_z(0.2);
    drop(t);
    let worn = MaterialComponent::new("pane".to_string());
    scene.world.set_material(pane, Some(worn));
    let cam = Camera::new(Vec3::ZERO, -90.0, 0.0);
    Pane {
        scene,
        pane,
        crate_,
        cam,
    }
}

pub(super) fn glass() -> MaterialAsset {
    MaterialAsset {
        render_mode: RenderMode::Transparent,
        alpha: 0.85,
        ..noise([0.4, 0.8, 1.0], [6.0, 5.0])
    }
}

fn last(r: &mut Renderer, look: &MaterialAsset, edit: &Edit, mask: Mask) -> Vec<u8> {
    let mut p = pane(MaterialAsset {
        reactive: match mask {
            Mask::Off => TaaReactive::Off,
            _ => TaaReactive::Auto,
        },
        ..look.clone()
    });
    let mut v = view(r);
    let mut last = Vec::new();
    for i in 0..FRAMES {
        edit(&mut p, i);
        last = frame(r, &mut v, &p.scene, &p.cam);
        v.post_fx.motion.history.still.never = mask == Mask::Moving;
    }
    last
}

/// Whether `Auto` drew it as `Off` does (else exactly as a moving one).
pub(super) fn still(r: &mut Renderer, look: &MaterialAsset, edit: &Edit) -> bool {
    let [auto, off, moving] =
        [Mask::Auto, Mask::Off, Mask::Moving].map(|mask| last(r, look, edit, mask));
    assert!(
        off != moving,
        "the mask changed nothing: the case shows nothing"
    );
    assert!(auto == off || auto == moving, "`Auto` drew a third picture");
    auto == off
}

struct Shader(String);

impl Shader {
    fn bake(block: &str) -> Self {
        let id = block.into();
        let params = Default::default();
        Self::of(BlockSel { id, params })
    }

    fn of(block: BlockSel) -> Self {
        let name = format!("test_2973_{}_{}", block.id, std::process::id());
        let recipe = ShaderRecipe {
            pass: PassKind::Surface,
            name: name.clone(),
            blocks: vec![block],
        };
        bake_recipe(&recipe, engine_shader_dir(), DEFAULT_OUT_DIR).expect("bake succeeds");
        Self(name)
    }

    fn glass(&self) -> MaterialAsset {
        MaterialAsset {
            shader: Some(self.0.clone()),
            ..glass()
        }
    }
}

impl Drop for Shader {
    fn drop(&mut self) {
        for ext in ["wgsl", "params.json", "recipe.json"] {
            let _ = std::fs::remove_file(format!("{DEFAULT_OUT_DIR}/{}.{ext}", self.0));
        }
    }
}

pub(super) fn tick(p: &mut Pane, i: u32) {
    p.scene.shader_time = i as f32 / 60.0;
}

#[test]
fn gpu_a_still_pane_keeps_its_history_and_a_moving_one_does_not() {
    let Some(mut r) = renderer() else { return };
    assert!(still(&mut r, &glass(), &tick), "nothing moved");
    let turn = |p: &mut Pane, i| p.cam = Camera::new(Vec3::ZERO, -90.0 + 0.3 * i as f32, 0.0);
    assert!(
        still(&mut r, &glass(), &turn),
        "the camera turned on the spot"
    );
    let behind = |p: &mut Pane, _| p.shift(p.crate_, 0.05);
    assert!(still(&mut r, &glass(), &behind), "blended over a mover");

    let slide = |p: &mut Pane, _| p.shift(p.pane, 0.05);
    assert!(!still(&mut r, &glass(), &slide), "the pane slid");
    let step = |p: &mut Pane, _| p.cam.position.x += 0.05;
    assert!(!still(&mut r, &glass(), &step), "the camera stepped");
    let scroll = |p: &mut Pane, _| p.material().offset[0] += 0.02;
    assert!(
        !still(&mut r, &glass(), &scroll),
        "a script scrolled its map"
    );
    let fade = |p: &mut Pane, _| p.material().alpha -= 0.02;
    assert!(!still(&mut r, &glass(), &fade), "a script faded it");
}

#[test]
fn gpu_a_surface_shader_is_still_until_the_clock_or_a_param_moves_it() {
    let Some(mut r) = renderer() else { return };
    for block in ["uv_scroll", "vertex_waves"] {
        let shader = Shader::bake(block);
        assert!(!still(&mut r, &shader.glass(), &tick), "{block} runs");
    }
    let flash = Shader::bake("hit_flash");
    assert!(
        still(&mut r, &flash.glass(), &tick),
        "a shader that holds still"
    );
    let shared = |p: &mut Pane, i| {
        let params = &mut p.material().shader_params;
        params.insert("amount".into(), vec![0.05 * i as f32]);
    };
    assert!(
        !still(&mut r, &flash.glass(), &shared),
        "its material flashed"
    );
    let own = |p: &mut Pane, i| {
        let values = vec![0.05 * i as f32];
        p.scene
            .shader_overrides
            .set(p.pane, "amount".into(), values);
    };
    assert!(!still(&mut r, &flash.glass(), &own), "the entity flashed");
}

#[test]
fn gpu_a_refracting_pane_is_still_until_something_moves_behind_it() {
    let Some(mut r) = renderer() else { return };
    let bent = MaterialAsset {
        refraction_model: RefractionModel::Planar,
        thickness: 0.2,
        ..glass()
    };
    assert!(still(&mut r, &bent, &tick), "nothing moved");
    let behind = |p: &mut Pane, _| p.shift(p.crate_, 0.05);
    assert!(!still(&mut r, &bent, &behind), "a crate slid behind it");
    let aside = |p: &mut Pane, i| {
        p.scene.world.transform_mut(p.pane).unwrap().scale = Vec3::new(0.8, 0.8, 0.1);
        let mut t = p.scene.world.transform_mut(p.crate_).unwrap();
        t.position = Vec3::new(3.0, 0.05 * i as f32, -6.5);
    };
    assert!(
        still(&mut r, &bent, &aside),
        "a crate slid in view beside it"
    );
    let ball = MaterialAsset {
        refraction_model: RefractionModel::Sphere,
        ..bent.clone()
    };
    assert!(!still(&mut r, &ball, &aside), "a sphere bends to beside it");
    let debris = |p: &mut Pane, i| {
        let mut e = ParticleEmitterComponent::default();
        e.render.mode = ParticleRenderMode::Mesh;
        e.render.mesh = Some("Box".into());
        let at = Vec3::new(0.05 * i as f32, 0.5, -6.0);
        e.runtime.particles = vec![Particle::at(at, 0.4, [1.0; 4], 99.0)];
        p.scene.world.set_particles(p.crate_, Some(e));
    };
    assert!(!still(&mut r, &bent, &debris), "debris flew behind it");
}

#[test]
fn gpu_a_pane_reading_the_scene_behind_is_still_until_anything_in_view_moves() {
    let Some(mut r) = renderer() else { return };
    let code = "fn custom(c: vec4<f32>, in: VertexOutput) -> vec4<f32> {
        return vec4<f32>(c.rgb + 0.2 * scene_behind(vec2<f32>(0.3, 0.0)), c.a);
    }";
    let (id, params) = ("custom".into(), Default::default());
    let shader = Shader::of(BlockSel { id, params }.with_code(code));
    let small = |p: &mut Pane, y: f32| {
        p.scene.world.transform_mut(p.pane).unwrap().scale = Vec3::new(0.8, 0.8, 0.1);
        p.scene.world.transform_mut(p.crate_).unwrap().position = Vec3::new(3.0, y, -6.5);
    };
    let rest = move |p: &mut Pane, _| small(p, 0.0);
    assert!(still(&mut r, &shader.glass(), &rest), "nothing moved");
    let aside = move |p: &mut Pane, i| small(p, 0.05 * i as f32);
    assert!(!still(&mut r, &shader.glass(), &aside), "beside it");
}
