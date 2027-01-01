//! Work planted in a still scene's frames fails its budget, naming the count and who did it.

use rusty::render::test_gpu::{plant, KeptList, Planted};

use super::budgets;
use super::scene::{hold, still};

#[test]
fn gpu_a_list_or_a_write_planted_in_every_frame_fails_the_budget() {
    rusty_test_support::alone!(|| {
        let out = crate::temp::dir().join("still_planted");
        let Some((mut harness, _)) = still("smoke", &out) else {
            return;
        };
        for (work, count, at) in [
            (Planted::List(KeptList::MipPlan), "lists_remade", "mip plan"),
            (Planted::Write, "buffer_writes", "gpu/src/ops/sites.rs"),
            (Planted::Copy, "texture_copies", "gpu/src/ops/sites.rs"),
            (Planted::Copy, "texels_copied", "gpu/src/ops/sites.rs"),
        ] {
            plant(Some(work));
            let failed = hold("smoke", &mut harness, &budgets::SMOKE);
            plant(None);
            let said = failed.expect_err("planted work passes the budget");
            assert!(said.contains(&format!("`smoke`: {count} is")), "{said}");
            assert!(
                said.contains("over its budget") && said.contains(at),
                "{said}"
            );
        }
        hold("smoke", &mut harness, &budgets::SMOKE).unwrap();
    });
}
