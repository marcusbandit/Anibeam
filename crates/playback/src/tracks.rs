//! The track pick, spec 4.4: the series' track choice first (exact kind, language and
//! title; then kind and language; then language), then the language orders (a sidecar
//! beats an embedded track, dialogue beats signs), then the first subtitle track and the
//! file's default audio, so a file never plays unsubbed by accident.

use crate::languages;
use anibeam_contract::i18n::tr;
use anibeam_contract::{SubtitleChoice, SubtitleDefaults, TrackChoice, TrackKind, TrackRef};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    pub id: i64,
    pub kind: String,
    pub lang: Option<String>,
    pub title: Option<String>,
    pub default: bool,
    pub forced: bool,
    pub external: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pick {
    pub aid: Option<i64>,
    pub sid: Option<i64>,
}

/// mpv's `track-list`, observed as a node. An entry without an id or a type is not a
/// track, so it is dropped rather than guessed at.
pub fn parse(list: &Value) -> Vec<Track> {
    list.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|t| {
                    Some(Track {
                        id: t.get("id")?.as_i64()?,
                        kind: t.get("type")?.as_str()?.to_string(),
                        lang: t.get("lang").and_then(Value::as_str).map(String::from),
                        title: t.get("title").and_then(Value::as_str).map(String::from),
                        default: t.get("default").and_then(Value::as_bool).unwrap_or(false),
                        forced: t.get("forced").and_then(Value::as_bool).unwrap_or(false),
                        external: t.get("external").and_then(Value::as_bool).unwrap_or(false),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Every spelling of a language is the same language: `en`, `eng`, `en-US` and the word
/// English (#1857). An undetermined tag is no language, so it is the same as another
/// undetermined tag and as nothing else: a language order never reaches for it, but a
/// choice stored on one still finds it again.
pub fn same_lang(a: &str, b: &str) -> bool {
    languages::canon(a) == languages::canon(b)
}

/// A track with no language tag is in the one its title names, when it names one.
fn lang_matches(t: &Track, lang: &str) -> bool {
    languages::of_track(t.lang.as_deref(), t.title.as_deref())
        .is_some_and(|l| l == languages::canon(lang))
}

/// A track meant to carry the dialogue rather than the signs, the songs, a forced line or
/// a commentary. Nothing in the title is the ordinary case, so it says yes, unless the file
/// flags the track forced: a release that names both English tracks "English" marks the
/// signs-only one that way and no other.
fn is_dialogue(t: &Track) -> bool {
    let title = t.title.as_deref().unwrap_or("").to_ascii_lowercase();
    !t.forced
        && !["signs", "songs", "forced", "commentary"]
            .iter()
            .any(|w| title.contains(w))
}

/// Two optional tags are the same when both are missing, or both are there and `eq` says so.
fn same_opt(a: Option<&str>, b: Option<&str>, eq: fn(&str, &str) -> bool) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => eq(a, b),
        (None, None) => true,
        _ => false,
    }
}

/// A track a ref's `nth` counts among: same place (sidecar or embedded), language, title
/// and forced flag. Storing and looking up both go through here, so `nth` names the same
/// track both times. The caller has already kept to one kind, audio or sub.
fn is_twin(
    t: &Track,
    external: bool,
    lang: Option<&str>,
    title: Option<&str>,
    forced: bool,
) -> bool {
    t.external == external
        && t.forced == forced
        && same_opt(t.lang.as_deref(), lang, same_lang)
        && same_opt(t.title.as_deref(), title, str::eq_ignore_ascii_case)
}

/// The stored choice against what this file actually carries, loosening a step at a time:
/// the nth of its exact twins; then kind, language and title; then kind and language; then
/// the language alone. Every loose step takes a track with the stored forced flag before
/// one without, so a pick of the full track never lands on a signs-only one when the
/// full one is there.
fn by_ref<'a>(tracks: &'a [Track], kind: &str, r: &TrackRef) -> Option<&'a Track> {
    let of_kind: Vec<&Track> = tracks.iter().filter(|t| t.kind == kind).collect();
    let external = r.kind == TrackKind::Sidecar;
    let kind_ok = |t: &Track| t.external == external;
    // A choice made on an undetermined track finds the next file's undetermined one
    let tongue = |t: &Track, l: &str| {
        if languages::canon(l).is_empty() {
            t.lang.as_deref().is_some_and(|x| same_lang(x, l))
        } else {
            lang_matches(t, l)
        }
    };
    let lang_ok = |t: &Track| match &r.language {
        Some(l) => tongue(t, l),
        None => t.lang.is_none(),
    };
    let title_ok = |t: &Track| {
        r.title
            .as_deref()
            .is_none_or(|x| x.eq_ignore_ascii_case(t.title.as_deref().unwrap_or("")))
    };
    let lang_alone = |t: &Track| r.language.as_deref().is_some_and(|l| tongue(t, l));
    let prefer_forced = |ok: &dyn Fn(&Track) -> bool| {
        of_kind
            .iter()
            .copied()
            .find(|t| ok(t) && t.forced == r.forced)
            .or_else(|| of_kind.iter().copied().find(|t| ok(t)))
    };
    let twins: Vec<&Track> = of_kind
        .iter()
        .copied()
        .filter(|t| {
            is_twin(
                t,
                external,
                r.language.as_deref(),
                r.title.as_deref(),
                r.forced,
            )
        })
        .collect();
    twins
        .get(r.nth as usize)
        .or(twins.first())
        .copied()
        .or_else(|| prefer_forced(&|t| kind_ok(t) && lang_ok(t) && title_ok(t)))
        .or_else(|| prefer_forced(&|t| kind_ok(t) && lang_ok(t)))
        .or_else(|| prefer_forced(&lang_alone))
}

pub fn pick(tracks: &[Track], choice: &TrackChoice, defaults: &SubtitleDefaults) -> Pick {
    let subs: Vec<&Track> = tracks.iter().filter(|t| t.kind == "sub").collect();
    let audio: Vec<&Track> = tracks.iter().filter(|t| t.kind == "audio").collect();

    // A stored track that this file still has wins outright; one it no longer has falls
    // through to the language orders rather than leaving the file unsubbed.
    let stored = match &choice.subtitle {
        Some(SubtitleChoice::Track { track }) => by_ref(tracks, "sub", track),
        _ => None,
    };
    let sid = match &choice.subtitle {
        Some(SubtitleChoice::Off) => None,
        _ => stored.map(|t| t.id).or_else(|| {
            defaults
                .subtitle_languages
                .iter()
                .find_map(|lang| {
                    let in_lang: Vec<&Track> = subs
                        .iter()
                        .copied()
                        .filter(|t| lang_matches(t, lang))
                        .collect();
                    if in_lang.is_empty() {
                        return None;
                    }
                    in_lang
                        .iter()
                        .copied()
                        .find(|t| t.external && is_dialogue(t))
                        .or_else(|| in_lang.iter().copied().find(|t| t.external))
                        .or_else(|| in_lang.iter().copied().find(|t| is_dialogue(t)))
                        .or_else(|| in_lang.first().copied())
                        .map(|t| t.id)
                })
                .or_else(|| subs.first().map(|t| t.id))
        }),
    };

    let aid = choice
        .audio
        .as_ref()
        .and_then(|r| by_ref(tracks, "audio", r))
        .map(|t| t.id)
        .or_else(|| {
            defaults.audio_languages.iter().find_map(|lang| {
                audio
                    .iter()
                    .copied()
                    .find(|t| lang_matches(t, lang))
                    .map(|t| t.id)
            })
        })
        .or_else(|| {
            audio
                .iter()
                .copied()
                .find(|t| t.default)
                .or_else(|| audio.first().copied())
                .map(|t| t.id)
        });

    Pick { aid, sid }
}

/// The ref a pick is stored as. `tracks` is the file's whole list, which places the track
/// among its twins: the tracks of its kind with the same language, title and forced flag.
pub fn track_ref(tracks: &[Track], t: &Track) -> TrackRef {
    let nth = tracks
        .iter()
        .filter(|o| {
            o.kind == t.kind
                && is_twin(
                    o,
                    t.external,
                    t.lang.as_deref(),
                    t.title.as_deref(),
                    t.forced,
                )
        })
        .position(|o| o.id == t.id)
        .unwrap_or(0) as u32;
    TrackRef {
        kind: if t.external {
            TrackKind::Sidecar
        } else {
            TrackKind::Embedded
        },
        language: t.lang.clone(),
        title: t.title.clone(),
        forced: t.forced,
        nth,
    }
}

/// A track as the picker names it: its title, the language it is in when the title does not
/// say so already, and "(file)" for a sidecar beside the video. "Full Dialogue · English",
/// "English (file)", "Spanish", "Track 2".
pub fn label(t: &Track) -> String {
    // A tag not in the list still names the language, as the tag itself
    let lang = t
        .lang
        .as_deref()
        .filter(|code| *code != "und")
        .map(|code| languages::name(code).unwrap_or_else(|| code.to_string()));
    let mut out = match (&t.title, lang) {
        // A title that only repeats the language ("Simplified" on Chinese (Simplified)) says
        // it once, as the language
        (Some(title), Some(lang)) if lang.to_lowercase().contains(&title.to_lowercase()) => lang,
        (Some(title), Some(lang)) if !title.to_lowercase().contains(&lang.to_lowercase()) => {
            format!("{title} · {lang}")
        }
        (Some(title), _) => title.clone(),
        (None, Some(lang)) => lang,
        (None, None) => tr(
            "core-playback-track-number",
            &[("number", t.id.to_string().into())],
        ),
    };
    if t.external {
        out = tr("core-playback-track-file", &[("label", out.into())]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use anibeam_contract::{SubtitleChoice, SubtitleDefaults, TrackChoice, TrackKind, TrackRef};
    use serde_json::json;

    fn list() -> Vec<Track> {
        parse(&json!([
            { "id": 1, "type": "video" },
            { "id": 1, "type": "audio", "lang": "jpn", "title": "Japanese", "default": true },
            { "id": 2, "type": "audio", "lang": "eng", "title": "English Dub" },
            { "id": 1, "type": "sub", "lang": "eng", "title": "Signs & Songs" },
            { "id": 2, "type": "sub", "lang": "eng", "title": "Full Dialogue" },
            { "id": 3, "type": "sub", "lang": "eng", "title": "English", "external": true, "external-filename": "/x/ep.en.srt" },
            { "id": 4, "type": "sub", "lang": "spa" }
        ]))
    }

    fn defaults() -> SubtitleDefaults {
        SubtitleDefaults::default()
    }

    #[test]
    fn language_orders_prefer_a_sidecar_and_dialogue_and_the_first_audio_match() {
        let p = pick(&list(), &TrackChoice::default(), &defaults());
        assert_eq!(
            p.sid,
            Some(3),
            "the sidecar beats the embedded English tracks"
        );
        assert_eq!(p.aid, Some(1), "ja is first in the audio order");
        let no_sidecar: Vec<Track> = list().into_iter().filter(|t| !t.external).collect();
        assert_eq!(
            pick(&no_sidecar, &TrackChoice::default(), &defaults()).sid,
            Some(2),
            "dialogue beats signs"
        );
        let mut d = defaults();
        d.subtitle_languages = vec!["es".into()];
        d.audio_languages = vec!["en".into()];
        let p = pick(&list(), &TrackChoice::default(), &d);
        assert_eq!(
            (p.aid, p.sid),
            (Some(2), Some(4)),
            "two letter codes match three letter tags"
        );
        // With nothing matching, the first subtitle and the default audio play.
        d.subtitle_languages = vec!["fr".into()];
        d.audio_languages = vec!["fr".into()];
        let p = pick(&list(), &TrackChoice::default(), &d);
        assert_eq!((p.aid, p.sid), (Some(1), Some(1)));
    }

    #[test]
    fn a_track_choice_wins_by_kind_language_and_title_then_loosens() {
        let exact = TrackChoice {
            audio: Some(TrackRef {
                kind: TrackKind::Embedded,
                language: Some("eng".into()),
                title: Some("English Dub".into()),
                forced: false,
                nth: 0,
            }),
            subtitle: Some(SubtitleChoice::Track {
                track: TrackRef {
                    kind: TrackKind::Embedded,
                    language: Some("en".into()),
                    title: Some("Signs & Songs".into()),
                    forced: false,
                    nth: 0,
                },
            }),
        };
        let p = pick(&list(), &exact, &defaults());
        assert_eq!((p.aid, p.sid), (Some(2), Some(1)));
        let loose = TrackChoice {
            audio: None,
            subtitle: Some(SubtitleChoice::Track {
                track: TrackRef {
                    kind: TrackKind::Sidecar,
                    language: Some("en".into()),
                    title: Some("gone".into()),
                    forced: false,
                    nth: 0,
                },
            }),
        };
        assert_eq!(
            pick(&list(), &loose, &defaults()).sid,
            Some(3),
            "kind and language match when the title is gone"
        );
        let lang_only = TrackChoice {
            audio: None,
            subtitle: Some(SubtitleChoice::Track {
                track: TrackRef {
                    kind: TrackKind::Embedded,
                    language: Some("es".into()),
                    title: None,
                    forced: false,
                    nth: 0,
                },
            }),
        };
        assert_eq!(pick(&list(), &lang_only, &defaults()).sid, Some(4));
        let off = TrackChoice {
            audio: None,
            subtitle: Some(SubtitleChoice::Off),
        };
        assert_eq!(
            pick(&list(), &off, &defaults()).sid,
            None,
            "off applies as off"
        );
    }

    #[test]
    fn a_choice_on_an_undetermined_track_survives_a_new_title() {
        let file = |title: &str| {
            parse(&json!([
                { "id": 1, "type": "sub", "lang": "eng", "title": "Signs" },
                { "id": 2, "type": "sub", "lang": "und", "title": title }
            ]))
        };
        let choice = stored(&file("Ep 01 subs"), 2);
        assert_eq!(pick(&file("Ep 02 subs"), &choice, &defaults()).sid, Some(2));
    }

    /// The Judas layout from #727: two "English" subtitles, the first forced and signs only,
    /// and two "French" ones told apart by nothing but their order.
    fn twins() -> Vec<Track> {
        parse(&json!([
            { "id": 1, "type": "audio", "lang": "jpn", "title": "Japanese", "default": true },
            { "id": 2, "type": "audio", "lang": "eng", "title": "English" },
            { "id": 1, "type": "sub", "lang": "eng", "title": "English", "forced": true, "default": true },
            { "id": 2, "type": "sub", "lang": "eng", "title": "English" },
            { "id": 3, "type": "sub", "lang": "fre", "title": "French" },
            { "id": 4, "type": "sub", "lang": "fre", "title": "French" }
        ]))
    }

    fn stored(tracks: &[Track], sid: i64) -> TrackChoice {
        let t = tracks
            .iter()
            .find(|t| t.kind == "sub" && t.id == sid)
            .unwrap();
        TrackChoice {
            audio: None,
            subtitle: Some(SubtitleChoice::Track {
                track: track_ref(tracks, t),
            }),
        }
    }

    #[test]
    fn a_pick_among_same_named_tracks_comes_back_as_that_track() {
        let t = twins();
        for sid in 1..=4 {
            assert_eq!(
                pick(&t, &stored(&t, sid), &defaults()).sid,
                Some(sid),
                "subtitle {sid} reopens as itself"
            );
        }
        // Through the store and back, as the next episode reads it
        let json = serde_json::to_string(&stored(&t, 4)).unwrap();
        let back: TrackChoice = serde_json::from_str(&json).unwrap();
        assert_eq!(pick(&t, &back, &defaults()).sid, Some(4));
    }

    #[test]
    fn a_choice_stored_before_the_forced_flag_finds_the_full_track() {
        let old: TrackChoice = serde_json::from_str(
            r#"{"audio":{"kind":"Embedded","language":"ja","title":"Japanese"},
                "subtitle":{"Track":{"track":{"kind":"Embedded","language":"en","title":"English"}}}}"#,
        )
        .unwrap();
        let p = pick(&twins(), &old, &defaults());
        assert_eq!((p.aid, p.sid), (Some(1), Some(2)));
    }

    #[test]
    fn a_loose_match_takes_the_full_track_over_its_forced_twin() {
        assert_eq!(
            pick(&twins(), &TrackChoice::default(), &defaults()).sid,
            Some(2),
            "the language order never takes the forced track as dialogue (#727)"
        );
        let untitled = TrackChoice {
            audio: None,
            subtitle: Some(SubtitleChoice::Track {
                track: TrackRef {
                    kind: TrackKind::Embedded,
                    language: Some("en".into()),
                    title: None,
                    forced: false,
                    nth: 0,
                },
            }),
        };
        assert_eq!(
            pick(&twins(), &untitled, &defaults()).sid,
            Some(2),
            "a ref with no title matches any title, and still skips the forced one"
        );
        let sidecar = TrackChoice {
            audio: None,
            subtitle: Some(SubtitleChoice::Track {
                track: TrackRef {
                    kind: TrackKind::Sidecar,
                    language: Some("en".into()),
                    title: Some("ep01.en".into()),
                    forced: false,
                    nth: 0,
                },
            }),
        };
        assert_eq!(
            pick(&twins(), &sidecar, &defaults()).sid,
            Some(2),
            "a sidecar pick on a file without one falls to the full embedded track"
        );
    }

    #[test]
    fn an_undetermined_tag_is_no_language_but_still_finds_its_own_ref() {
        let tracks = parse(&json!([
            { "id": 1, "type": "sub", "lang": "und", "title": "Unknown" },
            { "id": 2, "type": "sub", "lang": "eng", "title": "English" }
        ]));
        assert!(
            same_lang("und", "und") && !same_lang("und", "en"),
            "an undetermined tag is only ever itself"
        );
        assert!(
            !same_lang("sund", "s"),
            "the whole code is tested, so a code that spells und inside itself is left alone"
        );
        let stored = TrackChoice {
            audio: None,
            subtitle: Some(SubtitleChoice::Track {
                track: track_ref(&tracks, &tracks[0]),
            }),
        };
        assert_eq!(
            pick(&tracks, &stored, &defaults()).sid,
            Some(1),
            "a choice stored on an undetermined track finds it again"
        );
        assert_eq!(
            pick(&tracks, &TrackChoice::default(), &defaults()).sid,
            Some(2),
            "but the en order never reaches for it"
        );
    }
}
