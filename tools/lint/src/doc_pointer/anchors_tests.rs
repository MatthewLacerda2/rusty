use super::*;

const DOC: &str = "# Title\n\
## Teleports: `ResetHistory` (#1)\n\
**Which pose these move.** Text.\n\
- **Saving.** Bones are rebuilt.\n\
3. **Third:** a step\n\
#### The frame log — a minute ago\n\
```\n## Fenced\n```\n\
A **bold** word mid-line.\n\
#hashtag\n";

#[test]
fn headings_and_bold_leads_are_offered() {
    let a = anchors(DOC);
    for section in [
        "Title",
        "Teleports",
        "Teleports: ResetHistory",
        "which pose these move",
        "Saving",
        "Third",
        "The frame log",
    ] {
        assert!(offers(&a, section), "{section}: {a:?}");
    }
}

#[test]
fn fenced_mid_line_partial_and_missing_names_are_not() {
    let a = anchors(DOC);
    for section in ["Fenced", "bold", "hashtag", "Tele", "Title page", "Missing"] {
        assert!(!offers(&a, section), "{section}: {a:?}");
    }
}

#[test]
fn a_curly_apostrophe_reads_as_a_straight_one() {
    let a = anchors("## A cloud session\u{2019}s warm-up\n");
    assert!(offers(&a, "A cloud session's warm-up"));
}
