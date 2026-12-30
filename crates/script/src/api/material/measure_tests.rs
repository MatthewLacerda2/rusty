use std::cell::RefCell;
use std::rc::Rc;

use glam::{Mat4, Quat, Vec3};
use mlua::Lua;

use crate::api::bind;
use rusty_asset::Vertex;
use rusty_components::{MaterialComponent, MeshComponent};
use rusty_scene::Scene;

/// What `GetSurfaces(id)` returns, one `surface part_m w10 w50 up` line per slot.
fn surfaces(scene: &Rc<RefCell<Scene>>, id: u32) -> Vec<String> {
    let lua = Lua::new();
    crate::api::material::register(&lua, bind(&lua, scene)).unwrap();
    let script = format!(
        r#"local out = {{}}
        local function n(v) return v and string.format("%.3f", v) or "-" end
        for i, s in ipairs(Material.GetSurfaces({id})) do
            out[i] = table.concat({{s.surface or "-", n(s.part_m), n(s.w10), n(s.w50), n(s.up)}}, " ")
        end
        return out"#
    );
    crate::api::attempt(|| lua.load(script).eval()).unwrap()
}

/// A 1 x 10 floor strip and, as a second run, one of no size.
fn strip() -> MeshComponent {
    let at = |x, z| Vertex::new(Vec3::new(x, 0.0, z), Vec3::Y, [0.0, 0.0]);
    let corners = vec![at(0.0, 0.0), at(0.0, 10.0), at(1.0, 10.0), at(1.0, 0.0)];
    MeshComponent {
        ranges: vec![0..6, 6..6],
        ..MeshComponent::new("Asset", corners, vec![0, 1, 2, 0, 2, 3])
    }
}

fn scene_with(mesh: MeshComponent) -> (Rc<RefCell<Scene>>, u32) {
    let mut scene = Scene::new();
    let id = scene.add_entity("E".into());
    scene.world.set_mesh(id, Some(mesh));
    (Rc::new(RefCell::new(scene)), id)
}

#[test]
fn widths_are_at_the_objects_world_scale_and_an_empty_slot_measures_nothing() {
    let (scene, id) = scene_with(strip());
    assert_eq!(surfaces(&scene, id), ["- - 0.909 0.909 1.000", "- - - - -"]);
    scene.borrow_mut().world.transform_mut(id).unwrap().scale = Vec3::new(3.0, 1.0, 3.0);
    assert_eq!(surfaces(&scene, id)[0], "- - 2.727 2.727 1.000");
}

#[test]
fn turning_the_object_over_or_mirroring_it_moves_what_faces_up() {
    let (scene, id) = scene_with(strip());
    let turn = Quat::from_rotation_z(std::f32::consts::PI);
    scene.borrow_mut().world.transform_mut(id).unwrap().rotation = turn;
    assert!(surfaces(&scene, id)[0].ends_with("0.000"));
    let mut s = scene.borrow_mut();
    let mut t = s.world.transform_mut(id).unwrap();
    t.rotation = Quat::IDENTITY;
    t.scale = Vec3::new(-1.0, 1.0, 1.0);
    drop(t);
    drop(s);
    assert!(
        surfaces(&scene, id)[0].ends_with("1.000"),
        "a mirrored floor is a floor"
    );
}

#[test]
fn a_skinned_mesh_is_measured_in_its_bind_pose() {
    // Authored in centimetres with Z up, stood up by the armature above its joints.
    let mut mesh = strip();
    for v in mesh.vertices_mut() {
        let [x, y, z] = v.position;
        v.position = [x * 100.0, -z * 100.0, y * 100.0];
        v.joint_weights = [1.0, 0.0, 0.0, 0.0];
    }
    let stand = Mat4::from_rotation_x(-std::f32::consts::FRAC_PI_2);
    mesh.bind_palette = vec![stand * Mat4::from_scale(Vec3::splat(0.01))];
    let (scene, id) = scene_with(mesh);
    assert_eq!(surfaces(&scene, id)[0], "- - 0.909 0.909 1.000");
    let flip = Mat4::from_scale(Vec3::new(-1.0, 1.0, 1.0));
    let mirrored = flip * scene.borrow().world.mesh(id).unwrap().bind_palette[0];
    scene.borrow_mut().world.mesh_mut(id).unwrap().bind_palette[0] = mirrored;
    assert!(surfaces(&scene, id)[0].ends_with("1.000"), "mirrored");
}

#[test]
fn a_slot_past_the_last_run_reads_it_again_and_no_mesh_has_no_slots() {
    let (scene, id) = scene_with(MeshComponent {
        ranges: Vec::new(),
        ..strip()
    });
    let materials = vec!["a".into(), "b".into()];
    let listed = MaterialComponent { materials };
    scene.borrow_mut().world.set_material(id, Some(listed));
    let got = surfaces(&scene, id);
    assert_eq!((got.len(), &got[0]), (2, &got[1]));
    let bare = scene.borrow_mut().add_entity("Bare".into());
    assert!(surfaces(&scene, bare).is_empty());
    assert!(surfaces(&scene, 9999).is_empty());
}

#[test]
fn an_imported_mesh_names_the_surface_its_file_does() {
    let dir = rusty_test_support::temp::dir().join("rusty_get_surfaces");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("tri.gltf");
    let gltf = r#"{"asset":{"version":"2.0"},
        "materials":[{"name":"M","extras":{"surface":"brick","part_m":0.25}}],
        "meshes":[{"name":"Tri","primitives":[{"attributes":{"POSITION":0},"material":0}]}],
        "accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3",
            "min":[0,0,0],"max":[1,1,0]}],
        "bufferViews":[{"buffer":0,"byteLength":36}],
        "buffers":[{"byteLength":36,"uri":
            "data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA"}]}"#;
    std::fs::write(&path, gltf).unwrap();
    let (scene, id) = scene_with(MeshComponent {
        asset_ref: Some(format!("{}::Tri", path.display())),
        ranges: Vec::new(),
        ..strip()
    });
    assert!(surfaces(&scene, id)[0].starts_with("brick 0.250 "));
}
