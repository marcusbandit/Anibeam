//! Posters at the width a client draws them (#1919). A phone shows a poster a few hundred
//! pixels wide, and the cached cover can be four times that. Asked with `?w=`, the host
//! scales it down once, keeps the result beside its cache and answers that from then on.
//! JPEG, which every client decodes and this host encodes without a native library; a
//! poster already that narrow, or one that would come out no smaller, goes as it is.

use std::path::{Path, PathBuf};

/// The only widths a poster is scaled to: an asked width is rounded up to one of these, so a
/// few files serve every client and nobody can make the host encode many copies of each.
/// Wider than the last, the poster goes as it is.
const WIDTHS: [u32; 5] = [120, 240, 360, 480, 720];
/// The JPEG quality a scaled poster is written at.
const QUALITY: u8 = 82;
/// More scaled posters than this and the oldest half go.
const KEPT_MAX: usize = 6000;

/// The width a `w` query value asks for, rounded up to one of [`WIDTHS`]; None for none, or
/// wider than them all.
pub fn width(asked: &str) -> Option<u32> {
    let w: u32 = asked.parse().ok()?;
    (w > 0).then_some(())?;
    WIDTHS.into_iter().find(|step| *step >= w)
}

/// Where the scaled copies are kept.
pub fn dir(cache: &Path) -> PathBuf {
    cache.join("host-posters")
}

/// The poster at `source`, whose tag is `tag`, scaled to `width`: its bytes, as JPEG. None
/// when the poster goes as it is: already that narrow, smaller as it is, or not an image
/// this host reads. Blocking: decoding and encoding take a few milliseconds each.
pub fn scaled(cache: &Path, source: &Path, tag: &str, width: u32) -> Option<Vec<u8>> {
    // The tag is ten hex digits the host made; nothing else names a file here.
    if tag.is_empty() || !tag.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let dir = dir(cache);
    let kept = dir.join(format!("{tag}-{width}.jpg"));
    let as_is = dir.join(format!("{tag}-{width}.as-is"));
    if let Ok(bytes) = std::fs::read(&kept) {
        return Some(bytes);
    }
    if as_is.exists() {
        return None;
    }
    let original = std::fs::read(source).ok()?;
    let out = scale(&original, width);
    let _ = std::fs::create_dir_all(&dir);
    match &out {
        Some(bytes) => {
            let _ = anibeam_foundation::atomic_file::write(&kept, bytes);
        }
        // Remembered, so the next ask does not decode it again.
        None => {
            let _ = std::fs::write(&as_is, b"");
        }
    }
    trim(&dir);
    out
}

/// The image scaled to `width` as JPEG, when that is narrower and smaller than it was.
fn scale(original: &[u8], width: u32) -> Option<Vec<u8>> {
    let image = image::load_from_memory(original).ok()?;
    if image.width() <= width {
        return None;
    }
    let height = (u64::from(image.height()) * u64::from(width) / u64::from(image.width())).max(1);
    let small = image.resize_exact(
        width,
        u32::try_from(height).ok()?,
        image::imageops::FilterType::CatmullRom,
    );
    let mut out = Vec::new();
    let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, QUALITY);
    small.to_rgb8().write_with_encoder(encoder).ok()?;
    (out.len() < original.len()).then_some(out)
}

/// Keeps the folder from growing without end: past the most, the older half goes.
fn trim(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut files: Vec<(std::time::SystemTime, PathBuf)> = entries
        .flatten()
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    if files.len() <= KEPT_MAX {
        return;
    }
    files.sort();
    for (_, path) in files.iter().take(files.len() / 2) {
        let _ = std::fs::remove_file(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jpeg(w: u32, h: u32) -> Vec<u8> {
        let image = image::RgbImage::from_fn(w, h, |x, y| {
            image::Rgb([
                (x * 7 % 255) as u8,
                (y * 5 % 255) as u8,
                ((x ^ y) % 255) as u8,
            ])
        });
        let mut out = Vec::new();
        let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 95);
        image::DynamicImage::ImageRgb8(image)
            .write_with_encoder(encoder)
            .unwrap();
        out
    }

    #[test]
    fn a_width_is_rounded_up_to_one_of_a_few() {
        assert_eq!(width("300"), Some(360));
        assert_eq!(width("360"), Some(360));
        assert_eq!(width("1"), Some(120));
        assert_eq!(width("721"), None, "as it is");
        assert_eq!(width("0"), None);
        assert_eq!(width("wide"), None);
    }

    #[test]
    fn a_wide_poster_is_scaled_once_and_a_narrow_one_goes_as_it_is() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("cover.jpg");
        let big = jpeg(920, 1300);
        std::fs::write(&source, &big).unwrap();
        let small = scaled(dir.path(), &source, "0a1b2c3d4e", 360).unwrap();
        let read = image::load_from_memory(&small).unwrap();
        assert_eq!((read.width(), read.height()), (360, 508));
        assert!(
            small.len() < big.len() / 4,
            "{} of {}",
            small.len(),
            big.len()
        );
        // The second ask reads the kept copy, even with the source gone.
        std::fs::remove_file(&source).unwrap();
        assert_eq!(scaled(dir.path(), &source, "0a1b2c3d4e", 360), Some(small));

        let narrow = dir.path().join("narrow.jpg");
        std::fs::write(&narrow, jpeg(200, 280)).unwrap();
        assert_eq!(scaled(dir.path(), &narrow, "ffff000011", 360), None);
        assert_eq!(scaled(dir.path(), &narrow, "../escape", 360), None);
    }
}
