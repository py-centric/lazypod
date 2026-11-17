use super::*;

#[test]
fn formats_bytes_human_readably() {
    assert_eq!(format_bytes(512), "512B");
    assert_eq!(format_bytes(2048), "2.0KiB");
    assert_eq!(format_bytes(5 * 1024 * 1024), "5.0MiB");
    assert_eq!(format_bytes(3 * 1024 * 1024 * 1024), "3.0GiB");
}
