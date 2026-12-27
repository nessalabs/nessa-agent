use super::check_whole;
use crate::Error;
use image::{DynamicImage, ImageFormat, Rgb, RgbImage};
use std::io::Cursor;
#[cfg(target_os = "macos")]
use std::{fs, process::Command};

fn plain(width: u32, height: u32) -> Vec<u8> {
    let pixels = RgbImage::from_fn(width, height, |x, y| {
        Rgb([(x % 251) as u8, (y % 241) as u8, ((x + y) % 239) as u8])
    });
    let mut bytes = Cursor::new(Vec::new());
    DynamicImage::from(pixels)
        .write_to(&mut bytes, ImageFormat::Jpeg)
        .unwrap();
    bytes.into_inner()
}

fn scan_start(input: &[u8]) -> usize {
    input
        .windows(2)
        .position(|pair| pair == [0xff, 0xda])
        .expect("a baseline JPEG has a scan")
}

#[cfg(target_os = "macos")]
fn has_marker(input: &[u8], marker: u8) -> bool {
    let mut at = 2;
    while at + 4 <= input.len() && input[at] == 0xff {
        if input[at + 1] == marker {
            return true;
        }
        if input[at + 1] == 0xda {
            return false;
        }
        at += 2 + usize::from(u16::from_be_bytes([input[at + 2], input[at + 3]]));
    }
    false
}

#[test]
fn a_whole_jpeg_is_vouched_for() {
    let whole = plain(64, 48);
    assert_eq!(check_whole(&whole, 64, 48), Ok(()));
}

#[test]
fn a_jpeg_cut_short_inside_its_scan_is_refused_although_it_still_renders() {
    let whole = plain(400, 400);
    let cut = &whole[..whole.len() * 3 / 4];
    assert!(image::load_from_memory(cut).is_ok());
    assert_eq!(check_whole(cut, 400, 400), Err(Error::Undecodable));
}

#[test]
fn padding_and_a_comment_between_the_headers_are_not_damage() {
    let whole = plain(32, 32);
    let scan = scan_start(&whole);

    let mut padded = whole.clone();
    padded.splice(scan..scan, [0xff; 8]);
    assert_eq!(check_whole(&padded, 32, 32), Ok(()));

    let mut commented = whole.clone();
    let mut segment = vec![0xff, 0xfe, 0x00, 0x10];
    segment.extend(b"written by hand");
    commented.splice(scan..scan, segment);
    assert_eq!(check_whole(&commented, 32, 32), Ok(()));
}

#[cfg(target_os = "macos")]
fn adobe_cmyk(width: u32, height: u32) -> Vec<u8> {
    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("source.png");
    let target = directory.path().join("target.jpg");
    let pixels = RgbImage::from_fn(width, height, |x, y| {
        Rgb([(x * 4 % 256) as u8, (y * 4 % 256) as u8, 128])
    });
    DynamicImage::from(pixels)
        .save_with_format(&source, ImageFormat::Png)
        .unwrap();
    let converted = Command::new("/usr/bin/sips")
        .args([
            "--matchTo",
            "/System/Library/ColorSync/Profiles/Generic CMYK Profile.icc",
        ])
        .args(["-s", "format", "jpeg"])
        .arg(&source)
        .arg("--out")
        .arg(&target)
        .output()
        .unwrap();
    assert!(
        converted.status.success(),
        "{}",
        String::from_utf8_lossy(&converted.stderr)
    );
    fs::read(target).unwrap()
}

#[cfg(target_os = "macos")]
#[test]
fn an_adobe_cmyk_jpeg_with_restart_markers_is_vouched_for() {
    let cmyk = adobe_cmyk(64, 64);
    assert!(has_marker(&cmyk, 0xee), "no Adobe APP14 marker");
    assert!(has_marker(&cmyk, 0xe2), "no embedded ICC profile");
    assert!(has_marker(&cmyk, 0xdd), "no restart interval");
    assert!(has_marker(&cmyk, 0xe1), "no EXIF block");
    assert_eq!(check_whole(&cmyk, 64, 64), Ok(()));
}
