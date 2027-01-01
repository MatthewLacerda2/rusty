pub fn is_gpu_test(name: &str, integration: bool) -> bool {
    let test_fn = name.rsplit("::").next().unwrap_or(name);
    (integration && name.starts_with("gpu::")) || test_fn.starts_with("gpu_")
}

/// Whether `exe` is the workspace's one integration binary (`[[test]]` in the root
/// `Cargo.toml`): cargo names it `integration-<hash>`. A crate's own `gpu` module is no mark.
fn is_integration(exe: &std::path::Path) -> bool {
    let name = exe.file_name().and_then(|n| n.to_str());
    name.is_some_and(|n| n.starts_with("integration-"))
}

pub fn check_current_thread() {
    if !cfg!(debug_assertions) {
        return;
    }
    let thread = std::thread::current();
    let Some(name) = thread.name() else { return };
    let exe = std::env::current_exe().unwrap_or_default();
    let integration = is_integration(&exe);
    assert!(
        !name.contains("::") || is_gpu_test(name, integration),
        "test `{name}` builds a headless renderer but its name does not mark it as a \
         GPU test, so nextest will not cap it with the others (the `gpu` \
         test group in .config/nextest.toml). Start the test function's name with `gpu_`, or move an \
         integration test under tests/gpu/. See docs/testing.md."
    );
}

#[cfg(test)]
mod tests {
    use super::{is_gpu_test, is_integration};
    use std::path::Path;

    const NEXTEST_FILTER: &str = "(kind(test) & test(/^gpu::/)) | test(/(^|::)gpu_[^:]*$/)";

    #[test]
    fn integration_gpu_module_and_gpu_prefixed_fns_are_gpu_tests() {
        assert!(is_gpu_test(
            "gpu::fxaa_screenshot::fxaa_softens_edges",
            true
        ));
        assert!(is_gpu_test(
            "view::view_tests::gpu_resize_tracks_the_new_size",
            false
        ));
        assert!(is_gpu_test("test_gpu::tests::gpu_adapter_present", false));
        assert!(is_gpu_test(
            "gpu::shaders::tests::gpu_compiles_every_shader",
            false
        ));
    }

    #[test]
    fn a_gpu_word_elsewhere_in_the_path_is_not_enough() {
        // This crate's own `gpu` module: a unit test there is a CPU test by its path.
        assert!(!is_gpu_test(
            "gpu::shaders::tests::all_shaders_compose",
            false
        ));
        assert!(!is_gpu_test(
            "gpu::textures::mips::tests::halves_each_level",
            false
        ));
        assert!(!is_gpu_test("test_gpu::tests::adapter_present", false));
        assert!(!is_gpu_test("gpu_utils::tests::packs_rows", true));
        assert!(!is_gpu_test("physics::tests::gpu", true));
    }

    #[test]
    fn only_the_integration_binarys_gpu_module_is_a_mark() {
        assert!(is_integration(Path::new(
            "/t/debug/deps/integration-0a1b2c"
        )));
        assert!(!is_integration(Path::new(
            "/t/debug/deps/rusty_render-0a1b2c"
        )));
        assert!(!is_integration(Path::new("")));
    }

    #[test]
    fn nextest_config_uses_the_same_filter() {
        let config = include_str!("../../../../.config/nextest.toml");
        let line = format!("filter = '{NEXTEST_FILTER}'");
        assert!(
            config.lines().any(|l| l.trim() == line),
            "`.config/nextest.toml` must select the gpu test group with `{line}`, the \
             filter gpu::headless::gpu_rule::is_gpu_test mirrors"
        );
    }
}
