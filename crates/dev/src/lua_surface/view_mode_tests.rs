use super::super::session::Session;

fn run(s: &mut Session, line: &str) -> String {
    s.command(line)
        .unwrap_or_else(|e| panic!("`{line}` failed: {e}"))
}

fn pair(s: &Session, a: &str, b: &str) -> String {
    s.eval(&format!("return {a}, {b}"))
        .expect("two literals evaluate")
}

#[test]
fn a_view_mode_is_per_camera_and_an_unknown_name_lists_the_names() {
    let mut s = Session::new("").expect("an empty session boots");
    run(&mut s, "Editor.SetSceneViewMode('Normals')");
    let free = "return Camera.GetViewMode(), Editor.GetSceneViewMode()";
    assert_eq!(run(&mut s, free), pair(&s, "'Normals'", "'Normals'"));
    let cam = run(
        &mut s,
        "local c = Scene.CreateEntity('Cam'); Scene.AddComponent(c, 'Camera'); return c",
    );
    run(&mut s, &format!("Camera.SetViewMode({cam}, 'Albedo')"));
    let both = format!("return Camera.GetViewMode({cam}), Editor.GetSceneViewMode()");
    assert_eq!(run(&mut s, &both), pair(&s, "'Albedo'", "'Normals'"));
    let err = s
        .command("Camera.SetViewMode(nil, 'albedo')")
        .expect_err("unknown");
    assert!(
        err.contains("unknown view mode `albedo`") && err.contains("IndirectSource"),
        "{err}"
    );
    let err = s.command("Camera.SetViewMode(Scene.CreateEntity('Box'), 'Albedo')");
    assert!(err.expect_err("no camera").contains("has no Camera"));
    run(&mut s, &format!("Scene.DestroyEntity({cam})"));
    assert!(s
        .world()
        .world
        .scene
        .borrow()
        .cameras
        .view_modes
        .of(Some(cam.parse().unwrap()))
        .shaded());
}
