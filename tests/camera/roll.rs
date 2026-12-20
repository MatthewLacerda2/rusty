//! A roll on the main camera entity rolls the main view: a banked chase cam sets it with
//! `Transform.SetRotation`, and `Camera.GetRoll` / `SetRoll` read and write the same angle.

use std::cell::RefCell;
use std::rc::Rc;

use glam::Vec3;
use rusty::app::GameWorld;
use rusty::edit::authoring::default_camera;
use rusty::scene::Scene;

use crate::play::{attach_script, playing, run};

fn session(script: &str, file: &str) -> (GameWorld, Rc<RefCell<Scene>>, u32) {
    let mut scene = Scene::new();
    let cam = scene.add_entity("MainCamera".to_string());
    scene.world.set_camera(cam, Some(default_camera()));
    let driver = scene.add_entity("Driver".to_string());
    attach_script(&mut scene, driver, file, script);
    let scene = Rc::new(RefCell::new(scene));
    (playing(Rc::clone(&scene), 10.0), scene, cam)
}

#[test]
fn a_rolled_camera_transform_rolls_the_main_view() {
    let (mut game, _scene, cam) = session("return {}", "rusty_2884_roll_transform.lua");
    run(&mut game, 1);
    let eval = |line: &str| game.script_manager().eval(line).expect("evaluates");
    eval(&format!("Transform.SetRotation({cam}, 0, -90, 30)"));
    run(&mut game, 1);
    let roll = game.camera().borrow().roll();
    assert!((roll - 30.0).abs() < 1e-2, "roll {roll}");
}

#[test]
fn set_roll_reads_back_and_survives_a_yaw_change() {
    let (mut game, _scene, _cam) = session("return {}", "rusty_2884_roll_api.lua");
    run(&mut game, 1);
    let eval = |line: &str| game.script_manager().eval(line).expect("evaluates");
    eval("Camera.SetRoll(-45)");
    assert_eq!(eval("string.format('%.1f', Camera.GetRoll())"), "-45.0");
    eval("Camera.SetYaw(-60)");
    eval("Camera.SetPitch(-10)");
    assert_eq!(eval("string.format('%.1f', Camera.GetRoll())"), "-45.0");
    // SetPosition never touches the roll.
    eval("Camera.SetPosition(1, 2, 3)");
    assert_eq!(eval("string.format('%.1f', Camera.GetRoll())"), "-45.0");
    run(&mut game, 1);
    let at = game.camera().borrow().position;
    assert!(at.abs_diff_eq(Vec3::new(1.0, 2.0, 3.0), 1e-4), "{at:?}");
    let roll = game.camera().borrow().roll();
    assert!((roll + 45.0).abs() < 1e-2, "roll {roll}");
}

#[test]
fn play_then_stop_gives_back_the_authored_roll() {
    let (mut game, _scene, cam) = session("return {}", "rusty_2884_roll_stop.lua");
    run(&mut game, 1);
    let eval = |line: &str| game.script_manager().eval(line).expect("evaluates");
    eval(&format!("Transform.SetRotation({cam}, 0, -90, 30)"));
    run(&mut game, 1);
    assert!((game.camera().borrow().roll() - 30.0).abs() < 1e-2);
    game.set_playing(false);
    run(&mut game, 1);
    let roll = game.camera().borrow().roll();
    assert!(roll.abs() < 1e-2, "roll {roll} after Stop");
}
