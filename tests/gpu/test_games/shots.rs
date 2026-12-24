//! The shots show what they ask for: the shot's camera is the only one that draws, at the size
//! the shot names, and two shots of one image fail the play-test.

use super::game_test;

/// A floor and two active cameras, the second looking up at the sky, over the first's view.
const RECIPE: &str = r#"Scene.New()
Scene.CreateEntity("Floor", "Plane")
for _, pitch in ipairs({ -20, 80 }) do
    local id = Scene.CreateEntity("View" .. pitch)
    Scene.AddComponent(id, "Camera")
    Transform.SetPosition(id, 0, 2, 0)
    Transform.SetRotation(id, pitch, 0, 0)
end
Scene.Save("assets/scenes/views.scene")
Application.SetStartupScene("assets/scenes/views.scene")
"#;

fn play(name: &str, shots: &str) -> (std::process::Output, String) {
    let games = crate::temp::dir().join("games");
    let game = games.join(name);
    std::fs::create_dir_all(&game).unwrap();
    std::fs::write(game.join("recipe.lua"), RECIPE).unwrap();
    std::fs::write(game.join("shots.lua"), shots).unwrap();
    let out = game_test(name, Some(&games));
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    (out, stdout)
}

#[test]
fn a_second_active_camera_does_not_draw_over_the_shots() {
    let (out, stdout) = play(
        "views",
        r#"return {
            { name = "down", position = { 0, 4, -4 }, target = { 0, 0, 0 } },
            { name = "along", position = { 0, 1, -8 }, target = { 0, 1, 0 } },
        }"#,
    );
    assert!(out.status.success(), "{stdout}");
}

#[test]
fn two_shots_of_one_view_fail_the_play_test_and_are_both_named() {
    let (out, stdout) = play(
        "twins",
        r#"return {
            { name = "first", position = { 0, 4, -4 }, target = { 0, 0, 0 } },
            { name = "second", position = { 0, 4, -4 }, target = { 0, 0, 0 } },
        }"#,
    );
    // Without a GPU adapter no shot is written, so there is nothing to compare.
    if !stdout.contains("first.png") {
        return;
    }
    assert_eq!(out.status.code(), Some(1), "{stdout}");
    let same = stdout.lines().find(|l| l.contains("are the same image"));
    let same = same.unwrap_or_else(|| panic!("{stdout}"));
    assert!(
        same.contains("first.png") && same.contains("second.png"),
        "{same}"
    );
}

#[test]
fn a_shot_is_drawn_at_the_size_it_names_and_else_at_the_game_views() {
    let (out, stdout) = play(
        "sizes",
        r#"return {
            { name = "small", position = { 0, 4, -4 }, target = { 0, 0, 0 }, size = { 320, 180 } },
            { name = "plain", position = { 0, 1, -8 }, target = { 0, 1, 0 } },
        }"#,
    );
    assert!(out.status.success(), "{stdout}");
    // Without a GPU adapter no shot is written.
    if !stdout.contains("small.png") {
        return;
    }
    let shots = crate::temp::dir().join("sizes/cache/test/shots");
    let size = |name: &str| image::image_dimensions(shots.join(name)).unwrap();
    assert_eq!(size("small.png"), (320, 180));
    assert_eq!(size("plain.png"), (1280, 720));
}
