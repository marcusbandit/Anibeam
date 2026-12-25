//! What the player page draws, as it crosses to Kotlin. Everything but the position comes
//! here, whole, and only when it changed; the position goes on its own, as two numbers, a
//! few times a second (`Sink::at`). A field that is empty or off is left out.

use serde::Serialize;

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Shown {
    /// The file playing now: the one asked for, or the episode the player moved on to.
    pub file: u64,
    /// Opening: no session yet, or the file is not loaded.
    #[serde(skip_serializing_if = "no")]
    pub waiting: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub title: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub episode: String,
    #[serde(skip_serializing_if = "zero")]
    pub duration: f64,
    #[serde(skip_serializing_if = "no")]
    pub paused: bool,
    #[serde(skip_serializing_if = "no")]
    pub buffering: bool,
    /// At the end with nothing counting: the last frame stays, with Replay on it.
    #[serde(skip_serializing_if = "no")]
    pub replay: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "no")]
    pub prev: bool,
    #[serde(skip_serializing_if = "no")]
    pub next: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_up: Option<NextUp>,
    /// The Skip chip's words while the position is in a window.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skip: Option<String>,
    /// The skip windows, drawn on the seek bar.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub bands: Vec<[f64; 2]>,
    /// Chapter starts, in seconds.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub chapters: Vec<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notice: Option<Notice>,
    /// The rewatch question (#1915) while it is up: `true` once pressed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rewatch: Option<bool>,
    /// The rating prompt once the last episode is marked.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rate: Option<RateAsk>,
    /// The tracks and the speed (`controls.rs`).
    #[serde(flatten)]
    pub controls: super::controls::Controls,
}

/// The pill that rises at the credits.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct NextUp {
    pub label: String,
    /// The countdown runs: the next episode starts in [`COUNT_SECS`](super::COUNT) seconds.
    #[serde(skip_serializing_if = "no")]
    pub counting: bool,
}

/// The show the rating prompt asks about: its title only when another show is on by now.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct RateAsk {
    pub series: u64,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub title: String,
}

/// A line that comes and goes, with a way to take back what it says happened.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Notice {
    pub line: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub undo: Option<String>,
}

fn no(b: &bool) -> bool {
    !*b
}

fn zero(v: &f64) -> bool {
    *v == 0.0
}

/// `1:02:03`, `4:05`: a time in the episode as the page shows it.
pub fn clock(secs: f64) -> String {
    let s = secs.max(0.0) as u64;
    let (h, m, s) = (s / 3600, s / 60 % 60, s % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_off_does_not_cross() {
        let shown = Shown {
            file: 7,
            title: "Paper Comet".into(),
            ..Shown::default()
        };
        assert_eq!(
            serde_json::to_string(&shown).unwrap(),
            r#"{"file":7,"title":"Paper Comet"}"#
        );
    }

    #[test]
    fn times_read_as_a_clock() {
        assert_eq!(clock(0.0), "0:00");
        assert_eq!(clock(65.4), "1:05");
        assert_eq!(clock(3723.0), "1:02:03");
        assert_eq!(clock(-3.0), "0:00");
    }
}
