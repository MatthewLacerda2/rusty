//! A light's own mesh is drawn unlit: its colour is light, and its emission is not read.

use rusty_asset::MapRef;
use rusty_components::{BlendMode, MaterialAsset, MaterialComponent, RenderMode};
use rusty_scene::create::default_light;

use super::looks::{near, Looks};
use super::texels::{two_boxes, RED};
use super::*;

const LAMP: Vec3 = Vec3::new(1.0, 0.9, 0.7);

/// `two_boxes`, and a 2 m lamp of `material`, or of none, 1 m before the red one.
fn with_lamp(material: Option<MaterialAsset>, light: bool) -> Scene {
    let mut scene = two_boxes();
    let (min, max) = (Vec3::new(1.0, 1.0, 5.0), Vec3::new(3.0, 3.0, 5.0));
    let id = block(&mut scene, "Lamp", min, max);
    if let Some(material) = material {
        paint(&mut scene, id, material);
    }
    scene.world.set_light(id, light.then(default_light));
    scene
}

fn lamp() -> MaterialAsset {
    MaterialAsset {
        base_color: LAMP.to_array(),
        ..Default::default()
    }
}

fn glass(alpha: f32, blend_mode: BlendMode) -> MaterialAsset {
    MaterialAsset {
        render_mode: RenderMode::Transparent,
        alpha,
        blend_mode,
        ..lamp()
    }
}

fn on(looks: &Looks) -> [Vec3; 2] {
    looks.at(Vec3::new(2.0, 2.0, 5.0), Vec3::Z)
}

fn front(material: Option<MaterialAsset>) -> [Vec3; 2] {
    on(&bake(&read(&with_lamp(material, true)), 0.0))
}

#[test]
fn a_lights_own_mesh_glows_with_its_base_colour_alone() {
    for emissive in [0.0, 20.0] {
        let material = MaterialAsset {
            emissive: [emissive; 3],
            ..lamp()
        };
        let [base, glow] = front(Some(material));
        near(base, Vec3::ZERO);
        near(glow, LAMP);
    }
    let [base, glow] = front(None);
    near(base, Vec3::ZERO);
    near(glow, Vec3::ONE);
}

#[test]
fn the_same_mesh_with_no_light_stays_lit() {
    let looks = bake(&read(&with_lamp(Some(lamp()), false)), 0.0);
    near(on(&looks)[0], LAMP);
    assert_eq!(looks.atlas.emission, None);
}

/// Its occlusion map dims only light it is lit by.
#[test]
fn a_lamps_occlusion_map_is_not_read_and_its_vertex_colours_are() {
    let material = MaterialAsset {
        occlusion_map: Some(MapRef::from("ao.png")),
        ..lamp()
    };
    let half = |_: &MapRef, _| Some(Vec3::splat(0.5));
    let scene = with_lamp(Some(material), true);
    let unread = UnreadScene::for_probes(&scene);
    let mut piece =
        (unread.read(MapReads::averages(&half), &BakeProgress::default())).expect("read");
    near(on(&bake(&piece, 0.0))[1], LAMP);
    let bulb = piece.meshes.last_mut().expect("the lamp");
    near(bulb.runs[0].albedo, LAMP * 0.5);
    bulb.colors = vec![[255, 51, 255, 255]; bulb.positions.len()];
    near(on(&bake(&piece, 0.0))[1], LAMP * Vec3::new(1.0, 0.2, 1.0));
}

#[test]
fn a_glass_lamp_adds_its_light_over_the_wall_behind_it() {
    let wall = Vec3::from(RED);
    for (alpha, blend, base, glow) in [
        (0.25, BlendMode::Alpha, wall * 0.75, LAMP * 0.25),
        (0.5, BlendMode::Additive, wall, LAMP * 0.5),
        (0.5, BlendMode::Premultiply, wall * 0.5, LAMP),
        (1.0, BlendMode::Multiply, wall * LAMP, Vec3::ZERO),
    ] {
        let got = front(Some(glass(alpha, blend)));
        near(got[0], base);
        near(got[1], glow);
    }
    let mut piece = read(&with_lamp(Some(glass(0.5, BlendMode::Alpha)), true));
    let bulb = piece.meshes.last_mut().expect("the lamp");
    bulb.colors = vec![[255, 255, 255, 51]; bulb.positions.len()];
    let [base, glow] = on(&bake(&piece, 0.0));
    near(base, wall * 0.9);
    near(glow, LAMP * 0.1);
}

#[test]
fn a_glass_lamp_over_nothing_is_as_solid_as_a_pane() {
    let green = LAMP * Vec3::new(0.2, 1.0, 0.2);
    for alpha in [0.0, 0.25, 1.0] {
        for (blend, base, glow) in [
            (BlendMode::Alpha, Vec3::ZERO, green),
            (BlendMode::Additive, Vec3::ZERO, green),
            (BlendMode::Premultiply, Vec3::ZERO, green),
            (BlendMode::Multiply, green, Vec3::ZERO),
        ] {
            let mut piece = read(&with_lamp(Some(glass(alpha, blend)), true));
            piece.meshes.drain(..2);
            piece.meshes[0].colors = vec![[51, 255, 51, 51]; 24];
            let [day, night] = on(&bake(&piece, 0.0));
            near(day, base);
            near(night, glow);
        }
    }
}

#[test]
fn an_opaque_layer_over_a_glass_lamp_is_the_light_seen() {
    let clear = glass(0.25, BlendMode::Alpha);
    let mut scene = with_lamp(Some(clear), true);
    let ids = scene.world.ids_with_mesh();
    let id = (ids.into_iter()).find(|&id| scene.world.has_light(id));
    let id = id.expect("the lamp");
    let green = MaterialAsset {
        base_color: [0.0, 1.0, 0.0],
        ..Default::default()
    };
    scene.materials.insert("over".to_string(), green);
    let materials = vec![format!("m{id}"), "over".to_string()];
    let slots = MaterialComponent { materials };
    scene.world.set_material(id, Some(slots));
    let [base, glow] = on(&bake(&read(&scene), 0.0));
    near(base, Vec3::ZERO);
    near(glow, Vec3::Y);
}
