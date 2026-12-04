//! Appearance (#754): the theme and the text size. A pick is written to `look.json` and
//! applied to the `Theme` global at once, so every page re-tones where it stands. The themes
//! are a few palettes of the desktop's, cut to what a phone needs, and the phone's own
//! Material You colours; the glass over them (panes, hairlines, soft accent) the theme file
//! derives from the ground and the ink, as the desktop's Tokens do.

use std::cell::RefCell;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use slint::{Color, ComponentHandle, ModelRc, VecModel, Weak};

use crate::{AppWindow, LookData, LookTheme, Theme};

/// One palette: the ground, the three inks, the accent and the few hues with a job.
#[derive(Clone, Copy)]
struct Palette {
    id: &'static str,
    name: &'static str,
    dark: bool,
    ground: u32,
    text: u32,
    dim: u32,
    faint: u32,
    accent: u32,
    red: u32,
    yellow: u32,
    green: u32,
    cyan: u32,
    purple: u32,
}

const PALETTES: [Palette; 8] = [
    Palette {
        id: "graphite-dark",
        name: "Graphite Glass",
        dark: true,
        ground: 0x0e1013,
        text: 0xeef2f5,
        dim: 0x9aa3ad,
        faint: 0x646c75,
        accent: 0xf2f4f6,
        red: 0xff7a4d,
        yellow: 0xe0b25a,
        green: 0x8cc58a,
        cyan: 0x6cc4c0,
        purple: 0xb49be0,
    },
    Palette {
        id: "tokyo-night",
        name: "Tokyo Night",
        dark: true,
        ground: 0x1a1b26,
        text: 0xc0caf5,
        dim: 0x9aa5ce,
        faint: 0x565f89,
        accent: 0x7aa2f7,
        red: 0xf7768e,
        yellow: 0xe0af68,
        green: 0x9ece6a,
        cyan: 0x7dcfff,
        purple: 0xbb9af7,
    },
    Palette {
        id: "catppuccin-mocha",
        name: "Catppuccin Mocha",
        dark: true,
        ground: 0x1e1e2e,
        text: 0xcdd6f4,
        dim: 0xa6adc8,
        faint: 0x6c7086,
        accent: 0xcba6f7,
        red: 0xf38ba8,
        yellow: 0xf9e2af,
        green: 0xa6e3a1,
        cyan: 0x94e2d5,
        purple: 0xcba6f7,
    },
    Palette {
        id: "nord",
        name: "Nord",
        dark: true,
        ground: 0x2e3440,
        text: 0xeceff4,
        dim: 0xc1c8d6,
        faint: 0x7b88a1,
        accent: 0x88c0d0,
        red: 0xbf616a,
        yellow: 0xebcb8b,
        green: 0xa3be8c,
        cyan: 0x8fbcbb,
        purple: 0xb48ead,
    },
    Palette {
        id: "gruvbox-dark",
        name: "Gruvbox Dark",
        dark: true,
        ground: 0x282828,
        text: 0xebdbb2,
        dim: 0xbdae93,
        faint: 0x7c6f64,
        accent: 0xfabd2f,
        red: 0xfb4934,
        yellow: 0xfabd2f,
        green: 0xb8bb26,
        cyan: 0x8ec07c,
        purple: 0xd3869b,
    },
    Palette {
        id: "graphite-light",
        name: "Graphite Glass Light",
        dark: false,
        ground: 0xf4f5f7,
        text: 0x14161a,
        dim: 0x5a626c,
        faint: 0x8b929b,
        accent: 0x1a1c20,
        red: 0xd4491e,
        yellow: 0xb07d12,
        green: 0x3f8f45,
        cyan: 0x1f8a86,
        purple: 0x7a56c2,
    },
    Palette {
        id: "catppuccin-latte",
        name: "Catppuccin Latte",
        dark: false,
        ground: 0xeff1f5,
        text: 0x4c4f69,
        dim: 0x6c6f85,
        faint: 0x9ca0b0,
        accent: 0x8839ef,
        red: 0xd20f39,
        yellow: 0xdf8e1d,
        green: 0x40a02b,
        cyan: 0x179299,
        purple: 0x8839ef,
    },
    Palette {
        id: "gruvbox-light",
        name: "Gruvbox Light",
        dark: false,
        ground: 0xfbf1c7,
        text: 0x3c3836,
        dim: 0x665c54,
        faint: 0x928374,
        accent: 0xaf3a03,
        red: 0x9d0006,
        yellow: 0xb57614,
        green: 0x79740e,
        cyan: 0x427b58,
        purple: 0x8f3f71,
    },
];

/// The text sizes, as the desktop's theme.toml names them and as its row says them.
const SIZES: [f32; 5] = [0.875, 1.0, 1.15, 1.3, 1.5];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Choice {
    /// 0 dark, 1 light, 2 follow the phone.
    pub mode: i32,
    pub dark: String,
    pub light: String,
    /// The phone's Material You colours, over the two themes above.
    pub system: bool,
    /// An index into the text sizes; 1 is Normal.
    pub size: i32,
    /// The poster grids, as the desktop's: 0 Compact, 1 Comfortable.
    pub grid: i32,
}

impl Default for Choice {
    fn default() -> Self {
        Choice {
            mode: 0,
            dark: "graphite-dark".into(),
            light: "graphite-light".into(),
            system: false,
            size: 1,
            grid: 0,
        }
    }
}

fn file(data_dir: &Path) -> PathBuf {
    data_dir.join("look.json")
}

fn load(data_dir: &Path) -> Choice {
    std::fs::read(file(data_dir))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn save(data_dir: &Path, choice: &Choice) {
    let path = file(data_dir);
    let tmp = path.with_extension("json.tmp");
    let written = serde_json::to_vec_pretty(choice)
        .map_err(std::io::Error::other)
        .and_then(|b| std::fs::write(&tmp, b))
        .and_then(|()| std::fs::rename(&tmp, &path));
    if let Err(e) = written {
        crate::local::log(&format!("look: could not keep the choice: {e}"));
    }
}

struct Page {
    window: Weak<AppWindow>,
    data_dir: PathBuf,
    choice: Choice,
}

thread_local! {
    static PAGE: RefCell<Option<Page>> = const { RefCell::new(None) };
}

fn with(f: impl FnOnce(&mut Page)) {
    PAGE.with(|cell| {
        if let Some(p) = cell.borrow_mut().as_mut() {
            f(p);
        }
    });
}

/// Reads the saved choice and dresses the window in it, before the first frame.
pub fn install(window: &AppWindow, data_dir: &Path) {
    let choice = load(data_dir);
    PAGE.with(|cell| {
        *cell.borrow_mut() = Some(Page {
            window: window.as_weak(),
            data_dir: data_dir.to_path_buf(),
            choice,
        })
    });
    let d = window.global::<LookData>();
    d.on_read(|| with(Page::apply));
    d.on_pick_mode(|i| {
        with(|p| {
            p.choice.mode = i.clamp(0, 2);
            p.keep();
        })
    });
    d.on_pick_theme(|dark, i| {
        with(|p| {
            let i = usize::try_from(i).unwrap_or(usize::MAX);
            if let Some(pal) = palettes(dark).nth(i) {
                p.choice.system = false;
                if dark {
                    p.choice.dark = pal.id.into();
                } else {
                    p.choice.light = pal.id.into();
                }
                p.keep();
            } else if i == palettes(dark).count() {
                p.choice.system = true;
                p.keep();
            }
        })
    });
    d.on_pick_size(|i| {
        with(|p| {
            p.choice.size = i.clamp(0, SIZES.len() as i32 - 1);
            p.keep();
        })
    });
    d.on_pick_grid(|i| {
        with(|p| {
            p.choice.grid = i.clamp(0, 1);
            p.keep();
        })
    });
    with(Page::apply);
}

/// The phone's own light or dark setting, or its colours, changed.
pub fn system_changed() {
    with(|p| {
        if p.choice.mode == 2 || p.choice.system {
            p.apply();
        }
    });
}

/// The language changed: System is named again.
pub fn relocalize() {
    with(Page::apply);
}

/// The phone's Material You colours as a theme, on the hues of the first one; None before
/// Android 12.
fn system(dark: bool) -> Option<Palette> {
    let [ground, text, dim, faint, accent] = crate::platform::system_colours(dark)?;
    Some(Palette {
        id: "system",
        ground,
        text,
        dim,
        faint,
        accent,
        ..*palette(dark, "")
    })
}

fn palettes(dark: bool) -> impl Iterator<Item = &'static Palette> {
    PALETTES.iter().filter(move |p| p.dark == dark)
}

fn palette(dark: bool, id: &str) -> &'static Palette {
    palettes(dark)
        .find(|p| p.id == id)
        .or_else(|| palettes(dark).next())
        .unwrap_or(&PALETTES[0])
}

fn color(rgb: u32) -> Color {
    Color::from_rgb_u8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

/// `a` moved `t` of the way to `b`, per channel.
fn mix(a: u32, b: u32, t: f32) -> u32 {
    let ch = |shift: u32| {
        let (x, y) = (((a >> shift) & 0xff) as f32, ((b >> shift) & 0xff) as f32);
        ((x + (y - x) * t).round() as u32).min(255) << shift
    };
    ch(16) | ch(8) | ch(0)
}

/// How bright a colour reads, 0 to 1, enough to choose dark or light ink over it.
fn luma(rgb: u32) -> f32 {
    let c = |shift: u32| {
        let v = ((rgb >> shift) & 0xff) as f32 / 255.0;
        if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * c(16) + 0.7152 * c(8) + 0.0722 * c(0)
}

impl Page {
    fn keep(&mut self) {
        save(&self.data_dir, &self.choice);
        self.apply();
    }

    fn dark(&self) -> bool {
        match self.choice.mode {
            1 => false,
            2 => crate::platform::system_dark(),
            _ => true,
        }
    }

    fn apply(&mut self) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        let dark = self.dark();
        let own = |dark: bool| {
            *palette(
                dark,
                if dark {
                    &self.choice.dark
                } else {
                    &self.choice.light
                },
            )
        };
        let system = [true, false].map(system);
        let pal = system[usize::from(!dark)]
            .filter(|_| self.choice.system)
            .unwrap_or_else(|| own(dark));
        let accent = pal.accent;
        let ink = if dark { 0xffffff } else { pal.text };
        let t = window.global::<Theme>();
        t.set_dark(dark);
        t.set_comfortable(self.choice.grid == 1);
        t.set_ground(color(pal.ground));
        t.set_ink(color(ink));
        t.set_float(color(mix(pal.ground, ink, if dark { 0.07 } else { 0.06 })));
        t.set_text(color(pal.text));
        t.set_dim(color(pal.dim));
        t.set_faint(color(pal.faint));
        t.set_accent(color(accent));
        // Ink on the accent: the ground when the accent is light, white when it is deep.
        t.set_on_accent(color(if luma(accent) > 0.3 {
            if dark { pal.ground } else { 0x14161a }
        } else {
            0xffffff
        }));
        t.set_ok(color(pal.green));
        t.set_warn(color(pal.yellow));
        t.set_yellow(color(pal.yellow));
        t.set_bad(color(pal.red));
        t.set_cyan(color(pal.cyan));
        t.set_purple(color(pal.purple));
        t.set_text_scale(SIZES[self.choice.size.clamp(0, SIZES.len() as i32 - 1) as usize]);
        crate::platform::bars(0xff00_0000 | pal.ground);

        t.set_system(pal.id == "system");

        // The phone's own colours come last, so every theme keeps its place in the list.
        let rows = |dark: bool| {
            let row = |p: &Palette, name: String| LookTheme {
                name: name.into(),
                ground: color(p.ground),
                text: color(p.text),
                accent: color(p.accent),
            };
            let rows: Vec<LookTheme> = palettes(dark)
                .map(|p| row(p, p.name.into()))
                .chain(
                    system[usize::from(!dark)]
                        .iter()
                        .map(|p| row(p, tr!("look-system"))),
                )
                .collect();
            ModelRc::new(VecModel::from(rows))
        };
        let pick = |dark: bool| {
            if self.choice.system && system[usize::from(!dark)].is_some() {
                return palettes(dark).count() as i32;
            }
            let id = own(dark).id;
            palettes(dark).position(|p| p.id == id).unwrap_or(0) as i32
        };
        let d = window.global::<LookData>();
        d.set_mode(self.choice.mode);
        d.set_system_dark(crate::platform::system_dark());
        d.set_dark_themes(rows(true));
        d.set_light_themes(rows(false));
        d.set_dark_pick(pick(true));
        d.set_light_pick(pick(false));
        d.set_size(self.choice.size);
        d.set_grid(self.choice.grid);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_mode_has_a_theme_and_the_defaults_name_real_ones() {
        let c = Choice::default();
        assert_eq!(palette(true, &c.dark).id, "graphite-dark");
        assert_eq!(palette(false, &c.light).id, "graphite-light");
        assert!(palettes(true).count() >= 3 && palettes(false).count() >= 3);
        // A theme file that names one that is gone falls back to the mode's first.
        assert_eq!(palette(true, "gone").id, "graphite-dark");
        assert!(!palette(false, "graphite-dark").dark);
    }

    #[test]
    fn a_saved_choice_survives_a_reload_and_an_old_file_gets_defaults() {
        let dir = std::env::temp_dir().join(format!("anibeam-look-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let c = Choice {
            mode: 2,
            dark: "nord".into(),
            light: "gruvbox-light".into(),
            system: true,
            size: 4,
            grid: 1,
        };
        save(&dir, &c);
        assert_eq!(load(&dir), c);
        // One saved with an accent of its own (before #1698) keeps the rest.
        std::fs::write(file(&dir), r#"{"mode":1,"accent":3}"#).unwrap();
        let old = load(&dir);
        assert_eq!((old.mode, old.size, old.system), (1, 1, false));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn ink_over_the_accent_is_chosen_by_how_bright_it_is() {
        assert!(luma(0xf2f4f6) > 0.3);
        assert!(luma(0x1a1c20) < 0.3);
        assert_eq!(mix(0x000000, 0xffffff, 0.5), 0x808080);
        assert_eq!(mix(0x0e1013, 0xffffff, 0.0), 0x0e1013);
    }

    #[test]
    fn the_text_sizes_are_the_desktops() {
        assert_eq!(SIZES[1], 1.0);
        assert_eq!(SIZES.len(), 5);
        assert!(SIZES.windows(2).all(|w| w[0] < w[1]));
    }
}
