use super::*;

fn tops() -> BTreeSet<String> {
    ["crates", "docs", ".claude"].map(String::from).into()
}

#[test]
fn spans_close_on_a_run_as_long_as_the_one_that_opened_them() {
    let codes: Vec<&str> = code_spans("a `x` b ``y ` z`` c `open")
        .into_iter()
        .map(|(_, c)| c)
        .collect();
    assert_eq!(codes, ["x", "y ` z"]);
    let (past, _) = code_spans("`a.md`, *S*")[0];
    assert_eq!(past, 6);
}

#[test]
fn a_path_starts_at_a_top_level_folder_and_loses_its_suffixes() {
    for (code, want) in [
        ("crates/a/x.rs", Some("crates/a/x.rs")),
        ("crates/a/x.rs:12", Some("crates/a/x.rs")),
        ("crates/a/x.rs::run", Some("crates/a/x.rs")),
        (".claude/worktrees/ and more", Some(".claude/worktrees/")),
        ("docs/x.md.", Some("docs/x.md")),
        ("tools/list", None),
        ("crates/<module>/", None),
        ("crates/**", None),
        ("crates/…", None),
        ("assets/x.glb", None),
        ("a::b", None),
    ] {
        assert_eq!(path_of(code, &tops()), want, "{code}");
    }
}

#[test]
fn a_verb_is_the_first_word_after_make_past_its_variables() {
    assert_eq!(verb_of("make gates"), Some("gates"));
    assert_eq!(verb_of("make test PART=dev1"), Some("test"));
    assert_eq!(verb_of("make PART=dev1 test"), Some("test"));
    assert_eq!(verb_of("make <verb>"), None);
    assert_eq!(verb_of("make"), None);
    assert_eq!(verb_of("cmake gates"), None);
}

#[test]
fn a_section_follows_a_backticked_or_linked_md_file() {
    assert_eq!(
        sections("see `docs/testing.md`, *Test games*, below"),
        [("docs/testing.md", "Test games")]
    );
    assert_eq!(sections("(`a.md` *B*)"), [("a.md", "B")]);
    assert_eq!(
        sections("[Camera](Camera.md#x), *Teleports*"),
        [("Camera.md", "Teleports")]
    );
}

#[test]
fn bold_text_web_links_and_loose_italics_are_no_section() {
    for line in [
        "`a.md`, **bold**",
        "`a.md`,*glued*",
        "`a.md` then *later*",
        "[x](https://e.com/a.md) *S*",
        "*S* `a.md`",
        "`a b.md` *S*",
    ] {
        assert!(sections(line).is_empty(), "{line}");
    }
}

#[test]
fn a_fence_opens_with_backticks_or_tildes() {
    assert!(fence("```rust"));
    assert!(fence("  ~~~"));
    assert!(!fence("a ``` b"));
    assert!(!fence("```` ```lua ```` block in prose"));
}
