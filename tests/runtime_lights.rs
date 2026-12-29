//! A light made while the game plays is live: no bake can take in a light
//! the edit-mode scene never held, so `Baked`, the edit-mode default, would light
//! nothing in a shipped game. It casts a shadow that fades a few ranges from the
//! camera. One made in edit mode stays `Baked`, and casts with no fade.

use std::cell::RefCell;
use std::rc::Rc;

use rusty::components::LightMode;
use rusty::edit::authoring::{add_component, create_entity, ComponentKind, Primitive};
use rusty::edit::prefab::{instantiate_prefab, read_prefab_file, save_prefab};
use rusty::scene::create::RUNTIME_SHADOW_FADE_RANGES;
use rusty::scene::Scene;

use crate::play::{attach_script, playing, run};

#[test]
fn a_light_created_in_update_is_realtime_and_drawn_live() {
    let scene = Rc::new(RefCell::new(Scene::new()));
    let gun = scene.borrow_mut().add_entity("Gun".to_string());
    let source = r#"
        local done = false
        return { Update = function()
            if done then return end
            done = true
            Scene.CreateEntity("Flash", "PointLight")
            Scene.AddComponent(Scene.CreateEntity("Spot"), "Light")
        end }
    "#;
    attach_script(&mut scene.borrow_mut(), gun, "flash.lua", source);
    let mut game = playing(scene.clone(), 1.0);
    run(&mut game, 2);
    let scene = scene.borrow();
    for name in ["Flash", "Spot"] {
        let id = scene.world.find_by_name(name).expect("the script made it");
        let light = scene.world.light(id).expect("a light").clone();
        assert_eq!(light.mode, LightMode::Realtime, "{name}");
        assert!(light.cast_shadows, "{name}: a runtime light casts shadows");
        let fade = light.range * RUNTIME_SHADOW_FADE_RANGES;
        assert_eq!(light.shadow_fade_distance, fade, "{name}: and fades them");
        for preview in [true, false] {
            let drawn = scene.drawn_mode(id, &light, preview);
            assert!(drawn.renders_live(false), "{name} preview={preview}");
        }
        assert!(!scene.awaits_bake(id, &light), "{name}: never waits");
    }
}

#[test]
fn a_light_created_in_edit_mode_is_baked_and_casts() {
    let mut scene = Scene::new();
    let lamp = create_entity(&mut scene, "Lamp", Some(Primitive::PointLight));
    let torch = create_entity(&mut scene, "Torch", Some(Primitive::SpotLight));
    let empty = scene.add_entity("Empty".to_string());
    assert!(add_component(&mut scene, empty, ComponentKind::Light));
    for id in [lamp, torch, empty] {
        let light = scene.world.light(id).unwrap();
        assert_eq!(light.mode, LightMode::Baked);
        assert!(light.cast_shadows && light.shadow_fade_distance == 0.0);
    }
}

#[test]
fn a_file_naming_no_cast_shadows_loads_a_light_that_casts() {
    let mut scene = Scene::new();
    let lamp = create_entity(&mut scene, "Lamp", Some(Primitive::PointLight));
    scene.world.light_mut(lamp).unwrap().cast_shadows = false;
    let path = |name: &str| crate::temp::dir().join(name).to_string_lossy().into_owned();
    let (file, prefab) = (path("rusty_3244.scene"), path("rusty_3244.prefab"));
    rusty::edit::save_to_file(&scene, &file).unwrap();
    save_prefab(&scene, lamp, &prefab).unwrap();
    let loaded = || {
        let mut loaded = Scene::new();
        rusty::edit::load_from_file(&mut loaded, &file).unwrap();
        let mut stamped = Scene::new();
        let root = instantiate_prefab(&mut stamped, &read_prefab_file(&prefab).unwrap(), None);
        let casts = |s: &Scene, id| s.world.light(id).expect("a light").cast_shadows;
        [casts(&loaded, lamp), casts(&stamped, root)]
    };
    assert_eq!(loaded(), [false, false], "a file's `false` stays");
    for f in [&file, &prefab] {
        let text = std::fs::read_to_string(f).unwrap();
        let bare = text.replace("\"cast_shadows\": false,", "");
        assert_ne!(bare, text, "{f} names the key");
        std::fs::write(f, bare).unwrap();
    }
    assert_eq!(loaded(), [true, true], "a left-out key casts");
}

/// A runtime light's fade follows its range while it is still the runtime
/// default; a fade the script set stays where the script put it.
#[test]
fn a_runtime_lights_fade_follows_its_range_until_a_script_sets_it() {
    let scene = Rc::new(RefCell::new(Scene::new()));
    let gun = scene.borrow_mut().add_entity("Gun".to_string());
    let source = r#"
        local step, flash = 0, nil
        return { Update = function()
            step = step + 1
            if step == 1 then
                flash = Scene.CreateEntity("Flash", "PointLight")
                Light.SetRange(flash, 2)
            elseif step == 2 then
                Light.SetShadowFadeDistance(flash, 30)
                Light.SetRange(flash, 5)
            end
        end }
    "#;
    attach_script(&mut scene.borrow_mut(), gun, "flash.lua", source);
    let mut game = playing(scene.clone(), 1.0);
    let fade = |s: &Rc<RefCell<Scene>>| {
        let s = s.borrow();
        let id = s.world.find_by_name("Flash").expect("the script made it");
        let light = s.world.light(id).expect("a light").clone();
        (light.range, light.shadow_fade_distance)
    };
    run(&mut game, 1);
    assert_eq!(
        fade(&scene),
        (2.0, 8.0),
        "four times the range it was set to"
    );
    run(&mut game, 1);
    assert_eq!(fade(&scene), (5.0, 30.0), "the script's fade stays");
}
