use std::cell::RefCell;
use std::rc::Rc;

use super::*;
use crate::play::{playing, run as run_game};

#[test]
fn set_constraints_takes_unitys_names_and_get_lists_the_axes() {
    let mut scene = Scene::new();
    let id = add_body(&mut scene, Vec3::ZERO, Vec3::ONE, (NONE, NONE));
    let bare = scene.add_entity("Bare".to_string());
    let mut game = playing(Rc::new(RefCell::new(scene)), 5.0);
    run_game(&mut game, 1);
    let eval = |line: &str| game.script_manager().eval(line);
    let get = |id: u32| {
        let line = format!("table.concat(Physics.GetConstraints({id}), ' ')");
        eval(&line).unwrap()
    };
    let set = |names: &str| eval(&format!("Physics.SetConstraints({id}, {names})"));
    assert_eq!(get(id), "");
    set("{ 'FreezePositionY', 'freezerotationx', 'FreezeRotationZ' }").unwrap();
    assert_eq!(get(id), "FreezePositionY FreezeRotationX FreezeRotationZ");
    set("{ 'FreezePosition', 'FreezeRotationY' }").unwrap();
    let position = "FreezePositionX FreezePositionY FreezePositionZ";
    assert_eq!(get(id), format!("{position} FreezeRotationY"));
    let rotation = "FreezeRotationX FreezeRotationY FreezeRotationZ";
    set("'FreezeRotation'").unwrap();
    assert_eq!(get(id), rotation, "the last call replaces the one before");
    set("'FreezeAll'").unwrap();
    assert_eq!(get(id), format!("{position} {rotation}"));
    let wrong = set("{ 'FreezeRotationX', 'FreezeSpin' }").unwrap_err();
    assert!(
        wrong.contains("FreezeSpin") && wrong.contains("FreezePositionX"),
        "{wrong}"
    );
    assert!(set("7").is_err());
    assert_eq!(
        get(id),
        format!("{position} {rotation}"),
        "an error sets nothing"
    );
    set("'None'").unwrap();
    assert_eq!(get(id), "");
    set("'FreezeAll'").unwrap();
    set("{}").unwrap();
    assert_eq!(get(id), "");
    assert_eq!(get(bare), "", "no Rigidbody");
}
