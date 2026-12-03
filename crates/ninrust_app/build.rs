//! Build script: embeds `assets/ninrust.ico` into the Windows executable by
//! writing a hand-made Win32 `.res` file and passing it to the MSVC linker.

use std::env;
use std::fs;
use std::path::PathBuf;

const RT_ICON: u16 = 3;
const RT_GROUP_ICON: u16 = 14;
const FLAGS_ICON: u16 = 0x1010;
const FLAGS_GROUP: u16 = 0x1030;
const LANG_EN_US: u16 = 0x0409;

/// One image entry of an `.ico` file.
struct IconImage {
    width: u8,
    height: u8,
    color_count: u8,
    planes: u16,
    bit_count: u16,
    data: Vec<u8>,
}

fn u16_at(bytes: &[u8], at: usize) -> u16 {
    match bytes.get(at..at + 2) {
        Some(s) => u16::from_le_bytes([s[0], s[1]]),
        None => panic!("ninrust.ico is truncated (u16 at offset {at})"),
    }
}

fn u32_at(bytes: &[u8], at: usize) -> u32 {
    match bytes.get(at..at + 4) {
        Some(s) => u32::from_le_bytes([s[0], s[1], s[2], s[3]]),
        None => panic!("ninrust.ico is truncated (u32 at offset {at})"),
    }
}

fn parse_ico(bytes: &[u8]) -> Vec<IconImage> {
    if u16_at(bytes, 0) != 0 || u16_at(bytes, 2) != 1 {
        panic!("assets/ninrust.ico is not a valid ICO file (bad header)");
    }
    let count = usize::from(u16_at(bytes, 4));
    if count == 0 {
        panic!("assets/ninrust.ico contains no images");
    }
    let mut images = Vec::with_capacity(count);
    for i in 0..count {
        let e = 6 + i * 16;
        let size = u32_at(bytes, e + 8) as usize;
        let offset = u32_at(bytes, e + 12) as usize;
        let data = match offset
            .checked_add(size)
            .and_then(|end| bytes.get(offset..end))
        {
            Some(d) => d.to_vec(),
            None => panic!("assets/ninrust.ico image {i} points outside the file"),
        };
        images.push(IconImage {
            width: bytes[e],
            height: bytes[e + 1],
            color_count: bytes[e + 2],
            planes: u16_at(bytes, e + 4),
            bit_count: u16_at(bytes, e + 6),
            data,
        });
    }
    images
}

/// Appends one `.res` entry with ordinal type and name, padded to 4 bytes.
fn push_resource(out: &mut Vec<u8>, kind: u16, id: u16, flags: u16, data: &[u8]) {
    let size = u32::try_from(data.len()).expect("icon resource larger than 4 GiB");
    out.extend_from_slice(&size.to_le_bytes());
    out.extend_from_slice(&32u32.to_le_bytes());
    out.extend_from_slice(&[0xFF, 0xFF]);
    out.extend_from_slice(&kind.to_le_bytes());
    out.extend_from_slice(&[0xFF, 0xFF]);
    out.extend_from_slice(&id.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes()); // DataVersion
    out.extend_from_slice(&flags.to_le_bytes());
    out.extend_from_slice(&LANG_EN_US.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes()); // Version
    out.extend_from_slice(&0u32.to_le_bytes()); // Characteristics
    out.extend_from_slice(data);
    while out.len() % 4 != 0 {
        out.push(0);
    }
}

fn build_res(images: &[IconImage]) -> Vec<u8> {
    let mut out = Vec::new();
    // Empty leading entry required by the .res format (32 bytes).
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&32u32.to_le_bytes());
    out.extend_from_slice(&[0xFF, 0xFF, 0, 0, 0xFF, 0xFF, 0, 0]);
    out.extend_from_slice(&[0u8; 16]);

    let mut group = Vec::new();
    group.extend_from_slice(&0u16.to_le_bytes());
    group.extend_from_slice(&1u16.to_le_bytes());
    let count = u16::try_from(images.len()).expect("too many icon images");
    group.extend_from_slice(&count.to_le_bytes());
    for (i, img) in images.iter().enumerate() {
        let id = u16::try_from(i + 1).expect("too many icon images");
        push_resource(&mut out, RT_ICON, id, FLAGS_ICON, &img.data);
        group.extend_from_slice(&[img.width, img.height, img.color_count, 0]);
        group.extend_from_slice(&img.planes.to_le_bytes());
        group.extend_from_slice(&img.bit_count.to_le_bytes());
        let len = u32::try_from(img.data.len()).expect("icon image too large");
        group.extend_from_slice(&len.to_le_bytes());
        group.extend_from_slice(&id.to_le_bytes());
    }
    push_resource(&mut out, RT_GROUP_ICON, 1, FLAGS_GROUP, &group);
    out
}

fn main() {
    println!("cargo:rerun-if-changed=assets/ninrust.ico");
    println!("cargo:rerun-if-changed=build.rs");
    let os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if os != "windows" || target_env != "msvc" {
        return;
    }
    let manifest = env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR is not set");
    let ico_path = PathBuf::from(manifest).join("assets").join("ninrust.ico");
    let bytes =
        fs::read(&ico_path).unwrap_or_else(|e| panic!("cannot read {}: {e}", ico_path.display()));
    let res = build_res(&parse_ico(&bytes));
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR is not set"));
    let res_path = out_dir.join("ninrust_icon.res");
    fs::write(&res_path, res)
        .unwrap_or_else(|e| panic!("cannot write {}: {e}", res_path.display()));
    println!("cargo:rustc-link-arg-bin=ninrust={}", res_path.display());
}
