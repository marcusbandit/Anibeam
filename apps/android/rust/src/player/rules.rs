//! The desktop's auto-skip and auto-next rules, as the Slint app carries them, apart from mpv
//! and the page so they can be tested on their own. Auto-skip fires once per kind and Undo
//! disarms it; a seek that lands inside a window never skips out of it. The next pill rises
//! at the outro, or eight seconds from the end with none, and counts from the outro's end or
//! three seconds from the end.

use anibeam_core::{AutoSkip, SkipKind, SkipWindow};

#[derive(Debug, Default)]
pub struct Rules {
    pub duration: f64,
    pub position: f64,
    pub loaded: bool,
    pub windows: Vec<SkipWindow>,
    pub auto: AutoSkip,
    pub has_next: bool,
    /// Armed per kind for the length of the session; Undo disarms its kind for good.
    armed: [bool; 2],
    /// A seek put the position inside the window: the frames that follow must not skip out.
    landed: [bool; 2],
    last: Option<f64>,
    pub next_visible: bool,
    pub next_counting: bool,
    pub next_dismissed: bool,
    /// A watch together room drives the player: nobody leaves the others in the outro, so
    /// the count waits for the last seconds.
    pub roomed: bool,
}

/// What a new position asks the player to do.
#[derive(Debug, PartialEq)]
pub enum Step {
    /// Auto-skip: seek to `to` and offer Undo back to `undo`.
    Skip {
        to: f64,
        undo: f64,
        kind: SkipKind,
    },
    StartCount,
    StopCount,
}

fn slot(kind: &SkipKind) -> usize {
    match kind {
        SkipKind::Intro => 0,
        SkipKind::Outro => 1,
    }
}

impl Rules {
    pub fn new(windows: Vec<SkipWindow>, auto: AutoSkip, has_next: bool) -> Rules {
        Rules {
            windows,
            auto,
            has_next,
            armed: [true, true],
            ..Rules::default()
        }
    }

    pub fn window(&self, kind: SkipKind) -> Option<&SkipWindow> {
        self.windows.iter().find(|w| w.kind == kind)
    }

    fn inside(w: Option<&SkipWindow>, t: f64) -> bool {
        w.is_some_and(|w| t >= w.start && t < w.end)
    }

    /// The window the position is in, for the Skip chip.
    pub fn current(&self) -> Option<&SkipWindow> {
        [SkipKind::Intro, SkipKind::Outro]
            .into_iter()
            .filter_map(|k| self.window(k))
            .find(|w| Self::inside(Some(w), self.position))
    }

    pub fn disarm(&mut self, kind: &SkipKind) {
        self.armed[slot(kind)] = false;
    }

    /// The position moved: auto-skip, then the next pill and its countdown.
    pub fn moved(&mut self, t: f64) -> Vec<Step> {
        self.position = t;
        let jumped = self.last.is_some_and(|l| (t - l).abs() > 2.0);
        self.last = Some(t);
        let mut steps = Vec::new();
        for (kind, on) in [
            (SkipKind::Intro, self.auto.intro),
            (SkipKind::Outro, self.auto.outro),
        ] {
            let Some(w) = self.window(kind).cloned() else {
                continue;
            };
            let i = slot(&kind);
            if !Self::inside(Some(&w), t) {
                self.landed[i] = false;
                continue;
            }
            if jumped {
                self.landed[i] = true;
                continue;
            }
            if !on || !self.armed[i] || self.landed[i] {
                continue;
            }
            self.armed[i] = false;
            steps.push(Step::Skip {
                to: w.end + 1.0,
                undo: w.start,
                kind,
            });
        }
        steps.extend(self.update_next());
        steps
    }

    /// The pill appears when the outro starts, or eight seconds from the end with no outro;
    /// the countdown starts at the outro's end when the outro runs to the end of the file,
    /// else three seconds from the end. A seek back out of the counting zone stops it.
    pub fn update_next(&mut self) -> Option<Step> {
        if !self.has_next || self.next_dismissed || !self.loaded || self.duration <= 0.0 {
            self.next_visible = false;
            return self.stop_count();
        }
        let t = self.position;
        let remaining = self.duration - t;
        let outro = self.window(SkipKind::Outro).cloned();
        let count = outro
            .as_ref()
            .is_some_and(|o| !self.roomed && self.duration - o.end < 20.0 && t >= o.end)
            || remaining <= 3.0;
        let step = if count && !self.next_counting {
            self.next_counting = true;
            Some(Step::StartCount)
        } else if !count && self.next_counting {
            self.stop_count()
        } else {
            None
        };
        self.next_visible =
            self.next_counting || outro.map(|o| t >= o.start).unwrap_or(remaining <= 8.0);
        step
    }

    pub fn stop_count(&mut self) -> Option<Step> {
        if self.next_counting {
            self.next_counting = false;
            return Some(Step::StopCount);
        }
        None
    }

    pub fn stay(&mut self) {
        self.next_dismissed = true;
        self.next_visible = false;
        self.next_counting = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anibeam_core::SkipSource;

    fn w(kind: SkipKind, start: f64, end: f64) -> SkipWindow {
        SkipWindow {
            kind,
            start,
            end,
            source: SkipSource::Chapters,
        }
    }

    fn rules(windows: Vec<SkipWindow>, intro: bool) -> Rules {
        let mut r = Rules::new(
            windows,
            AutoSkip {
                intro,
                outro: false,
            },
            true,
        );
        r.loaded = true;
        r.duration = 1420.0;
        r
    }

    #[test]
    fn auto_skip_fires_once_on_playing_into_the_intro() {
        let mut r = rules(vec![w(SkipKind::Intro, 60.0, 150.0)], true);
        assert!(r.moved(59.5).is_empty());
        assert_eq!(
            r.moved(60.2),
            vec![Step::Skip {
                to: 151.0,
                undo: 60.0,
                kind: SkipKind::Intro
            }]
        );
        // Undo seeks back to the start; disarmed, playing on does not skip again.
        assert!(r.moved(60.0).is_empty());
        assert!(r.moved(61.0).is_empty());
    }

    #[test]
    fn a_seek_into_a_window_does_not_skip_out_of_it() {
        let mut r = rules(vec![w(SkipKind::Intro, 60.0, 150.0)], true);
        r.moved(10.0);
        assert!(r.moved(100.0).is_empty(), "the seek landed inside");
        assert!(r.moved(100.5).is_empty(), "and the frames after it stay");
    }

    #[test]
    fn auto_skip_off_leaves_the_chip_only() {
        let mut r = rules(vec![w(SkipKind::Intro, 60.0, 150.0)], false);
        r.moved(59.8);
        assert!(r.moved(60.3).is_empty());
        assert_eq!(r.current().map(|w| w.kind), Some(SkipKind::Intro));
    }

    #[test]
    fn the_next_pill_rises_at_the_outro_and_counts_at_its_end() {
        let mut r = rules(vec![w(SkipKind::Outro, 1300.0, 1410.0)], false);
        r.moved(1290.0);
        assert!(!r.next_visible);
        r.moved(1300.5);
        assert!(r.next_visible && !r.next_counting);
        assert_eq!(r.moved(1410.2), vec![Step::StartCount]);
        // A seek back out of the zone stops the countdown.
        assert_eq!(r.moved(1200.0), vec![Step::StopCount]);
        assert!(!r.next_visible);
    }

    #[test]
    fn with_no_outro_the_pill_rises_eight_seconds_from_the_end() {
        let mut r = rules(vec![], false);
        r.moved(1411.0);
        assert!(!r.next_visible);
        r.moved(1412.5);
        assert!(r.next_visible && !r.next_counting);
        assert_eq!(r.moved(1417.5), vec![Step::StartCount]);
        r.stay();
        assert!(r.moved(1418.0).is_empty());
        assert!(!r.next_visible);
    }

    #[test]
    fn the_last_episode_has_no_pill() {
        let mut r = rules(vec![], false);
        r.has_next = false;
        r.moved(1418.0);
        assert!(!r.next_visible && !r.next_counting);
    }
}
