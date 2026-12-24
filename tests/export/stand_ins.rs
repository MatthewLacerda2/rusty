//! A streamed world's baked stand-ins are among the files an export ships.

use std::io::Write;
use std::path::Path;
use std::process::Stdio;

use super::{export, project};

const SCENE: &str = "assets/scenes/town.scene";

/// A box, saved, cut and baked in an edit session of `game`.
fn bake(game: &Path) {
    let mut session = crate::spawn::engine_bin!("session")
        .arg("--project")
        .arg(game)
        .arg("--empty")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("the session runs");
    let lines = format!(
        "Scene.SetStatic(Scene.CreateEntity('Box', 'Box'), true); return Scene.Save({SCENE:?})\n\
         Editor.SplitScene({SCENE:?}, 10); \
         return Editor.BakeStandIns('assets/scenes/town.world.json')\n"
    );
    let mut stdin = session.stdin.take().unwrap();
    stdin.write_all(lines.as_bytes()).unwrap();
    drop(stdin);
    let out = session.wait_with_output().unwrap();
    let reply = String::from_utf8_lossy(&out.stdout);
    assert!(!reply.contains("\"ok\":false"), "the world bakes: {reply}");
}

#[test]
fn an_export_ships_a_world_s_stand_ins() {
    let game = project(&[], "");
    std::fs::create_dir_all(game.join("assets/scenes")).unwrap();
    bake(&game);
    let out = crate::temp::dir().join("out");
    assert!(export(&game, &out).status.success());
    let hlod = "assets/scenes/town_0_0_0.scene.hlod";
    let shipped = std::fs::read(out.join(hlod)).expect("the stand-in is shipped");
    assert_eq!(shipped, std::fs::read(game.join(hlod)).unwrap());
    let manifest = std::fs::read_to_string(out.join("assets/scenes/town.world.json")).unwrap();
    assert!(manifest.contains("town_0_0_0.scene.hlod"), "{manifest}");
}
