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
use std::time::Duration;

use rusqlite::params;
use tokio::sync::{Notify, mpsc, watch};
use tokio::time::Instant;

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
/// may never be (#1421), so a pass goes on without it and what it holds is
/// recorded once it is.
#[derive(Clone, Copy)]
struct Asking {
    /// How long a pass waits for a lookup, from when the lookup started.
    limit: Duration,
    /// How long a try gets before the next is made beside it, since one stuck
    /// on a dead mount stays stuck once the mount is back. Doubles with each
    /// that sticks, so their threads stay few.
    retry: Duration,
    resolve: fn(&str) -> Option<String>,
}

const ASKING: Asking = Asking {
    limit: Duration::from_secs(2),
    retry: Duration::from_secs(30),
    resolve: real_path,
};

/// A source's real path being looked up.
#[derive(Clone)]
struct Lookup {
    /// None until it is over, then the path, or None when it is not there.
    answer: watch::Receiver<Option<Option<String>>>,
    began: Instant,
}

/// The last lookup of each source, which every pass that needs it shares.
static LOOKUPS: LazyLock<Mutex<HashMap<String, Lookup>>> = LazyLock::new(Default::default);

/// Said after a scan brought files in, when a mount may well be back.
static SCANNED: Notify = Notify::const_new();

/// One pass at a time, so one never writes over what another just recorded.
static PASS: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Torrents marked read, unless the pass that marked them ends early.
struct Marked(Vec<String>);

impl Marked {
    fn keep(mut self) {
        self.0.clear();
    }
}

impl Drop for Marked {
    fn drop(&mut self) {
        let mut seen = seen();
        for hash in &self.0 {
            seen.remove(hash);
        }
    }
}

/// Records which finished torrent holds each library file whose origin is
/// unknown, or older than the file. A torrent that lists its own files (the
/// phone's engine, #620) is read from that list; otherwise a one-file
/// torrent is its content path and a batch is asked of `client` file by
/// file. A torrent still downloading is left for a later read, and a
/// finished one is read once until the library gains files again, so a
/// client full of done torrents costs no request at all. Two torrents
/// holding one path (a cross-seed) leave the first one read. A source that is
/// slow to resolve is left out of the count: its files are recorded when it is.
pub async fn record_from(
    services: &Arc<Services>,
    client: Option<&Arc<QbtClient>>,
    torrents: &[Torrent],
) -> Result<u64, CoreError> {
    record_asking(services, client, torrents, ASKING).await
}

/// Waits for the pass now running, for a caller whose own found its torrents
/// already marked by it.
pub async fn pass_over() {
    drop(PASS.lock().await);
}

async fn record_asking(
    services: &Arc<Services>,
    client: Option<&Arc<QbtClient>>,
    torrents: &[Torrent],
    asking: Asking,
) -> Result<u64, CoreError> {
    let done = |t: &Torrent| t.progress >= 1.0;
    let new = {
        let seen = seen();
        let unread = |t: &Torrent| !seen.contains(&t.hash.to_ascii_lowercase());
        torrents.iter().any(|t| done(t) && unread(t))
    };
    if !new {
        return Ok(0);
    }
    // Read before anything is waited for, while the torrents are as they were
    // listed
    let (waiting, sources) = files_waiting(services).await?;
    let one = PASS.lock().await;
    let mut marked = Marked(Vec::new());
    let fresh: Vec<Torrent> = {
        let mut seen = seen();
        let mut mark = |t: &&Torrent| {
            let hash = t.hash.to_ascii_lowercase();
            let new = seen.insert(hash.clone());
            if new {
                marked.0.push(hash);
            }
            new
        };
        let read = torrents.iter().filter(|t| done(t) && mark(t));
        read.cloned().collect()
    };
    if fresh.is_empty() {
        return Ok(0);
    }
    let asked: Vec<_> = sources
        .into_iter()
        .map(|source| (look_up(services, &source, asking), source))
        .collect();
    let mut links = Vec::new();
    let mut late = Vec::new();
    for (mut lookup, source) in asked {
        let until = lookup.began + asking.limit;
        match tokio::time::timeout_at(until, lookup.real()).await {
            Ok(real) => links.extend(link(real, source)),
            Err(_) => late.push((lookup, source)),
        }
    }
    let (count, more) = place(services, client, &fresh, &waiting, Local { links }).await?;
    // A file a scan brought in since is for the next pass, which needs the
    // torrents unmarked. One it brings in later clears the marks itself.
    if !more {
        marked.keep();
    }
    drop(one);
    if !late.is_empty() {
        let read = Arc::new((fresh, waiting));
        for (mut lookup, source) in late {
            tracing::debug!("{source} not resolved in time for origins");
            let (owner, client, read) = (services.clone(), client.cloned(), read.clone());
            services.handle.spawn(async move {
                let Some(link) = link(lookup.real().await, source) else {
                    return;
                };
                let _one = PASS.lock().await;
                let (torrents, waiting) = &*read;
                let links = vec![link];
                let marked = Marked(
                    torrents
                        .iter()
                        .map(|t| t.hash.to_ascii_lowercase())
                        .collect(),
                );
                let recorded =
                    place(&owner, client.as_ref(), torrents, waiting, Local { links }).await;
                if recorded.is_ok() {
                    marked.keep();
                }
                logged(recorded.map(|(count, _)| count), "from a slow source");
            });
        }
    }
    Ok(count)
}

/// The files whose origin is unknown or older than the file, each with its
/// time, and the library sources, or none of those when no file waits.
async fn files_waiting(
    services: &Services,
) -> Result<(HashMap<String, i64>, Vec<String>), CoreError> {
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

/// Records which of `torrents` holds each file in `waiting`, as `local` reads
/// their paths. The torrents were listed when `waiting` was read, so they say
/// nothing of a file recorded, replaced or brought in since: that one is left
/// alone. Says how many it recorded and whether others wait now.
async fn place(
    services: &Services,
    client: Option<&Arc<QbtClient>>,
    torrents: &[Torrent],
    waiting: &HashMap<String, i64>,
    local: Local,
) -> Result<(u64, bool), CoreError> {
    let mut unknown = files_waiting(services).await?.0;
    let all = unknown.len();
    unknown.retain(|path, mtime| waiting.get(path) == Some(mtime));
    let more = unknown.len() < all;
    let mut found: Vec<(String, String, String, i64)> = Vec::new();
    let mut taken: HashSet<String> = HashSet::new();
    for t in torrents {
        let hash = t.hash.to_ascii_lowercase();
        if unknown.is_empty() {
            continue;
        }
        let files: Cow<[TorrentFile]> = if !t.files.is_empty() {
            Cow::Borrowed(&t.files)
        } else {
            let content = local.path(&t.content_path);
            if let Some(mtime) = unknown.get(&content) {
                if taken.insert(content.clone()) {
                    found.push((content, hash, t.name.clone(), *mtime));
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
            if let Some(mtime) = unknown.get(&path)
                && taken.insert(path.clone())
            {
                found.push((path, hash.clone(), t.name.clone(), *mtime));
            }
        }
    }
    let now = anibeam_foundation::time::now_secs();
    let count = services.store
        .tx_async(move |tx| {
            let mut count = 0;
            {
                // Not on a file replaced while the client was asked
                let mut stmt = tx.prepare(
                    "INSERT OR REPLACE INTO file_origins (path, info_hash, torrent_name, recorded_at)
                     SELECT path, ?2, ?3, ?4 FROM files WHERE path = ?1 AND mtime = ?5",
                )?;
                for (path, hash, name, mtime) in &found {
                    count += stmt.execute(params![path, hash, name, now, mtime])? as u64;
                }
            }
            // A file the library no longer holds takes its origin with it
            tx.execute(
                "DELETE FROM file_origins WHERE path NOT IN (SELECT path FROM files)",
                [],
            )?;
            Ok(count)
        })
        .await?;
    // The torrents those files came from are kept while the client still has them
    crate::kept::sync(services, client.map(|c| &**c), torrents).await;
    Ok((count, more))
}

/// After a scan brought files in: one read of the client's torrents, only
/// through a client already running, so a scan never starts one. The
/// finished torrents are read again, since one of them may hold the new
/// files. Not a job; a failure is a debug line and the files stay
/// unrecorded until the next read.
pub fn after_scan(downloads: &Arc<Downloads>) {
    seen().clear();
    SCANNED.notify_waiters();
    #[cfg(feature = "phone")]
    crate::phone::after_scan(downloads);
    let Some(client) = downloads.state().qbt.clone() else {
        return;
    };
    let owner = downloads.clone();
    downloads.services.handle.spawn(async move {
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

/// (real, as kept) of a source whose real path is another than its own.
fn link(real: Option<String>, source: String) -> Option<(String, String)> {
    real.filter(|real| *real != source)
        .map(|real| (real, source))
}

impl Lookup {
    async fn real(&mut self) -> Option<String> {
        let answer = self.answer.wait_for(Option::is_some).await.ok()?;
        answer.clone().flatten()
    }

    fn is_running(&self) -> bool {
        self.answer.borrow().is_none() && self.answer.has_changed().is_ok()
    }
}

/// The lookup of `source` now running, else a new one.
fn look_up(services: &Services, source: &str, asking: Asking) -> Lookup {
    let mut lookups = recover(&LOOKUPS);
    if let Some(running) = lookups.get(source).filter(|l| l.is_running()) {
        return running.clone();
    }
    let (tx, answer) = watch::channel(None);
    services
        .handle
        .spawn(resolve_until_known(source.to_string(), asking, tx));
    let began = Instant::now();
    let lookup = Lookup { answer, began };
    lookups.insert(source.to_string(), lookup.clone());
    lookup
}

/// Tries `source` until one try answers. Each has a thread of its own, not one
/// of the runtime's, which waits for its blocking threads when it shuts down.
async fn resolve_until_known(
    source: String,
    asking: Asking,
    known: watch::Sender<Option<Option<String>>>,
) {
    let (tx, mut answers) = mpsc::unbounded_channel();
    let mut stuck = 0u32;
    loop {
        let (owned, tx) = (source.clone(), tx.clone());
        let spawned = std::thread::Builder::new()
            .name("source-lookup".into())
            .spawn(move || {
                let _ = tx.send((asking.resolve)(&owned));
            });
        if let Err(e) = spawned {
            tracing::debug!("{source} not looked up for origins: {e}");
        }
        let began = Instant::now();
        loop {
            // Past ten the wait stays about eight hours
            let next = began + asking.retry * 2u32.pow(stuck.min(10));
            tokio::select! {
                answer = answers.recv() => {
                    known.send_replace(Some(answer.flatten()));
                    return;
                }
                () = tokio::time::sleep_until(next) => break,
                // Four minutes at most, and doubling from there again
                () = SCANNED.notified() => stuck = stuck.min(3),
            }
        }
        stuck += 1;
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
        let client = Arc::new(client);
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

    /// A file in a source of its own, `at`, and the finished torrent that holds
    /// it under the source's real path, `/real` before it.
    fn behind(running: &Running, at: &str, file: &str, hash: &str) -> Torrent {
        let source = at.to_string();
        let path = format!("{at}/{file}");
        running
            .services
            .store
            .write(move |c| {
                c.execute(
                    "INSERT OR IGNORE INTO sources (path, available, added_at) VALUES (?1, 1, 0)",
                    [&source],
                )?;
                c.execute(
                    "INSERT INTO files (series_id, path, size, mtime, kind, number, label, episode_key, sidecars, seen_at)
                     VALUES (1, ?1, 0, 0, 'episode', 3, 'EP', ?1, '[]', 0)",
                    [&path],
                )?;
                Ok(())
            })
            .unwrap();
        torrent(hash, hash, &format!("/real{at}/{file}"))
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

    fn hash_of(running: &Running, path: &str) -> Option<String> {
        let known = running.services.store.read(|c| of(c, &[path])).unwrap();
        known.get(path).map(|o| o.hash.clone())
    }

    /// Waits for `path` to have an origin, with no pass to give it one.
    fn placed(running: &Running, path: &str) -> String {
        let began = Instant::now();
        loop {
            if let Some(hash) = hash_of(running, path) {
                return hash;
            }
            assert!(began.elapsed() < Duration::from_secs(20), "{path} placed");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn touch(running: &Running, path: &str) {
        let path = path.to_string();
        running
            .services
            .store
            .write(move |c| {
                c.execute("UPDATE files SET mtime = 1 WHERE path = ?1", [&path])?;
                Ok(())
            })
            .unwrap();
    }

    /// A source on a mount that hangs (#1421) does not hold up the pass: what
    /// needs no link and what sits behind another source is recorded, and the
    /// rest as soon as the mount answers. A file replaced meanwhile is not.
    #[test]
    fn a_source_that_hangs_does_not_hold_up_the_pass() {
        static ASKED: AtomicUsize = AtomicUsize::new(0);
        static ANSWERS: AtomicBool = AtomicBool::new(false);
        let asking = Asking {
            retry: Duration::from_secs(3600),
            resolve: |source| {
                if source == "/hung" {
                    ASKED.fetch_add(1, Ordering::SeqCst);
                    while !ANSWERS.load(Ordering::SeqCst) {
                        std::thread::sleep(Duration::from_millis(5));
                    }
                }
                Some(match source {
                    "/lib" => source.into(),
                    _ => format!("/real{source}"),
                })
            },
            ..ASKING
        };
        let (_dir, running) = running_with(FakeHttp::new());
        library(&running);
        let torrents = vec![
            torrent("R2AAA", "one", "/lib/Show/[Grp] Show - 01 [1080p].mkv"),
            behind(&running, "/hung", "Show - 03.mkv", "R2BBB"),
            behind(&running, "/hung", "Show - 04.mkv", "R2CCC"),
            behind(&running, "/linked", "Show - 05.mkv", "R2DDD"),
        ];
        assert_eq!(pass(&running, &torrents, asking), 2);
        assert_eq!(
            hash_of(&running, "/linked/Show - 05.mkv").as_deref(),
            Some("r2ddd")
        );
        // A scan clears what was read; the lookup is overdue, so it is neither
        // waited for nor started again
        seen().clear();
        let began = Instant::now();
        assert_eq!(pass(&running, &torrents, asking), 0);
        assert!(began.elapsed() < asking.limit);
        assert_eq!(ASKED.load(Ordering::SeqCst), 1);

        touch(&running, "/hung/Show - 04.mkv");
        ANSWERS.store(true, Ordering::SeqCst);
        assert_eq!(placed(&running, "/hung/Show - 03.mkv"), "r2bbb");
        assert_eq!(hash_of(&running, "/hung/Show - 04.mkv"), None);
        running.shutdown();
    }

    /// A lookup stuck on a mount that is gone for good does not speak for the
    /// one mounted there since: another is tried, with no pass to ask for it.
    #[test]
    fn a_stuck_lookup_is_tried_again() {
        static ASKED: AtomicUsize = AtomicUsize::new(0);
        static DONE: AtomicBool = AtomicBool::new(false);
        let asking = Asking {
            limit: Duration::from_millis(50),
            retry: Duration::from_millis(300),
            resolve: |source| {
                if source == "/lib" {
                    return Some(source.into());
                }
                if ASKED.fetch_add(1, Ordering::SeqCst) == 0 {
                    while !DONE.load(Ordering::SeqCst) {
                        std::thread::sleep(Duration::from_millis(5));
                    }
                }
                Some(format!("/real{source}"))
            },
        };
        let (_dir, running) = running_with(FakeHttp::new());
        library(&running);
        let torrents = vec![behind(&running, "/stuck", "Show - 03.mkv", "R3AAA")];
        assert_eq!(pass(&running, &torrents, asking), 0);
        assert_eq!(placed(&running, "/stuck/Show - 03.mkv"), "r3aaa");
        DONE.store(true, Ordering::SeqCst);
        running.shutdown();
    }

    /// A pass that ends early, as when whoever asked stops waiting, does not
    /// leave its torrents marked read.
    #[test]
    fn a_pass_cut_short_is_read_again() {
        let asking = Asking {
            limit: Duration::from_secs(20),
            resolve: |source| {
                if source == "/cut" {
                    std::thread::sleep(Duration::from_millis(500));
                }
                Some(source.into())
            },
            ..ASKING
        };
        let (_dir, running) = running_with(FakeHttp::new());
        library(&running);
        behind(&running, "/cut", "Show - 03.mkv", "R4AAA");
        let path = "/lib/Show/[Grp] Show - 01 [1080p].mkv";
        let torrents = [torrent("R4BBB", "one", path)];
        let services = &running.services;
        services.handle.block_on(async {
            let read = record_asking(services, None, &torrents, asking);
            let cut = tokio::time::timeout(Duration::from_millis(100), read).await;
            assert!(cut.is_err());
        });
        assert_eq!(pass(&running, &torrents, asking), 1);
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
