use super::*;
use glam::Vec2;
use rusty_edit::authoring::{add_component, create_entity, ComponentKind, Primitive};
use rusty_scene::Camera;
use rusty_scene::Scene;

const SCREEN: Vec2 = Vec2::new(1920.0, 1080.0);

fn cam() -> Camera {
    Camera::new(Vec3::new(1.0, 2.0, 3.0), 10.0, -5.0)
}

fn view() -> UiView {
    UiView::with_camera(SCREEN, cam(), Default::default())
}

#[test]
fn world_envelope_reports_frame_camera_and_play_state() {
    let scene = Scene::new();
    let v = world_value(&scene, &cam(), 42, true, &view());
    assert_eq!(v["frame"].as_u64(), Some(42));
    assert_eq!(v["play_state"].as_str(), Some("playing"));
    assert_eq!(v["camera"]["pos"][0].as_f64(), Some(1.0));
    assert!(v["entities"].as_array().unwrap().is_empty());

    let editor = world_value(&scene, &cam(), 0, false, &view());
    assert_eq!(editor["play_state"].as_str(), Some("editor"));
}

#[test]
fn entity_reports_transform_scale_and_component_inventory() {
    let mut scene = Scene::new();
    let id = create_entity(&mut scene, "Crate", Some(Primitive::Box));
    add_component(&mut scene, id, ComponentKind::Light);
    if let Some(mut t) = scene.world.transform_mut(id) {
        t.scale = Vec3::new(2.0, 3.0, 4.0);
    }

    let v = world_value(&scene, &cam(), 0, false, &view());
    let ent = &v["entities"][0];
    assert_eq!(ent["name"].as_str(), Some("Crate"));
    assert_eq!(ent["transform"]["scale"].as_array().unwrap().len(), 3);
    assert_eq!(ent["transform"]["scale"][1].as_f64(), Some(3.0));

    let inv: Vec<&str> = ent["components"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|c| c.as_str())
        .collect();
    assert!(inv.contains(&"Mesh"), "primitive carries a mesh");
    assert!(inv.contains(&"Light"), "added Light shows in the inventory");
}

#[test]
fn mesh_and_material_reflect_authored_values() {
    let mut scene = Scene::new();
    let id = create_entity(&mut scene, "Box", Some(Primitive::Box));
    add_component(&mut scene, id, ComponentKind::Texture);
    let key = scene.world.material(id).unwrap().first().to_string();
    if let Some(mat) = scene.materials.get_mut(&key) {
        mat.base_color = [0.5, 0.25, 0.125];
        mat.base_color_map = Some("assets/textures/wood.png".into());
    }

    let ent = &world_value(&scene, &cam(), 0, false, &view())["entities"][0];
    assert_eq!(ent["mesh"]["primitive_type"].as_str(), Some("Box"));
    assert_eq!(ent["material"]["color"][0].as_f64(), Some(0.5));
    assert_eq!(
        ent["material"]["texture"].as_str(),
        Some("assets/textures/wood.png")
    );
}

#[test]
fn collider_yields_world_bounds() {
    let mut scene = Scene::new();
    let id = create_entity(&mut scene, "Solid", Some(Primitive::Box));
    add_component(&mut scene, id, ComponentKind::Collider);

    let ent = &world_value(&scene, &cam(), 0, false, &view())["entities"][0];
    let bounds = &ent["bounds"];
    assert!(bounds.is_object(), "an entity with geometry exposes bounds");
    assert_eq!(bounds["min"].as_array().unwrap().len(), 3);
    assert_eq!(bounds["max"].as_array().unwrap().len(), 3);
}

#[test]
fn entity_value_matches_world_entry() {
    let mut scene = Scene::new();
    let id = create_entity(&mut scene, "Solo", None);
    let wm = scene.world.local_to_world(id);
    let direct = entity_value(
        &scene,
        id,
        wm,
        &rusty_ui::UiView::screen(SCREEN, Default::default()),
    );
    assert_eq!(direct["name"].as_str(), Some("Solo"));
    assert!(direct["bounds"].is_null());
}

#[test]
fn ui_elements_report_their_components_and_computed_rect() {
    let mut scene = Scene::new();
    let root = create_entity(&mut scene, "Canvas", None);
    add_component(&mut scene, root, ComponentKind::Canvas);
    let hud = create_entity(&mut scene, "Hud", None);
    add_component(&mut scene, hud, ComponentKind::RectTransform);
    scene.set_parent(hud, Some(root)).expect("parent exists");
    let v = world_value(&scene, &cam(), 0, false, &view());
    let ent = &v["entities"][1];
    assert_eq!(ent["components"], json!(["RectTransform"]));
    assert_eq!(ent["rect_transform"]["size_delta"], json!([100.0, 100.0]));
    assert_eq!(ent["ui_rect"]["x"], json!(910.0));
    assert_eq!(ent["ui_rect"]["screen"]["width"], json!(100.0));
    assert_eq!(ent["ui_rect"]["canvas"], json!(root));
    assert_eq!(
        v["entities"][0]["canvas"]["reference_resolution"],
        json!([1920.0, 1080.0])
    );
    assert!(v["entities"][0]["ui_rect"].is_object());
}

#[test]
fn an_image_reads_back_its_shadow_and_glow_as_a_shape_does() {
    use rusty_components::{ImageComponent, ShapeComponent, ShapeGlow, ShapeShadow};
    let shadow = ShapeShadow {
        offset: Vec2::new(2.0, -3.0),
        blur: 5.0,
        color: glam::Vec4::new(0.0, 0.0, 0.0, 0.5),
    };
    let glow = ShapeGlow {
        size: 6.0,
        intensity: 0.75,
        color: glam::Vec4::new(1.0, 0.5, 0.0, 1.0),
    };
    let image = ImageComponent {
        shadow,
        glow,
        ..Default::default()
    };
    let shape = ShapeComponent {
        shadow,
        glow,
        ..Default::default()
    };
    let v = super::ui::image_value(&image);
    assert_eq!(v["shadow"]["offset"], json!([2.0, -3.0]));
    assert_eq!(v["shadow"]["blur"], json!(5.0));
    assert_eq!(v["glow"]["size"], json!(6.0));
    assert_eq!(v["glow"]["intensity"], json!(0.75));
    assert_eq!(v["glow"]["color"], json!([1.0, 0.5, 0.0, 1.0]));
    assert_eq!(v["shadow"], super::ui::shape_value(&shape)["shadow"]);
    assert_eq!(v["glow"], super::ui::shape_value(&shape)["glow"]);
}

#[test]
fn an_image_reads_back_its_shader_and_none_when_it_has_none() {
    use rusty_components::{ImageComponent, UiShader};
    assert!(super::ui::image_value(&ImageComponent::default())["shader"].is_null());
    let image = ImageComponent {
        shader: Some(UiShader {
            name: "glitch".into(),
            ..Default::default()
        }),
        ..Default::default()
    };
    assert_eq!(
        super::ui::image_value(&image)["shader"]["name"],
        json!("glitch")
    );
}

#[test]
fn nav_agent_reports_its_turning() {
    let mut scene = Scene::new();
    let id = create_entity(&mut scene, "Bot", None);
    add_component(&mut scene, id, ComponentKind::NavMeshAgent);
    let ent = &world_value(&scene, &cam(), 0, false, &view())["entities"][0];
    let agent = &ent["nav_agent"];
    assert_eq!(agent["update_rotation"].as_bool(), Some(true));
    assert_eq!(agent["angular_speed"].as_f64(), Some(120.0));
    assert_eq!(agent["angular_acceleration"].as_f64(), Some(720.0));
}

#[test]
fn a_subdivided_plane_reports_its_subdivisions() {
    use super::mesh::mesh_value;
    let mut scene = Scene::new();
    let id = create_entity(&mut scene, "Water", Some(Primitive::Plane));
    let read = |s: &Scene| mesh_value(&s.world.mesh(id).unwrap());
    assert!(read(&scene).get("subdivisions").is_none(), "1 stays out");
    scene.world.mesh_mut(id).unwrap().subdivisions = 64;
    assert_eq!(read(&scene)["subdivisions"].as_u64(), Some(64));
}
