//! The mpv options every Anibeam player sets, whichever shell draws it: the ones the app
//! owns, and the subtitle defaults as options. The desktop and the phone share these so a
//! file plays the same on both.

/// Set after every include, in this order. The subtitle defaults, the language orders,
/// volume and mute follow from their own tables.
pub fn owned_options() -> Vec<(&'static str, String)> {
    [
        ("vo", "libmpv"),
        ("osc", "no"),
        ("osd-level", "0"),
        ("input-default-bindings", "no"),
        ("input-vo-keyboard", "no"),
        ("input-media-keys", "no"),
        ("resume-playback", "no"),
        ("save-position-on-quit", "no"),
        ("keep-open", "always"),
        ("pause", "no"),
        ("fullscreen", "no"),
        ("loop-file", "no"),
        ("loop-playlist", "no"),
        ("ytdl", "no"),
        ("sub-auto", "no"),
        ("audio-file-auto", "no"),
        ("reset-on-next-file", "sub-delay,audio-delay"),
        ("volume-max", "100"),
    ]
    .into_iter()
    .map(|(k, v)| (k, v.to_string()))
    .collect()
}

fn colour(c: &anibeam_contract::Colour) -> String {
    format!("#{:02X}{:02X}{:02X}{:02X}", c.a, c.r, c.g, c.b)
}

/// mpv reads "1", not "1.0", and a whole number written whole is what a user editing the
/// option by hand would have typed.
fn num(v: f64) -> String {
    if v.fract() == 0.0 {
        format!("{}", v as i64)
    } else {
        format!("{v}")
    }
}

/// Every field of SubtitleDefaults as one mpv option, spec 4.4's table.
pub fn subtitle_options(d: &anibeam_contract::SubtitleDefaults) -> Vec<(&'static str, String)> {
    use anibeam_contract::AssOverride;
    let s = &d.text_style;
    let mut o = vec![
        ("slang", d.subtitle_languages.join(",")),
        ("alang", d.audio_languages.join(",")),
        ("sub-scale", num(d.scale)),
        (
            "sub-ass-override",
            match d.ass_override {
                AssOverride::AsScripted => "no",
                AssOverride::ScaleOnly => "scale",
                AssOverride::Force => "force",
            }
            .to_string(),
        ),
        ("sub-font", s.font.clone()),
        ("sub-color", colour(&s.colour)),
        ("sub-outline-size", num(s.outline_size)),
        ("sub-outline-color", colour(&s.outline_colour)),
        ("sub-shadow-offset", num(s.shadow_offset)),
        ("sub-bold", if s.bold { "yes" } else { "no" }.to_string()),
        // 100 is the bottom of the picture. An old setting could go past it, which put the
        // lines outside (#1857), so it stands at the bottom instead.
        ("sub-pos", num(s.position.clamp(0.0, 100.0))),
    ];
    // The box is an opacity, not a colour: any opacity at all switches mpv's border style
    // to the box and sets the black behind it, and none of it leaves the outline alone.
    if s.box_opacity > 0.0 {
        o.push(("sub-border-style", "background-box".to_string()));
        o.push((
            "sub-back-color",
            format!(
                "#{:02X}000000",
                (s.box_opacity.clamp(0.0, 1.0) * 255.0).round() as u8
            ),
        ));
    } else {
        o.push(("sub-border-style", "outline-and-shadow".to_string()));
        o.push(("sub-back-color", "#00000000".to_string()));
    }
    o
}

/// A plain line at 1x, as a share of the picture's height: mpv's own `sub-font-size` of 38
/// on a page 720 high.
const PLAIN_SIZE: f64 = 38.0 / 720.0;

/// How far a styled file's own size is evened out. A style outside this is a sign or a joke,
/// not dialogue anyone reads.
const EVENED: std::ops::RangeInclusive<f64> = 0.5..=2.0;

/// The `sub-scale` for the subtitles now showing. `header` is mpv's `sub-ass-extradata`,
/// empty for a plain file. A styled file brings a size of its own, and one release's is
/// close to three times another's, so in the mode that keeps the look and takes the
/// person's size (#1857) the scale is what brings its dialogue to that size: 1x looks the
/// same in every file. The other two modes need nothing: one takes no size at all, the
/// other sets it outright.
pub fn subtitle_scale(d: &anibeam_contract::SubtitleDefaults, header: &str) -> f64 {
    let evened = match d.ass_override {
        anibeam_contract::AssOverride::ScaleOnly => dialogue_size(header)
            .map(|own| (PLAIN_SIZE / own).clamp(*EVENED.start(), *EVENED.end())),
        _ => None,
    };
    d.scale * evened.unwrap_or(1.0)
}

/// The size of a styled file's dialogue as a share of the picture's height, from its header.
/// The header names styles and not which one the lines use, so the name decides: a main or
/// dialogue style, else the default one, else the first at the foot of the picture.
fn dialogue_size(header: &str) -> Option<f64> {
    let field = |name: &str| {
        header.lines().find_map(|l| {
            let (k, v) = l.split_once(':')?;
            k.trim().eq_ignore_ascii_case(name).then(|| v.trim())
        })
    };
    // What libass takes a file that does not say to be drawn on
    let page: f64 = field("PlayResY")
        .and_then(|v| v.parse().ok())
        .filter(|v| *v > 0.0)
        .unwrap_or(288.0);
    let mut columns: Vec<String> = Vec::new();
    let mut styles: Vec<(String, f64, bool)> = Vec::new();
    let mut in_styles = false;
    for line in header.lines().map(str::trim) {
        if line.starts_with('[') {
            in_styles = line.to_ascii_lowercase().contains("styles]");
            continue;
        }
        let Some((key, rest)) = line.split_once(':').filter(|_| in_styles) else {
            continue;
        };
        let cells = rest.split(',').map(|c| c.trim().to_string());
        if key.eq_ignore_ascii_case("Format") {
            columns = cells.map(|c| c.to_ascii_lowercase()).collect();
        } else if key.eq_ignore_ascii_case("Style") {
            let cells: Vec<String> = cells.collect();
            let cell = |name: &str| {
                let at = columns.iter().position(|c| c == name)?;
                cells.get(at).map(String::as_str)
            };
            let number = |name: &str| cell(name).and_then(|v| v.parse::<f64>().ok());
            let Some(size) = number("fontsize").filter(|v| *v > 0.0) else {
                continue;
            };
            let stretch = number("scaley").filter(|v| *v > 0.0).unwrap_or(100.0) / 100.0;
            let foot = number("alignment").is_some_and(|a| (1.0..=3.0).contains(&a));
            let name = cell("name").unwrap_or_default().to_ascii_lowercase();
            styles.push((name, size * stretch / page, foot));
        }
    }
    let named = |words: &[&str]| {
        styles
            .iter()
            .find(|(n, _, foot)| *foot && words.iter().any(|w| n.contains(w)))
    };
    named(&["main", "dialog"])
        .or_else(|| named(&["default"]))
        .or_else(|| styles.iter().find(|(_, _, foot)| *foot))
        .map(|(_, size, _)| *size)
}

#[cfg(test)]
mod tests {
    use super::*;
    use anibeam_contract::{AssOverride, SubtitleDefaults};

    fn header(page: u32, styles: &str) -> String {
        format!(
            "[Script Info]\nPlayResY: {page}\n\n[V4+ Styles]\nFormat: Name, Fontname, Fontsize, \
             PrimaryColour, ScaleX, ScaleY, Alignment\n{styles}\n\n[Events]\nFormat: Layer, Text\n"
        )
    }

    fn defaults(mode: AssOverride, scale: f64) -> SubtitleDefaults {
        SubtitleDefaults {
            ass_override: mode,
            scale,
            ..Default::default()
        }
    }

    /// What the dialogue ends up as, a share of the picture's height.
    fn shown(d: &SubtitleDefaults, header: &str) -> f64 {
        dialogue_size(header).unwrap() * subtitle_scale(d, header)
    }

    #[test]
    fn a_small_and_a_big_file_come_out_the_same_size() {
        let d = defaults(AssOverride::ScaleOnly, 1.0);
        let small = header(1080, "Style: Default,Serif,38,&H00,100,100,2");
        let big = header(360, "Style: Default,Serif,28,&H00,100,100,2");
        assert!((shown(&d, &small) - PLAIN_SIZE).abs() < 1e-9);
        assert!((shown(&d, &big) - PLAIN_SIZE).abs() < 1e-9);
        let larger = defaults(AssOverride::ScaleOnly, 1.5);
        assert!((shown(&larger, &big) - PLAIN_SIZE * 1.5).abs() < 1e-9);
    }

    #[test]
    fn a_plain_file_and_the_other_modes_keep_the_set_size() {
        let styled = header(1080, "Style: Default,Serif,90,&H00,100,100,2");
        assert_eq!(
            subtitle_scale(&defaults(AssOverride::ScaleOnly, 1.2), ""),
            1.2
        );
        assert_eq!(
            subtitle_scale(&defaults(AssOverride::Force, 1.2), &styled),
            1.2
        );
        assert_eq!(
            subtitle_scale(&defaults(AssOverride::AsScripted, 1.2), &styled),
            1.2
        );
    }

    #[test]
    fn the_dialogue_style_counts_and_a_sign_does_not() {
        let h = header(
            1000,
            "Style: Sign,Serif,200,&H00,100,100,8\nStyle: Default - Top,Serif,20,&H00,100,100,8\n\
             Style: Default,Serif,50,&H00,100,100,2\nStyle: Main Dialogue,Serif,70,&H00,100,50,2",
        );
        assert_eq!(dialogue_size(&h), Some(0.035));
        let only_signs = header(1000, "Style: Sign,Serif,200,&H00,100,100,8");
        assert_eq!(dialogue_size(&only_signs), None);
    }

    #[test]
    fn an_odd_size_is_evened_only_so_far() {
        let tiny = header(1080, "Style: Default,Serif,2,&H00,100,100,2");
        assert_eq!(
            subtitle_scale(&defaults(AssOverride::ScaleOnly, 1.0), &tiny),
            2.0
        );
    }
}
