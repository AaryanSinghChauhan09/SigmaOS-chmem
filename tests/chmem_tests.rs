// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests for the SigmaOS-chmem engine — pure-function coverage only;
//! sysfs-touching paths are covered by differential testing against
//! the util-linux oracle.

use sigmaos_chmem as cm;

fn desc() -> cm::ChmemDesc {
    cm::ChmemDesc {
        dirs: Vec::new(),
        block_size: 0x800_0000, // 128 MiB
        start: 0,
        end: 0,
        size: 0,
        use_blocks: false,
        is_size: false,
        verbose: false,
        have_zones: false,
    }
}

#[test]
fn parse_size_suffixes() {
    assert_eq!(cm::parse_size(b"1K").unwrap(), 1024);
    assert_eq!(cm::parse_size(b"1KB").unwrap(), 1000);
    assert_eq!(cm::parse_size(b"1KiB").unwrap(), 1024);
    assert_eq!(cm::parse_size(b"1M").unwrap(), 1024 * 1024);
    assert_eq!(cm::parse_size(b"1MB").unwrap(), 1000 * 1000);
    assert_eq!(cm::parse_size(b"2G").unwrap(), 2 * 1024 * 1024 * 1024);
    assert_eq!(cm::parse_size(b"0x100").unwrap(), 256);
    assert_eq!(cm::parse_size(b"010").unwrap(), 8); // octal
    assert_eq!(cm::parse_size(b"1.5K").unwrap(), 1536);
    assert_eq!(cm::parse_size(b"1.5KiB").unwrap(), 1536);
    assert!(cm::parse_size(b"").is_err());
    assert!(cm::parse_size(b"bogus").is_err());
}

#[test]
fn strv_split_skips_empty_words() {
    assert_eq!(
        cm::strv_split(b"a-b-c"),
        vec![b"a".to_vec(), b"b".to_vec(), b"c".to_vec()]
    );
    assert_eq!(cm::strv_split(b"a--b"), vec![b"a".to_vec(), b"b".to_vec()]);
    assert_eq!(cm::strv_split(b"-"), Vec::<Vec<u8>>::new());
    assert_eq!(cm::strv_split(b""), Vec::<Vec<u8>>::new());
    assert_eq!(cm::strv_split(b"a-"), vec![b"a".to_vec()]);
    assert_eq!(
        cm::strv_split(b"0x10-0x20"),
        vec![b"0x10".to_vec(), b"0x20".to_vec()]
    );
}

#[test]
fn zone_names() {
    assert_eq!(cm::zone_name_to_id(b"DMA"), 0);
    assert_eq!(cm::zone_name_to_id(b"dma32"), 1);
    assert_eq!(cm::zone_name_to_id(b"Normal"), 2);
    assert_eq!(cm::zone_name_to_id(b"Highmem"), 3);
    assert_eq!(cm::zone_name_to_id(b"Movable"), 4);
    assert_eq!(cm::zone_name_to_id(b"Device"), 5);
    assert_eq!(cm::zone_name_to_id(b"bogus"), -1);
}

#[test]
fn idx_to_str_format() {
    assert_eq!(
        cm::idxtostr(0, 0x800_0000),
        "Memory Block 0 (0x0000000000000000-0x0000000007ffffff)"
    );
    assert_eq!(
        cm::idxtostr(149, 0x800_0000),
        "Memory Block 149 (0x00000004a8000000-0x00000004afffffff)"
    );
}

#[test]
fn human_size_format() {
    assert_eq!(cm::size_to_human_1letter(0), "0B");
    assert_eq!(cm::size_to_human_1letter(512), "512B");
    assert_eq!(cm::size_to_human_1letter(1024), "1K");
    assert_eq!(cm::size_to_human_1letter(1536), "1.5K");
    assert_eq!(cm::size_to_human_1letter(1024 * 1024), "1M");
    assert_eq!(cm::size_to_human_1letter(0x800_0000), "128M");
    assert_eq!(cm::size_to_human_1letter(1024 * 1024 * 1024), "1G");
}

#[test]
fn ascii_compare_helpers() {
    assert_eq!(cm::strcasecmp_c(b"DMA", b"dma"), 0);
    assert_eq!(cm::strncasecmp_c(b"DMA32x", b"dma32", 5), 0);
    assert!(cm::strncmp6_c("online_movable", b"online"));
    assert!(!cm::strncmp6_c("offline_x", b"online"));
    assert!(cm::strcasestr_c(b"foo DMA32 bar", b"dma32"));
    assert!(!cm::strcasestr_c(b"foo", b"dma"));
}

#[test]
fn digit_string() {
    assert!(cm::isdigit_string(b"123"));
    assert!(!cm::isdigit_string(b"12a"));
    // C loop semantics: `while (*s && isdigit(*s)) s++; return !*s;`
    // — empty string is vacuously all-digits.
    assert!(cm::isdigit_string(b""));
}

#[test]
fn parse_parameter_size_form() {
    let mut d = desc();
    cm::parse_parameter(&mut d, b"1G");
    assert!(d.is_size);
    assert_eq!(d.size, 8); // 1 GiB / 128 MiB
}

#[test]
fn parse_parameter_bare_number_is_mebibytes() {
    let mut d = desc();
    cm::parse_parameter(&mut d, b"128");
    assert!(d.is_size);
    assert_eq!(d.size, 1); // 128 MiB / 128 MiB
}

#[test]
fn parse_parameter_range_form() {
    let mut d = desc();
    cm::parse_parameter(&mut d, b"0x0-0x7ffffff");
    assert!(!d.is_size);
    assert_eq!(d.start, 0);
    assert_eq!(d.end, 0); // 0x7ffffff / 128MiB = 0
}

#[test]
fn parse_parameter_blocks_form() {
    let mut d = desc();
    d.use_blocks = true;
    cm::parse_parameter(&mut d, b"5");
    assert_eq!(d.start, 5);
    assert_eq!(d.end, 5);
}

#[test]
fn parse_parameter_blocks_range() {
    let mut d = desc();
    d.use_blocks = true;
    cm::parse_parameter(&mut d, b"1-3");
    assert_eq!(d.start, 1);
    assert_eq!(d.end, 3);
}

#[test]
fn read_leaf_real_sysfs() {
    // Real sysfs: /sys/devices/system/memory/memory0/state exists on
    // kernels with CONFIG_MEMORY_HOTPLUG; skip gracefully otherwise.
    let path = "/sys/devices/system/memory/memory0/state";
    if !std::path::Path::new(path).exists() {
        return;
    }
    let (n, buf) = cm::read_leaf("memory0", "state").unwrap();
    assert!(n > 0);
    let s = String::from_utf8_lossy(&buf);
    assert!(s == "online\n" || s == "offline\n" || s.starts_with("online"));
}
