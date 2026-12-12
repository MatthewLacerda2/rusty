use super::*;
use crate::frame_log::segments::{self, Segments};

fn log_text(dir: &std::path::Path) -> String {
    let (_, path) = segments::numbered(dir).into_iter().last().unwrap();
    std::fs::read_to_string(path).unwrap()
}

/// One log in the process (`alone!`), so its file is the open one.
#[test]
fn a_panic_with_a_frame_log_open_lands_in_its_file_even_inside_quietly() {
    rusty_test_support::alone!(|| {
        let dir = rusty_test_support::temp::dir();
        // The writer thread's own `Segments`, driven by hand: a segment opens on its first line.
        let mut segments = Segments::open(&dir, 1 << 20, None).unwrap();
        segments.write(r#"{"ch":"frames","t":1,"tick":0}"#);
        segments.flush();
        rusty_logging::panic::install();
        let caught = std::panic::catch_unwind(|| {
            rusty_core::quiet::quietly(|| panic!("physics blew up"));
        });
        assert!(caught.is_err());
        let text = log_text(&dir);
        assert!(
            text.starts_with(r#"{"ch":"frames""#),
            "the frame's line is kept: {text}"
        );
        let crash = text
            .lines()
            .find(|l| l.contains(r#""ch":"crash""#))
            .unwrap();
        assert!(crash.contains("[Panic] thread"), "{crash}");
        assert!(crash.contains("physics blew up"), "{crash}");
        assert!(crash.contains("backtrace:"), "{crash}");
        drop(segments);
        serde_json::from_str::<serde_json::Value>(crash).unwrap();
    });
}

#[test]
fn with_no_segment_open_a_crash_creates_no_file() {
    rusty_test_support::alone!(|| {
        let dir = rusty_test_support::temp::dir();
        opened(None);
        rusty_logging::on_crash(append);
        append("nobody is listening");
        assert!(segments::numbered(&dir).is_empty());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
    });
}
