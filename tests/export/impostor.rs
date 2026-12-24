//! An export ships a far picture: its mesh, its atlas and the shader that turns it.

use std::io::Write;
use std::process::Stdio;

use super::{export, project};

#[test]
fn gpu_an_export_ships_a_far_picture() {
    let game = project(&[], "");
    std::fs::create_dir_all(game.join("assets/scenes")).unwrap();
    let mut session = crate::spawn::engine_bin!("session")
        .arg("--project")
        .arg(&game)
        .arg("--empty")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("the session runs");
    let mut stdin = session.stdin.take().unwrap();
    let line = "local box = Scene.CreateEntity('Box', 'Box'); \
                local picture = Editor.BakeImpostor(box, 'box', {atlas = 128}); \
                Scene.Save('assets/scenes/far.scene'); return tostring(picture)\n";
    stdin.write_all(line.as_bytes()).unwrap();
    drop(stdin);
    let reply = session.wait_with_output().unwrap();
    let reply = String::from_utf8_lossy(&reply.stdout);
    assert!(!reply.contains("\"ok\":false"), "the box bakes: {reply}");
    if reply.contains("\"nil\"") && std::env::var_os("RUSTY_REQUIRE_GPU").is_none() {
        eprintln!("skipped: no GPU adapter");
        return;
    }
    let out = crate::temp::dir().join("out");
    assert!(export(&game, &out).status.success());
    for file in [
        "assets/impostors/box.glb",
        "assets/impostors/box_base_color.png",
        "assets/impostors/box_normal.png",
        "assets/shaders/impostor.wgsl",
    ] {
        let shipped = std::fs::read(out.join(file)).expect(file);
        assert_eq!(shipped, std::fs::read(game.join(file)).unwrap(), "{file}");
    }
}
