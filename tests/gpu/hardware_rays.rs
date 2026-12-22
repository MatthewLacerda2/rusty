//! `Debug.SetHardwareRays` swaps what traces SSR's *Mixed* rays while a scene runs, and a
//! load keeps the choice.

use rusty::dev::harness::Harness;

const SCENE: &str = r#"
local floor = Scene.CreateEntity("Floor", "Box")
Transform.SetLocalScale(floor, 12, 0.2, 12)
Scene.SetStatic(floor, true)
Material.SetMetallic(floor, 1)
Material.SetRoughness(floor, 0)
local cube = Scene.CreateEntity("Cube", "Box")
Transform.SetPosition(cube, 0, 1, -4)
Scene.SetStatic(cube, true)
local cam = Scene.CreateEntity("Cam")
Scene.AddComponent(cam, "Camera")
Transform.SetPosition(cam, 0, 1.5, 2)
Scene.AddComponent(cam, "PostProcessing")
Component.Set(cam, "PostProcessing", { ssr = { active = true, tracing = "Mixed" } })
"#;

fn eval(h: &Harness, line: &str) -> String {
    let world = h.world.borrow();
    let said = world.script_manager().eval(line);
    said.unwrap_or_else(|e| panic!("`{line}` failed: {e}"))
}

/// How many trees the hardware traced in a frame that traced.
fn hardware(h: &mut Harness) -> u32 {
    h.step(1);
    let counters = h.render_frame().expect("a frame").counters;
    assert!(counters.ssr_ray_texels > 0, "the frame traces rays");
    counters.ray_tree_hardware
}

#[test]
fn a_running_scene_swaps_between_the_hardware_and_the_shader() {
    let dir = crate::temp::dir().join("hardware_rays");
    std::fs::create_dir_all(&dir).unwrap();
    let mut h = Harness::new(dir.join("run"), "");
    h.set_size(64, 48);
    let Some(renderer) = h.renderer() else {
        assert!(!rusty::render::gpu_required(), "no adapter");
        return;
    };
    let mut features = renderer.device.features().iter_names();
    let best = u32::from(features.any(|(name, _)| name == "EXPERIMENTAL_RAY_QUERY"));
    if best == 0 {
        eprintln!("[rays] this adapter has no ray queries: only the shader's walk is checked");
    }
    h.step(1);
    eval(&h, SCENE);
    assert_eq!(eval(&h, "return Debug.GetHardwareRays()"), "true");
    assert_eq!(hardware(&mut h), best);
    for (on, traced) in [(false, 0), (true, best), (false, 0)] {
        eval(&h, &format!("Debug.SetHardwareRays({on})"));
        let read = eval(&h, "return Debug.GetHardwareRays()");
        assert_eq!(read, on.to_string());
        assert_eq!(hardware(&mut h), traced, "set to {on}");
    }
    let file = rusty::core::paths::to_slash(&dir.join("saved.scene"));
    rusty::edit::save_to_file(&rusty::scene::Scene::new(), &file).unwrap();
    eval(&h, &format!("Scene.Load('{file}')"));
    h.step(2);
    eval(&h, SCENE);
    assert_eq!(eval(&h, "return Debug.GetHardwareRays()"), "false");
    assert_eq!(hardware(&mut h), 0, "a load keeps the choice");
}
