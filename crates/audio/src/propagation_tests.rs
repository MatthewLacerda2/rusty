use super::Propagation::{Off, Paths, Simple};
use super::PropagationSource::{Game, Level, Play};
use super::*;

#[test]
fn play_wins_over_the_level_which_wins_over_the_game() {
    let table = [
        (None, None, Simple, (Simple, Game)),
        (None, None, Paths, (Paths, Game)),
        (None, Some(Off), Paths, (Off, Level)),
        (None, Some(Simple), Off, (Simple, Level)),
        (Some(Paths), None, Off, (Paths, Play)),
        (Some(Off), Some(Paths), Simple, (Off, Play)),
    ];
    for (play, level, game, expected) in table {
        assert_eq!(
            in_force(play, level, game),
            expected,
            "{play:?} {level:?} {game}"
        );
    }
}

#[test]
fn a_new_run_forgets_plays_mode_and_keeps_the_levels() {
    let mut audio = AudioMaestro::default();
    audio.set_level_propagation(Some(Off));
    audio.set_propagation(Paths);
    assert_eq!(audio.propagation(), Paths);
    audio.reset_propagation(Simple);
    assert_eq!(audio.propagation(), Off);
    audio.set_level_propagation(None);
    assert_eq!(audio.propagation(), Simple);
}

#[test]
fn paths_with_no_bake_is_told_once_a_run() {
    let mut audio = AudioMaestro::default();
    assert!(!audio.tell_unbaked(false), "Simple asks for no bake");
    audio.set_propagation(Paths);
    assert!(!audio.tell_unbaked(true));
    assert!(audio.tell_unbaked(false));
    assert!(!audio.tell_unbaked(false));
    audio.reset_propagation(Paths);
    assert!(audio.tell_unbaked(false));
}
