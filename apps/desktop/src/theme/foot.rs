//! foot's config, foot.ini(5): an ini file whose `include` lines pull in others, last write
//! wins. The colours sit in `[colors-dark]` and `[colors-light]`, or in an older file's
//! `[colors]` and `[colors2]`, written without a `#`; `initial-color-theme` says which of
//! the two foot starts in, dark when it says nothing.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::theme::kitty::{Chain, Env, MAX_DEPTH, config_home, expand, palette_from};

#[derive(Default)]
struct Ini {
    dark: HashMap<String, String>,
    light: HashMap<String, String>,
    starts_light: bool,
}

/// foot's name for a slot, as the shared palette reads it: `regular0-7` are colours 0 to 7
/// and `bright0-7` colours 8 to 15.
fn slot(key: &str) -> Option<String> {
    if key == "foreground" || key == "background" {
        return Some(key.to_string());
    }
    let (first, n) = match key.strip_prefix("regular") {
        Some(n) => (0, n),
        None => (8, key.strip_prefix("bright")?),
    };
    let n: usize = n.parse().ok().filter(|n| *n < 8)?;
    Some(format!("color{}", first + n))
}

fn walk(path: &Path, depth: usize, ini: &mut Ini, files: &mut Vec<PathBuf>, env: &dyn Env) {
    files.push(path.to_path_buf());
    if depth > MAX_DEPTH {
        return;
    }
    let Ok(text) = std::fs::read_to_string(path) else {
        return;
    };
    let base = path.parent().unwrap_or(Path::new("/"));
    let mut section = "main".to_string();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            section = name.trim().to_string();
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        // A comment may follow the value; a colour carries no `#` of its own here
        let (key, value) = (key.trim(), value.split(" #").next().unwrap_or("").trim());
        match (section.as_str(), key) {
            ("main", "include") => walk(&expand(value, base, env), depth + 1, ini, files, env),
            ("main", "initial-color-theme") => ini.starts_light = matches!(value, "light" | "2"),
            ("colors" | "colors-dark", _) => {
                if let Some(slot) = slot(key) {
                    ini.dark.insert(slot, format!("#{value}"));
                }
            }
            ("colors2" | "colors-light", _) => {
                if let Some(slot) = slot(key) {
                    ini.light.insert(slot, format!("#{value}"));
                }
            }
            _ => {}
        }
    }
}

pub fn root_config(env: &dyn Env) -> PathBuf {
    config_home(env).join("foot").join("foot.ini")
}

pub fn read_chain(root: &Path, env: &dyn Env) -> Chain {
    let mut ini = Ini::default();
    let mut files = Vec::new();
    walk(root, 0, &mut ini, &mut files, env);
    let (first, second) = if ini.starts_light {
        (&ini.light, &ini.dark)
    } else {
        (&ini.dark, &ini.light)
    };
    let palette = palette_from(first, "foot").or_else(|| palette_from(second, "foot"));
    Chain { files, palette }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// All eighteen slots, every colour `ground` but the foreground
    fn colours(section: &str, ground: &str) -> String {
        let mut s = format!("[{section}]\nbackground = {ground}\nforeground = eeeeee\n");
        for i in 0..8 {
            s.push_str(&format!(
                "regular{i}={ground} # slot {i}\nbright{i}={i}{i}{i}{i}{i}{i}\n"
            ));
        }
        s
    }

    fn read(files: &[(&str, String)]) -> Chain {
        let dir = tempfile::tempdir().unwrap();
        for (name, text) in files {
            std::fs::write(dir.path().join(name), text).unwrap();
        }
        let env: HashMap<String, String> = HashMap::new();
        read_chain(&dir.path().join("foot.ini"), &env)
    }

    #[test]
    fn colours_come_through_an_include_and_a_later_line_wins() {
        let chain = read(&[
            (
                "foot.ini",
                "include = theme.ini\n[main]\nfont = Mono\n[colors-dark]\nalpha = 0.9\nregular4 = 72C2F2\n"
                    .into(),
            ),
            ("theme.ini", colours("colors-dark", "0F1114")),
        ]);
        let p = chain.palette.expect("a full palette");
        assert_eq!(p.source, "foot");
        assert_eq!(p.background.to_hex(), "#0f1114");
        assert_eq!(p.colors[1].to_hex(), "#0f1114", "the comment is cut off");
        assert_eq!(p.colors[4].to_hex(), "#72c2f2");
        assert_eq!(p.colors[11].to_hex(), "#333333", "bright3 is colour 11");
        assert_eq!(chain.files.len(), 2, "both files are watched");
    }

    #[test]
    fn the_starting_theme_picks_the_section_and_old_names_still_read() {
        let both = colours("colors", "101010") + &colours("colors2", "f0f0f0");
        let ground = |text: String| {
            let p = read(&[("foot.ini", text)]).palette;
            p.map(|p| p.background.to_hex())
        };
        assert_eq!(ground(both.clone()).as_deref(), Some("#101010"));
        assert_eq!(
            ground(format!("initial-color-theme=light\n{both}")).as_deref(),
            Some("#f0f0f0")
        );
        assert_eq!(
            ground(colours("colors-light", "f0f0f0")).as_deref(),
            Some("#f0f0f0"),
            "the only section there is"
        );
        assert_eq!(ground("[colors-dark]\nbackground=101010\n".into()), None);
    }
}
