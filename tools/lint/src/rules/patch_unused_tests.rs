use super::{check, RULE};

const STOCK: &str = "[[package]]\nname = \"lua-src\"\nversion = \"551.1.1\"\n\
                     source = \"registry+https://github.com/rust-lang/crates.io-index\"\n\
                     checksum = \"00\"\n";

const UNUSED: &str = "\n[[patch.unused]]\nname = \"lua-src\"\nversion = \"551.0.2\"\n";

#[test]
fn flags_an_unused_patch_naming_both_versions() {
    let lock = format!("version = 4\n\n{STOCK}{UNUSED}");
    let found = check(&lock);
    assert_eq!(found.len(), 1);
    let f = &found[0];
    assert_eq!((f.path.as_str(), f.line, f.rule), ("Cargo.lock", 9, RULE));
    for part in [
        "`lua-src`",
        "`551.1.1`",
        "`551.0.2`",
        "vendor/lua-src/PATCH.md",
    ] {
        assert!(f.message.contains(part), "{part} missing: {}", f.message);
    }
}

#[test]
fn flags_an_unused_patch_with_no_registry_copy() {
    let found = check(UNUSED);
    assert_eq!(found.len(), 1);
    assert!(
        found[0].message.contains("another version"),
        "{}",
        found[0].message
    );
}

#[test]
fn passes_a_patch_the_graph_takes() {
    // A used patch is a path package: no source line, and no `[[patch.unused]]`.
    let lock = "[[package]]\nname = \"lua-src\"\nversion = \"551.1.1\"\n";
    assert!(check(lock).is_empty());
}

#[test]
fn passes_the_repository_s_lockfile() {
    let lock = include_str!("../../../../Cargo.lock");
    assert!(check(lock).is_empty(), "{:?}", check(lock));
}
