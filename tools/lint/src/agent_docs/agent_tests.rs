use super::{check, KEYS};

fn def(name: &str, rest: &str) -> String {
    format!("---\nname: {name}\ndescription: Use it.\n{rest}---\n\nBody.\n")
}

fn problems(stem: &str, source: &str) -> Vec<String> {
    check(stem, source).into_iter().map(|(_, m)| m).collect()
}

#[test]
fn a_model_without_a_space_after_its_colon_is_no_model() {
    let found = problems("helper", &def("helper", "model:opus\n"));
    assert!(found.iter().any(|m| m.contains("no `model:`")), "{found:?}");
}

#[test]
fn a_trailing_comment_is_cut_from_an_unquoted_model() {
    let commented = def("helper", "model: opus  # the reviewer's\n");
    assert!(problems("helper", &commented).is_empty());
    let quoted = problems("helper", &def("helper", "model: \"opus # x\"\n"));
    assert!(quoted[0].contains("is not `opus`"), "{quoted:?}");
}

#[test]
fn optional_documented_keys_and_concrete_models_pass() {
    let optional = "model: sonnet\nisolation: worktree\ndisallowedTools: Edit\n\
                    tools: Read, Grep\neffort: high\n";
    assert!(problems("helper", &def("helper", optional)).is_empty());
    for m in ["opus", "sonnet", "haiku"] {
        let one = def("helper", &format!("model: {m}\neffort: medium\n"));
        assert!(problems("helper", &one).is_empty(), "{m}");
    }
    let hooks = "model: opus\nhooks:\n  PreToolUse:\n    - matcher: Bash\n";
    assert!(
        problems("helper", &def("helper", hooks)).is_empty(),
        "nested lines"
    );
    assert!(KEYS.contains(&"experimental"));
}

#[test]
fn a_missing_or_inherited_model_fails() {
    assert!(problems("helper", &def("helper", ""))[0].contains("no `model:`"));
    let inherit = problems("helper", &def("helper", "model: inherit\n"));
    assert!(inherit[0].contains("`model: inherit` is not"));
}

#[test]
fn fable_a_full_id_and_an_effort_past_high_are_flagged_and_say_why() {
    for m in ["fable", "claude-opus-5-5"] {
        let found = check("helper", &def("helper", &format!("model: {m}\n")));
        assert_eq!(found.len(), 1, "{m}: {found:?}");
        assert_eq!(found[0].0, 4);
        assert!(found[0].1.contains("not used in this project"), "{found:?}");
    }
    for e in ["xhigh", "max"] {
        let found = check(
            "helper",
            &def("helper", &format!("model: opus\neffort: {e}\n")),
        );
        assert_eq!(found.len(), 1, "{e}: {found:?}");
        assert_eq!(found[0].0, 5);
        assert!(found[0].1.contains("efforts past `high`"), "{found:?}");
    }
}

#[test]
fn the_pins_hold_the_merge_fixer_on_haiku_and_a_coder_per_model_and_one_reviewer_on_opus() {
    let pins: std::collections::BTreeMap<_, _> = super::PINS.iter().copied().collect();
    assert_eq!(pins["merge-fixer"], "haiku");
    assert_eq!(pins["coder"], "opus");
    assert_eq!(pins["coder-sonnet"], "sonnet");
    assert_eq!(pins["coder-haiku"], "haiku");
    assert_eq!(pins["reviewer"], "opus");
    assert!(!pins.contains_key("reviewer-sonnet") && !pins.contains_key("reviewer-haiku"));
    assert_eq!(pins["sketcher"], "sonnet");
    let found = problems("merge-fixer", &def("merge-fixer", "model: sonnet\n"));
    assert!(found[0].contains("pinned to `model: haiku`"), "{found:?}");
}

#[test]
fn the_settings_models_and_efforts_are_held_to_the_same_rule() {
    assert!(
        super::settings("{\n  \"effortLevel\": \"medium\",\n  \"model\": \"opus\"\n}").is_empty()
    );
    let bad = super::settings("{\n  \"model\": \"fable\",\n  \"effortLevel\": \"max\"\n}");
    assert_eq!(bad.iter().map(|b| b.0).collect::<Vec<_>>(), [2, 3]);
}

#[test]
fn a_misspelt_key_fails_on_its_line() {
    let found = check("helper", &def("helper", "modle: opus\n"));
    let at: Vec<usize> = found.iter().map(|f| f.0).collect();
    assert!(found[0].1.contains("`modle` is no key"), "{found:?}");
    assert_eq!(at[0], 4);
    assert!(found.iter().any(|f| f.1.contains("no `model:`")));
}

#[test]
fn a_pinned_definition_on_another_model_fails() {
    let found = problems("reviewer", &def("reviewer", "model: sonnet\n"));
    assert_eq!(found.len(), 1);
    assert!(found[0].contains("pinned to `model: opus`"));
    assert!(problems("coder", &def("coder", "model: opus\n")).is_empty());
}

#[test]
fn the_frontmatter_opens_the_file_and_names_its_stem() {
    assert!(problems("a", "# A helper\n")[0].contains("opens with `---`"));
    let other = problems("coder", &def("helper", "model: opus\n"));
    assert!(other[0].contains("must equal its file's stem, `coder`"));
    let bare = "---\nname: a\nmodel: opus\n---\n";
    assert!(problems("a", bare)[0].contains("`description:` is missing"));
}

#[test]
fn an_empty_description_is_flagged() {
    let empty = "---\nname: helper\ndescription:\nmodel: opus\n---\n";
    let found = problems("helper", empty);
    assert!(
        found.iter().any(|m| m.contains("`description:`")),
        "{found:?}"
    );
}

#[test]
fn an_unknown_key_is_reported_at_its_own_line() {
    let source = def("helper", "model: opus\nmodle: x\n");
    let at: Vec<usize> = check("helper", &source).iter().map(|(l, _)| *l).collect();
    // `---` is line 1, so the frontmatter's fourth line is the file's fifth.
    assert_eq!(at, [5]);
}
