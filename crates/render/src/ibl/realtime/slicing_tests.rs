use super::{allowance, face_cost, step_faces, step_items, FACES, FACE_COST, PREFILTER_STEPS};
use crate::ibl::reflection_prefilter::mip_count;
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

#[test]
fn the_steps_share_the_encode_evenly_and_each_level_after_its_filter() {
    for size in (4..=11).map(|p| 1_u32 << p) {
        let levels = mip_count(size) as usize;
        let done: Vec<usize> = (0..PREFILTER_STEPS)
            .flat_map(|step| step_faces(size, step..step + 1))
            .collect();
        assert_eq!(done, (0..6 * levels).collect::<Vec<_>>(), "{size}");
        assert_eq!(step_faces(size, 0..PREFILTER_STEPS), 0..6 * levels);
        let cost = |faces: std::ops::Range<usize>| faces.map(|f| face_cost(size, f)).sum::<u64>();
        // No step takes more than its eighth and one face over.
        let most = cost(0..6 * levels) / 8 + face_cost(size, 0);
        for step in 0..PREFILTER_STEPS {
            let faces = step_faces(size, step..step + 1);
            let load = cost(faces.clone());
            assert!(load <= most, "{size} step {step}: {load} of {most}");
            let filtered = step_items(levels, step).end;
            let level = faces.map(|f| f / 6).max().unwrap_or(0);
            assert!(
                level == 0 || level < filtered,
                "{size} step {step}: {level}"
            );
        }
    }
}
