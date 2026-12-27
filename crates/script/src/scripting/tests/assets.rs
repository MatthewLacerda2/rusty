use std::cell::RefCell;
use std::rc::Rc;

use glam::Vec3;

use rusty_core::input::InputState;
use rusty_edit::asset_instance::instantiate_asset;
use rusty_navigation::NavigationGraph;
use rusty_test_support::models::quad_file as quad_model;

use crate::scripting::{ConsoleLogs, ScriptManager};
use rusty_scene::{Camera, Scene};
use rusty_time::Time;

#[test]
fn the_assets_api_sets_and_reads_the_setting() {
    let path = quad_model("rusty_lmuv_api");
    let mut raw = Scene::new();
    let id = instantiate_asset(&mut raw, &format!("{path}::Quad"), None, Vec3::ZERO);
    let scene = Rc::new(RefCell::new(raw));
    let m = manager(&scene);
    let lua = format!(
        "local p = {path:?}
         assert(Assets.GetLightmapUVSettings(p).generate == false)
         assert(Assets.SetLightmapUVSettings(p, {{ generate = true, packMargin = 100 }}) == 1)
         local s = Assets.GetLightmapUVSettings(p)
         assert(s.generate and s.hardAngle == 88 and s.packMargin == 64, 'clamped')"
    );
    m.exec(&lua).unwrap();
    assert!(scene
        .borrow()
        .world
        .mesh(id.unwrap())
        .unwrap()
        .has_lightmap_uv());
}

#[test]
fn the_assets_api_sets_and_reads_a_models_scale_factor() {
    let path = quad_model("rusty_scale_api");
    let mut raw = Scene::new();
    let id = instantiate_asset(&mut raw, &format!("{path}::Quad"), None, Vec3::ZERO);
    let scene = Rc::new(RefCell::new(raw));
    let lua = format!(
        "local p = {path:?}
         assert(Assets.GetModelImportSettings(p).scaleFactor == 1)
         assert(Assets.SetModelImportSettings(p, {{ scaleFactor = 0.5 }}) == 1)
         assert(Assets.GetModelImportSettings(p).scaleFactor == 0.5)
         Assets.SetModelImportSettings(p, {{ scaleFactor = 0/0 }})
         assert(Assets.GetModelImportSettings(p).scaleFactor == 0.5, 'NaN changes nothing')"
    );
    manager(&scene).exec(&lua).unwrap();
    let scene = scene.borrow();
    let mesh = scene.world.mesh(id.unwrap()).unwrap();
    assert!(mesh.vertices.iter().all(|v| v.position[0] <= 0.5));
}

#[test]
fn instantiating_a_bare_model_path_spawns_the_whole_model() {
    let path = quad_model("rusty_1083_api");
    let scene = Rc::new(RefCell::new(Scene::new()));
    let lua = format!("_G.root = Scene.Instantiate({path:?}, 'Kit', 1, 2, 3)");
    let m = manager(&scene);
    m.exec(&lua).unwrap();
    let root: u32 = m.eval("_G.root").unwrap().parse().unwrap();
    let scene = scene.borrow();
    assert_eq!(*scene.world.name(root).unwrap(), "Kit");
    assert_eq!(
        scene.world.transform(root).unwrap().position,
        Vec3::new(1.0, 2.0, 3.0)
    );
    let children = scene.world.children(root);
    assert_eq!(children.len(), 1);
    assert!(scene.world.mesh(children[0]).is_some(), "the quad's node");
}

#[test]
fn the_assets_api_sets_and_reads_a_textures_import_settings() {
    let png = rusty_test_support::temp::dir().join("brick.png");
    let m = manager(&Rc::new(RefCell::new(Scene::new())));
    let lua = format!(
        "local p = {png:?}
         local s = Assets.GetTextureImportSettings(p)
         assert(s.wrapMode == 'Repeat' and s.filterMode == 'Trilinear' and s.generateMipmaps)
         Assets.SetTextureImportSettings(p, {{ filterMode = 'Point', generateMipmaps = false }})
         s = Assets.GetTextureImportSettings(p)
         assert(s.wrapMode == 'Repeat' and s.filterMode == 'Point' and not s.generateMipmaps)
         local ok, err = pcall(Assets.SetTextureImportSettings, p, {{ wrapMode = 'Tile' }})
         assert(not ok and tostring(err):find('Mirror'), tostring(err))
         assert(s.compression == 'Normal' and s.maxSize == 2048)
         Assets.SetTextureImportSettings(p, {{ compression = 'HighQuality', maxSize = 512 }})
         s = Assets.GetTextureImportSettings(p)
         assert(s.compression == 'HighQuality' and s.maxSize == 512 and s.filterMode == 'Point')
         ok, err = pcall(Assets.SetTextureImportSettings, p, {{ maxSize = 500 }})
         assert(not ok and tostring(err):find('4096'), tostring(err))
         ok, err = pcall(Assets.SetTextureImportSettings, p, {{ compression = 'BC7' }})
         assert(not ok and tostring(err):find('HighQuality'), tostring(err))"
    );
    m.exec(&lua).unwrap();
    let stored = rusty_asset::sidecar::texture(&png);
    assert_eq!(stored.filter_mode, rusty_asset::sidecar::FilterMode::Point);
}

pub(super) fn manager(scene: &Rc<RefCell<Scene>>) -> ScriptManager {
    let mut m = ScriptManager::new(
        Rc::clone(scene),
        Rc::new(RefCell::new(InputState::new())),
        Rc::new(RefCell::new(NavigationGraph::new(
            -1.0, 1.0, -1.0, 1.0, 1.0,
        ))),
        Rc::new(RefCell::new(ConsoleLogs::new())),
        Rc::new(RefCell::new(Camera::new(Vec3::ZERO, 0.0, 0.0))),
        Rc::new(RefCell::new(Time::new())),
    );
    m.init_runtime().unwrap();
    m
}

#[test]
fn a_misspelled_key_in_an_import_setter_is_refused_and_writes_nothing() {
    let path = quad_model("rusty_unknown_import_key");
    let mut raw = Scene::new();
    instantiate_asset(&mut raw, &format!("{path}::Quad"), None, Vec3::ZERO).unwrap();
    let scene = Rc::new(RefCell::new(raw));
    let lua = format!(
        "local p = {path:?}
         local ok, err = pcall(Assets.SetModelImportSettings, p, {{ scale = 2 }})
         assert(not ok and tostring(err):find('unknown key \"scale\"'), tostring(err))
         ok, err = pcall(Assets.SetModelImportSettings, p, {{ scaleFactor = 2,
            colliders = {{ Quad = {{ kind = 'TriMesh', meshh = 'x' }} }} }})
         assert(not ok and tostring(err):find('unknown key \"meshh\"'), tostring(err))
         assert(Assets.GetModelImportSettings(p).scaleFactor == 1, 'the refused call wrote nothing')
         ok, err = pcall(Assets.SetLightmapUVSettings, p, {{ generat = true }})
         assert(not ok and tostring(err):find('unknown key \"generat\"'), tostring(err))"
    );
    manager(&scene).exec(&lua).unwrap();
}
