//! mpv's own folder: the fonts libass falls back to, and the fontconfig setup that names
//! them, both of which mpv finds there by itself (`fonts.conf`, `subfont.ttf`).
//!
//! Android ships no fontconfig configuration, so libmpv's fontconfig runs bare: it finds the
//! system fonts, but nothing says which one a subtitle falls back to, and it keeps no cache,
//! so every start scans the fonts again. An ASS file whose embedded font holds only the
//! glyphs its lines use (many do) asks for the rest, spaces and punctuation among them, from
//! that fallback, and libass sizes every font by its own height: a fallback taller than the
//! embedded font draws those glyphs smaller. Liberation Sans has the metrics of Arial, the
//! font most subtitles are set in, so it is the fallback on every phone, as in the Slint app.

use std::path::{Path, PathBuf};

const FONTS: [(&str, &[u8]); 4] = [
    (
        "LiberationSans-Regular.ttf",
        include_bytes!("fonts/LiberationSans-Regular.ttf"),
    ),
    (
        "LiberationSans-Bold.ttf",
        include_bytes!("fonts/LiberationSans-Bold.ttf"),
    ),
    (
        "LiberationSans-Italic.ttf",
        include_bytes!("fonts/LiberationSans-Italic.ttf"),
    ),
    (
        "LiberationSans-BoldItalic.ttf",
        include_bytes!("fonts/LiberationSans-BoldItalic.ttf"),
    ),
];

/// Makes mpv's folder under `config` and its caches under `cache`, and gives the folder to
/// pass as `config-dir`. Files already right are left alone, so a start after the first
/// only reads them.
pub fn prepare(config: &Path, cache: &Path) -> PathBuf {
    let dir = config.join("mpv");
    let fonts = dir.join("fonts");
    let cached = cache.join("fontconfig");
    for d in [&fonts, &cached] {
        if let Err(e) = std::fs::create_dir_all(d) {
            crate::log(&format!("player: no folder {}: {e}", d.display()));
        }
    }
    for (name, bytes) in FONTS {
        write_if_changed(&fonts.join(name), bytes);
    }
    // libass's default font, for a line no other font has the glyphs of
    write_if_changed(&dir.join("subfont.ttf"), FONTS[0].1);
    write_if_changed(&dir.join("fonts.conf"), conf(&cached, &fonts).as_bytes());
    dir
}

fn write_if_changed(path: &Path, bytes: &[u8]) {
    // By length first, so a start reads no font whole
    let same = std::fs::metadata(path).is_ok_and(|m| m.len() == bytes.len() as u64)
        && std::fs::read(path).is_ok_and(|on_disk| on_disk == bytes);
    if !same && let Err(e) = std::fs::write(path, bytes) {
        crate::log(&format!("player: cannot write {}: {e}", path.display()));
    }
}

/// The fontconfig setup: the system's fonts, the app's own, Liberation Sans as the fallback
/// for every family, and the cache in the app's folder.
pub fn conf(cache: &Path, fonts: &Path) -> String {
    let escape = |p: &Path| {
        p.to_string_lossy()
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    };
    let (cache, fonts) = (escape(cache), escape(fonts));
    format!(
        r#"<?xml version="1.0"?>
<!DOCTYPE fontconfig SYSTEM "urn:fontconfig:fonts.dtd">
<fontconfig>
  <dir>/system/fonts</dir>
  <dir>/system_ext/fonts</dir>
  <dir>/product/fonts</dir>
  <dir>/vendor/fonts</dir>
  <dir>/odm/fonts</dir>
  <dir>/data/fonts/files</dir>
  <dir>{fonts}</dir>
  <cachedir>{cache}</cachedir>
  <alias>
    <family>sans-serif</family>
    <prefer><family>Liberation Sans</family></prefer>
  </alias>
  <match target="pattern">
    <edit name="family" mode="append_last"><string>Liberation Sans</string></edit>
  </match>
</fontconfig>
"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folder_is_made_once_and_falls_back_to_liberation_sans() {
        let root = std::env::temp_dir().join(format!("anibeam-fonts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let dir = prepare(&root.join("config"), &root.join("cache"));
        let conf = std::fs::read_to_string(dir.join("fonts.conf")).unwrap();
        assert!(conf.contains("<string>Liberation Sans</string>"));
        assert!(conf.contains(&root.join("cache/fontconfig").display().to_string()));
        assert_eq!(std::fs::read(dir.join("subfont.ttf")).unwrap(), FONTS[0].1);
        let before = std::fs::metadata(dir.join("subfont.ttf"))
            .unwrap()
            .modified()
            .unwrap();
        prepare(&root.join("config"), &root.join("cache"));
        let after = std::fs::metadata(dir.join("subfont.ttf"))
            .unwrap()
            .modified()
            .unwrap();
        assert_eq!(before, after, "a second start writes nothing");
        let _ = std::fs::remove_dir_all(&root);
    }
}
