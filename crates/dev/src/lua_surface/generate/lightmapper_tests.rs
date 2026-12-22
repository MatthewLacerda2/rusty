use crate::bake::lightmap::backend::pretend::{self, Pretend};
use crate::session::Session;
use rusty_edit::authoring::{primitive_mesh_component, Primitive};
use rusty_render::rays::bake::backend::{BakeAdapter, Vram};

const SMALL: &str = "Lighting.SetSettings{ texelsPerUnit = 1, samples = 2, bounces = 1, \
    maxLightmapSize = 32, denoiser = 'None', lightmapper = 'Auto' }";
const RAN: &str = "local r = Lighting.GetBakeReport('lightmaps').lightmapper return r.ran .. r.why";

fn session() -> Session {
    Session::new("").expect("an empty session boots")
}

/// A saved scene of one lightmapped floor.
fn floor(name: &str) -> (Session, String) {
    let s = session();
    {
        let mut scene = s.world().scene().borrow_mut();
        let id = scene.add_entity("Floor".into());
        let mesh = primitive_mesh_component(Primitive::Plane);
        scene.world.set_mesh(id, mesh);
        scene.world.set_static(id, true);
    }
    s.eval(SMALL).unwrap();
    let dir = rusty_test_support::temp::dir().join(format!("lightmapper_{name}"));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("level.scene").to_string_lossy().into_owned();
    rusty_edit::save_to_file(&s.world().scene().borrow(), &path).unwrap();
    *s.world().script_manager().scene_path_cell().borrow_mut() = Some(path.clone());
    (s, path)
}

fn vram(total: u64, free: u64) -> Pretend {
    let vram = Vram {
        total,
        free: Some(free),
    };
    Pretend {
        real: true,
        vram: Some(vram),
        lose_at: None,
    }
}

#[test]
fn the_lightmapper_round_trips_through_the_settings_and_the_scene_file() {
    let (s, path) = floor("round_trip");
    let read = "return Lighting.GetSettings().lightmapper";
    assert_eq!(s.eval(read).unwrap(), "Auto");
    s.eval("Lighting.SetSettings{ lightmapper = 'gpu' }")
        .unwrap();
    assert_eq!(s.eval(read).unwrap(), "GPU");
    rusty_edit::save_to_file(&s.world().scene().borrow(), &path).unwrap();
    let other = session();
    rusty_edit::load_from_file(&mut other.world().scene().borrow_mut(), &path).unwrap();
    assert_eq!(other.eval(read).unwrap(), "GPU");
    let err = s.eval("Lighting.SetSettings{ lightmapper = 'Enlighten' }");
    assert!(err.unwrap_err().contains("(Auto, GPU or CPU)"));
    assert_eq!(s.eval(read).unwrap(), "GPU", "nothing changed");
}

#[test]
fn gpu_past_the_free_vram_each_blocking_call_errors_and_its_flag_bakes() {
    if BakeAdapter::find().is_none() {
        assert!(!rusty_render::gpu_required());
        return;
    }
    let (s, path) = floor("vram");
    pretend::set(vram(8 << 30, 1 << 20));
    let queued = format!("Lighting.GenerateScenes({{ '{path}' }}");
    for call in ["Lighting.BakeLightmaps(", "Lighting.Generate("] {
        let err = s.eval(&format!("{call})")).unwrap_err();
        assert!(err.contains("ignoreVramWarning"), "{call}: {err}");
    }
    let scenes = |more: &str| {
        let line = format!("local q = {queued}{more}).scenes[1] return q.state .. ' ' .. q.reason");
        s.eval(&line).unwrap()
    };
    let refused = scenes("");
    assert!(
        refused.starts_with("failed") && refused.contains("ignoreVramWarning"),
        "{refused}"
    );
    let flag = "{ ignoreVramWarning = true }";
    let positional = format!("Lighting.BakeLightmaps(nil, nil, nil, nil, nil, {flag})");
    for call in [positional, format!("Lighting.Generate({flag})")] {
        s.eval(&call).unwrap();
        assert!(s.eval(RAN).unwrap().starts_with("GPU"), "{call}");
    }
    let done = scenes(&format!(", {flag}"));
    assert!(
        done.starts_with("done") && done.contains("lightmapper GPU"),
        "{done}"
    );
}

#[test]
fn gpu_past_all_its_vram_auto_bakes_on_the_cpu_and_says_so() {
    if BakeAdapter::find().is_none() {
        return;
    }
    let (s, _) = floor("total");
    pretend::set(vram(1 << 20, 1 << 20));
    s.eval("Lighting.BakeLightmaps()").unwrap();
    let ran = s.eval(RAN).unwrap();
    assert!(ran.starts_with("CPU") && ran.contains("in all"), "{ran}");
}

#[test]
fn an_async_bakes_flag_reaches_the_request() {
    let (s, _) = floor("async");
    let app = &s.world().resources.application;
    app.borrow_mut().mark_bake_host();
    s.eval("Lighting.GenerateAsync{ ignoreVramWarning = true }")
        .unwrap();
    let asked = s.world().scene().borrow().lighting_bake_requested;
    assert!(asked.is_some_and(|a| a.ignore_vram_warning));
}
