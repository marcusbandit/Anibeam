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
