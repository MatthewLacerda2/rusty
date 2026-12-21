use super::super::workspace;

fn member(deps: &str) -> String {
    format!("[package]\nname = \"w-m\"\n\n[dependencies]\n{deps}\n")
}

fn folded(rows: &[&str]) -> String {
    let all: Vec<_> = rows.iter().map(|r| workspace::deps(&member(r))).collect();
    let root = "[workspace]\nmembers = [\"crates/*\"]\n\n[package]\nname = \"w\"\n";
    workspace::manifest(root, &all, &[])
}

#[test]
fn a_members_features_on_a_workspace_dependency_reach_the_fold() {
    let out = folded(&[
        "bc = { workspace = true }",
        "bc = { workspace = true, features = [\"wgpu\"] }",
    ]);
    assert!(
        out.contains("bc = { workspace = true, features = [\"wgpu\"] }"),
        "{out}"
    );
}

#[test]
fn two_members_features_are_united_sorted_and_written_once() {
    let out = folded(&[
        "bc = { workspace = true, features = [\"wgpu\", \"b\"] }",
        "bc = { workspace = true, features = [\"a\", \"wgpu\"] }",
        "bc = \"1\"",
    ]);
    assert!(
        out.contains("bc = { workspace = true, features = [\"a\", \"b\", \"wgpu\"] }"),
        "{out}"
    );
    assert_eq!(out.matches("bc =").count(), 1, "{out}");
}

#[test]
fn a_plain_row_alone_stays_plain() {
    let out = folded(&["bc = \"1\""]);
    assert!(out.contains("bc = { workspace = true }\n"), "{out}");
}

#[test]
fn default_features_are_on_when_any_row_turns_them_on() {
    let off = folded(&["bc = { workspace = true, default-features = false, features = [\"x\"] }"]);
    assert!(
        off.contains("bc = { workspace = true, features = [\"x\"] }"),
        "{off}"
    );
    let on = folded(&[
        "bc = { workspace = true, default-features = false }",
        "bc = { workspace = true, default-features = true }",
    ]);
    assert!(
        on.contains("bc = { workspace = true, default-features = true }"),
        "{on}"
    );
}
