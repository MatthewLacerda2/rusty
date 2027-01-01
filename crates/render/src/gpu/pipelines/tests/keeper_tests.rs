use crate::test_gpu::headless_or_skip;
use crate::Renderer;

#[test]
fn gpu_a_renderers_own_pipelines_go_into_the_cache_of_the_folder_it_moved_to() {
    let dir = rusty_test_support::temp::dir();
    let Some(mut renderer) = headless_or_skip(4, 4) else {
        return;
    };
    let build_two = |r: &Renderer| {
        let before = r.pipeline_keeper.as_ref().unwrap().built();
        let drawn = r.lazy_pipelines(true);
        drawn.iter().find(|p| !p.is_built()).unwrap().get();
        let computed = r.lazy_computes();
        computed.iter().find(|p| !p.is_built()).unwrap().get();
        r.pipeline_keeper.as_ref().unwrap().built() - before
    };
    let files = |folder: &str| std::fs::read_dir(dir.join(folder)).map_or(0, |d| d.count());
    renderer.keep_pipelines_in(Some(dir.join("picker")));
    assert_eq!(build_two(&renderer), 2);
    renderer.keep_pipelines_in(Some(dir.join("project")));
    assert_eq!((files("picker"), files("project")), (1, 0), "moving saves");
    assert_eq!(build_two(&renderer), 2);
    drop(renderer);
    assert_eq!((files("picker"), files("project")), (1, 1));
}
