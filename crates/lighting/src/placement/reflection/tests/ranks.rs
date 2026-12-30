use super::*;
use crate::placement::rank::Rank;
use crate::placement::reflection::limit::{join, line, Wanted};
use crate::placement::reflection::split::Fitted;

fn wanted(space: usize, rank: Rank, side: f32) -> Wanted {
    let plan = ReflectionPlan {
        position: Vec3::new(10.0, 1.0, 2.0),
        box_min: Vec3::new(10.0, 0.0, 0.0),
        box_max: Vec3::new(10.0 + side, 4.0, side),
        rotation: Quat::IDENTITY,
        box_projection: true,
        blend_distance: 1.0,
        importance: 1,
    };
    let space = Some(space);
    Wanted { space, rank, plan }
}

#[test]
fn the_console_line_says_how_many_of_which_rank_and_where() {
    let placed = [wanted(0, Rank::Reached, 2.0)];
    // A box of a space that keeps another is no space left out.
    let left = [
        wanted(0, Rank::Reached, 20.0),
        wanted(1, Rank::Seen, 6.0),
        wanted(2, Rank::Other, 8.0),
        wanted(2, Rank::Other, 2.0),
    ];
    let said = line((3, 5, 1), (&placed, &left), true);
    assert_eq!(
        said,
        "[Lighting] the level's 3 spaces want 5 reflection probes, past the 1-probe ceiling; \
         placed 1, left out 4; spaces with none: 2 (0 reached, 1 seen, 1 other), the largest \
         about (14.0, 2.0, 4.0)"
    );
    let said = line((3, 5, 1), (&placed, &left), false);
    assert!(said.contains("2 (all of one rank)"), "{said}");
    let said = line((1, 2, 1), (&placed, &left[..1]), true);
    assert!(said.ends_with("left out 1, no space without one"), "{said}");
}

#[test]
fn split_spaces_join_the_lowest_rank_first_whatever_they_lose() {
    let split = |space: usize, gain: f32| {
        let plan = wanted(space, Rank::Reached, 2.0).plan;
        Fitted {
            space,
            parts: vec![plan; 2],
            whole: plan,
            gain,
        }
    };
    // The one actors reach loses the least by joining.
    let mut fitted = [split(0, 0.1), split(1, 5.0)];
    join(&mut fitted, 1, &[Rank::Reached, Rank::Seen], |_| true);
    assert_eq!(fitted.map(|f| f.parts.len()), [2, 1]);
}
