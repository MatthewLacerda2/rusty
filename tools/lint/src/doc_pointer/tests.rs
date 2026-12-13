use super::*;
use crate::repo::scaffold::Repo;

const MAKEFILE: &str = ".PHONY: gates\ngates: ## all\n\techo\nGATES := x\nsize: ; echo\n";

fn repo(tag: &str, doc: &str) -> Repo {
    let repo = Repo::new(tag, true);
    repo.file("Makefile", MAKEFILE);
    repo.file(".gitignore", "target/\n");
    repo.file("crates/a/src/lib.rs", "\n");
    repo.file("docs/testing.md", "# Testing\n## Test games (#9)\n");
    repo.file("docs/doc.md", doc);
    repo.git(&["add", "."]);
    repo
}

fn messages(repo: &Repo) -> Vec<String> {
    let tree = Tree::read(&repo.0).expect("git lists the tree");
    let source = fs::read_to_string(repo.0.join("docs/doc.md")).expect("doc");
    file("docs/doc.md", &source, &tree, &mut BTreeMap::new())
        .into_iter()
        .map(|f| format!("{}: {}", f.line, f.message))
        .collect()
}

#[test]
fn each_kind_resolves_and_passes() {
    let doc = "`crates/a/src/lib.rs:3`, `crates/a/`, `crates/a/src`, `target/warm.log`\n\
               `make gates`, `make size ARGS=x`, `make <verb>`\n\
               `testing.md`, *Test games*; [t](../docs/testing.md#x) *Testing*\n\
               a wrapped `docs/testing.md`, *Test\n  games*, read across the break\n\
               ```\n`crates/gone.rs` `make gone`\n```\n";
    assert_eq!(
        messages(&repo("doc-pointer-pass", doc)),
        Vec::<String>::new()
    );
}

#[test]
fn each_kind_that_resolves_nowhere_is_flagged_with_what_to_do() {
    let doc = "`crates/a/src/gone.rs`\n`make gate`\n`docs/testing.md`, *Demos*\n\
               `nowhere.md`, *X*\n`crates/gone.md`, *X*\n`docs/testing.md`, *Test\nruns*\n";
    let found = messages(&repo("doc-pointer-flag", doc));
    assert_eq!(found.len(), 6, "{found:?}");
    assert!(found[0].starts_with("1: `crates/a/src/gone.rs` is in neither the tree"));
    assert!(found[1].starts_with("2: `make gate` is not a target"));
    assert!(found[2].starts_with("3: `docs/testing.md` has no heading or bold lead *Demos*"));
    assert!(found[3].starts_with("4: `nowhere.md` names no tracked file"));
    assert!(
        found[4].starts_with("5: `crates/gone.md` is in neither"),
        "one finding, not two"
    );
    assert!(
        found[5].starts_with("6: `docs/testing.md` has no heading or bold lead *Test runs*"),
        "a wrapped pointer is read across the break"
    );
    assert!(found.iter().all(|m| m.contains("lint: allow(doc-pointer)")));
}

#[test]
fn an_allow_with_a_reason_excuses_its_line_and_a_bare_one_does_not() {
    let doc = format!(
        "`crates/x.rs` <!-- lint: allow(doc-pointer) an example -->\n\
         <!-- lint: allow(doc-pointer) MCP method names -->\n`crates/y.rs`\n\
         `crates/z.rs` <!-- lint: {}allow(doc-pointer) -->\n",
        ""
    );
    let found = messages(&repo("doc-pointer-allow", &doc));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].starts_with("4: "));
}

#[test]
fn the_namespace_list_needs_a_page_per_name() {
    let repo = repo("doc-pointer-ns", "");
    repo.file("docs/api/Time.md", "# Time\n");
    repo.git(&["add", "."]);
    let tree = Tree::read(&repo.0).expect("tree");
    let claude = "x\none stable set of namespaces (`Time`,\n`Input`) shared\n";
    let found = file("CLAUDE.md", claude, &tree, &mut BTreeMap::new());
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].line, 2);
    assert!(found[0]
        .message
        .contains("`Input` has no `docs/api/Input.md`"));
    let gone = file("CLAUDE.md", "no list\n", &tree, &mut BTreeMap::new());
    assert!(gone[0].message.contains("is gone"));
}

#[test]
fn the_gate_reads_every_doc_but_the_vendored_ones_or_the_listed_docs() {
    let repo = repo("doc-pointer-gate", "`make gate`\n");
    repo.file("vendor/x/README.md", "`make gate`\n");
    repo.file("README.md", "`make gate`\n");
    repo.git(&["add", "."]);
    let (all, note) = gate(&repo.0, &[]);
    assert_eq!(note, None);
    assert_eq!(all.len(), 2, "{all:?}");
    assert!(all[0].starts_with("README.md:1: [doc-pointer]"), "{all:?}");
    let (listed, _) = gate(
        &repo.0,
        &["./README.md".into(), "crates/a/src/lib.rs".into()],
    );
    assert_eq!(listed.len(), 1, "{listed:?}");
}

#[test]
fn make_verbs_are_the_makefile_targets() {
    let verbs = make_verbs(MAKEFILE);
    assert_eq!(verbs, ["gates", "size"].map(String::from).into());
}

#[test]
fn a_relative_path_folds_and_never_climbs_out() {
    assert_eq!(
        join("docs/api", "../testing.md").as_deref(),
        Some("docs/testing.md")
    );
    assert_eq!(join("", "./a.md").as_deref(), Some("a.md"));
    assert_eq!(join("docs", "../../a.md"), None);
}
