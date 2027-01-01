use crate::session::Session;

fn hosted(tag: &str, saved: bool) -> Session {
    let s = Session::new("").expect("an empty session boots");
    s.world()
        .resources
        .application
        .borrow_mut()
        .mark_bake_host();
    if saved {
        let dir = rusty_test_support::temp::dir().join(format!("generate_async_{tag}"));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("level.scene").to_string_lossy().into_owned();
        rusty_edit::save_to_file(&s.world().scene().borrow(), &path).unwrap();
        *s.world().script_manager().scene_path_cell().borrow_mut() = Some(path);
    }
    s
}

#[test]
fn a_headless_session_refuses_and_names_the_blocking_verb() {
    let s = Session::new("").expect("an empty session boots");
    let err = s.eval("Lighting.GenerateAsync()").unwrap_err();
    assert!(err.contains("Lighting.Generate()"), "{err}");
    assert_eq!(s.eval("Lighting.IsRunning()").unwrap(), "false");
    assert!(s.world().scene().borrow().lighting_bake_requested.is_none());
}

#[test]
fn an_unsaved_scene_is_refused() {
    let err = hosted("unsaved", false)
        .eval("Lighting.GenerateAsync()")
        .unwrap_err();
    assert!(err.contains("save the scene first"), "{err}");
}

#[test]
fn play_is_refused() {
    let s = hosted("play", true);
    s.world().scene().borrow_mut().set_playing(true);
    let err = s.eval("Lighting.GenerateAsync()").unwrap_err();
    assert!(err.contains(rusty_edit::LIGHTING_IN_PLAY), "{err}");
}

#[test]
fn a_running_bake_is_refused_and_reads_as_running() {
    let s = hosted("running", true);
    s.world().scene().borrow_mut().lighting_queue.running = true;
    assert_eq!(s.eval("Lighting.IsRunning()").unwrap(), "true");
    let err = s.eval("Lighting.GenerateAsync()").unwrap_err();
    assert!(err.contains("already running"), "{err}");
}

#[test]
fn a_request_reads_as_running_and_holds_off_another_bake() {
    let s = hosted("requested", true);
    assert_eq!(s.eval("Lighting.GenerateAsync()").unwrap(), "true");
    assert!(s.world().scene().borrow().lighting_bake_requested.is_some());
    assert_eq!(s.eval("Lighting.IsRunning()").unwrap(), "true");
    let again = s.eval("Lighting.GenerateAsync()").unwrap_err();
    assert!(again.contains("already running"), "{again}");
    let blocking = s.eval("Lighting.Generate()").unwrap_err();
    assert!(blocking.contains("already running"), "{blocking}");
}

#[test]
fn a_load_drops_a_request_and_the_status_says_why() {
    let s = hosted("load_drops", true);
    s.eval("Lighting.GenerateAsync()").unwrap();
    let other = rusty_test_support::temp::dir().join("generate_async_other.scene");
    let other = other.to_string_lossy().into_owned();
    rusty_edit::save_to_file(&rusty_scene::Scene::new(), &other).unwrap();
    rusty_edit::load_from_file(&mut s.world().scene().borrow_mut(), &other).unwrap();
    assert_eq!(s.eval("Lighting.IsRunning()").unwrap(), "false");
    let state = s.eval("return Lighting.GetBakeStatus().state").unwrap();
    assert!(state.contains("refused"), "{state}");
    let why = s.eval("return Lighting.GetBakeStatus().message").unwrap();
    assert!(why.contains("another scene was loaded"), "{why}");
}

#[test]
fn play_requested_but_not_taken_is_refused() {
    let s = hosted("play_heading", true);
    let err = s
        .eval("Editor.EnterPlay(); Lighting.GenerateAsync()")
        .unwrap_err();
    assert!(err.contains(rusty_edit::LIGHTING_IN_PLAY), "{err}");
    let host = hosted("host_play", true);
    let app = &host.world().resources.application;
    app.borrow_mut().set_host_play(true);
    let err = host.eval("Lighting.GenerateAsync()").unwrap_err();
    assert!(err.contains(rusty_edit::LIGHTING_IN_PLAY), "{err}");
}

#[test]
fn a_new_scene_drops_a_request_and_the_status_says_why() {
    let s = hosted("new_drops", true);
    s.eval("Lighting.GenerateAsync(); Scene.New()").unwrap();
    assert_eq!(s.eval("Lighting.IsRunning()").unwrap(), "false");
    let line = "local st = Lighting.GetBakeStatus(); return st.state .. ' ' .. st.message";
    let st = s.eval(line).unwrap();
    assert!(
        st.starts_with("refused") && st.contains("a new scene"),
        "{st}"
    );
}
