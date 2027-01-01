use super::DeviceThread;
use std::sync::atomic::{AtomicU32, Ordering::SeqCst};
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::sync::Arc;
use std::time::Duration;

#[test]
fn dropping_it_waits_for_the_job_in_progress_and_drops_the_rest() {
    let finished = Arc::new(AtomicU32::new(0));
    let (began, begun) = channel();
    let count = finished.clone();
    let thread = DeviceThread::start("held", move |_: Arc<()>, stop| {
        _ = began.send(());
        // Bounded, so an owner that never asks fails the count rather than hang.
        let polls = (0..1000).take_while(|_| !stop.asked());
        polls.for_each(|_| std::thread::sleep(Duration::from_millis(1)));
        std::thread::sleep(Duration::from_millis(50));
        count.fetch_add(1, SeqCst);
    });
    let thread = thread.unwrap();
    let job = Arc::new(());
    for _ in 0..8 {
        thread.queue(job.clone());
    }
    begun.recv().unwrap();
    drop(thread);
    assert_eq!(finished.load(SeqCst), 1, "the one in progress, to its end");
    assert_eq!(Arc::strong_count(&job), 1, "the queue is gone");
}

#[test]
fn dropping_an_idle_one_ends_it() {
    let held = Arc::new(());
    let owned = held.clone();
    let thread = DeviceThread::start("idle", move |(), _| _ = &owned).unwrap();
    drop(thread);
    assert_eq!(Arc::strong_count(&held), 1);
}

#[test]
fn a_closed_one_works_off_its_queue_and_ends() {
    let (tx, rx) = channel();
    let mut thread = DeviceThread::start("closed", move |n: u32, _| _ = tx.send(n)).unwrap();
    (0..5).for_each(|n| thread.queue(n));
    thread.close();
    assert_eq!(rx.iter().take(5).collect::<Vec<_>>(), [0, 1, 2, 3, 4]);
    let ended = rx.recv_timeout(Duration::from_secs(10));
    assert_eq!(ended, Err(RecvTimeoutError::Disconnected));
}

#[test]
fn a_job_that_panics_does_not_panic_the_owner() {
    let (began, begun) = channel();
    let thread = DeviceThread::start("panics", move |(), _| {
        _ = began.send(());
        panic!("a job's own");
    });
    let thread = thread.unwrap();
    thread.queue(());
    begun.recv().unwrap();
    drop(thread);
}
