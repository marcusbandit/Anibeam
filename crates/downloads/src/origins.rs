//! Which torrent each downloaded file came from (#241), so On disk can
//! tell this release from another by the torrent rather than by the name.
//!
//! The torrent client is the one that knows: a file in the library is
//! recorded once the client lists a finished torrent that holds it, and
//! again when the file is newer than its record (downloaded over). The core reads
//! the client's torrents when the Downloads page does, and once after a
//! scan that brought in files, but only through a client already running:
//! a scan never starts one. Nothing here polls. A file the client never
//! listed, or one from before this, has no origin, and On disk reads its
//! name the way it always has.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};

use rusqlite::params;
use tokio::sync::watch;

use crate::Downloads;
use crate::qbt::QbtClient;
use anibeam_contract::*;
use anibeam_foundation::services::Services;
use anibeam_foundation::sync::recover;

/// The reader lives with the store, so the series page reads origins by the
/// same rule: one older than its file is not current.
pub use anibeam_foundation::store::origins::{Origin, of};

/// Whether a search's release is the torrent a file came from: its magnet
/// names the same info hash, or, for a `.torrent` link, which names none,
/// the release reads as the torrent the way it would read as the file
/// (`releases::facts::same_release`, with the torrent's name in the file's place).
pub fn is_release(origin: &Origin, title: &str, link: &str, facts: &ReleaseFacts) -> bool {
    match anibeam_foundation::magnet::hash(link) {
        Some(hash) => hash.eq_ignore_ascii_case(&origin.hash),
        None => super::facts::same_release(title, facts, &origin.name),
    }
}

/// The finished torrents already read since the library last gained files:
/// a torrent's files do not change once it is done, so it is read once,
/// and a scan that brings files in clears this for the next read.
static SEEN: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Default::default);

fn seen() -> std::sync::MutexGuard<'static, HashSet<String>> {
    recover(&SEEN)
}

/// How the library sources are resolved on disk. One on a mount that hangs
/// may never be (#1421), so nothing waits for it without end.
#[derive(Clone, Copy)]
struct Asking {
    /// How long a lookup is waited for, from when it started.
    limit: Duration,
    /// How old a lookup gets before another is tried beside it, since one
    /// stuck on a dead mount stays stuck once the mount is back. Doubles with
    /// each one that sticks, so their threads stay few.
    retry: Duration,
    resolve: fn(&str) -> Option<String>,
}

impl Asking {
    /// How old a lookup gets before the next, after `stuck` that stuck.
    fn patience(self, stuck: u32) -> Duration {
        // Past ten it stays about eight hours
        self.retry * 2u32.pow(stuck.min(10))
    }
}

/// For a read somebody waits on, the torrent list above all.
const WAITED_ON: Asking = Asking {
    limit: Duration::from_secs(2),
    retry: Duration::from_secs(30),
    resolve: real_path,
};

/// For the wait before the read after a scan, which holds nobody up.
const AFTER_SCAN: Asking = Asking {
    limit: Duration::from_secs(30),
    ..WAITED_ON
};

/// What is known of a source's real path.
struct Source {
    lookup: Lookup,
    /// How many lookups before this one stuck.
    stuck: u32,
    /// What the last lookup that ended found, for a pass this one is late for.
    known: Option<String>,
    /// Whether torrents were marked read with a lookup late, so another try is
    /// worth reading them again for.
    missed: bool,
    /// The real paths passes went by when a lookup was late for them, with the
    /// files and hashes recorded by each. They hold until a lookup ends.
    assumed: HashMap<String, Vec<(String, String)>>,
}

/// A source's real path being looked up on a thread of its own.
#[derive(Clone)]
struct Lookup {
    /// The path once it is known. The sender goes when the lookup is over.
    real: watch::Receiver<Option<String>>,
    began: Instant,
}

/// How far a lookup is.
enum Progress {
    Running,
    Found(String),
    Failed,
}

type Sources = HashMap<String, Source>;

/// The sources of each library, by its data folder.
static SOURCES: LazyLock<Mutex<HashMap<String, Sources>>> = LazyLock::new(Default::default);

fn with_sources<T>(services: &Services, f: impl FnOnce(&mut Sources) -> T) -> T {
    let mut all = recover(&SOURCES);
    f(all.entry(services.paths.data_dir.clone()).or_default())
}

/// Records which finished torrent holds each library file whose origin is
/// unknown, or older than the file. A torrent that lists its own files (the
/// phone's engine, #620) is read from that list; otherwise a one-file
/// torrent is its content path and a batch is asked of `client` file by
/// file. A torrent still downloading is left for a later read, and a
/// finished one is read once until the library gains files again, so a
/// client full of done torrents costs no request at all. Two torrents
/// holding one path (a cross-seed) leave the first one read.
pub async fn record_from(
    services: &Services,
    client: Option<&QbtClient>,
    torrents: &[Torrent],
) -> Result<u64, CoreError> {
    record_asking(services, client, torrents, WAITED_ON).await
}

/// Gives slow sources time to be resolved before the read after a scan. The
/// torrents are asked for only after this, so what that read records is not as
/// old as the wait was long.
pub(crate) async fn await_sources(services: &Services) {
    // New files say a mount may be back: a source stuck for hours is tried
    // again within four minutes from here on
    with_sources(services, |sources| {
        for source in sources.values_mut() {
            source.stuck = source.stuck.min(3);
        }
    });
    match waiting(services).await {
        Ok((_, sources)) => {
            Local::read(services, sources, AFTER_SCAN).await;
        }
        Err(e) => tracing::debug!("sources not read for origins: {e}"),
    }
}

/// The files whose origin is unknown or older than the file, each with its
/// time, and the library sources, or none of those when no file waits.
async fn waiting(services: &Services) -> Result<(HashMap<String, i64>, Vec<String>), CoreError> {
    services
        .store
        .write_async(|c| {
            let mut stmt = c.prepare(
                "SELECT f.path, f.mtime FROM files f
                 LEFT JOIN file_origins o ON o.path = f.path
                 WHERE o.path IS NULL OR o.recorded_at < f.mtime",
            )?;
            let unknown = stmt
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<Result<HashMap<_, _>, _>>()?;
            if unknown.is_empty() {
                return Ok((unknown, Vec::new()));
            }
            let mut stmt = c.prepare("SELECT path FROM sources")?;
            let sources = stmt
                .query_map([], |r| r.get::<_, String>(0))?
                .collect::<Result<Vec<_>, _>>()?;
            Ok((unknown, sources))
        })
        .await
}

async fn record_asking(
    services: &Services,
    client: Option<&QbtClient>,
    torrents: &[Torrent],
    asking: Asking,
) -> Result<u64, CoreError> {
    settle_assumed(services, asking).await?;
    let fresh: Vec<&Torrent> = {
        let seen = seen();
        torrents
            .iter()
            .filter(|t| t.progress >= 1.0 && !seen.contains(&t.hash.to_ascii_lowercase()))
            .collect()
    };
    if fresh.is_empty() {
        return Ok(0);
    }
    let (before, sources) = waiting(services).await?;
    let (local, late) = Local::read(services, sources, asking).await;
    // The torrents were listed before the wait, so they say nothing of a file
    // another pass placed or a scan brought in since. One a scan did is for the
    // next pass, so the torrents are not marked read.
    let mut unknown = waiting(services).await?.0;
    let all = unknown.len();
    unknown.retain(|path, mtime| before.get(path) == Some(mtime));
    let settled = unknown.len() == all;
    let mut found: Vec<(String, String, String)> = Vec::new();
    let mut taken: HashSet<String> = HashSet::new();
    for t in fresh {
        let hash = t.hash.to_ascii_lowercase();
        if settled {
            seen().insert(hash.clone());
        }
        if unknown.is_empty() {
            continue;
        }
        let files: Cow<[TorrentFile]> = if !t.files.is_empty() {
            Cow::Borrowed(&t.files)
        } else {
            let content = local.path(&t.content_path);
            if unknown.contains_key(&content) {
                if taken.insert(content.clone()) {
                    found.push((content, hash, t.name.clone()));
                }
                continue;
            }
            let folder = format!("{}/", content.trim_end_matches('/'));
            let Some(client) = client else { continue };
            if !unknown.keys().any(|p| p.starts_with(&folder)) {
                continue;
            }
            match client.files(&t.hash).await {
                Ok(files) => Cow::Owned(files),
                Err(e) => {
                    tracing::debug!("files of {} not read for origins: {e}", t.name);
                    seen().remove(&hash);
                    continue;
                }
            }
        };
        let base = local.path(&t.save_path);
        for f in files.iter() {
            let path = format!("{}/{}", base.trim_end_matches('/'), slashes(&f.name));
            if unknown.contains_key(&path) && taken.insert(path.clone()) {
                found.push((path, hash.clone(), t.name.clone()));
            }
        }
    }
    let late: Vec<_> = late
        .into_iter()
        .map(|(source, real)| {
            let folder = format!("{}/", source.trim_end_matches('/'));
            let placed: Vec<(String, String)> = found
                .iter()
                .filter(|(path, ..)| real != source && path.starts_with(&folder))
                .map(|(path, hash, _)| (path.clone(), hash.clone()))
                .collect();
            (source, real, placed)
        })
        .collect();
    let now = anibeam_foundation::time::now_secs();
    let count = found.len() as u64;
    let written = services.store
        .tx_async(move |tx| {
            {
                let mut stmt = tx.prepare(
                    "INSERT OR REPLACE INTO file_origins (path, info_hash, torrent_name, recorded_at)
                     VALUES (?1, ?2, ?3, ?4)",
                )?;
                for (path, hash, name) in &found {
                    stmt.execute(params![path, hash, name, now])?;
                }
            }
            // A file the library no longer holds takes its origin with it
            tx.execute(
                "DELETE FROM file_origins WHERE path NOT IN (SELECT path FROM files)",
                [],
            )?;
            Ok(())
        })
        .await;
    // Said only now that the torrents are marked and the files recorded: a
    // pass beside this one that finds a path wrong undoes both
    with_sources(services, |sources| {
        for (source, real, placed) in late {
            if let Some(s) = sources.get_mut(&source) {
                s.missed = true;
                s.assumed.entry(real).or_default().extend(placed);
            }
        }
    });
    written?;
    // The torrents those files came from are kept while the client still has them
    crate::kept::sync(services, client, torrents).await;
    Ok(count)
}

/// Settles what passes assumed of the sources whose lookup was late. Where it
/// has since found another path, the origins recorded by the wrong one go and
/// the finished torrents are read again. They are too when a stuck lookup is
/// due another try.
async fn settle_assumed(services: &Services, asking: Asking) -> Result<(), CoreError> {
    let mut again = false;
    let mut wrong: Vec<(String, String)> = Vec::new();
    with_sources(services, |sources| {
        for source in sources.values_mut() {
            match source.lookup.progress() {
                Progress::Running if source.is_stuck(asking) => {
                    again |= std::mem::take(&mut source.missed);
                }
                Progress::Found(real) => {
                    source.missed = false;
                    for (assumed, placed) in source.assumed.drain().filter(|(a, _)| *a != real) {
                        tracing::debug!("origins read by {assumed} are read again by {real}");
                        again = true;
                        wrong.extend(placed);
                    }
                }
                _ => {}
            }
        }
    });
    if !wrong.is_empty() {
        services
            .store
            .tx_async(move |tx| {
                let mut stmt =
                    tx.prepare("DELETE FROM file_origins WHERE path = ?1 AND info_hash = ?2")?;
                for (path, hash) in &wrong {
                    stmt.execute(params![path, hash])?;
                }
                Ok(())
            })
            .await?;
    }
    if again {
        seen().clear();
    }
    Ok(())
}

/// After a scan brought files in: one read of the client's torrents, only
/// through a client already running, so a scan never starts one. The
/// finished torrents are read again, since one of them may hold the new
/// files. Not a job; a failure is a debug line and the files stay
/// unrecorded until the next read.
pub fn after_scan(downloads: &Arc<Downloads>) {
    seen().clear();
    #[cfg(feature = "phone")]
    crate::phone::after_scan(downloads);
    let Some(client) = downloads.state().qbt.clone() else {
        return;
    };
    let owner = downloads.clone();
    downloads.services.handle.spawn(async move {
        await_sources(&owner.services).await;
        let torrents = match client.torrents().await {
            Ok(t) => t,
            Err(e) => {
                tracing::debug!("origins after a scan skipped: {e}");
                return;
            }
        };
        logged(
            record_from(&owner.services, Some(&client), &torrents).await,
            "after a scan",
        );
    });
}

/// The debug line a read of origins off the caller's path leaves: nothing
/// when no file was new, else how many, or why none were.
pub fn logged(recorded: Result<u64, CoreError>, when: &str) {
    match recorded {
        Ok(0) => {}
        Ok(n) => tracing::debug!("recorded the torrent of {n} files {when}"),
        Err(e) => tracing::debug!("origins {when} not recorded: {e}"),
    }
}

/// A client's path as the library writes it: forward slashes on Windows,
/// and a source the library reaches through a symlink written the way the
/// library added it, so the client's real path and the library's agree.
struct Local {
    /// Each source whose real path differs from the one the library keeps:
    /// (real, as kept).
    links: Vec<(String, String)>,
}

impl Local {
    /// Resolves `sources`. One that takes too long goes by the path it was
    /// last found at, or by its own, and is handed back with that path.
    async fn read(
        services: &Services,
        sources: Vec<String>,
        asking: Asking,
    ) -> (Local, Vec<(String, String)>) {
        let asked: Vec<_> = sources
            .into_iter()
            .map(|s| {
                let asked = with_sources(services, |known| Source::look_up(known, &s, asking));
                (asked, s)
            })
            .collect();
        let mut links = Vec::new();
        let mut late = Vec::new();
        for ((mut lookup, known), source) in asked {
            let until = (lookup.began + asking.limit).into();
            let answer = tokio::time::timeout_at(until, lookup.real.wait_for(Option::is_some))
                .await
                .map(|found| found.ok().and_then(|real| real.clone()));
            let real = answer.unwrap_or_else(|_| {
                tracing::debug!("{source} not resolved in time for origins");
                let assumed = known.unwrap_or_else(|| source.clone());
                late.push((source.clone(), assumed.clone()));
                Some(assumed)
            });
            if let Some(real) = real.filter(|real| *real != source) {
                links.push((real, source));
            }
        }
        (Local { links }, late)
    }

    fn path(&self, client: &str) -> String {
        let p = slashes(client);
        for (real, kept) in &self.links {
            if let Some(rest) = p.strip_prefix(real.as_str())
                && (rest.is_empty() || rest.starts_with('/'))
            {
                return format!("{kept}{rest}");
            }
        }
        p
    }
}

impl Source {
    /// A lookup of `source`, the one running unless it is stuck, and the path
    /// it was last found at.
    fn look_up(sources: &mut Sources, source: &str, asking: Asking) -> (Lookup, Option<String>) {
        let Some(s) = sources.get_mut(source) else {
            let lookup = Lookup::start(source, asking);
            let new = Source {
                lookup: lookup.clone(),
                stuck: 0,
                known: None,
                missed: false,
                assumed: HashMap::new(),
            };
            sources.insert(source.to_string(), new);
            return (lookup, None);
        };
        match s.lookup.progress() {
            Progress::Running if !s.is_stuck(asking) => {
                return (s.lookup.clone(), s.known.clone());
            }
            Progress::Running => s.stuck += 1,
            Progress::Found(real) => {
                s.known = Some(real);
                s.stuck = 0;
            }
            Progress::Failed => {
                s.known = None;
                s.stuck = 0;
            }
        }
        s.lookup = Lookup::start(source, asking);
        (s.lookup.clone(), s.known.clone())
    }

    /// Whether the running lookup is so old that another is worth a try.
    fn is_stuck(&self, asking: Asking) -> bool {
        self.lookup.began.elapsed() >= asking.patience(self.stuck)
    }
}

impl Lookup {
    /// Its thread is not one of the runtime's, which waits for its blocking
    /// threads when it shuts down.
    fn start(source: &str, asking: Asking) -> Lookup {
        let (tx, real) = watch::channel(None);
        let owned = source.to_string();
        let spawned = std::thread::Builder::new()
            .name("source-lookup".into())
            .spawn(move || {
                let _ = tx.send((asking.resolve)(&owned));
            });
        if let Err(e) = spawned {
            tracing::debug!("{source} not looked up for origins: {e}");
        }
        Lookup {
            real,
            began: Instant::now(),
        }
    }

    fn progress(&self) -> Progress {
        // Before the answer is read, so one that lands in between is not
        // taken for a failure
        let ended = self.real.has_changed().is_err();
        match self.real.borrow().clone() {
            Some(real) => Progress::Found(real),
            None if ended => Progress::Failed,
            None => Progress::Running,
        }
    }
}

/// `source` with its symlinks followed. None when it is not there.
fn real_path(source: &str) -> Option<String> {
    let real = std::fs::canonicalize(source).ok()?;
    Some(slashes(&real.to_string_lossy()))
}

fn slashes(p: &str) -> String {
    if cfg!(windows) {
        p.replace('\\', "/")
    } else {
        p.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anibeam_foundation::testing::Running;
    use anibeam_net::FakeHttp;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    fn origin(hash: &str, name: &str) -> Origin {
        Origin {
            hash: hash.into(),
            name: name.into(),
        }
    }

    fn running_with(http: Arc<FakeHttp>) -> (tempfile::TempDir, Running) {
        let dir = tempfile::tempdir().unwrap();
        let running = Running::open(dir.path(), http);
        (dir, running)
    }

    /// One show with episode 1 on its own and episode 2 inside a batch
    /// folder, the way two torrents would leave them.
    fn library(running: &Running) -> u64 {
        running.services.store
            .write(|c| {
                c.execute(
                    "INSERT INTO sources (path, available, added_at) VALUES ('/lib', 1, 0)",
                    [],
                )?;
                c.execute(
                    "INSERT INTO series (source_id, kind, path, folder_name, added_at)
                     VALUES (1, 'show', '/lib/Show', 'Show', 0)",
                    [],
                )?;
                for (path, n) in [
                    ("/lib/Show/[Grp] Show - 01 [1080p].mkv", 1.0),
                    ("/lib/Show/Batch/Show - 02.mkv", 2.0),
                ] {
                    c.execute(
                        "INSERT INTO files (series_id, path, size, mtime, kind, number, label, episode_key, sidecars, seen_at)
                         VALUES (1, ?1, 0, 0, 'episode', ?2, 'EP', ?3, '[]', 0)",
                        params![path, n, format!("{n}")],
                    )?;
                }
                Ok(1)
            })
            .unwrap()
    }

    fn torrent(hash: &str, name: &str, content: &str) -> Torrent {
        let mut t = crate::qbt::tests_torrent();
        t.progress = 1.0;
        t.hash = hash.into();
        t.name = name.into();
        t.save_path = "/lib/Show".into();
        t.content_path = content.into();
        t
    }

    /// A one-file torrent is its content path; a batch is read file by
    /// file. A torrent elsewhere records nothing, and a second pass over
    /// files already known asks the client for nothing.
    #[test]
    fn the_client_says_which_torrent_holds_each_file() {
        let http = FakeHttp::new();
        let (_dir, running) = running_with(http.clone());
        library(&running);
        http.push_for(
            "torrents/files",
            200,
            r#"[{"name":"Batch/Show - 02.mkv","size":1,"progress":1}]"#,
        );
        let client = QbtClient::new("http://localhost:9090", "me", "pw", http.clone());
        let torrents = vec![
            torrent(
                "AAA",
                "[Grp] Show - 01 [1080p].mkv",
                "/lib/Show/[Grp] Show - 01 [1080p].mkv",
            ),
            torrent("R1BBB", "Batch", "/lib/Show/Batch"),
            torrent("R1CCC", "Elsewhere", "/downloads/Elsewhere"),
        ];
        let n = running
            .services
            .handle
            .block_on(record_from(&running.services, Some(&client), &torrents))
            .unwrap();
        assert_eq!(n, 2);
        let known = running
            .services
            .store
            .read(|c| {
                of(
                    c,
                    &[
                        "/lib/Show/[Grp] Show - 01 [1080p].mkv",
                        "/lib/Show/Batch/Show - 02.mkv",
                    ],
                )
            })
            .unwrap();
        assert_eq!(
            known["/lib/Show/[Grp] Show - 01 [1080p].mkv"],
            origin("aaa", "[Grp] Show - 01 [1080p].mkv")
        );
        assert_eq!(
            known["/lib/Show/Batch/Show - 02.mkv"],
            origin("r1bbb", "Batch")
        );

        let asked = http.requests().len();
        let again = running
            .services
            .handle
            .block_on(record_from(&running.services, Some(&client), &torrents))
            .unwrap();
        assert_eq!(again, 0);
        assert_eq!(http.requests().len(), asked);

        // Downloaded over by another torrent: the file is newer than its
        // record, so that record is not its origin any more, and the new
        // torrent is once the client is read. A file the library no longer
        // holds loses its origin. The record goes back in time rather than
        // the file forward, so the new record, made now, is not older than
        // the file.
        running
            .services
            .store
            .write(|c| {
                c.execute(
                    "UPDATE file_origins SET recorded_at = (SELECT mtime FROM files WHERE number = 1) - 10
                     WHERE path = '/lib/Show/[Grp] Show - 01 [1080p].mkv'",
                    [],
                )?;
                c.execute("DELETE FROM files WHERE number = 2", [])?;
                Ok(())
            })
            .unwrap();
        let stale = running
            .services
            .store
            .read(|c| of(c, &["/lib/Show/[Grp] Show - 01 [1080p].mkv"]))
            .unwrap();
        assert!(stale.is_empty(), "{stale:?}");
        seen().clear();
        let over = vec![torrent(
            "R1DDD",
            "[Grp] Show - 01 [1080p].mkv",
            "/lib/Show/[Grp] Show - 01 [1080p].mkv",
        )];
        running
            .services
            .handle
            .block_on(record_from(&running.services, Some(&client), &over))
            .unwrap();
        let known = running
            .services
            .store
            .read(|c| {
                of(
                    c,
                    &[
                        "/lib/Show/[Grp] Show - 01 [1080p].mkv",
                        "/lib/Show/Batch/Show - 02.mkv",
                    ],
                )
            })
            .unwrap();
        assert_eq!(known.len(), 1, "{known:?}");
        assert_eq!(known["/lib/Show/[Grp] Show - 01 [1080p].mkv"].hash, "r1ddd");
        running.shutdown();
    }

    /// The phone's engine lists each torrent's files with it and has no
    /// client to ask (#620): a batch written straight into the show folder
    /// is read from that list, without a request.
    #[test]
    fn a_torrent_that_lists_its_files_is_read_from_them() {
        let http = FakeHttp::new();
        let (_dir, running) = running_with(http.clone());
        library(&running);
        let file = |name: &str| TorrentFile {
            name: name.into(),
            size: 1,
            progress: 1.0,
            priority: 1,
            episode: None,
        };
        // librqbit writes a batch's files straight into its save path, with no root
        // folder, so the content path the engine reports holds none of them.
        let mut batch = torrent("EEE", "Show Batch", "/lib/Show/Batch/Show Batch");
        batch.save_path = "/lib/Show/Batch".into();
        batch.files = vec![file("Show - 02.mkv"), file("Show - 03.mkv")];
        let mut one = torrent(
            "FFF",
            "[Grp] Show - 01 [1080p].mkv",
            "/lib/Show/[Grp] Show - 01 [1080p].mkv",
        );
        one.files = vec![file("[Grp] Show - 01 [1080p].mkv")];
        // Without a list of its own and no client, a batch records nothing, even one
        // whose folder holds a file with no origin.
        let unlisted = torrent("GGG", "Batch", "/lib/Show/Batch");
        let n = running
            .services
            .handle
            .block_on(record_from(
                &running.services,
                None,
                &[batch, one, unlisted],
            ))
            .unwrap();
        assert_eq!(n, 2);
        assert!(http.requests().is_empty());
        let known = running
            .services
            .store
            .read(|c| {
                of(
                    c,
                    &[
                        "/lib/Show/[Grp] Show - 01 [1080p].mkv",
                        "/lib/Show/Batch/Show - 02.mkv",
                    ],
                )
            })
            .unwrap();
        assert_eq!(
            known["/lib/Show/Batch/Show - 02.mkv"],
            origin("eee", "Show Batch")
        );
        assert_eq!(
            known["/lib/Show/[Grp] Show - 01 [1080p].mkv"],
            origin("fff", "[Grp] Show - 01 [1080p].mkv")
        );
        running.shutdown();
    }

    /// A library with episode 3 in a source of its own, `at`, and the finished
    /// torrent that holds it under the source's real path, `/real` before it.
    fn behind(running: &Running, at: &str, hash: &str) -> Torrent {
        let source = at.to_string();
        running
            .services
            .store
            .write(move |c| {
                c.execute(
                    "INSERT INTO sources (path, available, added_at) VALUES (?1, 1, 0)",
                    [&source],
                )?;
                c.execute(
                    "INSERT INTO files (series_id, path, size, mtime, kind, number, label, episode_key, sidecars, seen_at)
                     VALUES (1, ?1 || '/Show - 03.mkv', 0, 0, 'episode', 3, 'EP', ?1, '[]', 0)",
                    [&source],
                )?;
                Ok(())
            })
            .unwrap();
        torrent(hash, hash, &format!("/real{at}/Show - 03.mkv"))
    }

    fn pass(running: &Running, torrents: &[Torrent], asking: Asking) -> u64 {
        let read = record_asking(&running.services, None, torrents, asking);
        running
            .services
            .handle
            .block_on(async { tokio::time::timeout(Duration::from_secs(20), read).await })
            .expect("the pass answers")
            .unwrap()
    }

    /// A source on a mount that hangs (#1421) does not hold up the pass: what
    /// needs no link and what sits behind another source is recorded, and the
    /// rest once the mount answers, from the one lookup it had.
    #[test]
    fn a_source_that_hangs_does_not_hold_up_the_pass() {
        static ASKED: AtomicUsize = AtomicUsize::new(0);
        static HANGS: Mutex<()> = Mutex::new(());
        fn resolve(source: &str) -> Option<String> {
            if source == "/hung" {
                ASKED.fetch_add(1, Ordering::SeqCst);
                drop(recover(&HANGS));
            }
            Some(match source {
                "/lib" => source.into(),
                _ => format!("/real{source}"),
            })
        }
        let asking = Asking {
            limit: Duration::from_secs(2),
            retry: Duration::from_secs(3600),
            resolve,
        };
        let (_dir, running) = running_with(FakeHttp::new());
        library(&running);
        let torrents = vec![
            torrent("R2AAA", "one", "/lib/Show/[Grp] Show - 01 [1080p].mkv"),
            behind(&running, "/hung", "R2BBB"),
            behind(&running, "/linked", "R2CCC"),
        ];
        let hold = recover(&HANGS);
        assert_eq!(pass(&running, &torrents, asking), 2);
        // A scan clears what was read; the lookup is overdue, so it is neither
        // waited for nor started again
        seen().clear();
        let began = Instant::now();
        assert_eq!(pass(&running, &torrents, asking), 0);
        assert!(began.elapsed() < asking.limit);
        assert_eq!(ASKED.load(Ordering::SeqCst), 1);

        drop(hold);
        let began = Instant::now();
        while pass(&running, &torrents, asking) == 0 {
            assert!(
                began.elapsed() < Duration::from_secs(20),
                "the late source is read once it answers"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
        let known = running
            .services
            .store
            .read(|c| of(c, &["/hung/Show - 03.mkv", "/linked/Show - 03.mkv"]))
            .unwrap();
        assert_eq!(known["/hung/Show - 03.mkv"], origin("r2bbb", "R2BBB"));
        assert_eq!(known["/linked/Show - 03.mkv"], origin("r2ccc", "R2CCC"));
        running.shutdown();
    }

    /// A lookup stuck on a mount that is gone for good does not speak for the
    /// one mounted there since: once it is old, another is tried.
    #[test]
    fn a_stuck_lookup_is_tried_again() {
        static ASKED: AtomicUsize = AtomicUsize::new(0);
        static HANGS: Mutex<()> = Mutex::new(());
        fn resolve(source: &str) -> Option<String> {
            if source == "/stuck" && ASKED.fetch_add(1, Ordering::SeqCst) == 0 {
                drop(recover(&HANGS));
            }
            Some(match source {
                "/lib" => source.into(),
                _ => format!("/real{source}"),
            })
        }
        let asking = Asking {
            limit: Duration::from_millis(200),
            retry: Duration::from_secs(3600),
            resolve,
        };
        let (_dir, running) = running_with(FakeHttp::new());
        library(&running);
        let torrents = vec![behind(&running, "/stuck", "R3AAA")];
        let hold = recover(&HANGS);
        assert_eq!(pass(&running, &torrents, asking), 0);
        let again = Asking {
            limit: Duration::from_secs(20),
            retry: Duration::ZERO,
            ..asking
        };
        assert_eq!(pass(&running, &torrents, again), 1);
        assert_eq!(ASKED.load(Ordering::SeqCst), 2);
        drop(hold);
        running.shutdown();
    }

    /// Waits for the lookup of `source` that a pass did not wait for.
    fn settle(running: &Running, source: &str) {
        let began = Instant::now();
        while !matches!(
            with_sources(&running.services, |s| s[source].lookup.progress()),
            Progress::Found(_)
        ) {
            assert!(
                began.elapsed() < Duration::from_secs(20),
                "{source} answers"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    const SLOW: Asking = Asking {
        limit: Duration::from_millis(50),
        retry: Duration::from_secs(3600),
        resolve: real_path,
    };

    /// A source that is always slower than a pass waits goes by the path its
    /// last lookup found, however long ago, so the next pass places its files.
    #[test]
    fn a_slow_answer_is_used_by_the_next_pass() {
        let asking = Asking {
            resolve: |source| {
                if source != "/slow" {
                    return Some(source.into());
                }
                std::thread::sleep(Duration::from_millis(500));
                Some("/real/slow".into())
            },
            ..SLOW
        };
        let (_dir, running) = running_with(FakeHttp::new());
        library(&running);
        let torrents = vec![behind(&running, "/slow", "R4AAA")];
        assert_eq!(pass(&running, &torrents, asking), 0);
        settle(&running, "/slow");
        assert_eq!(pass(&running, &torrents, asking), 1);
        running.shutdown();
    }

    /// A slow source that points elsewhere since its last lookup is read by the
    /// old path once. When the new one is found, what the old one placed goes.
    #[test]
    fn a_slow_source_that_moved_is_read_again() {
        static ASKED: AtomicUsize = AtomicUsize::new(0);
        let asking = Asking {
            resolve: |source| {
                if source != "/moved" {
                    return Some(source.into());
                }
                let first = ASKED.fetch_add(1, Ordering::SeqCst) == 0;
                std::thread::sleep(Duration::from_millis(500));
                Some(if first { "/before" } else { "/real/moved" }.into())
            },
            ..SLOW
        };
        let (_dir, running) = running_with(FakeHttp::new());
        library(&running);
        let torrents = vec![
            torrent("R6AAA", "old", "/before/Show - 03.mkv"),
            behind(&running, "/moved", "R6BBB"),
        ];
        let placed = || {
            let known = running
                .services
                .store
                .read(|c| of(c, &["/moved/Show - 03.mkv"]))
                .unwrap();
            known.get("/moved/Show - 03.mkv").map(|o| o.hash.clone())
        };
        assert_eq!(pass(&running, &torrents, asking), 0);
        settle(&running, "/moved");
        assert_eq!(pass(&running, &torrents, asking), 1);
        assert_eq!(placed().as_deref(), Some("r6aaa"));
        settle(&running, "/moved");
        assert_eq!(pass(&running, &torrents, asking), 1);
        assert_eq!(placed().as_deref(), Some("r6bbb"));
        running.shutdown();
    }

    /// However long a mount was away, a scan that finds files has it tried again
    /// within minutes.
    #[test]
    fn a_scan_cuts_the_doubled_retry_short() {
        let (_running, real) = watch::channel(None);
        let away = Source {
            lookup: Lookup {
                real,
                began: Instant::now(),
            },
            stuck: 40,
            known: None,
            missed: true,
            assumed: HashMap::new(),
        };
        let (_dir, running) = running_with(FakeHttp::new());
        let services = &running.services;
        with_sources(services, |s| s.insert("/away".into(), away));
        let patience = || WAITED_ON.patience(with_sources(services, |s| s["/away"].stuck));
        assert_eq!(patience(), Duration::from_secs(30 * 1024));
        services.handle.block_on(await_sources(services));
        assert_eq!(patience(), Duration::from_secs(240));
        running.shutdown();
    }

    /// A pass that waited on a source does not write what it read before the
    /// wait over the origin another pass recorded meanwhile, nor on a file
    /// replaced meanwhile.
    #[test]
    fn a_pass_that_waited_leaves_a_newer_origin() {
        static ASKED: AtomicBool = AtomicBool::new(false);
        static ANSWERS: AtomicBool = AtomicBool::new(false);
        fn resolve(source: &str) -> Option<String> {
            if source == "/held" {
                ASKED.store(true, Ordering::SeqCst);
                while !ANSWERS.load(Ordering::SeqCst) {
                    std::thread::sleep(Duration::from_millis(5));
                }
            }
            Some(source.into())
        }
        let patient = Asking {
            limit: Duration::from_secs(60),
            retry: Duration::from_secs(3600),
            resolve,
        };
        let brief = Asking {
            limit: Duration::from_millis(100),
            ..patient
        };
        let (_dir, running) = running_with(FakeHttp::new());
        library(&running);
        behind(&running, "/held", "R5AAA");
        let path = "/lib/Show/[Grp] Show - 01 [1080p].mkv";
        let replaced = "/lib/Show/Batch/Show - 02.mkv";
        assert_eq!(
            pass(&running, &[torrent("R5DDD", "first", replaced)], WAITED_ON),
            1
        );
        let old = [
            torrent("R5BBB", "old", path),
            torrent("R5EEE", "old", replaced),
        ];
        let new = [torrent("R5CCC", "new", path)];
        let services = &running.services;
        let (waited, recorded) = services.handle.block_on(async {
            tokio::join!(record_asking(services, None, &old, patient), async {
                while !ASKED.load(Ordering::SeqCst) {
                    tokio::time::sleep(Duration::from_millis(5)).await;
                }
                let recorded = record_asking(services, None, &new, brief).await;
                let touched = services.store.write_async(move |c| {
                    c.execute(
                        "UPDATE files SET mtime = 4000000000 WHERE path = ?1",
                        [replaced],
                    )?;
                    Ok(())
                });
                touched.await.unwrap();
                ANSWERS.store(true, Ordering::SeqCst);
                recorded
            })
        });
        assert_eq!((waited.unwrap(), recorded.unwrap()), (0, 1));
        let known = services.store.read(|c| of(c, &[path])).unwrap();
        assert_eq!(known[path], origin("r5ccc", "new"));
        // The replaced file is for the next pass, which reads the torrents anew
        assert_eq!(pass(&running, &old, brief), 1);
        running.shutdown();
    }

    fn release(title: &str, link: &str) -> Release {
        serde_json::from_value(serde_json::json!({ "title": title, "link": link })).unwrap()
    }

    /// With the torrent known, On disk is that torrent's alone: a release
    /// whose name reads the same but is another torrent is only another
    /// release on disk, and the known one is on disk whatever its name.
    #[test]
    fn on_disk_goes_by_the_torrent_where_one_is_known() {
        let http = FakeHttp::new();
        let (_dir, running) = running_with(http.clone());
        library(&running);
        running.services.store
            .write(|c| {
                c.execute(
                    "INSERT INTO file_origins (path, info_hash, torrent_name, recorded_at)
                     VALUES ('/lib/Show/[Grp] Show - 01 [1080p].mkv', 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa', 'renamed upload', 0)",
                    [],
                )?;
                Ok(())
            })
            .unwrap();
        let items = vec![
            release(
                "[Grp] Show - 01 [1080p]",
                "magnet:?xt=urn:btih:0000000000000000000000000000000000000000",
            ),
            release(
                "[Grp] Show - 01 [1080p]",
                "magnet:?xt=urn:btih:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
            ),
            // No origin for episode 2: the name still decides
            release("Show - 02", "https://example.invalid/2.torrent"),
        ];
        let (facts, show) = crate::annotate(&running.services, "Show", &items);
        assert!(show.is_some());
        assert_eq!((facts[0].on_disk, facts[0].other_on_disk), (false, true));
        assert_eq!((facts[1].on_disk, facts[1].other_on_disk), (true, false));
        assert!(facts[2].on_disk, "{:?}", facts[2]);
        running.shutdown();
    }
}
