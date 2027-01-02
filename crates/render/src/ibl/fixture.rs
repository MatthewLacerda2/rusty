use rusty_ibl::ktx2_encode::flat_cube;

pub(crate) fn cube_file(name: &str, size: u32, value: u8) -> String {
    let path = rusty_test_support::temp::dir().join(name);
    rusty_core::fs::written::write(&path, &flat_cube(size, value)).unwrap();
    path.to_string_lossy().into_owned()
}
