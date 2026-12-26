use super::*;
use crate::test_gpu::headless_or_skip;

const SOURCE: &str = "@group(0) @binding(0) var<storage, read_write> v: array<f32>;
@compute @workgroup_size(1) fn main() { v[0] = sin(v[1]) * 3.0; }
@compute @workgroup_size(1) fn other() { v[0] = v[2] / v[1] + 5.0; }";

fn build(device: &wgpu::Device, entry: &str) {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: None,
        source: wgpu::ShaderSource::Wgsl(SOURCE.into()),
    });
    device.cached_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: None,
        layout: None,
        module: &module,
        entry_point: Some(entry),
        compilation_options: Default::default(),
        cache: None,
    });
}

fn size(keeper: &PipelineKeeper) -> usize {
    keeper
        .kept
        .cache
        .get_data()
        .expect("the cache's data")
        .len()
}

#[test]
fn gpu_a_second_device_takes_the_first_ones_file_and_adds_only_what_is_new() {
    let folder = rusty_test_support::temp::dir().join("pipelines");
    let Some(first) = headless_or_skip(4, 4) else {
        return;
    };
    let keeper = PipelineKeeper::open_in(&first.device, folder.clone()).expect("the feature");
    let (file, empty) = (keeper.kept.file.clone(), size(&keeper));
    build(&first.device, "main");
    let one = size(&keeper);
    // Lavapipe's cache is its header alone, whatever it built (Mesa 25.2).
    let hardware = first.device.adapter_info().device_type != wgpu::DeviceType::Cpu;
    assert!(one > empty || !hardware, "the pipeline went into the cache");
    assert!(!file.exists(), "nothing is written as it is built");
    drop(keeper);
    let written = std::fs::read(&file).expect("the drop saved it");
    drop(first);

    let second = headless_or_skip(4, 4).expect("an adapter, as before");
    let keeper = PipelineKeeper::open_in(&second.device, folder.clone()).unwrap();
    let taken = size(&keeper);
    assert!(taken > empty || !hardware, "the driver took the file");
    build(&second.device, "main");
    assert_eq!(size(&keeper), taken, "found, not built again");
    std::fs::remove_file(&file).unwrap();
    drop(keeper);
    assert!(!file.exists(), "nothing new, nothing written");

    std::fs::write(&file, written).unwrap();
    let keeper = PipelineKeeper::open_in(&second.device, folder.clone()).unwrap();
    build(&second.device, "other");
    assert!(size(&keeper) > taken || !hardware, "a new one is added");
    drop(keeper);
    std::fs::write(&file, b"RUSTYPC1 torn").unwrap();
    let keeper = PipelineKeeper::open_in(&second.device, folder).unwrap();
    assert_eq!(size(&keeper), empty, "a torn file is left out");
    build(&second.device, "main");
    drop(keeper);
    let mended = file::read(
        &file,
        file::maker(&second.device.adapter_info()),
        file::MAX_BYTES,
    );
    assert!(mended.is_some_and(|d| d.len() >= one), "and replaced");
}

#[test]
fn gpu_a_pause_in_the_builds_saves_them_off_the_frame() {
    let folder = rusty_test_support::temp::dir().join("pipelines");
    let Some(renderer) = headless_or_skip(4, 4) else {
        return;
    };
    let mut keeper = PipelineKeeper::open_in(&renderer.device, folder).expect("the feature");
    keeper.frame();
    assert!(
        keeper.quiet_since.is_none(),
        "nothing built, nothing to save"
    );
    build(&renderer.device, "main");
    keeper.frame();
    keeper.frame();
    assert!(keeper.writer.is_none(), "the builds may go on");
    keeper.quiet_since = Instant::now().checked_sub(QUIET);
    keeper.frame();
    assert!(keeper.writer.is_some(), "a frame after the pause asks");
    let give_up = Instant::now() + Duration::from_secs(60);
    while !keeper.kept.file.exists() {
        assert!(Instant::now() < give_up, "the writer never saved");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn gpu_an_adapter_without_the_feature_builds_as_before() {
    let folder = rusty_test_support::temp::dir().join("pipelines");
    let _permit = crate::setup::budget::acquire_headless();
    let wanted = wgpu::Features::empty();
    let Some((device, _queue)) = pollster::block_on(crate::setup::headless::device_with(wanted))
    else {
        return;
    };
    assert!(PipelineKeeper::open_in(&device, folder.clone()).is_none());
    build(&device, "main");
    assert!(!folder.exists());
}

#[test]
fn gpu_a_renderers_own_pipelines_go_into_the_cache_of_the_folder_it_moved_to() {
    let dir = rusty_test_support::temp::dir();
    let Some(mut renderer) = headless_or_skip(4, 4) else {
        return;
    };
    let build_two = |r: &crate::Renderer| {
        let before = r.pipeline_keeper.as_ref().unwrap().kept.built.load(Relaxed);
        let drawn = r.lazy_pipelines(true);
        drawn.iter().find(|p| !p.is_built()).unwrap().get();
        let computed = r.lazy_computes();
        computed.iter().find(|p| !p.is_built()).unwrap().get();
        r.pipeline_keeper.as_ref().unwrap().kept.built.load(Relaxed) - before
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

#[test]
fn the_variable_names_another_folder_or_none() {
    let project = || Some(PathBuf::from("/p"));
    assert_eq!(folder_or_env(project(), None), project());
    assert_eq!(
        folder_or_env(project(), Some("/x".into())),
        Some("/x".into())
    );
    assert_eq!(folder_or_env(None, Some("/x".into())), Some("/x".into()));
    assert_eq!(folder_or_env(project(), Some("".into())), None);
}
