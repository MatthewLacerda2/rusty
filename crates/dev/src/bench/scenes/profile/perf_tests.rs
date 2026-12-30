use super::*;

const OWN: &str = "bench-scenes";
const BIN: &str = "/repo/target/profiling/bench-scenes";

fn sample(secs: &str, frames: &[(&str, &str)]) -> String {
    let mut out = format!("  {secs}:     250000   cycles:u: \n");
    for (i, (sym, image)) in frames.iter().enumerate() {
        out.push_str(&format!("\t    55d0c0ffee{i:02x} {sym} ({image})\n"));
    }
    out + "\n"
}

fn win(start: u64, end: u64) -> Window {
    Window {
        start: start * 1_000_000_000,
        end: end * 1_000_000_000,
    }
}

#[test]
fn script_blocks_fold_root_first_with_unknown_frames_named_by_image() {
    let render = [
        ("rusty_render::Renderer::render", BIN),
        ("rusty_dev::bench::measure_posed", BIN),
        ("main", BIN),
    ];
    let unknown = [("[unknown]", "/usr/lib/libc.so.6"), ("main", BIN)];
    let text = [
        sample("10.5", &render),
        sample("10.6", &unknown),
        sample("10.7", &render),
    ]
    .concat();
    let (f, tally, _) = parse(&text, &[win(10, 11)], OWN);
    assert_eq!(f.samples(), 3);
    let stack = "main;rusty_dev::bench::measure_posed;rusty_render::Renderer::render";
    assert_eq!(f.0.get(stack), Some(&2));
    assert_eq!(f.0.get("main;[libc.so.6]"), Some(&1), "{:?}", f.0);
    assert_eq!((tally.samples, tally.own, tally.unknown), (3, 2, 1));
    assert_eq!(tally.images.get("bench-scenes"), Some(&2));
}

#[test]
fn only_the_samples_inside_a_window_are_kept() {
    let own = [("rusty_dev::bench::measure_posed", BIN)];
    let libc = [(
        "pthread_cond_timedwait",
        "/usr/lib/x86_64-linux-gnu/libc.so.6",
    )];
    // Stamps either side of the windows' edges: both edges count, so 5.0 and 10.0 are kept.
    let text = [
        sample("4.999999", &own),
        sample("5.000000", &own),
        sample("6.25", &libc),
        sample("7.500000001", &own),
        sample("9.0", &own),
        sample("10.000000", &libc),
        sample("12.0", &own),
    ]
    .concat();
    let (f, tally, _) = parse(&text, &[win(5, 7), win(9, 10)], OWN);
    assert_eq!(f.samples(), 4, "{:?}", f.0);
    assert_eq!(f.0.get("rusty_dev::bench::measure_posed"), Some(&2));
    assert_eq!(f.0.get("pthread_cond_timedwait"), Some(&2));
    assert_eq!((tally.own, tally.images.get("libc.so.6")), (2, Some(&2)));
}

#[test]
fn a_sample_without_a_call_stack_carries_its_frame_on_the_header() {
    let text = "  5.5: 250000 cycles:u:      55d0c0ffee10 rusty_dev::bench::measure_posed (/x/bench-scenes)\n\
                  5.6: 250000 cycles:u:      7f0000000010 [unknown] ([unknown])\n\
                  8.0: 250000 cycles:u:      55d0c0ffee10 main (/x/bench-scenes)\n";
    let (f, tally, _) = parse(text, &[win(5, 6)], OWN);
    assert_eq!(f.samples(), 2, "{:?}", f.0);
    assert_eq!((tally.own, tally.unknown), (1, 1));
}

#[test]
fn perfs_lost_sample_lines_become_warnings() {
    let said = "[ perf record: Woken up 3 times to write data ]\n\
                Warning:\nProcessed 9000 events and lost 12 chunks!\n\
                Processed 9000 events and lost 12 chunks!\n";
    assert_eq!(
        warnings(said),
        vec!["perf: Processed 9000 events and lost 12 chunks!".to_string()]
    );
}

#[test]
fn a_paranoid_refusal_says_what_to_set() {
    let said = refusal("Error: Access to performance monitoring is limited by perf_event_paranoid");
    assert!(
        said.contains("sudo sysctl kernel.perf_event_paranoid=2"),
        "{said}"
    );
}

#[test]
fn an_event_the_recording_lacks_says_why_and_one_it_holds_does_not() {
    let set: &[&str] = &["cycles:u", INSTRUCTIONS, MISSES];
    let said = "Error:\nThe cache-misses:u event is not supported.\n".to_string();
    let refused = [(set, said)];
    let listed = "cycles:u\ninstructions:u\n";
    assert_eq!(uncounted(INSTRUCTIONS, listed, &refused, ""), None);
    assert_eq!(
        uncounted(MISSES, listed, &refused, "").as_deref(),
        Some("The cache-misses:u event is not supported.")
    );
    // A perf that dropped the event and recorded the rest.
    let warned = "Failure to open event 'cache-misses:u' which will be removed.";
    assert_eq!(
        uncounted(MISSES, listed, &[], warned).as_deref(),
        Some(warned)
    );
    assert_eq!(
        uncounted(MISSES, listed, &[], "").as_deref(),
        Some("perf recorded no cache-misses:u")
    );
}

#[cfg(target_os = "linux")]
#[test]
fn a_refused_event_is_left_out_and_the_others_are_still_recorded() {
    use std::os::unix::fs::PermissionsExt;
    let dir = rusty_test_support::temp::dir().join(format!("fakeperf_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let fake = dir.join("perf");
    let script = "#!/bin/sh\ncase \"$3\" in *cache-misses*)\n\
                  echo 'The cache-misses:u event is not supported.' >&2; exit 1;; esac\n\
                  exec sleep 30\n";
    // lint: allow(asset-write) a stand-in `perf` for this test
    std::fs::write(&fake, script).unwrap();
    std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut r = start(&fake, &dir.join("perf.data")).unwrap();
    let _ = r.child.kill();
    let _ = r.child.wait();
    assert_eq!(r.asked, ["cycles:u", INSTRUCTIONS]);
    assert!(r.refused[0].1.contains("cache-misses"));
}
