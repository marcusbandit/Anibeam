//! Themes made in the app (#1900): a ground and an accent become a whole base16 theme, and
//! the theme is a file in the user's themes folder, the same kind a person can drop there.

use std::io;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use crate::theme::colour::Rgb;
use crate::theme::{Base16Theme, Mode, Steps, base16, tokens};

/// What the files made here begin with; any other name is a file a person brought.
const OURS: &str = "own-";

/// Red, orange, yellow, green, cyan, blue, purple and brown for a dark ground and a light one:
/// Anibeam's own.
const DARK_HUES: [&str; 8] = [
    "#f0626a", "#f59a4c", "#fdc901", "#8ccf8a", "#6cc9c4", "#7cb6f0", "#b9a2ea", "#b8925f",
];
const LIGHT_HUES: [&str; 8] = [
    "#c23a34", "#b05a10", "#8a6500", "#3c7538", "#22706c", "#245f96", "#7150a8", "#7d5a3c",
];

fn hex(s: &str) -> Rgb {
    Rgb::hex(s).expect("a literal colour")
}

/// The sixteen slots from the two colours a person picks. The ink is the one that reads on the
/// ground, whichever mode the theme is for, and the panes are steps from the ground toward it.
pub fn derive(bg: Rgb, accent: Rgb) -> [Rgb; 16] {
    let (light_ink, dark_ink) = (hex("#f0f1f4"), hex("#14151a"));
    let dark = light_ink.contrast(bg) >= dark_ink.contrast(bg);
    let text = if dark { light_ink } else { dark_ink }.mix(bg, 0.03);
    let hues = if dark { DARK_HUES } else { LIGHT_HUES }.map(hex);
    let steps = Steps::default();
    let mut p = [bg; 16];
    p[1] = bg.mix(text, steps.surface);
    p[2] = bg.mix(text, steps.raised);
    p[3] = bg.mix(text, steps.line_strong);
    p[4] = bg.mix(text, 0.62);
    p[5] = text;
    p[6] = text;
    p[7] = accent;
    p[8..].copy_from_slice(&hues);
    p
}

fn slot(i: usize) -> String {
    format!("base{i:02X}")
}

/// A theme's slots as the editor takes them: its accent in base07, where ours keep it. A file
/// from elsewhere may name another slot for it, blue unless it says.
pub fn editable(t: &Base16Theme) -> [Rgb; 16] {
    let mut p = t.palette;
    p[7] = tokens::accent_of(t);
    p
}

/// The slots as `{ "base00": "#rrggbb", ... }`, the shape the editor works on.
pub fn slots_json(palette: &[Rgb; 16]) -> Value {
    Value::Object(
        palette
            .iter()
            .enumerate()
            .map(|(i, c)| (slot(i), Value::String(c.to_hex())))
            .collect::<Map<_, _>>(),
    )
}

/// All sixteen, or None when one is missing or is no colour.
pub fn slots_from_json(text: &str) -> Option<[Rgb; 16]> {
    let v: Value = serde_json::from_str(text).ok()?;
    let mut out = [hex("#000000"); 16];
    for (i, c) in out.iter_mut().enumerate() {
        *c = Rgb::hex(v.get(slot(i))?.as_str()?)?;
    }
    Some(out)
}

/// A theme file is one line to a value, so a name is one line too, and holds no quote of ours.
fn clean(name: &str) -> String {
    let flat: String = name
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .filter(|c| *c != '"')
        .collect();
    flat.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn theme(stem: &str, name: &str, mode: Mode, palette: [Rgb; 16]) -> Base16Theme {
    Base16Theme {
        stem: stem.to_string(),
        name: clean(name),
        variant: Some(mode),
        accent: "base07".to_string(),
        palette,
        own: true,
    }
}

fn yaml(t: &Base16Theme) -> String {
    let mut s = format!(
        "system: \"base16\"\nname: \"{}\"\nvariant: \"{}\"\naccent: \"{}\"\npalette:\n",
        t.name,
        t.mode().as_str(),
        t.accent
    );
    for (i, c) in t.palette.iter().enumerate() {
        s.push_str(&format!("  {}: \"{}\"\n", slot(i), c.to_hex()));
    }
    s
}

/// The file a theme of this stem was read from, whichever of the two endings it has.
fn file_of(dir: &Path, stem: &str) -> Option<PathBuf> {
    ["yaml", "yml"]
        .iter()
        .map(|ext| dir.join(format!("{stem}.{ext}")))
        .find(|p| p.is_file())
}

/// A file name for it that no other theme has: "My theme" in dark is `own-my-theme-dark`.
fn free_stem(dir: &Path, name: &str, mode: Mode, replaces: &str) -> String {
    let words: String = name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect();
    // A file name has room for 255 bytes, and a letter may take four
    let slug: String = words
        .split_whitespace()
        .collect::<Vec<_>>()
        .join("-")
        .chars()
        .take(40)
        .collect();
    let slug = if slug.is_empty() { "theme" } else { &slug };
    (1..)
        .map(|n| match n {
            1 => format!("{OURS}{slug}-{}", mode.as_str()),
            n => format!("{OURS}{slug}-{n}-{}", mode.as_str()),
        })
        .find(|s| s == replaces || file_of(dir, s).is_none())
        .expect("the numbers do not run out")
}

/// Writes the theme, in the place of `replaces` when it is an edit, and gives it back as the
/// engine will read it. The app's own files take the theme's name; a file a person brought
/// keeps its own, and everything in it that is no colour of ours. The write is a rename, so
/// the watcher never reads half a file.
pub fn save(
    dir: &Path,
    name: &str,
    mode: Mode,
    palette: [Rgb; 16],
    replaces: &str,
) -> io::Result<Base16Theme> {
    std::fs::create_dir_all(dir)?;
    let old = (!replaces.is_empty())
        .then(|| file_of(dir, replaces))
        .flatten();
    if let Some(path) = old.as_ref().filter(|_| !replaces.starts_with(OURS)) {
        let text = std::fs::read_to_string(path)?;
        if let Some(was) = base16::parse(replaces, &text) {
            let t = brought(&was, name, mode, palette);
            write(path, &base16::rewrite(&text, &t))?;
            return Ok(t);
        }
    }
    let t = theme(
        &free_stem(dir, &clean(name), mode, replaces),
        name,
        mode,
        palette,
    );
    let to = dir.join(format!("{}.yaml", t.stem));
    write(&to, &yaml(&t))?;
    if let Some(old) = old.filter(|o| *o != to) {
        std::fs::remove_file(old)?;
    }
    Ok(t)
}

/// An edit of a file a person brought. The editor showed its accent in base07 (`editable`): an
/// accent still in the slot the file names stays there, and base07 gets its own colour back. A
/// file that names no mode takes it from its ground, so it is named once that would change it.
fn brought(was: &Base16Theme, name: &str, mode: Mode, mut palette: [Rgb; 16]) -> Base16Theme {
    let mut t = was.clone();
    t.name = clean(name);
    t.own = true;
    let accent = palette[7];
    t.palette = palette;
    if was.accent != "base07" && tokens::accent_of(&t).to_hex() == accent.to_hex() {
        palette[7] = was.palette[7];
        t.palette = palette;
    } else {
        t.accent = "base07".to_string();
    }
    if t.mode() != mode {
        t.variant = Some(mode);
    }
    t
}

fn write(to: &Path, text: &str) -> io::Result<()> {
    let part = to.with_extension("part");
    std::fs::write(&part, text)?;
    std::fs::rename(&part, to)
}

pub fn delete(dir: &Path, stem: &str) -> io::Result<()> {
    match file_of(dir, stem) {
        Some(p) => std::fs::remove_file(p),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::base16::load_dir;
    use crate::theme::tokens::{TEXT_MIN_CONTRAST, from_base16};

    fn dir(name: &str) -> PathBuf {
        let d =
            std::env::temp_dir().join(format!("anibeam-own-theme-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn two_colours_make_a_theme_that_can_be_read() {
        for bg in [
            "#000000", "#0d0e11", "#3b1f5b", "#777777", "#d9a0b0", "#faf9f6", "#ffffff",
        ] {
            for mode in [Mode::Dark, Mode::Light] {
                let t = theme("t", "T", mode, derive(hex(bg), hex("#e3a900")));
                let p = from_base16(&t, false, &Steps::default());
                assert_eq!(p.bg.to_hex(), bg);
                assert_eq!(p.accent.to_hex(), "#e3a900");
                let min = if bg == "#777777" {
                    4.0
                } else {
                    TEXT_MIN_CONTRAST
                };
                assert!(p.text.contrast(p.bg) >= min, "{bg} {mode:?}: text");
            }
        }
    }

    #[test]
    fn a_saved_theme_reads_back_the_same_and_an_edit_takes_its_place() {
        let d = dir("roundtrip");
        let slots = derive(hex("#101820"), hex("#ff8800"));
        let a = save(&d, "  Rose \"wood\" # 1 ", Mode::Dark, slots, "").unwrap();
        assert_eq!(a.stem, "own-rose-wood-1-dark");
        assert_eq!(a.name, "Rose wood # 1");
        let read = load_dir(&d);
        assert_eq!(read.len(), 1);
        assert_eq!(
            (read[0].name(), read[0].mode()),
            ("Rose wood # 1", Mode::Dark)
        );
        // The same name again is another file, never written over the first
        let b = save(&d, "Rose wood 1", Mode::Dark, slots, "").unwrap();
        assert_eq!(b.stem, "own-rose-wood-1-2-dark");
        // An edit keeps its file, and a new name moves it
        assert_eq!(
            save(&d, "Rose wood 1", Mode::Dark, slots, &b.stem)
                .unwrap()
                .stem,
            b.stem
        );
        let c = save(&d, "薔薇", Mode::Dark, slots, &b.stem).unwrap();
        assert_eq!(c.stem, "own-薔薇-dark");
        assert_eq!(load_dir(&d).len(), 2);
        delete(&d, &c.stem).unwrap();
        delete(&d, "own-never-was-dark").unwrap();
        assert_eq!(load_dir(&d).len(), 1);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_file_a_person_brought_is_edited_where_it_is() {
        let d = dir("brought");
        std::fs::create_dir_all(&d).unwrap();
        let file = d.join("mine.yml");
        let text = "system: \"base16\"\nname: 'Mine' # by hand\nauthor: \"Alex Example\"\nvariant: \"dark\"\npalette:\n".to_string()
            + &(0..16).map(|i| format!("  base{i:02X}: \"#0000{i:02x}\" # slot {i}\n")).collect::<String>();
        std::fs::write(&file, &text).unwrap();
        let read = |stem: &str| match load_dir(&d).into_iter().find(|t| t.stem() == stem) {
            Some(base16::Theme::Base16(t)) => t,
            _ => panic!("{stem} is gone"),
        };
        // Saved as it was, nothing in it changes
        let slots = editable(&read("mine"));
        assert_eq!(slots[7].to_hex(), "#00000d");
        assert_eq!(
            save(&d, "Mine", Mode::Dark, slots, "mine").unwrap().stem,
            "mine"
        );
        assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
        // A new red and a new name change those two values
        let mut red = slots;
        red[8] = hex("#aa0000");
        let t = save(&d, "Ours", Mode::Dark, red, "mine").unwrap();
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            text.replace("'Mine'", "\"Ours\"")
                .replace("#000008", "#aa0000")
        );
        assert_eq!(
            (t.accent.as_str(), t.palette[7].to_hex().as_str()),
            ("base0D", "#000007")
        );
        // A new accent stands in base07, and the blue it used to be stays
        red[7] = hex("#44dd88");
        save(&d, "Ours", Mode::Dark, red, "mine").unwrap();
        let t = read("mine");
        assert_eq!(tokens::accent_of(&t).to_hex(), "#44dd88");
        assert_eq!(t.palette[13].to_hex(), "#00000d");
        // And the next one, now that the file names base07 itself
        red[7] = hex("#dd4488");
        save(&d, "Ours", Mode::Dark, red, "mine").unwrap();
        assert_eq!(tokens::accent_of(&read("mine")).to_hex(), "#dd4488");
        assert_eq!(load_dir(&d).len(), 1);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_brought_file_without_a_mode_keeps_the_one_it_was_edited_in() {
        let d = dir("no-variant");
        std::fs::create_dir_all(&d).unwrap();
        let file = d.join("mine.yaml");
        let text = (0..16)
            .map(|i| format!("base{i:02X}: \"#0000{i:02x}\"\n"))
            .collect::<String>();
        std::fs::write(&file, &text).unwrap();
        let mode = || load_dir(&d)[0].mode();
        let mut slots = derive(hex("#000000"), hex("#ff8800"));
        save(&d, "mine", Mode::Dark, slots, "mine").unwrap();
        assert!(!std::fs::read_to_string(&file).unwrap().contains("variant"));
        slots[0] = hex("#eeeeee");
        save(&d, "mine", Mode::Dark, slots, "mine").unwrap();
        assert_eq!(mode(), Mode::Dark);
        // A line that is already there is the one that changes
        slots[0] = hex("#000000");
        save(&d, "mine", Mode::Light, slots, "mine").unwrap();
        assert_eq!(mode(), Mode::Light);
        let now = std::fs::read_to_string(&file).unwrap();
        assert_eq!(now.matches("variant").count(), 1);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn slots_go_to_the_editor_and_back() {
        let slots = derive(hex("#101820"), hex("#ff8800"));
        let text = slots_json(&slots).to_string();
        let back = slots_from_json(&text).unwrap();
        assert_eq!(back.map(|c| c.to_hex()), slots.map(|c| c.to_hex()));
        assert!(slots_from_json("{}").is_none());
        assert!(slots_from_json(&text.replace("#101820", "blue")).is_none());
    }
}
