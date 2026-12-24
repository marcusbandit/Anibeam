//! The player's own controls, as the Slint app and the desktop have them: the audio and
//! subtitle tracks, kept for the series as the desktop keeps them, and the speed, kept for
//! this file and the episodes Next and Previous open from it. A finger held on the picture
//! plays at twice the speed until it lifts, and never changes the speed that is kept.
//!
//! The subtitle and audio delays step by a tenth of a second and go back to 0 with the next
//! file. Mark watched marks the episode on the device that holds it, and says what the
//! trackers made of it.
//!
//! The page asks through `Ask::Control`, and hears what there is in [`Controls`], which
//! crosses with the rest of [`Shown`](super::Shown) and only when it changed.

use anibeam_core::playback::tracks::{self, Pick, Track};
use anibeam_core::{Call, CoreError, Refusal, Reply};
use anibeam_core::{SubtitleChoice, TrackChoice};
use serde::{Deserialize, Serialize};

use super::mpv::Mpv;
use super::{NOTICE_FOR, Player, act, word};

/// What the page asks of the controls.
#[derive(Debug, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Control {
    /// The audio track mpv numbers `id`.
    Audio {
        id: i64,
    },
    /// The subtitle track mpv numbers `id`, or none.
    Subtitles {
        #[serde(default)]
        id: Option<i64>,
    },
    Speed {
        to: f64,
    },
    /// A finger is held on the picture, or lifted.
    Hold {
        on: bool,
    },
    /// One delay moves by `by` seconds, or back to 0 with none.
    Delay {
        of: Delay,
        #[serde(default)]
        by: Option<f64>,
    },
    Mark,
}

/// The subtitles' delay or the sound's.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Delay {
    Subtitles,
    Audio,
}

/// What the controls show, beside the rest of the page.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Controls {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub audio: Vec<Row>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub subtitles: Vec<Row>,
    /// No subtitles show.
    #[serde(skip_serializing_if = "no")]
    pub subtitles_off: bool,
    /// The speed kept, left out at 1.
    #[serde(skip_serializing_if = "one")]
    pub speed: f64,
    #[serde(skip_serializing_if = "no")]
    pub holding: bool,
    /// The delays in seconds, left out at 0.
    #[serde(skip_serializing_if = "zero")]
    pub subtitle_delay: f64,
    #[serde(skip_serializing_if = "zero")]
    pub audio_delay: f64,
    /// An episode, not an extra: it can be marked watched.
    #[serde(skip_serializing_if = "no")]
    pub can_mark: bool,
}

/// Nothing to pick and the speed at 1, which crosses as nothing at all.
impl Default for Controls {
    fn default() -> Controls {
        Controls {
            audio: Vec::new(),
            subtitles: Vec::new(),
            subtitles_off: false,
            speed: 1.0,
            holding: false,
            subtitle_delay: 0.0,
            audio_delay: 0.0,
            can_mark: false,
        }
    }
}

/// One track in a picker.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Row {
    pub id: i64,
    pub label: String,
    #[serde(skip_serializing_if = "no")]
    pub on: bool,
}

/// The tracks mpv plays and whether a finger holds the picture.
#[derive(Debug, Default)]
pub struct Held {
    aid: Option<i64>,
    sid: Option<i64>,
    holding: bool,
    subtitle_delay: f64,
    audio_delay: f64,
}

impl Held {
    /// The core's pick, made when the file loaded.
    pub fn picked(&mut self, pick: &Pick) {
        self.aid = pick.aid;
        self.sid = pick.sid;
    }
}

/// A new file starts with no delay: mpv keeps the last file's otherwise.
pub fn start(m: &Mpv) {
    m.set("sub-delay", "0");
    m.set("audio-delay", "0");
}

/// The speeds the picker offers: the desktop's quarter steps over the useful range.
pub const SPEEDS: [f64; 8] = [0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0, 3.0];
/// What a held finger plays at.
const HELD_SPEED: f64 = 2.0;

/// Answers one ask on the open episode.
pub fn ask(p: &mut Player, m: &Mpv, c: Control) {
    match c {
        Control::Audio { id } => {
            let Some(t) = find(&p.tracks, "audio", id) else {
                return;
            };
            m.set("aid", &id.to_string());
            p.held.aid = Some(id);
            p.session.track_choice.audio = Some(tracks::track_ref(&p.tracks, &t));
            keep(p);
        }
        Control::Subtitles { id: None } => {
            m.set("sid", "no");
            p.held.sid = None;
            p.session.track_choice.subtitle = Some(SubtitleChoice::Off);
            keep(p);
        }
        Control::Subtitles { id: Some(id) } => {
            let Some(t) = find(&p.tracks, "sub", id) else {
                return;
            };
            m.set("sid", &id.to_string());
            p.held.sid = Some(id);
            p.session.track_choice.subtitle = Some(SubtitleChoice::Track {
                track: tracks::track_ref(&p.tracks, &t),
            });
            keep(p);
        }
        Control::Speed { to } => {
            let Some(to) = SPEEDS.iter().copied().find(|s| (s - to).abs() < 0.01) else {
                return;
            };
            p.speed = to;
            if !p.held.holding {
                m.set("speed", &to.to_string());
            }
        }
        Control::Hold { on } => {
            if on == p.held.holding {
                return;
            }
            p.held.holding = on;
            let speed = if on { HELD_SPEED } else { p.speed };
            m.set("speed", &speed.to_string());
        }
        Control::Delay { of, by } => {
            let now = match of {
                Delay::Subtitles => &mut p.held.subtitle_delay,
                Delay::Audio => &mut p.held.audio_delay,
            };
            // Hundredths, so a step from a fine value moves by exactly a tenth
            let to = by.map_or(0.0, |by| ((*now + by) * 100.0).round() / 100.0);
            *now = to;
            let (property, line) = match of {
                Delay::Subtitles => ("sub-delay", "player-sub-delay-now"),
                Delay::Audio => ("audio-delay", "player-audio-delay-now"),
            };
            m.set(property, &to.to_string());
            p.flash(word(line, &[("value", seconds(to))]), None, NOTICE_FOR);
        }
        Control::Mark => mark(p),
    }
}

/// `+0.1 s`, `-0.25 s`, `0.0 s`: a delay as the sheet and the notice write it.
pub fn seconds(v: f64) -> String {
    let r = (v * 100.0).round() / 100.0;
    let value = if r == 0.0 {
        "0.0".to_string()
    } else {
        let sign = if r > 0.0 { "+" } else { "" };
        let fine = (r * 10.0 - (r * 10.0).round()).abs() > 1e-6;
        if fine {
            format!("{sign}{r:.2}")
        } else {
            format!("{sign}{r:.1}")
        }
    };
    word("phone-player-delay-seconds", &[("value", value)])
}

/// Marks the episode watched where it lives, then says how it went. The session carries
/// the file, not the episode's number, so the series is read for it, on a thread of its own.
fn mark(p: &Player) {
    if p.session.is_extra {
        return;
    }
    let (series, file, session) = (p.session.series, p.session.file, p.session.session);
    let _ = std::thread::Builder::new()
        .name("player-mark".into())
        .spawn(move || {
            let Some(core) = crate::open::opened() else {
                return;
            };
            let line = match marked(core, series, file) {
                Ok(()) => word("player-marked-watched", &[]),
                Err(CoreError::Refused { reason }) => {
                    word("player-not-tracked-why", &[("reason", refusal(&reason))])
                }
                Err(e) => e.to_string(),
            };
            act(|p, _| {
                if p.session.session == session {
                    p.flash(line, None, NOTICE_FOR);
                }
            });
        });
}

fn marked(core: &anibeam_core::Core, series: u64, file: u64) -> Result<(), CoreError> {
    let number = match core.call(Call::GetSeries { series })? {
        Reply::SeriesDetail { detail } => detail
            .episodes
            .iter()
            .find(|e| e.file == file)
            .map(|e| e.number),
        _ => None,
    };
    let Some(episode) = number else {
        return Err(CoreError::Refused {
            reason: Refusal::Extra,
        });
    };
    core.call(Call::MarkEpisode { series, episode }).map(|_| ())
}

/// Why a mark was refused, in the words the Slint app uses.
fn refusal(r: &Refusal) -> String {
    let id = match r {
        Refusal::Hidden => "refusal-hidden",
        // The phone matches from the show's page; the shared words name the desktop's Show info
        Refusal::NoMatch => "phone-player-refusal-no-match",
        Refusal::NotNewer => "refusal-not-newer",
        Refusal::Extra => "refusal-extra",
        Refusal::Unmatched => "refusal-unmatched",
        Refusal::OnDisk => "refusal-on-disk",
    };
    word(id, &[])
}

/// The choice goes to the core for the series, which tells a computer's series to it.
fn keep(p: &Player) {
    let TrackChoice { audio, subtitle } = p.session.track_choice.clone();
    super::call(Call::SetTrackChoice {
        series: p.session.series,
        audio,
        subtitle,
    });
}

fn find(all: &[Track], kind: &str, id: i64) -> Option<Track> {
    all.iter().find(|t| t.kind == kind && t.id == id).cloned()
}

/// What the controls show for `p`.
pub fn shown(p: &Player) -> Controls {
    Controls {
        can_mark: !p.session.is_extra,
        ..controls(&p.tracks, &p.held, p.speed)
    }
}

fn controls(all: &[Track], held: &Held, speed: f64) -> Controls {
    let rows = |kind: &str, on: Option<i64>| -> Vec<Row> {
        all.iter()
            .filter(|t| t.kind == kind)
            .map(|t| Row {
                id: t.id,
                label: tracks::label(t),
                on: Some(t.id) == on,
            })
            .collect()
    };
    let subtitles = rows("sub", held.sid);
    Controls {
        audio: rows("audio", held.aid),
        subtitles_off: !subtitles.is_empty() && held.sid.is_none(),
        subtitles,
        speed,
        holding: held.holding,
        subtitle_delay: held.subtitle_delay,
        audio_delay: held.audio_delay,
        can_mark: false,
    }
}

fn no(b: &bool) -> bool {
    !*b
}

fn zero(v: &f64) -> bool {
    *v == 0.0
}

fn one(v: &f64) -> bool {
    (*v - 1.0).abs() < f64::EPSILON
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(id: i64, kind: &str, lang: &str) -> Track {
        Track {
            id,
            kind: kind.into(),
            lang: Some(lang.into()),
            title: None,
            default: false,
            forced: false,
            external: false,
        }
    }

    #[test]
    fn asks_read_as_the_page_writes_them() {
        let read = |s: &str| serde_json::from_str::<Control>(s).unwrap();
        assert_eq!(read(r#"{"audio":{"id":2}}"#), Control::Audio { id: 2 });
        assert_eq!(read(r#"{"subtitles":{}}"#), Control::Subtitles { id: None });
        assert_eq!(
            read(r#"{"subtitles":{"id":3}}"#),
            Control::Subtitles { id: Some(3) }
        );
        assert_eq!(read(r#"{"speed":{"to":1.5}}"#), Control::Speed { to: 1.5 });
        assert_eq!(read(r#"{"hold":{"on":true}}"#), Control::Hold { on: true });
        assert_eq!(
            read(r#"{"delay":{"of":"subtitles","by":-0.1}}"#),
            Control::Delay {
                of: Delay::Subtitles,
                by: Some(-0.1)
            }
        );
        assert_eq!(
            read(r#"{"delay":{"of":"audio"}}"#),
            Control::Delay {
                of: Delay::Audio,
                by: None
            }
        );
        assert_eq!(read(r#""mark""#), Control::Mark);
    }

    #[test]
    fn delays_read_with_their_sign_and_tenths() {
        assert_eq!(seconds(0.0), "0.0 s");
        assert_eq!(seconds(0.1), "+0.1 s");
        assert_eq!(seconds(-0.25), "-0.25 s");
        assert_eq!(seconds(0.30000000000000004), "+0.3 s");
    }

    #[test]
    fn the_rows_mark_what_plays_and_a_plain_file_sends_nothing() {
        assert_eq!(
            serde_json::to_string(&controls(&[], &Held::default(), 1.0)).unwrap(),
            "{}"
        );
        let all = [
            track(1, "video", "und"),
            track(1, "audio", "jpn"),
            track(2, "audio", "eng"),
            track(1, "sub", "eng"),
        ];
        let held = Held {
            aid: Some(2),
            sid: None,
            holding: true,
            ..Held::default()
        };
        let c = controls(&all, &held, 1.5);
        assert_eq!(c.audio.len(), 2);
        assert!(!c.audio[0].on && c.audio[1].on);
        assert_eq!(c.subtitles.len(), 1);
        assert!(c.subtitles_off);
        let json = serde_json::to_string(&c).unwrap();
        assert!(json.contains(r#""speed":1.5"#), "{json}");
        assert!(json.contains(r#""holding":true"#), "{json}");
    }
}
