//! The player's own controls, as the Slint app and the desktop have them: the audio and
//! subtitle tracks, kept for the series as the desktop keeps them, and the speed, kept for
//! this file and the episodes Next and Previous open from it. A finger held on the picture
//! plays at twice the speed until it lifts, and never changes the speed that is kept.
//!
//! The page asks through `Ask::Control`, and hears what there is in [`Controls`], which
//! crosses with the rest of [`Shown`](super::Shown) and only when it changed.

use anibeam_core::Call;
use anibeam_core::playback::tracks::{self, Pick, Track};
use anibeam_core::{SubtitleChoice, TrackChoice};
use serde::{Deserialize, Serialize};

use super::Player;
use super::mpv::Mpv;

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
}

/// What the controls show, beside the rest of the page.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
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
}

impl Held {
    /// The core's pick, made when the file loaded.
    pub fn picked(&mut self, pick: &Pick) {
        self.aid = pick.aid;
        self.sid = pick.sid;
    }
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
    }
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
    controls(&p.tracks, &p.held, p.speed)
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
    }
}

fn no(b: &bool) -> bool {
    !*b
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
