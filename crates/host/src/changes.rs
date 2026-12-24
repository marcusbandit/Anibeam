//! The library by change (#1919): what [`wire::LIBRARY`] answers.
//!
//! Each profile has a book: every series as last built, the hash of its record, and the
//! number of the build it last changed in. A client names the last revision it read and
//! gets the series stamped after it, and the ids gone since. The book is built again only
//! once the event bus moved on since the last build, and no more often than every
//! [`REBUILD_EVERY`], so an unchanged library answers without reading the store at all.
//!
//! A revision is the book's number with this process's epoch in front, so a host that
//! restarted, whose numbers start again, answers the whole library to a client that names
//! one from before.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::io::Write as _;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anibeam_contract::*;
use anibeam_foundation::sync::recover;
use anibeam_host_api as wire;
use tokio::sync::Notify;

use crate::Host;
use crate::build::{self, LibraryPart};

/// A book is not built again sooner than this after the last build, however busy the bus:
/// a show playing here moves its resume point every few seconds.
pub const REBUILD_EVERY: Duration = Duration::from_millis(1500);
/// After the bus moves, how long a held answer waits for the rest of a burst.
const SETTLE: Duration = Duration::from_millis(250);
/// The most ids of gone series a book remembers. A client further behind gets it all.
const GONE_MAX: usize = 4096;
/// An answer smaller than this goes as plain JSON: gzip's own frame would add to it.
const PLAIN_UNDER: usize = 512;

/// Every profile's book, and the bell the bus rings.
pub struct Changes {
    epoch: String,
    books: Mutex<HashMap<u64, Arc<tokio::sync::Mutex<Book>>>>,
    bell: Arc<Notify>,
}

impl Default for Changes {
    fn default() -> Changes {
        // Different for each start of the host, so numbers from before never match.
        let epoch = format!("{:x}", rand::random::<u32>());
        Changes {
            epoch,
            books: Mutex::default(),
            bell: Arc::new(Notify::new()),
        }
    }
}

/// Rings the bell for every event, so a held answer looks again.
pub struct Bell(Arc<Notify>);

impl EventListener for Bell {
    fn on_event(&self, _event: Event) {
        self.0.notify_waiters();
    }
}

impl Changes {
    /// What the bus is to ring.
    pub fn bell(&self) -> Arc<Bell> {
        Arc::new(Bell(self.bell.clone()))
    }

    fn book(&self, profile: u64) -> Arc<tokio::sync::Mutex<Book>> {
        recover(&self.books).entry(profile).or_default().clone()
    }

    /// A revision names the run of the host and the profile's book it came from, so one
    /// from another run, or another person's book, is no place to count changes from.
    fn rev(&self, profile: u64, n: u64) -> String {
        format!("{}.{profile}.{n}", self.epoch)
    }

    /// The number in a revision of this run's book for `profile`, or None for any other.
    fn number(&self, profile: u64, rev: &str) -> Option<u64> {
        let mut parts = rev.split('.');
        let (epoch, of, n) = (parts.next()?, parts.next()?, parts.next()?);
        (parts.next().is_none() && epoch == self.epoch && of.parse::<u64>().ok()? == profile)
            .then_some(())?;
        n.parse().ok()
    }
}

/// One series as the book holds it.
struct Entry {
    hash: u64,
    stamp: u64,
    series: wire::Series,
}

#[derive(Default)]
struct Book {
    /// The bus generation the book was built at, and when.
    built: Option<(u64, Instant)>,
    /// The number of the last build that changed anything.
    n: u64,
    series: HashMap<u64, Entry>,
    /// The series gone, and the build they went in, oldest first.
    gone: Vec<(u64, u64)>,
    /// The lowest `since` a change list can be made from: gone ids before it are forgotten.
    floor: u64,
}

impl Book {
    /// Takes in a new build: a series whose record hashes differently, or is new, gets
    /// the next number, and one no longer there is gone at it.
    fn take(&mut self, series: Vec<wire::Series>) {
        let next = self.n + 1;
        let mut changed = false;
        let mut seen = std::collections::HashSet::with_capacity(series.len());
        for s in series {
            seen.insert(s.id);
            let hash = hash_of(&s);
            match self.series.get_mut(&s.id) {
                Some(e) if e.hash == hash => {}
                Some(e) => {
                    *e = Entry {
                        hash,
                        stamp: next,
                        series: s,
                    };
                    changed = true;
                }
                None => {
                    self.series.insert(
                        s.id,
                        Entry {
                            hash,
                            stamp: next,
                            series: s,
                        },
                    );
                    changed = true;
                }
            }
        }
        let gone: Vec<u64> = self
            .series
            .keys()
            .copied()
            .filter(|id| !seen.contains(id))
            .collect();
        for id in gone {
            self.series.remove(&id);
            self.gone.push((id, next));
            changed = true;
        }
        if self.gone.len() > GONE_MAX {
            let cut = self.gone.len() - GONE_MAX;
            self.floor = self.gone[cut - 1].1;
            self.gone.drain(..cut);
        }
        if changed {
            self.n = next;
        }
    }

    /// What changed after `since`, or everything for None and a `since` too far back.
    fn since(&self, since: Option<u64>) -> (bool, Vec<wire::Series>, Vec<u64>) {
        let since = since.filter(|n| *n >= self.floor && *n <= self.n);
        let Some(since) = since else {
            let mut all: Vec<wire::Series> =
                self.series.values().map(|e| e.series.clone()).collect();
            all.sort_by_key(|s| s.id);
            return (true, all, Vec::new());
        };
        let mut changed: Vec<wire::Series> = self
            .series
            .values()
            .filter(|e| e.stamp > since)
            .map(|e| e.series.clone())
            .collect();
        changed.sort_by_key(|s| s.id);
        let gone = self
            .gone
            .iter()
            .filter(|(_, at)| *at > since)
            .map(|(id, _)| *id)
            .collect();
        (false, changed, gone)
    }
}

/// A stable hash of a series' record.
fn hash_of(s: &wire::Series) -> u64 {
    let bytes = serde_json::to_vec(s).unwrap_or_default();
    let mut h = std::collections::hash_map::DefaultHasher::new();
    bytes.hash(&mut h);
    h.finish()
}

/// Builds the book again if the bus moved since its last build and that build is old
/// enough. Hands back the library part of a fresh build, for the poster table.
async fn refresh(
    host: &Arc<Host>,
    book: &mut Book,
    profile: u64,
) -> Result<Option<LibraryPart>, CoreError> {
    let generation = host.services.bus.generation();
    if let Some((at_gen, at)) = book.built {
        if at_gen == generation {
            return Ok(None);
        }
        let wait = REBUILD_EVERY.saturating_sub(at.elapsed());
        if !wait.is_zero() {
            tokio::time::sleep(wait).await;
        }
    }
    // The generation before the read: whatever moves it during the read is read next time.
    let generation = host.services.bus.generation();
    let reader = host.clone();
    let part = tokio::task::spawn_blocking(move || build::library_part(&reader.services, profile))
        .await
        .map_err(|e| CoreError::internal(format!("library read: {e}")))??;
    book.take(part.series.clone());
    book.built = Some((generation, Instant::now()));
    Ok(Some(part))
}

/// An answer: its body, and whether it is gzipped.
pub struct Answer {
    pub body: Vec<u8>,
    pub gzip: bool,
}

/// The answer to one [`wire::LIBRARY`] request: what changed after `since`, held for up to
/// `wait` while nothing did, or until `cut` ends what the listener sends. With it, the
/// library part of the last build it made, for the poster table.
pub async fn answer(
    host: &Arc<Host>,
    changes: &Changes,
    ask: Ask<'_>,
    cut: Option<tokio_util::sync::CancellationToken>,
) -> Result<(Answer, Option<LibraryPart>), CoreError> {
    let since = ask.since.and_then(|r| changes.number(ask.profile, r));
    let until = Instant::now() + ask.wait;
    let book = changes.book(ask.profile);
    let cut = cut.unwrap_or_default();
    let mut fresh = None;
    loop {
        // Listened for before the look, so a change between the two still wakes it.
        let rung = changes.bell.notified();
        let mut book = book.lock().await;
        if let Some(part) = refresh(host, &mut book, ask.profile).await? {
            fresh = Some(part);
        }
        let (full, series, gone) = book.since(since);
        let rev = changes.rev(ask.profile, book.n);
        drop(book);
        let over = Instant::now() >= until || cut.is_cancelled();
        if full || !series.is_empty() || !gone.is_empty() || over {
            let library = wire::Library {
                rev,
                full,
                series: series.into_iter().map(trimmed).collect(),
                gone,
                host: if full {
                    ask.hostname.to_string()
                } else {
                    String::new()
                },
                version: if full {
                    anibeam_net::VERSION.to_string()
                } else {
                    String::new()
                },
            };
            return Ok((encode(&library)?, fresh));
        }
        tokio::select! {
            _ = rung => tokio::time::sleep(SETTLE).await,
            _ = tokio::time::sleep_until(until.into()) => {}
            _ = cut.cancelled() => {}
        }
    }
}

/// What one [`wire::LIBRARY`] request asks.
pub struct Ask<'a> {
    pub profile: u64,
    /// The machine's name, for a whole answer.
    pub hostname: &'a str,
    pub since: Option<&'a str>,
    pub wait: Duration,
}

/// A series as the change list sends it: each episode without the key and code that
/// follow from its number.
fn trimmed(mut s: wire::Series) -> wire::Series {
    for e in &mut s.episodes {
        wire::trim_episode(e);
    }
    s
}

/// JSON, gzipped past [`PLAIN_UNDER`].
fn encode(library: &wire::Library) -> Result<Answer, CoreError> {
    pack(library)
}

/// Any answer as JSON, gzipped past [`PLAIN_UNDER`], as [`wire::LIBRARY`] sends it.
pub(crate) fn pack<T: serde::Serialize>(value: &T) -> Result<Answer, CoreError> {
    let json = serde_json::to_vec(value)?;
    if json.len() < PLAIN_UNDER {
        return Ok(Answer {
            body: json,
            gzip: false,
        });
    }
    let mut z = flate2::write::GzEncoder::new(
        Vec::with_capacity(json.len() / 4),
        flate2::Compression::best(),
    );
    z.write_all(&json)
        .and_then(|_| z.finish())
        .map(|body| Answer { body, gzip: true })
        .map_err(|e| CoreError::internal(format!("gzip: {e}")))
}

/// A change list's body as JSON, unpacked if it came gzipped; None when it is neither.
pub fn decode(body: &[u8], max: usize) -> Option<wire::Library> {
    unpack(body, max)
}

/// A body [`pack`] made, read back; None when it is neither JSON of `T` nor gzipped JSON
/// of `T` of up to `max` bytes.
pub(crate) fn unpack<T: serde::de::DeserializeOwned>(body: &[u8], max: usize) -> Option<T> {
    if !wire::is_gzip(body) {
        return serde_json::from_slice(body).ok();
    }
    let mut out = Vec::new();
    let z = flate2::read::GzDecoder::new(body);
    // One more than the most, to tell a body that fits from one cut short.
    std::io::Read::read_to_end(&mut std::io::Read::take(z, max as u64 + 1), &mut out).ok()?;
    if out.len() > max {
        return None;
    }
    serde_json::from_slice(&out).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn series(id: u64, title: &str) -> wire::Series {
        wire::Series {
            id,
            title: title.into(),
            episodes_on_disk: 1,
            ..wire::Series::default()
        }
    }

    #[test]
    fn a_book_hands_out_only_what_changed() {
        let mut book = Book::default();
        book.take(vec![series(1, "A"), series(2, "B")]);
        let (full, all, _) = book.since(None);
        assert!(full && all.len() == 2);
        let at = book.n;

        // Nothing new: nothing to send, and the number stays.
        book.take(vec![series(1, "A"), series(2, "B")]);
        assert_eq!(book.n, at);
        let (full, changed, gone) = book.since(Some(at));
        assert!(!full && changed.is_empty() && gone.is_empty());

        // One changes, one goes, one comes.
        book.take(vec![series(1, "A2"), series(3, "C")]);
        let (full, changed, gone) = book.since(Some(at));
        assert!(!full);
        assert_eq!(changed.iter().map(|s| s.id).collect::<Vec<_>>(), [1, 3]);
        assert_eq!(gone, [2]);
        // A number from the future, or from before the book forgot, is everything.
        assert!(book.since(Some(book.n + 5)).0);
    }

    #[test]
    fn a_book_that_forgot_old_gone_ids_sends_everything_to_one_that_far_back() {
        let mut book = Book::default();
        let all: Vec<_> = (0..GONE_MAX as u64 + 10).map(|i| series(i, "x")).collect();
        book.take(all);
        let first = book.n;
        book.take(vec![series(0, "x")]);
        assert!(
            book.since(Some(first)).0,
            "too far back to list every gone id"
        );
    }

    #[test]
    fn a_revision_is_this_starts_own() {
        let a = Changes::default();
        let b = Changes::default();
        assert_eq!(a.number(1, &a.rev(1, 7)), Some(7));
        assert_eq!(a.number(1, &b.rev(1, 7)), None, "another run");
        assert_eq!(a.number(2, &a.rev(1, 7)), None, "another person's book");
        assert_eq!(a.number(1, "junk"), None);
        assert_eq!(
            a.number(1, &format!("{}.7", a.epoch)),
            None,
            "the old shape"
        );
        assert!(wire::is_rev(&a.rev(1, 123)));
    }

    #[test]
    fn a_small_answer_goes_plain_and_a_big_one_gzipped() {
        let small = wire::Library {
            rev: "a.1".into(),
            ..wire::Library::default()
        };
        let out = encode(&small).unwrap();
        assert!(!out.gzip);
        assert_eq!(decode(&out.body, 1 << 20).unwrap(), small);
        let big = wire::Library {
            rev: "a.2".into(),
            series: (0..50).map(|i| series(i, "Some long title")).collect(),
            ..wire::Library::default()
        };
        let out = encode(&big).unwrap();
        assert!(out.gzip && wire::is_gzip(&out.body));
        assert_eq!(decode(&out.body, 1 << 20).unwrap(), big);
        assert!(decode(&out.body, 100).is_none(), "past the most it unpacks");
    }

    /// What a change list costs on a made-up library of 500 series (#1919). Bodies only:
    /// `crates/core/tests/host_sync.rs` counts the headers around them.
    #[test]
    fn five_hundred_series_cost_little_and_an_unchanged_check_almost_nothing() {
        let changes = Changes::default();
        let body = |book: &Book, since: Option<u64>| {
            let (full, series, gone) = book.since(since);
            let library = wire::Library {
                rev: changes.rev(1, book.n),
                full,
                series: series.into_iter().map(trimmed).collect(),
                gone,
                host: if full { "desk".into() } else { String::new() },
                version: if full { "9.9.9".into() } else { String::new() },
            };
            let out = encode(&library).unwrap();
            assert_eq!(decode(&out.body, 64 << 20).unwrap(), library);
            out.body.len()
        };
        let mut series = crate::made_up::library(500);
        let snapshot = serde_json::to_vec(&wire::Snapshot {
            series: series.clone(),
            ..wire::Snapshot::default()
        })
        .unwrap()
        .len();
        let mut book = Book::default();
        book.take(series.clone());
        let first = body(&book, None);
        let at = book.n;
        book.take(series.clone());
        let unchanged = body(&book, Some(at));
        crate::made_up::watch_one(&mut series, 17);
        book.take(series.clone());
        let one = body(&book, Some(at));
        eprintln!(
            "500 series: snapshot {snapshot} B, first {first} B, unchanged {unchanged} B, one watched {one} B"
        );
        assert!(first < 150_000, "{first}");
        assert!(unchanged < 100, "{unchanged}");
        assert!(one < 2_000, "{one}");
    }
}
