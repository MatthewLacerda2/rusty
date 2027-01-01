use std::cell::RefCell;
use std::rc::Rc;

use glam::Vec3;

use rusty_edit::asset_instance::instantiate_asset;
use rusty_scene::Scene;
use rusty_test_support::models::quad_file as quad_model;

use super::assets::manager;

#[test]
fn the_assets_api_turns_a_models_levels_of_detail_off_and_on() {
    let path = quad_model("rusty_lods_api");
    let mut raw = Scene::new();
    instantiate_asset(&mut raw, &format!("{path}::Quad"), None, Vec3::ZERO).unwrap();
    let scene = Rc::new(RefCell::new(raw));
    let lua = format!(
        "local p = {path:?}
         local function on() return Assets.GetModelImportSettings(p).generateMeshLods end
         assert(on() == true, 'on for every model')
         assert(Assets.SetModelImportSettings(p, {{ generateMeshLods = false }}) == 1)
         assert(on() == false)
         assert(Assets.SetModelImportSettings(p, {{ scaleFactor = 0.5 }}) == 1)
         assert(on() == false, 'a key not given keeps its value')
         assert(Assets.SetModelImportSettings(p, {{ generateMeshLods = false }}) == 0, 'no change')
         assert(Assets.SetModelImportSettings(p, {{ generateMeshLods = true }}) == 1)
         assert(on() == true)"
    );
    manager(&scene).exec(&lua).unwrap();
}
