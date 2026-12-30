use super::load::Loaded;
use super::upload::{fits, MAX_ARRAY_BYTES};
use super::{finish, Lightmaps};
use crate::test_gpu::headless_or_skip;
use rusty_lighting::lightmap::MAX_PAGES;
use rusty_scene::lighting::settings::MAX_PAGE;

#[test]
fn the_page_cap_is_the_bake_s_on_a_gpu_with_more_layers_too() {
    let default = wgpu::Limits::default();
    let more = wgpu::Limits {
        max_texture_array_layers: 2048,
        ..default.clone()
    };
    for limits in [default, more] {
        assert_eq!(fits(&limits, MAX_PAGE, MAX_PAGES, 0), Ok(()));
        let over = fits(&limits, MAX_PAGE, MAX_PAGES + 1, 0).unwrap_err();
        assert!(over.contains("the 256 layers"), "{over}");
    }
}

#[test]
fn gpu_two_scenes_past_the_page_cap_together_bind_no_lightmap() {
    let Some(r) = headless_or_skip(4, 4) else {
        return;
    };
    let (device, writes) = (&r.device, (&r.queue, &r.staging));
    let dir = rusty_test_support::temp::dir().join("rusty_page_cap");
    std::fs::create_dir_all(&dir).unwrap();
    let pages = |name: &str, count| {
        let path = dir.join(name);
        image::RgbaImage::new(1, 1).save(&path).unwrap();
        vec![path.to_string_lossy().into_owned(); count]
    };
    let (a, b) = (pages("a.png", 200), pages("b.png", 200));
    let rest = pages("c.png", MAX_PAGES - a.len());
    let mut maps = Lightmaps::new(device, true);
    maps.bind_parts(device, writes, &[[&a, &[], &[]], [&rest, &[], &[]]]);
    let last = MAX_PAGES as u32 - 1;
    assert!(maps.page(last).is_some(), "a full array binds");
    maps.bind_parts(device, writes, &[[&a, &[], &[]], [&b, &[], &[]]]);
    assert!(maps.page(0).is_none(), "400 pages bind none");
}

#[test]
fn fits_refuses_more_layers_or_a_larger_edge_than_the_limits() {
    let small = wgpu::Limits {
        max_texture_array_layers: 4,
        max_texture_dimension_2d: 64,
        ..wgpu::Limits::default()
    };
    assert_eq!(fits(&small, 64, 4, 0), Ok(()));
    let layers = fits(&small, 64, 5, 0).unwrap_err();
    assert!(
        layers.contains("5 pages") && layers.contains("the 4 layers"),
        "{layers}"
    );
    let edge = fits(&small, 128, 1, 0).unwrap_err();
    assert!(edge.contains("128²") && edge.contains("64²"), "{edge}");
}

#[test]
fn fits_refuses_an_array_past_the_byte_budget() {
    let limits = wgpu::Limits::default();
    assert_eq!(fits(&limits, 1024, 8, MAX_ARRAY_BYTES), Ok(()));
    let err = fits(&limits, 1024, 8, MAX_ARRAY_BYTES + 1).unwrap_err();
    assert!(err.contains("1024 MiB") && err.contains("8 pages"), "{err}");
}

#[test]
fn gpu_too_many_pages_leave_the_scene_unlit_instead_of_panicking() {
    let Some(renderer) = headless_or_skip(4, 4) else {
        return;
    };
    let (device, writes) = (&renderer.device, (&renderer.queue, &renderer.staging));
    let loaded = Loaded {
        format: wgpu::TextureFormat::Rgba8Unorm,
        edge: 1,
        layers: vec![vec![vec![0; 4]]; MAX_PAGES + 1],
    };
    let list = vec!["too_many.ktx2".to_string()];
    assert!(finish(device, writes, &list, Ok(loaded)).is_none());
}
