use super::*;

const MAKER: u64 = 7;
const DATA: &[u8] = b"what the driver gave";

fn info(driver: &str) -> wgpu::AdapterInfo {
    let mut info = wgpu::AdapterInfo::new(wgpu::DeviceType::Cpu, wgpu::Backend::Vulkan);
    (info.vendor, info.device) = (1, 2);
    info.driver_info = driver.into();
    info
}

#[test]
fn what_is_written_reads_back_for_its_maker_alone() {
    let path = rusty_test_support::temp::dir().join("new/folder/a.bin");
    assert_eq!(read(&path, MAKER, MAX_BYTES), None, "missing");
    write(&path, MAKER, DATA).unwrap();
    assert_eq!(read(&path, MAKER, MAX_BYTES).as_deref(), Some(DATA));
    assert_eq!(read(&path, MAKER + 1, MAX_BYTES), None);
}

#[test]
fn a_file_cut_anywhere_or_with_any_byte_changed_is_ignored() {
    let path = rusty_test_support::temp::dir().join("a.bin");
    write(&path, MAKER, DATA).unwrap();
    let whole = std::fs::read(&path).unwrap();
    let ignored = |bytes: &[u8], what: &str| {
        std::fs::write(&path, bytes).unwrap();
        assert_eq!(read(&path, MAKER, MAX_BYTES), None, "{what}");
    };
    for i in 0..whole.len() {
        ignored(&whole[..i], &format!("cut at {i}"));
        let mut changed = whole.clone();
        changed[i] ^= 1;
        ignored(&changed, &format!("byte {i} changed"));
    }
    ignored(&[&whole[..], b"x"].concat(), "longer");
}

#[test]
fn a_file_past_the_bound_is_started_afresh() {
    let path = rusty_test_support::temp::dir().join("a.bin");
    write(&path, MAKER, DATA).unwrap();
    let size = std::fs::metadata(&path).unwrap().len();
    assert!(read(&path, MAKER, size).is_some());
    assert_eq!(read(&path, MAKER, size - 1), None);
}

#[test]
fn a_new_driver_another_adapter_and_another_machine_are_other_makers() {
    let made = maker_on(b"here", &info("1.0"));
    assert_eq!(made, maker_on(b"here", &info("1.0")));
    assert_ne!(made, maker_on(b"here", &info("1.1")));
    assert_ne!(made, maker_on(b"there", &info("1.0")));
    let mut other = info("1.0");
    other.device = 3;
    assert_ne!(made, maker_on(b"here", &other));
}
