//! The sparks recipe refuses two stations at one x, and names both. The test
//! copies the real game, moves `embers` onto `collide`'s x, and expects the
//! generation to fail with that message.

use std::path::Path;

use super::game_test;

#[test]
fn two_stations_at_one_x_fail_the_recipe_and_name_both() {
    let games = crate::temp::dir().join("games");
    copy_dir(
        &rusty::dev::game::games_dir().join("sparks"),
        &games.join("sparks"),
    );
    let embers = games.join("sparks/scripts/stations/embers.lua");
    let text = std::fs::read_to_string(&embers).unwrap();
    assert!(text.contains("x = 300"), "embers' x moved: {text}");
    std::fs::write(&embers, text.replace("x = 300", "x = 240")).unwrap();
    let out = game_test("sparks", Some(&games));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(2), "{stderr}");
    assert!(
        stderr.contains("'collide' and 'embers' both stand at x = 240"),
        "{stderr}"
    );
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}
