//! Each launch is a device of its own: what a driver puts in a second cache object of one device,
//! for a pipeline that device already built, is the driver's choice.

use super::*;

fn launch(folder: &Path) -> Option<(PipelineKeeper, crate::Renderer)> {
    let renderer = headless_or_skip(4, 4)?;
    let keeper = PipelineKeeper::open_in(&renderer.device, folder.to_path_buf());
    Some((keeper.expect("the feature"), renderer))
}

/// Lavapipe's cache is its header alone, whatever it built (Mesa 25.2).
fn holds_pipelines(renderer: &crate::Renderer) -> bool {
    renderer.device.adapter_info().device_type != wgpu::DeviceType::Cpu
}

#[test]
fn gpu_a_second_device_takes_the_first_ones_file_and_adds_only_what_is_new() {
    let folder = rusty_test_support::temp::dir().join("pipelines");
    let Some((keeper, first)) = launch(&folder) else {
        return;
    };
    let (file, empty) = (keeper.kept.file.clone(), size(&keeper));
    let hardware = holds_pipelines(&first);
    build(&first.device, "main");
    let one = size(&keeper);
    assert!(one > empty || !hardware, "not cached: {empty} then {one}");
    assert!(!file.exists(), "nothing is written as it is built");
    drop(keeper);
    let written = std::fs::read(&file).expect("the drop saved it");
    drop(first);

    let (keeper, second) = launch(&folder).expect("an adapter, as before");
    let taken = size(&keeper);
    assert!(taken > empty || !hardware, "not taken: {empty}, {taken}");
    build(&second.device, "main");
    assert_eq!(size(&keeper), taken, "found, not built again");
    std::fs::remove_file(&file).unwrap();
    drop(keeper);
    assert!(!file.exists(), "nothing new, nothing written");
    drop(second);

    std::fs::write(&file, written).unwrap();
    let (keeper, third) = launch(&folder).expect("an adapter, as before");
    let taken = size(&keeper);
    build(&third.device, "other");
    let two = size(&keeper);
    assert!(two > taken || !hardware, "not added: {taken} then {two}");
}

#[test]
fn gpu_a_torn_file_is_left_out_and_the_launch_that_found_it_writes_a_whole_one() {
    let folder = rusty_test_support::temp::dir().join("pipelines");
    let Some((keeper, first)) = launch(&folder) else {
        return;
    };
    let (file, maker) = (keeper.kept.file.clone(), keeper.kept.maker);
    let empty = size(&keeper);
    drop((keeper, first));

    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(&file, b"RUSTYPC1 torn").unwrap();
    let (keeper, second) = launch(&folder).expect("an adapter, as before");
    let hardware = holds_pipelines(&second);
    assert_eq!(size(&keeper), empty, "the torn file is left out");
    build(&second.device, "main");
    drop(keeper);
    let mended = file::read(&file, maker, file::MAX_BYTES).map(|d| d.len());
    assert!(
        mended.is_some_and(|len| len > empty || !hardware),
        "the file holds {mended:?} bytes of the driver's (None: refused), an empty cache {empty}"
    );
}
