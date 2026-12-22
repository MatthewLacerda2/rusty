use super::{allowance, step_items, FACES, FACE_COST, PREFILTER_STEPS};
use rusty_scene::TimeSlicing::{self, AllFacesAtOnce, IndividualFaces, NoTimeSlicing};

/// `(faces, steps)` of each frame until the update is done.
fn frames(slicing: TimeSlicing, budget: u32) -> Vec<(usize, usize)> {
    let (mut faces, mut steps, mut out) = (FACES, PREFILTER_STEPS, Vec::new());
    while faces + steps > 0 && out.len() < 100 {
        let (f, s) = allowance(slicing, (faces, steps), budget * FACE_COST);
        (faces, steps) = (faces - f, steps - s);
        out.push((f, s));
    }
    out
}

#[test]
fn each_slicing_takes_unitys_number_of_frames_with_room() {
    assert_eq!(frames(NoTimeSlicing, 7), [(6, 8)]);
    let all = frames(AllFacesAtOnce, 7);
    assert_eq!((all.len(), all[0]), (9, (6, 0)));
    assert!(all[1..].iter().all(|&f| f == (0, 1)));
    let each = frames(IndividualFaces, 7);
    assert_eq!(each.len(), 14);
    assert!(each[..6].iter().all(|&f| f == (1, 0)));
    assert!(each[6..].iter().all(|&f| f == (0, 1)));
}

#[test]
fn the_budget_holds_back_faces_and_counts_the_prefilter_as_one_more() {
    let whole = frames(NoTimeSlicing, 1);
    assert_eq!(whole.len(), 7);
    assert_eq!(whole[5..], [(1, 0), (0, 8)]);
    assert_eq!(frames(NoTimeSlicing, 6), [(6, 0), (0, 8)]);
    assert_eq!(frames(AllFacesAtOnce, 2)[..3], [(2, 0); 3]);
    assert_eq!(frames(AllFacesAtOnce, 2).len(), 11);
    assert_eq!(allowance(NoTimeSlicing, (6, 8), 0), (0, 0));
}

#[test]
fn the_steps_share_the_prefilter_work_in_order_and_leave_none_out() {
    for items in [1, 5, 8, 12] {
        let done: Vec<usize> = (0..PREFILTER_STEPS)
            .flat_map(|step| step_items(items, step))
            .collect();
        assert_eq!(done, (0..items).collect::<Vec<_>>(), "{items}");
    }
}
