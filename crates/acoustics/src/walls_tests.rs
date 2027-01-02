use super::*;

fn wall(enter: f32, exit: f32, blocking: f32) -> Solid {
    Solid {
        enter,
        exit,
        slant: 1.0,
        blocking,
    }
}

fn of(solids: &[Solid]) -> f32 {
    loss(&mut solids.to_vec(), LOSS_PER_METRE)
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-3
}

#[test]
fn two_walls_apart_add_their_metres_and_the_harder_ones_material_once() {
    let both = of(&[wall(1.0, 2.0, 0.5), wall(5.0, 6.0, 1.0)]);
    assert!(near(both, 9.119 + 6.0 + 12.0), "{both}");
}

#[test]
fn metres_shared_count_once_at_the_higher_blocking_in_any_order() {
    let (soft, hard) = (wall(1.0, 3.0, 0.5), wall(2.0, 4.0, 1.0));
    // One metre at 0.5, two at 1.
    for pair in [[soft, hard], [hard, soft]] {
        assert!(near(of(&pair), 9.119 + 6.0 + 24.0), "{}", of(&pair));
    }
    let inside = of(&[wall(1.0, 4.0, 1.0), wall(2.0, 3.0, 1.0)]);
    assert!(near(inside, 9.119 + 36.0), "{inside}");
}

#[test]
fn a_wall_in_touching_pieces_sounds_as_one() {
    let slant = |s: f32, w: Solid| Solid { slant: s, ..w };
    let whole = of(&[slant(0.1, wall(1.0, 3.0, 1.0))]);
    assert!(near(whole, 9.119 + 2.4), "{whole}");
    // The second piece is met head on, at the seam.
    let pieces = [slant(0.1, wall(1.0, 2.0, 1.0)), wall(2.000_05, 3.0, 1.0)];
    assert!(near(of(&pieces), whole), "{}", of(&pieces));
}

#[test]
fn a_sheet_on_a_wall_leaves_it_the_walls_own_thickness() {
    let wall = Solid {
        slant: 0.5,
        ..wall(1.0, 3.0, 1.0)
    };
    let sheet = self::wall(1.0, 1.0, 1.0);
    assert!(near(of(&[sheet, wall]), 9.119 + 12.0));
}
