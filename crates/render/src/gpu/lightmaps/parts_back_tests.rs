use super::super::Lightmaps;
use crate::readback::read_mip_bytes;
use crate::test_gpu::headless_or_skip;

fn page(name: &str, edge: u32, shade: u8) -> String {
    let dir = rusty_test_support::temp::dir().join("rusty_parts_back");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    let texel = |x: u32, y: u32| image::Rgba([shade, (x * 40) as u8, (y * 40) as u8, 255]);
    image::RgbaImage::from_fn(edge, edge, texel)
        .save(&path)
        .unwrap();
    path.to_string_lossy().into_owned()
}

fn corner(r: &crate::Renderer, maps: &Lightmaps, edge: u32) -> Vec<u8> {
    let texture = &maps.current.as_ref().unwrap().texture;
    read_mip_bytes(&r.device, &r.queue, (texture, 0, 0), (edge, edge), 8)
}

#[test]
fn gpu_the_scene_left_after_an_unload_is_never_read_again_in_a_window() {
    let Some(r) = headless_or_skip(4, 4) else {
        return;
    };
    let (device, writes) = (&r.device, (&r.queue, &r.staging));
    let (a, b) = (vec![page("wa.png", 4, 10)], vec![page("wb.png", 4, 20)]);
    let none: &[String] = &[];
    let mut maps = Lightmaps::new(device, true);
    maps.bind(device, writes, &b, none, none);
    let b_alone = corner(&r, &maps, 4);
    maps.bind_parts(device, writes, &[[&a, none, none], [&b, none, none]]);
    maps.read_in_line(false);
    maps.bind_parts(device, writes, &[[&b, none, none]]);
    assert!(maps.resident(), "b drawn at once, from the bound array");
    assert_eq!(corner(&r, &maps, 4), b_alone, "b's page at layer 0");
    assert_eq!(maps.page(0).map(|p| p.scale), Some(1.0));
    assert!(maps.page(1).is_none(), "a's page gone");
    assert!(maps.cached_lists().is_empty(), "no read started");
}

#[test]
fn gpu_a_direction_list_short_of_its_colour_pages_stays_out_beside_another_scene() {
    let Some(r) = headless_or_skip(4, 4) else {
        return;
    };
    let (device, writes) = (&r.device, (&r.queue, &r.staging));
    let colour = vec![page("sa0.png", 2, 30), page("sa1.png", 2, 40)];
    let directions = vec![page("sa_dir.png", 2, 128)];
    let b = vec![page("sb.png", 2, 50)];
    let none: &[String] = &[];
    let mut maps = Lightmaps::new(device, true);
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    maps.bind_parts(
        device,
        writes,
        &[[&colour, &directions, none], [&b, none, none]],
    );
    let error = pollster::block_on(scope.pop());
    assert!(error.is_none(), "no copy past the source: {error:?}");
    let pages: Vec<_> = (0..3).map(|p| maps.page(p)).collect();
    assert!(pages.iter().all(|p| p.is_some()), "every colour page bound");
    assert!(
        pages.iter().all(|p| !p.unwrap().directional),
        "the short direction list left out, as one scene alone leaves it"
    );
}
