//! `Camera.backgroundColor`: kept by a scene round trip, defaulting to the backdrop grey for a
//! camera saved without it, and scriptable through `Get/SetBackgroundColor`.

use std::cell::RefCell;
use std::rc::Rc;

use mlua::Lua;
use rusty::components::CameraComponent;
use rusty::edit::{apply_scene_data, to_scene_data};
use rusty::scene::Scene;
use rusty::script::api::bind;

const BACKDROP: [f32; 3] = [0.06, 0.06, 0.08];

fn scene_with_camera(camera: CameraComponent) -> (Scene, u32) {
    let mut scene = Scene::new();
    let cam = scene.add_entity("Cam".to_string());
    scene.world.set_camera(cam, Some(camera));
    (scene, cam)
}

fn reload(scene: &Scene, edit: impl FnOnce(&mut serde_json::Value)) -> Scene {
    let mut json = serde_json::to_value(to_scene_data(scene)).unwrap();
    edit(&mut json);
    let mut restored = Scene::new();
    apply_scene_data(&mut restored, serde_json::from_value(json).unwrap());
    restored
}

fn cameras(json: &mut serde_json::Value) -> impl Iterator<Item = &mut serde_json::Value> {
    json["entities"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .filter_map(|e| e.get_mut("camera"))
}

#[test]
fn a_scene_round_trip_keeps_the_background_colour() {
    let camera = CameraComponent {
        background_color: [0.25, 0.5, 4.0],
        ..Default::default()
    };
    let (scene, cam) = scene_with_camera(camera);
    let restored = reload(&scene, |_| {});
    assert_eq!(
        restored.world.camera(cam).unwrap().background_color,
        [0.25, 0.5, 4.0]
    );
}

#[test]
fn a_camera_saved_without_the_field_loads_as_the_backdrop() {
    let camera = CameraComponent {
        background_color: [0.9, 0.9, 0.9],
        ..Default::default()
    };
    let (scene, cam) = scene_with_camera(camera);
    let restored = reload(&scene, |json| {
        for camera in cameras(json) {
            camera.as_object_mut().unwrap().remove("background_color");
        }
    });
    assert_eq!(
        restored.world.camera(cam).unwrap().background_color,
        BACKDROP
    );
}

fn run(scene: Scene, code: &str) -> mlua::Result<()> {
    let scene = Rc::new(RefCell::new(scene));
    let lua = Lua::new();
    crate::lua::attempt(|| {
        let table = lua.create_table()?;
        rusty::script::api::camera::component::register(&lua, &table, bind(&lua, &scene)).unwrap();
        lua.globals().set("Camera", table)?;
        lua.load(code).exec()
    })
}

#[test]
fn the_background_colour_round_trips_through_lua() {
    let (mut scene, cam) = scene_with_camera(CameraComponent::default());
    let bare = scene.add_entity("Bare".to_string());
    let code = format!(
        r#"
        local r, g, b = Camera.GetBackgroundColor({cam})
        assert(math.abs(r - 0.06) < 1e-6 and math.abs(g - 0.06) < 1e-6 and math.abs(b - 0.08) < 1e-6, "default is the backdrop")
        Camera.SetBackgroundColor({cam}, 0.2, 0.4, 3.0)
        r, g, b = Camera.GetBackgroundColor({cam})
        assert(math.abs(r - 0.2) < 1e-6 and math.abs(g - 0.4) < 1e-6 and b == 3.0, "HDR above 1 is kept")
        Camera.SetBackgroundColor({cam}, -1, 0.5, 0.5)
        r, g, b = Camera.GetBackgroundColor({cam})
        assert(r == 0 and g == 0.5 and b == 0.5, "a channel floors at 0")
        Camera.SetBackgroundColor({cam}, 0/0, 0.5, 1/0)
        r, g, b = Camera.GetBackgroundColor({cam})
        assert(r == 0 and g == 0 and b == 0, "NaN or infinity reads back as 0")
        assert(Camera.GetBackgroundColor({bare}) == nil)
        Camera.SetBackgroundColor({bare}, 1, 1, 1)
    "#
    );
    run(scene, &code).unwrap();
}
