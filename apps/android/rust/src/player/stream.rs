//! How a computer's episode streams. mpv reads it ahead, the whole episode on Wi-Fi and a
//! minute on a network that costs data, into a file in the app's cache when the episode fits
//! there with room to spare, so a seek back is never fetched again and a short loss of signal
//! plays on. A stream that broke anyway, as when the
//! phone moves from Wi-Fi to mobile data, opens again where it stopped.
//!
//! mpv's own stream already tries a dropped transfer again from where it was, five times
//! straight; between two networks every one of those fails at once, so the player's own
//! tries ([`Mend`]) wait between them and go at once when Android says a network came.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Whether the network costs data, as Android last said. Until it says, it may.
static METERED: AtomicBool = AtomicBool::new(true);
/// Where the read-ahead's file goes.
static AHEAD_DIR: OnceLock<PathBuf> = OnceLock::new();

/// How far ahead a stream reads on a network that costs data.
const METERED_AHEAD: &str = "60";
/// mpv's own default, set back on a free network: so far that the file's end comes first.
const FREE_AHEAD: &str = "3600000";
/// The read-ahead goes to disk only when the whole episode fits with this much to spare, since
/// its file grows by every byte streamed until the episode closes.
const SPARE: u64 = 1 << 30;
/// A file that stops this far before its duration stopped short.
const SHORT: f64 = 5.0;
/// The player's tries at a broken stream stop after this long, and the page says why.
const GIVE_UP: Duration = Duration::from_secs(60);

/// The options for streams, set before mpv starts. The read-ahead stays in memory within
/// mpv's limits until [`opened`] moves it to disk; a connection that does not answer gives up
/// after 10 s, so the next try comes sooner.
pub(super) fn boot_options(cache: &Path) -> Vec<(&'static str, String)> {
    let dir = cache.join("ahead");
    let _ = std::fs::create_dir_all(&dir);
    let _ = AHEAD_DIR.set(dir.clone());
    vec![
        ("demuxer-cache-dir", dir.to_string_lossy().into_owned()),
        // With the read-ahead on disk these two bound only what mpv keeps about it in memory
        ("demuxer-max-bytes", "64MiB".into()),
        ("demuxer-max-back-bytes", "32MiB".into()),
        ("cache-secs", ahead(METERED.load(Ordering::SeqCst)).into()),
        ("curl-connect-timeout", "10".into()),
    ]
}

/// A file starts to load: in memory until [`opened`] knows it fits on disk, so a file never
/// opens with the disk the last one was given.
pub(super) fn loading(m: &super::Mpv) {
    m.set("cache-on-disk", "no");
}

/// What the viewer set that a reload would lose: the tracks they picked and their delays,
/// which mpv sets back to nothing at every file.
pub(super) const KEPT: [&str; 4] = ["aid", "sid", "sub-delay", "audio-delay"];

/// A file opened: a streamed one reads ahead to disk when it fits there with [`SPARE`] left
/// over, else in memory.
pub(super) fn opened(m: &super::Mpv, path: &str) {
    let size = m.get("file-size").and_then(|s| s.parse::<u64>().ok());
    let room = AHEAD_DIR.get().and_then(|d| room(d));
    let disk = streamed(path) && fits(size, room);
    m.set("cache-on-disk", if disk { "yes" } else { "no" });
    if streamed(path) {
        crate::log(&format!(
            "player: reading ahead to {}",
            if disk { "disk" } else { "memory" }
        ));
    }
}

fn fits(size: Option<u64>, room: Option<u64>) -> bool {
    let need = size.and_then(|s| s.checked_add(SPARE));
    matches!((need, room), (Some(need), Some(room)) if room >= need)
}

fn ahead(metered: bool) -> &'static str {
    if metered { METERED_AHEAD } else { FREE_AHEAD }
}

/// The bytes free for this app where `dir` is.
fn room(dir: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let path = std::ffi::CString::new(dir.as_os_str().as_bytes()).ok()?;
    // SAFETY: statvfs is plain data, so all zeroes is a valid value for the call to fill.
    let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
    // SAFETY: path is a NUL-terminated string and s is a statvfs the call writes into.
    if unsafe { libc::statvfs(path.as_ptr(), &mut s) } != 0 {
        return None;
    }
    #[allow(clippy::unnecessary_cast)]
    Some(s.f_bavail as u64 * s.f_frsize as u64)
}

/// Android's default network changed, or what it costs did. The read-ahead follows at once,
/// and once the network is `ready` (Android validated it) a broken stream waiting for its
/// next try goes now.
// The JNI call is Android's own
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(crate) fn network(metered: bool, ready: bool) {
    let was = METERED.swap(metered, Ordering::SeqCst);
    crate::log(&format!(
        "player: network {}",
        if metered { "metered" } else { "free" }
    ));
    if let Some(m) = super::the_mpv()
        && was != metered
    {
        m.set("cache-secs", ahead(metered));
    }
    if ready {
        super::act(|p, m| p.mend_now(m));
    }
}

/// Whether the file is a computer's, streamed, and not one on the phone.
pub(super) fn streamed(path: &str) -> bool {
    path.starts_with("http://") || path.starts_with("https://")
}

/// Whether a streamed file ran out before its end: its stream broke and what was read ahead
/// played out. The last few seconds count as the end, since a duration is seldom exact.
pub(super) fn cut_short(path: &str, position: f64, duration: f64) -> bool {
    streamed(path) && duration > 0.0 && position < duration - SHORT
}

/// The player's tries at a broken stream: one at once, then after 1, 2, 4 and 8 s and every
/// 8 s after that, for a minute in all.
pub(super) struct Mend {
    tries: u32,
    since: Instant,
    /// Where it broke, and where it opens again.
    pub at: f64,
    /// Moves on with every try, so a try that waits is dropped once another went.
    pub generation: u64,
    /// A try is opening: a network that comes meanwhile does not start another.
    pub opening: bool,
    /// Whether the viewer wants it paused once it plays again. The pause mpv makes at the
    /// end it ran into is not theirs; one they make while it waits is.
    pub pause: bool,
    /// [`KEPT`] as it was when it broke, set back once it opens again.
    pub keep: Vec<(&'static str, String)>,
}

impl Mend {
    pub fn new(at: f64, pause: bool, keep: Vec<(&'static str, String)>) -> Mend {
        Mend {
            tries: 0,
            since: Instant::now(),
            at,
            generation: 0,
            opening: false,
            pause,
            keep,
        }
    }

    /// How long until the next try, or None once the minute is up.
    pub fn next(&mut self) -> Option<Duration> {
        let wait = match self.tries {
            0 => Duration::ZERO,
            n => Duration::from_secs(1 << (n - 1).min(3)),
        };
        if self.since.elapsed() + wait > GIVE_UP {
            return None;
        }
        self.tries += 1;
        self.generation += 1;
        Some(wait)
    }

    pub fn tries(&self) -> u32 {
        self.tries
    }

    pub fn since(&self) -> Instant {
        self.since
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_streamed_file_that_stops_before_its_end_stopped_short() {
        let url = "http://203.0.113.7:8790/api/v1/files/3";
        assert!(cut_short(url, 88.5, 360.0));
        assert!(
            !cut_short(url, 357.0, 360.0),
            "the last seconds are the end"
        );
        assert!(!cut_short(url, 88.5, 0.0), "no duration, no telling");
        assert!(!cut_short("/storage/emulated/0/Anime/ep.mkv", 88.5, 360.0));
        assert!(streamed("https://example.com/t/abc/api/v1/files/3"));
    }

    #[test]
    fn the_tries_wait_longer_each_time_and_stop_after_a_minute() {
        let mut mend = Mend::new(88.5, false, Vec::new());
        let waits: Vec<u64> = (0..6).map(|_| mend.next().unwrap().as_secs()).collect();
        assert_eq!(waits, [0, 1, 2, 4, 8, 8]);
        assert_eq!(mend.tries(), 6);
        assert_eq!(mend.generation, 6);
        if let Some(long_ago) = Instant::now().checked_sub(GIVE_UP) {
            mend.since = long_ago;
            assert_eq!(mend.next(), None);
            assert_eq!(mend.tries(), 6, "a try past the minute is not made");
        }
    }

    #[test]
    fn the_read_ahead_is_a_minute_on_a_metered_network() {
        assert_eq!(ahead(true), "60");
        assert_eq!(ahead(false), FREE_AHEAD);
        let dir = std::env::temp_dir().join(format!("anibeam-stream-{}", std::process::id()));
        let options = boot_options(&dir);
        let get = |k: &str| {
            options
                .iter()
                .find(|(o, _)| *o == k)
                .map(|(_, v)| v.clone())
        };
        assert_eq!(get("curl-connect-timeout").as_deref(), Some("10"));
        assert_eq!(
            get("demuxer-cache-dir"),
            Some(dir.join("ahead").to_string_lossy().into())
        );
        assert!(room(&dir.join("ahead")).is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_read_ahead_goes_to_disk_when_the_episode_fits_with_room_to_spare() {
        let gib = 1u64 << 30;
        assert!(fits(Some(gib), Some(2 * gib)));
        assert!(
            !fits(Some(gib), Some(2 * gib - 1)),
            "a gibibyte is left over"
        );
        assert!(
            !fits(None, Some(8 * gib)),
            "a size not known is not known to fit"
        );
        assert!(!fits(Some(gib), None));
        assert!(!fits(Some(u64::MAX), Some(u64::MAX)));
    }
}
