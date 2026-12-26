//! `Image`'s shadow and glow through the API, and through a save and a load.

use std::cell::RefCell;
use std::rc::Rc;

use rusty::components::ImageComponent;
use rusty::scene::Scene;

use super::look_api::with_api;

#[test]
fn an_images_shadow_and_glow_are_set_read_checked_and_saved() {
    let mut scene = Scene::new();
    let id = scene.add_entity("Icon".to_string());
    scene.world.set_image(id, Some(ImageComponent::default()));
    let scene = Rc::new(RefCell::new(scene));
    with_api(&scene, |lua| {
        let run = |code: &str| lua.load(code).exec();
        let numbers = |call: &str| -> Vec<f32> {
            let table = lua.load(format!("return {{ {call} }}")).eval();
            table.expect("numbers")
        };
        run(&format!("Image.SetGlow({id}, -2, 1.5, 0, 2, 1, 1)")).expect("set");
        run(&format!("Image.SetShadow({id}, 3, -4, 5, 0, 0, 0, 0.5)")).expect("set");
        let glow = numbers(&format!("Image.GetGlow({id})"));
        assert_eq!(glow, [0.0, 1.5, 0.0, 1.0, 1.0, 1.0], "clamped");
        let shadow = numbers(&format!("Image.GetShadow({id})"));
        assert_eq!(shadow, [3.0, -4.0, 5.0, 0.0, 0.0, 0.0, 0.5]);
        for verb in ["SetGlow", "SetShadow"] {
            let err = run(&format!("Image.{verb}({id}, 4)")).expect_err("too few");
            assert!(err.to_string().contains(&format!("Image.{verb} expects")));
        }
        assert_eq!(numbers("Image.GetGlow(999)"), [0.0; 6]);
        assert_eq!(numbers("Image.GetShadow(999)"), [0.0; 7]);
    });
    let image = scene.borrow().world.image(id).expect("image").clone();
    let saved = serde_json::to_string(&image).expect("saved");
    let loaded: ImageComponent = serde_json::from_str(&saved).expect("loaded");
    assert_eq!((loaded.shadow, loaded.glow), (image.shadow, image.glow));
}
