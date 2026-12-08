//! The picture inside the frame (#1632). Many film encodes are 16:9 on disk with
//! a 2.35:1 picture between burned-in black bars: 1920x1080, of which 1920x816
//! is picture and 132 px above and below are black. The player only knows the
//! frame, so on a screen wider than 16:9 it draws bars at the sides and keeps
//! the black ones above and below. Cropping to the picture lets it fill the
//! screen. Bars at the sides (a 4:3 picture in a 16:9 frame) come out of the
//! same scan.
//!
//! A file is scanned once, when it first plays: ffprobe reads its frame size
//! and runtime, then ffmpeg's `cropdetect` looks at a few frames in each of
//! [`WINDOWS`] windows spread over the runtime, clear of the first and last
//! [`EDGE`] (logos, credits). The threshold is a fraction of full scale, since
//! an absolute one finds no bars in 10-bit video, whose black sits at 64. The
//! answer most windows give wins ([`pick`]), each axis on its own: a dark
//! scene reads as a smaller picture and is outvoted, bars thinner than
//! [`NOISE`] of a side are none, and windows that disagree too much, or that
//! saw picture outside the winner, mean no crop, so a scan never cuts off
//! real picture.
//!
//! What a scan found is kept under `<cache>/crops/`, one small file per video
//! named for its path, size and mtime like the episode frames, a file with no
//! bars included, so the next play knows before the first frame. One ffmpeg
//! runs at a time, at the lowest priority, and a machine without ffmpeg says
//! so once in the trace and scans nothing.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anibeam_contract::*;
use anibeam_foundation::services::Services;
use anibeam_foundation::sync::recover;
use anibeam_library::frames;
use tokio::process::Command;

use crate::session::Sessions;

/// Windows sampled per file.
pub const WINDOWS: usize = 30;
/// The share of the runtime left out at each end: logos and credits.
pub const EDGE: f64 = 0.05;
/// Frames decoded per window. `cropdetect` skips the first two it sees, so
/// this leaves two to measure.
const FRAMES_PER_WINDOW: u32 = 4;
/// Bars thinner than this share of a side, both together, are none: an
/// encode's edge pixels, not a letterbox.
pub const NOISE: f64 = 0.01;
/// Fewer answers than this and the scan says nothing: it is tried again on a
/// later launch.
pub const MIN_ANSWERS: usize = WINDOWS / 3;
/// How long one ffprobe or ffmpeg run may take.
const RUN_LIMIT: Duration = Duration::from_secs(30);

/// What a scan settled on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Picked {
    /// Black bars, and the picture inside them.
    Bars(PictureCrop),
    /// The whole frame is picture, or the windows did not agree well enough to
    /// crop safely. Kept, so the file is not scanned again.
    Full,
    /// Too few windows answered to say. Not kept: tried again next launch.
    Unsure,
}

/// The sample times, in seconds, for a runtime of `duration` seconds: the
/// middle of each of [`WINDOWS`] equal slices of the runtime between the
/// first and the last [`EDGE`].
pub fn window_times(duration: f64) -> Vec<f64> {
    (0..WINDOWS)
        .map(|i| duration * (EDGE + (1.0 - 2.0 * EDGE) * (i as f64 + 0.5) / WINDOWS as f64))
        .collect()
}

/// The last `crop=W:H:X:Y` `cropdetect` printed in `log`, which with the
/// filter's default of never resetting is the box around every frame it
/// measured. None when it printed none, or one with a negative number in it,
/// which is what an all black frame gives.
pub fn parse(log: &str) -> Option<PictureCrop> {
    let line = log.lines().rev().find(|l| l.contains("crop="))?;
    let at = line.rfind("crop=")?;
    let rest = &line[at + "crop=".len()..];
    let rest = rest.split_whitespace().next()?;
    let mut parts = rest.split(':').map(|p| p.parse::<u32>().ok());
    let crop = PictureCrop {
        w: parts.next()??,
        h: parts.next()??,
        x: parts.next()??,
        y: parts.next()??,
    };
    parts.next().is_none().then_some(crop)
}

/// Settles on the picture from every window's answer, for a frame of
/// `width` by `height`. Answers that do not fit in the frame are dropped.
/// The two axes are settled apart ([`axis`]), since a scene dark at its sides
/// narrows a window's answer across while its bars above and below still read
/// true. The picture must keep at least a third of the frame. Otherwise, or
/// when either axis is in doubt, the frame is shown whole.
pub fn pick(width: u32, height: u32, answers: &[PictureCrop]) -> Picked {
    if width == 0 || height == 0 {
        return Picked::Unsure;
    }
    let valid: Vec<&PictureCrop> = answers
        .iter()
        .filter(|c| c.w > 0 && c.h > 0 && c.x + c.w <= width && c.y + c.h <= height)
        .collect();
    if valid.len() < MIN_ANSWERS {
        return Picked::Unsure;
    }
    let across: Vec<(u32, u32)> = valid.iter().map(|c| (c.x, c.w)).collect();
    let down: Vec<(u32, u32)> = valid.iter().map(|c| (c.y, c.h)).collect();
    let (Some((x, w)), Some((y, h))) = (axis(width, &across), axis(height, &down)) else {
        return Picked::Full;
    };
    let full = w == width && h == height;
    if full || u64::from(w) * u64::from(h) * 3 < u64::from(width) * u64::from(height) {
        return Picked::Full;
    }
    Picked::Bars(PictureCrop { w, h, x, y })
}

/// The picture's start and extent along one axis of `len` pixels, from each
/// window's `(start, extent)`, or None when the windows leave it in doubt.
/// Bars thinner than [`NOISE`] of the side, both together, are none. The span
/// the most windows agree with wins, the longer one on a tie; then at least
/// half of the windows must agree with it, and no more than one in ten may
/// have seen picture outside it. A window that saw less, a dark scene, is no
/// objection.
fn axis(len: u32, spans: &[(u32, u32)]) -> Option<(u32, u32)> {
    let spans: Vec<(u32, u32)> = spans
        .iter()
        .map(|&(start, extent)| {
            if f64::from(len - extent) < NOISE * f64::from(len) {
                (0, len)
            } else {
                (start, extent)
            }
        })
        .collect();
    let tol = tolerance(len);
    let agree = |a: (u32, u32), b: (u32, u32)| a.0.abs_diff(b.0) <= tol && a.1.abs_diff(b.1) <= tol;
    let (best, backing) = spans
        .iter()
        .map(|&s| (s, spans.iter().filter(|&&o| agree(s, o)).count()))
        .max_by_key(|&(s, n)| (n, s.1))?;
    let outside = spans
        .iter()
        .filter(|&&s| !agree(s, best) && (s.0 + tol < best.0 || s.0 + s.1 > best.0 + best.1 + tol))
        .count();
    (backing * 2 >= spans.len() && outside * 10 <= spans.len()).then_some(best)
}

/// How far two answers may differ on a side of `len` pixels and still be
/// the same answer: half a percent, and never under 2 px.
fn tolerance(len: u32) -> u32 {
    (len / 200).max(2)
}

// ---------------------------------------------------------------------------
// The cache
// ---------------------------------------------------------------------------

/// The scan's file for a video at `path` of this size and mtime, named the
/// way its episode frame is, so a file replaced in place is scanned again.
pub fn cache_file(dir: &Path, path: &str, size: u64, mtime: i64) -> PathBuf {
    frames::file_for(dir, path, size, mtime).with_extension("crop")
}

/// What an earlier scan kept: Some(None) for a file with no bars, None when
/// nothing is kept or it does not read.
pub fn read_cached(file: &Path) -> Option<Option<PictureCrop>> {
    let text = std::fs::read_to_string(file).ok()?;
    let text = text.trim();
    if text == "none" {
        return Some(None);
    }
    let n: Vec<u32> = text
        .split_whitespace()
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    match n.as_slice() {
        [w, h, x, y] => Some(Some(PictureCrop {
            w: *w,
            h: *h,
            x: *x,
            y: *y,
        })),
        _ => None,
    }
}

/// Keeps what a scan found. One that cannot be written costs a scan next
/// launch, nothing more.
fn write_cached(file: &Path, crop: Option<PictureCrop>) {
    let text = match crop {
        Some(c) => format!("{} {} {} {}\n", c.w, c.h, c.x, c.y),
        None => "none\n".to_string(),
    };
    let wrote = file
        .parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| std::fs::write(file, text));
    if let Err(e) = wrote {
        tracing::debug!("black bar scan for {} not kept: {e}", file.display());
    }
}

// ---------------------------------------------------------------------------
// The worker
// ---------------------------------------------------------------------------

/// The files waiting for a scan and the one worker that scans them, one
/// ffmpeg at a time.
pub struct Crops {
    services: Arc<Services>,
    sessions: Arc<Sessions>,
    state: Mutex<State>,
}

/// One file to scan, and where its answer goes.
struct Scan {
    source: PathBuf,
    out: PathBuf,
}

#[derive(Default)]
struct State {
    queue: VecDeque<Scan>,
    /// The sessions to tell when a file's scan ends, by its cache file.
    waiting: HashMap<PathBuf, Vec<u64>>,
    /// Every file asked for this launch: one whose scan failed is not tried
    /// again until the next.
    asked: HashSet<PathBuf>,
    running: bool,
    /// ffmpeg or ffprobe is not here: nothing more is asked of them.
    missing: bool,
}

/// Why a scan said nothing.
#[derive(Debug)]
enum Failed {
    /// ffmpeg or ffprobe could not be started at all.
    Missing,
    /// ffprobe read the file and found no video in it: kept as no bars.
    Unreadable(String),
    /// A run timed out or failed: tried again next launch.
    Other(String),
}

impl Crops {
    pub fn new(services: Arc<Services>, sessions: Arc<Sessions>) -> Arc<Crops> {
        Arc::new(Crops {
            services,
            sessions,
            state: Mutex::new(State::default()),
        })
    }

    /// The picture inside the frame of the video at `path`, as an earlier scan
    /// found it, for a session opening on it. When no scan has run, one is
    /// queued and `session` hears `PictureCropReady` if it finds bars while
    /// the session is still open. A stat and maybe a small read: opening pays
    /// nothing more.
    pub fn for_session(self: &Arc<Self>, session: u64, path: &str) -> Option<PictureCrop> {
        let meta = std::fs::metadata(path).ok()?;
        let mtime = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_secs() as i64);
        let out = cache_file(&self.services.paths.crops_dir(), path, meta.len(), mtime);
        if let Some(known) = read_cached(&out) {
            return known;
        }
        let mut state = recover(&self.state);
        if state.missing {
            return None;
        }
        state.waiting.entry(out.clone()).or_default().push(session);
        if state.asked.insert(out.clone()) {
            state.queue.push_back(Scan {
                source: PathBuf::from(path),
                out,
            });
        }
        if !state.running && !state.queue.is_empty() {
            state.running = true;
            drop(state);
            let me = self.clone();
            self.services.handle.spawn(async move { me.work().await });
        }
        None
    }

    /// Scans the queue one file at a time, keeps each answer and tells the
    /// sessions still open on that file.
    async fn work(self: Arc<Self>) {
        loop {
            let next = {
                let mut state = recover(&self.state);
                let next = state.queue.pop_front();
                if next.is_none() {
                    state.running = false;
                }
                next
            };
            let Some(scan) = next else {
                return;
            };
            let outcome = run_scan(&scan.source).await;
            let waiting = recover(&self.state)
                .waiting
                .remove(&scan.out)
                .unwrap_or_default();
            match outcome {
                Ok(Picked::Bars(crop)) => {
                    write_cached(&scan.out, Some(crop));
                    for session in waiting {
                        if !self.sessions.is_open(session) {
                            continue;
                        }
                        self.services.bus.debug(
                            Stage::Playback,
                            format!(
                                "black bars found: picture {}x{} at {},{}",
                                crop.w, crop.h, crop.x, crop.y
                            ),
                            EventBody::PictureCropReady { session, crop },
                        );
                    }
                }
                Ok(Picked::Full) => write_cached(&scan.out, None),
                Ok(Picked::Unsure) => {
                    tracing::debug!(
                        "black bar scan of {} was unsure this launch",
                        scan.source.display()
                    );
                }
                Err(Failed::Unreadable(e)) => {
                    tracing::debug!("no black bar scan of {}: {e}", scan.source.display());
                    write_cached(&scan.out, None);
                }
                Err(Failed::Other(e)) => {
                    tracing::debug!(
                        "no black bar scan of {} this launch: {e}",
                        scan.source.display()
                    );
                }
                Err(Failed::Missing) => {
                    {
                        let mut state = recover(&self.state);
                        state.missing = true;
                        state.queue.clear();
                        state.waiting.clear();
                        state.running = false;
                    }
                    tracing::info!("black bar scans are off: ffmpeg or ffprobe is not installed");
                    return;
                }
            }
        }
    }
}

/// Runs `cmd` to its end within [`RUN_LIMIT`] and hands back what it printed
/// on `stdout` or, for ffmpeg's filter log, on stderr. `nice` exits 127 when
/// the program it was asked to start is not there, which counts as missing.
async fn run(mut cmd: Command, stderr: bool) -> Result<Vec<u8>, Failed> {
    let (out, err) = if stderr {
        (Stdio::null(), Stdio::piped())
    } else {
        (Stdio::piped(), Stdio::null())
    };
    let run = cmd
        .stdin(Stdio::null())
        .stdout(out)
        .stderr(err)
        .kill_on_drop(true)
        .output();
    let output = match tokio::time::timeout(RUN_LIMIT, run).await {
        Err(_) => return Err(Failed::Other("timed out".into())),
        Ok(Err(e)) if e.kind() == std::io::ErrorKind::NotFound => return Err(Failed::Missing),
        Ok(Err(e)) => return Err(Failed::Other(e.to_string())),
        Ok(Ok(o)) => o,
    };
    match output.status.code() {
        Some(0) => Ok(if stderr { output.stderr } else { output.stdout }),
        Some(127) if cfg!(unix) => Err(Failed::Missing),
        code => Err(Failed::Other(format!("exited with {code:?}"))),
    }
}

/// The frame's width and height and the runtime in seconds, off ffprobe.
async fn probe(source: &Path) -> Result<(u32, u32, f64), Failed> {
    let mut cmd = frames::low("ffprobe");
    cmd.args([
        "-v",
        "error",
        "-select_streams",
        "V:0",
        "-show_entries",
        "stream=width,height:format=duration",
        "-of",
        "default=noprint_wrappers=1",
    ])
    .arg(source);
    let out = run(cmd, false).await?;
    let text = String::from_utf8_lossy(&out);
    let field = |key: &str| {
        text.lines()
            .find_map(|l| l.strip_prefix(key)?.strip_prefix('='))
            .map(str::trim)
    };
    let width = field("width").and_then(|v| v.parse::<u32>().ok());
    let height = field("height").and_then(|v| v.parse::<u32>().ok());
    let duration = field("duration")
        .and_then(|v| v.parse::<f64>().ok())
        .filter(|d| d.is_finite() && *d > 0.0);
    match (width, height, duration) {
        (Some(w), Some(h), Some(d)) if w > 0 && h > 0 => Ok((w, h, d)),
        _ => Err(Failed::Unreadable("no video size or runtime".into())),
    }
}

/// ffmpeg's arguments for one window at `at` seconds. The seek goes before the
/// input and is not made exact, so ffmpeg starts at the keyframe before `at`
/// and decodes only the few frames it measures. `0:V:0` is the first video
/// stream that is not a cover picture.
fn window_args(source: &Path, at: f64) -> Vec<std::ffi::OsString> {
    let mut args: Vec<std::ffi::OsString> = [
        "-hide_banner",
        "-nostats",
        "-nostdin",
        "-loglevel",
        "info",
        "-noaccurate_seek",
        "-ss",
    ]
    .iter()
    .map(Into::into)
    .collect();
    args.push(format!("{at:.3}").into());
    args.push("-i".into());
    args.push(source.into());
    args.extend(
        ["-map", "0:V:0", "-an", "-sn", "-dn", "-frames:v"]
            .iter()
            .map(Into::into),
    );
    args.push(FRAMES_PER_WINDOW.to_string().into());
    args.extend(
        ["-vf", "cropdetect=limit=0.1:round=2", "-f", "null", "-"]
            .iter()
            .map(Into::into),
    );
    args
}

/// Scans one file: its size and runtime, then every window in turn. A window
/// that fails is left out; ffmpeg missing ends the scan.
async fn run_scan(source: &Path) -> Result<Picked, Failed> {
    let (width, height, duration) = probe(source).await?;
    let mut answers = Vec::with_capacity(WINDOWS);
    for at in window_times(duration) {
        let mut cmd = frames::low("ffmpeg");
        cmd.args(window_args(source, at));
        match run(cmd, true).await {
            Ok(log) => answers.extend(parse(&String::from_utf8_lossy(&log))),
            Err(Failed::Missing) => return Err(Failed::Missing),
            Err(_) => {}
        }
    }
    Ok(pick(width, height, &answers))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(w: u32, h: u32, x: u32, y: u32) -> PictureCrop {
        PictureCrop { w, h, x, y }
    }

    /// `n` windows of the same answer.
    fn many(n: usize, crop: PictureCrop) -> Vec<PictureCrop> {
        vec![crop; n]
    }

    #[test]
    fn parse_takes_the_last_box_cropdetect_printed() {
        let log = "\
Input #0, matroska,webm, from 'film.mkv':
[Parsed_cropdetect_0 @ 0x5581] x1:0 x2:1919 y1:140 y2:939 w:1920 h:800 x:0 y:140 pts:10 t:0.4 limit:0.100000 crop=1920:800:0:140
[Parsed_cropdetect_0 @ 0x5581] x1:1 x2:1918 y1:132 y2:947 w:1916 h:816 x:2 y:132 pts:11 t:0.45 limit:0.100000 crop=1916:816:2:132
[out#0/null @ 0x5590] video:1KiB audio:0KiB subtitle:0KiB
";
        assert_eq!(parse(log), Some(c(1916, 816, 2, 132)));
    }

    #[test]
    fn parse_rejects_no_box_and_the_negative_box_of_a_black_frame() {
        assert_eq!(parse("Input #0, matroska,webm, from 'film.mkv':\n"), None);
        let black = "[Parsed_cropdetect_0 @ 0x1] x1:1919 x2:0 y1:1079 y2:0 w:-1918 h:-1078 x:1918 y:1078 pts:1 t:0.04 limit:0.100000 crop=-1918:-1078:1918:1078";
        assert_eq!(parse(black), None);
    }

    #[test]
    fn a_letterbox_wins_over_dark_scenes_and_edge_noise_is_no_side_bar() {
        // The shape of a real 2.35:1 film at 1920x1080: most windows see the picture with
        // ffmpeg's 2 px of side noise, several scenes are dark at one side or both, and one
        // is dark all over
        let mut answers = many(19, c(1916, 816, 2, 132));
        answers.extend([
            c(1826, 816, 2, 132),
            c(1554, 816, 364, 132),
            c(1896, 816, 0, 132),
            c(1756, 816, 164, 132),
            c(1742, 816, 176, 132),
            c(1786, 816, 132, 132),
            c(1714, 816, 204, 132),
            c(1668, 816, 250, 132),
            c(1872, 816, 18, 132),
            c(1896, 816, 2, 132),
            c(1408, 648, 510, 300),
        ]);
        assert_eq!(
            pick(1920, 1080, &answers),
            Picked::Bars(c(1920, 816, 0, 132))
        );
    }

    #[test]
    fn a_pillarbox_crops_the_sides() {
        let answers = many(30, c(1440, 1080, 240, 0));
        assert_eq!(
            pick(1920, 1080, &answers),
            Picked::Bars(c(1440, 1080, 240, 0))
        );
    }

    #[test]
    fn bars_under_one_percent_are_no_bars() {
        let answers = many(30, c(1916, 1072, 2, 4));
        assert_eq!(pick(1920, 1080, &answers), Picked::Full);
    }

    #[test]
    fn windows_that_disagree_keep_the_whole_frame() {
        // A film whose ratio keeps changing: no picture height has half the windows
        let mut answers = many(10, c(1920, 816, 0, 132));
        answers.extend(many(10, c(1920, 900, 0, 90)));
        answers.extend(many(10, c(1920, 700, 0, 190)));
        assert_eq!(pick(1920, 1080, &answers), Picked::Full);
    }

    #[test]
    fn picture_seen_outside_the_winner_keeps_the_whole_frame() {
        // Most windows agree, but four saw picture in the bars (subtitles burned into
        // them, say): cropping would cut it off
        let mut answers = many(26, c(1920, 816, 0, 132));
        answers.extend(many(4, c(1920, 1000, 0, 40)));
        assert_eq!(pick(1920, 1080, &answers), Picked::Full);
    }

    #[test]
    fn too_few_answers_say_nothing() {
        let answers = many(MIN_ANSWERS - 1, c(1920, 816, 0, 132));
        assert_eq!(pick(1920, 1080, &answers), Picked::Unsure);
    }

    #[test]
    fn the_cache_keeps_bars_and_no_bars() {
        let dir = tempfile::tempdir().unwrap();
        let bars = cache_file(dir.path(), "/films/a.mkv", 1, 2);
        let none = cache_file(dir.path(), "/films/b.mkv", 1, 2);
        assert_eq!(read_cached(&bars), None);
        write_cached(&bars, Some(c(1920, 816, 0, 132)));
        write_cached(&none, None);
        assert_eq!(read_cached(&bars), Some(Some(c(1920, 816, 0, 132))));
        assert_eq!(read_cached(&none), Some(None));
    }
}
