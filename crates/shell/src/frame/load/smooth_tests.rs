//! An additive load, a streamed piece's too, is no hitch in what already moves.

use super::load_first_tick_tests::{write_scene, Window};
use super::*;

#[test]
fn a_mover_is_drawn_at_an_even_speed_across_additive_loads() {
    let piece = write_scene("smooth", "Piece", "");
    let mover = write_scene("smooth", "Mover", "");
    for (raw, pieces) in [(0.007, 1), (0.007, 3), (FIXED_DELTA_TIME, 2), (0.029, 1)] {
        let mut window = Window::running(&format!("Scene.Load('{mover}')"));
        for _ in 0..12 {
            window.frame(raw);
        }
        let load = format!("Scene.Load('{piece}', 'Additive') ").repeat(pieces);
        window.game.script_manager().eval(&load).unwrap();
        // `Mover` rises 1 cm a tick.
        let even = 0.01 * raw / FIXED_DELTA_TIME;
        let mut last = window.drawn("Mover").unwrap();
        for frame in 0..24 {
            window.frame(raw);
            let now = window.drawn("Mover").unwrap();
            let rose = now - last;
            let case = format!("{pieces} at {raw} s, frame {frame}");
            assert!((rose - even).abs() < 1e-4, "{case}: {rose}, not {even}");
            last = now;
        }
        assert!(window.drawn("Piece").is_some());
    }
}
