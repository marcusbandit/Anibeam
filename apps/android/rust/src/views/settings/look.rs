//! The subtitle look: what Settings shows of the core's `TextStyle`, and how a change to it
//! lands, held inside the limits the core checks (`validate_subtitle_defaults`).
//!
//! Where the lines stand is a spot on the phone, top, middle or bottom, as on the desktop. The
//! core keeps a place instead: mpv puts the foot of the lines that share of the way down to its
//! own bottom margin, so the top and the middle move as the lines grow. A size change keeps the
//! lines at their spot.

use anibeam_core::{Colour, SubtitleDefaults, TextStyle};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Spot {
    Top,
    Middle,
    Bottom,
}

/// mpv draws on a page 720 high: a plain line 38 high and a bottom margin of 34, both grown
/// with the size. Two lines, as most subtitles are at their longest.
fn block(scale: f64) -> f64 {
    38.0 / 720.0 * scale * 2.0
}

fn margin(scale: f64) -> f64 {
    34.0 / 720.0 * scale
}

/// The two lines stand as far from the top edge as the bottom ones do from the bottom.
fn top(scale: f64) -> f64 {
    (100.0 * (block(scale) + margin(scale)) / (1.0 - margin(scale)))
        .round()
        .min(100.0)
}

fn middle(scale: f64) -> f64 {
    (100.0 * (0.5 + block(scale) / 2.0) / (1.0 - margin(scale))).round()
}

pub fn place(spot: Spot, scale: f64) -> f64 {
    match spot {
        Spot::Top => top(scale),
        Spot::Middle => middle(scale),
        Spot::Bottom => 100.0,
    }
}

/// None for a place of the person's own, set on the desktop.
pub fn spot(position: f64, scale: f64) -> Option<Spot> {
    if position >= 100.0 {
        Some(Spot::Bottom)
    } else if position <= top(scale) {
        Some(Spot::Top)
    } else if (position - middle(scale)).abs() < 1.0 {
        Some(Spot::Middle)
    } else {
        None
    }
}

/// A colour as Settings sends and shows it: `#rrggbb`.
pub fn hex(c: &Colour) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b)
}

fn colour(hex: &str) -> Option<Colour> {
    let h = hex.strip_prefix('#')?;
    if h.len() != 6 || !h.is_ascii() {
        return None;
    }
    let at = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
    Some(Colour {
        r: at(0)?,
        g: at(2)?,
        b: at(4)?,
        a: 255,
    })
}

fn snap(v: f64, step: f64, most: f64) -> f64 {
    let v = (v.clamp(0.0, most) / step).round() * step;
    // Two places, so 0.15 is not 0.15000000000000002
    (v * 100.0).round() / 100.0
}

/// What Settings draws of the look.
#[derive(Debug, PartialEq, Serialize)]
pub struct Shown {
    /// The family, or empty for the stock one.
    pub subs_font: String,
    pub subs_bold: bool,
    pub subs_colour: String,
    pub subs_line: String,
    pub subs_outline: f64,
    pub subs_shadow: f64,
    pub subs_box: f64,
    pub subs_spot: Option<Spot>,
    /// Anything differs from the stock look, so Reset is offered.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub subs_restyled: bool,
}

pub fn shown(d: &SubtitleDefaults) -> Shown {
    let stock = SubtitleDefaults::default();
    let s = &d.text_style;
    Shown {
        subs_font: if s.font == stock.text_style.font {
            String::new()
        } else {
            s.font.clone()
        },
        subs_bold: s.bold,
        subs_colour: hex(&s.colour),
        subs_line: hex(&s.outline_colour),
        subs_outline: s.outline_size,
        subs_shadow: s.shadow_offset,
        subs_box: s.box_opacity,
        subs_spot: spot(s.position, d.scale),
        subs_restyled: d.scale != stock.scale
            || d.ass_override != stock.ass_override
            || *s != stock.text_style,
    }
}

/// A change to the look. Each field given is applied; the rest stay as they are.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Restyle {
    pub subs_scale: Option<f64>,
    pub subs_font: Option<String>,
    pub subs_bold: Option<bool>,
    pub subs_colour: Option<String>,
    pub subs_line: Option<String>,
    pub subs_outline: Option<f64>,
    pub subs_shadow: Option<f64>,
    pub subs_box: Option<f64>,
    pub subs_spot: Option<Spot>,
    /// Back to the stock size, styled subtitles and look.
    pub subs_reset: Option<bool>,
}

impl Restyle {
    pub fn any(&self) -> bool {
        self.subs_scale.is_some()
            || self.subs_font.is_some()
            || self.subs_bold.is_some()
            || self.subs_colour.is_some()
            || self.subs_line.is_some()
            || self.subs_outline.is_some()
            || self.subs_shadow.is_some()
            || self.subs_box.is_some()
            || self.subs_spot.is_some()
            || self.subs_reset == Some(true)
    }

    pub fn apply(self, d: &mut SubtitleDefaults) {
        let stock = SubtitleDefaults::default();
        if self.subs_reset == Some(true) {
            d.scale = stock.scale;
            d.ass_override = stock.ass_override;
            d.text_style = stock.text_style.clone();
        }
        let s: &mut TextStyle = &mut d.text_style;
        if let Some(scale) = self.subs_scale {
            let was = spot(s.position, d.scale);
            d.scale = snap(scale, 0.05, 2.0).max(0.5);
            s.position = match was {
                Some(at) => place(at, d.scale),
                None => s.position.max(top(d.scale)),
            };
        }
        if let Some(at) = self.subs_spot {
            s.position = place(at, d.scale);
        }
        if let Some(font) = self.subs_font {
            let font = font.trim();
            s.font = if font.is_empty() {
                stock.text_style.font
            } else {
                font.to_string()
            };
        }
        if let Some(bold) = self.subs_bold {
            s.bold = bold;
        }
        if let Some(c) = self.subs_colour.as_deref().and_then(colour) {
            s.colour = c;
        }
        if let Some(c) = self.subs_line.as_deref().and_then(colour) {
            s.outline_colour = c;
        }
        if let Some(v) = self.subs_outline {
            s.outline_size = snap(v, 0.05, 5.0);
        }
        if let Some(v) = self.subs_shadow {
            s.shadow_offset = snap(v, 0.1, 5.0);
        }
        if let Some(v) = self.subs_box {
            s.box_opacity = snap(v, 0.05, 1.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn restyle(json: &str, d: &mut SubtitleDefaults) {
        serde_json::from_str::<Restyle>(json).unwrap().apply(d);
    }

    #[test]
    fn the_stock_look_is_at_the_bottom_with_nothing_to_reset() {
        let s = shown(&SubtitleDefaults::default());
        assert_eq!(s.subs_spot, Some(Spot::Bottom));
        assert_eq!(
            (
                s.subs_font.as_str(),
                s.subs_colour.as_str(),
                s.subs_line.as_str()
            ),
            ("", "#ffffff", "#000000")
        );
        assert!(!s.subs_restyled);
    }

    #[test]
    fn lines_at_a_spot_stay_there_as_they_grow() {
        let mut d = SubtitleDefaults::default();
        restyle(r#"{"subs_spot":"Top"}"#, &mut d);
        let small = d.text_style.position;
        restyle(r#"{"subs_scale":2.0}"#, &mut d);
        assert!(d.text_style.position > small);
        assert_eq!(spot(d.text_style.position, d.scale), Some(Spot::Top));

        restyle(r#"{"subs_spot":"Middle","subs_scale":0.5}"#, &mut d);
        assert_eq!(spot(d.text_style.position, d.scale), Some(Spot::Middle));
    }

    #[test]
    fn a_place_of_ones_own_is_kept_inside_the_picture() {
        let mut d = SubtitleDefaults::default();
        d.text_style.position = 70.0;
        assert_eq!(shown(&d).subs_spot, None);
        restyle(r#"{"subs_scale":1.5}"#, &mut d);
        assert_eq!(d.text_style.position, 70.0);
        d.text_style.position = 1.0;
        restyle(r#"{"subs_scale":2.0}"#, &mut d);
        assert_eq!(d.text_style.position, top(2.0));
    }

    #[test]
    fn values_stay_inside_what_the_core_accepts() {
        let mut d = SubtitleDefaults::default();
        restyle(
            r##"{"subs_scale":3.0,"subs_outline":9,"subs_shadow":-1,"subs_box":1.7,"subs_font":"  ","subs_colour":"#ffe14d","subs_line":"red"}"##,
            &mut d,
        );
        assert_eq!(d.scale, 2.0);
        assert_eq!(
            (
                d.text_style.outline_size,
                d.text_style.shadow_offset,
                d.text_style.box_opacity
            ),
            (5.0, 0.0, 1.0)
        );
        assert_eq!(
            d.text_style.font,
            SubtitleDefaults::default().text_style.font
        );
        assert_eq!(hex(&d.text_style.colour), "#ffe14d");
        assert_eq!(hex(&d.text_style.outline_colour), "#000000");
        anibeam_core::prefs::validate_subtitle_defaults(&d).unwrap();

        restyle(r#"{"subs_box":0.33,"subs_outline":1.234}"#, &mut d);
        assert_eq!(
            (d.text_style.box_opacity, d.text_style.outline_size),
            (0.35, 1.25)
        );
    }

    #[test]
    fn reset_brings_back_the_stock_look() {
        let mut d = SubtitleDefaults::default();
        restyle(
            r#"{"subs_bold":true,"subs_font":"Noto Serif","subs_scale":1.5}"#,
            &mut d,
        );
        let s = shown(&d);
        assert!(s.subs_restyled && s.subs_bold);
        assert_eq!(s.subs_font, "Noto Serif");
        restyle(r#"{"subs_reset":true}"#, &mut d);
        assert_eq!(d, SubtitleDefaults::default());
    }
}
