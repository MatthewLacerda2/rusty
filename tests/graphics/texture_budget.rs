//! The texture budget: `Graphics.Set/Get/ResetTextureBudget` write the player's choice
//! over the running preset's `texture_streaming.budget_mb`.

use std::cell::RefCell;
use std::rc::Rc;

use mlua::Lua;
use rusty::core::application::Application;
use rusty::core::settings::GraphicsSettings;
use rusty::scene::Scene;
use rusty::script::api::bind;

fn vm() -> (Lua, Rc<RefCell<GraphicsSettings>>) {
    let (lua, scene) = (Lua::new(), Rc::new(RefCell::new(Scene::new())));
    let graphics = Rc::new(RefCell::new(GraphicsSettings::default()));
    let app = Rc::new(RefCell::new(Application::new()));
    let screen = Rc::default();
    let cells = (bind(&lua, &graphics), bind(&lua, &screen));
    rusty::script::api::graphics::register(&lua, bind(&lua, &scene), cells, bind(&lua, &app))
        .unwrap();
    (lua, graphics)
}

fn get(lua: &Lua) -> u32 {
    lua.load("return Graphics.GetTextureBudget()")
        .eval()
        .unwrap()
}

fn run(lua: &Lua, chunk: &str) {
    lua.load(chunk).exec().unwrap();
}

#[test]
fn a_choice_wins_over_every_preset_until_it_is_reset() {
    let (lua, graphics) = vm();
    assert_eq!(get(&lua), 1024, "the running preset's");
    run(&lua, "Graphics.SetTextureBudget(300)");
    assert_eq!(get(&lua), 300);
    run(&lua, "Graphics.SetQuality('High')");
    assert_eq!(get(&lua), 300, "a preset change keeps the choice");
    run(
        &lua,
        "Graphics.SetQualityPreset('High', { texture_streaming = { budget_mb = 4096 } })",
    );
    assert_eq!(get(&lua), 300);
    let listed: u32 = lua
        .load("return Graphics.QualityPresets()[3].texture_streaming.budget_mb")
        .eval()
        .unwrap();
    assert_eq!(listed, 4096, "the preset keeps what was written");
    run(&lua, "Graphics.ResetTextureBudget()");
    assert_eq!(graphics.borrow().texture_budget, None);
    assert_eq!(get(&lua), 4096);
}

#[test]
fn a_low_value_is_raised_and_a_nan_changes_nothing() {
    let (lua, graphics) = vm();
    run(&lua, "Graphics.SetTextureBudget(1)");
    assert_eq!(get(&lua), 64);
    let err = lua
        .load("Graphics.SetTextureBudget(0/0)")
        .exec()
        .unwrap_err();
    assert!(err.to_string().contains("NaN"), "{err}");
    assert_eq!(graphics.borrow().texture_budget_mb(), 64);
}
