use super::plan::{keeps_all, plan};
use super::plan_tests::texture;

/// Over levels, sizes, reads in flight and budgets around what is held.
#[test]
fn a_plan_said_to_keep_every_level_does_and_one_that_moves_a_level_is_never_skipped() {
    let sizes = [None, Some(2.0), Some(40.0), Some(300.0), Some(f32::NAN)];
    let (mut kept, mut moved) = (0, 0);
    for seed in 0..4000usize {
        let mut maps = [0, 1, 2].map(|i| {
            let at = seed / 5usize.pow(i) + i as usize;
            texture(64 << (at % 3), (at % 4) as u32, sizes[at % 5])
        });
        maps[seed % 3].coming = (seed % 4 == 0).then_some(0);
        maps[seed % 2].grows &= seed % 7 != 0;
        let starts = maps.each_ref().map(|c| c.coming.unwrap_or(c.dropped));
        let held: u64 = maps.iter().zip(starts).map(|(c, s)| c.bytes(s)).sum();
        for budget in [held - 1, held, held + 5000, u64::MAX] {
            let plan = plan(&maps, 0, budget);
            let still = plan.targets == starts && !plan.over;
            let skipped = keeps_all(&maps, 0, budget);
            assert!(!skipped || still, "seed {seed}, {budget}: {plan:?}");
            kept += u32::from(skipped);
            moved += u32::from(!still);
        }
    }
    assert!(kept > 500 && moved > 500, "{kept} kept, {moved} moved");
}

#[test]
fn what_does_not_stream_counts_against_the_budget() {
    let maps = [texture(64, 1, None)];
    let held = maps[0].bytes(1);
    assert!(keeps_all(&maps, 100, held + 100));
    assert!(!keeps_all(&maps, 101, held + 100));
}
