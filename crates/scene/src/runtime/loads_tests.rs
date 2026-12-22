//! A cancelled operation is out of the queue and the next one starts from nothing.

use super::{LoadMode, LoadStatus, SceneLoads};

#[test]
fn cancel_takes_one_queued_operation_and_leaves_the_rest_in_order() {
    let mut loads = SceneLoads::default();
    let first = loads.request_async_in("a".to_string(), LoadMode::Additive);
    let second = loads.request_async_in("b".to_string(), LoadMode::Additive);
    let third = loads.request_async_in("c".to_string(), LoadMode::Additive);
    loads.set_loaded(first, 40);
    assert!(loads.cancel(second));
    assert_eq!(loads.loaded(), 40, "the front one is untouched");
    assert!(loads.cancel(first));
    assert_eq!(loads.loaded(), 0);
    assert_eq!(loads.status(first), Some(LoadStatus::Replaced));
    assert_eq!(loads.status(second), Some(LoadStatus::Replaced));
    assert_eq!(loads.pending_op(), Some(third));
    assert!(!loads.cancel(first), "no longer queued");
    assert!(loads.is_pending("c") && !loads.is_pending("a"));
}
