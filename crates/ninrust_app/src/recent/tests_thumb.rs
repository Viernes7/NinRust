use ninrust_core::FrameBuffer;

use super::*;
use crate::storage::paths::AppPaths;

fn temp_paths(name: &str) -> AppPaths {
    let root = std::env::temp_dir()
        .join("ninrust-tests")
        .join(format!("thumb-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    AppPaths::with_root(root)
}

#[test]
fn roundtrip_256x240_to_128x120() {
    let paths = temp_paths("roundtrip");
    let mut fb = FrameBuffer::new(256, 240);
    fb.fill([10, 20, 30, 255]);
    fb.set_pixel(0, 0, [100, 100, 100, 255]);
    save_thumb(&paths, 0xABCD, &fb).unwrap();
    assert!(thumb_path(&paths, 0xABCD).ends_with("0000abcd.thumb"));
    let img = load_thumb(&paths, 0xABCD).unwrap();
    assert_eq!((img.w, img.h), (128, 120));
    assert_eq!(img.rgba.len(), 128 * 120 * 4);
    assert_eq!(&img.rgba[4..8], &[10, 20, 30, 255]);
    assert_eq!(img.rgba[0], (100 + 10 * 3) / 4);
    let _ = std::fs::remove_dir_all(paths.root());
}

#[test]
fn small_frame_is_kept() {
    let paths = temp_paths("small");
    save_thumb(&paths, 1, &FrameBuffer::new(100, 50)).unwrap();
    let img = load_thumb(&paths, 1).unwrap();
    assert_eq!((img.w, img.h), (100, 50));
    let _ = std::fs::remove_dir_all(paths.root());
}

#[test]
fn truncated_missing_and_huge_files_give_none() {
    let paths = temp_paths("bad");
    assert!(load_thumb(&paths, 5).is_none());
    save_thumb(&paths, 5, &FrameBuffer::new(64, 64)).unwrap();
    let file = thumb_path(&paths, 5);
    let data = std::fs::read(&file).unwrap();
    std::fs::write(&file, &data[..data.len() - 7]).unwrap();
    assert!(load_thumb(&paths, 5).is_none());
    std::fs::write(&file, vec![1u8; 2 * 1024 * 1024]).unwrap();
    assert!(load_thumb(&paths, 5).is_none());
    std::fs::write(&file, [2u8, 1, 0, 1, 0, 0, 0, 0, 0]).unwrap();
    assert!(load_thumb(&paths, 5).is_none());
    let _ = std::fs::remove_dir_all(paths.root());
}
