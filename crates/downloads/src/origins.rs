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

/// How long a pass waits for the library sources to be resolved on disk. One
/// on a mount that hangs may never be, and the torrent list waits for the pass.
const RESOLVE_LIMIT: Duration = Duration::from_secs(2);

/// The last lookup of each source's real path: the path once it is known. A
/// lookup is over when its sender is gone.
static LOOKUPS: LazyLock<Mutex<HashMap<String, watch::Receiver<Option<String>>>>> =
    LazyLock::new(Default::default);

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
    record_within(services, client, torrents, RESOLVE_LIMIT, real_path).await
}

/// [`record_from`], with the sources resolved by `resolve` in `limit` at most.
async fn record_within(
    services: &Services,
    client: Option<&QbtClient>,
    torrents: &[Torrent],
    limit: Duration,
    resolve: fn(&str) -> Option<String>,
) -> Result<u64, CoreError> {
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
    let (unknown, sources) = services
        .store
        .write_async(|c| {
            let mut stmt = c.prepare(
                "SELECT f.path FROM files f
                 LEFT JOIN file_origins o ON o.path = f.path
                 WHERE o.path IS NULL OR o.recorded_at < f.mtime",
            )?;
            let unknown = stmt
                .query_map([], |r| r.get::<_, String>(0))?
                .collect::<Result<HashSet<_>, _>>()?;
            // With no file to place, no source is looked at
            if unknown.is_empty() {
                return Ok((unknown, Vec::new()));
            }
            let mut stmt = c.prepare("SELECT path FROM sources")?;
            let sources = stmt
                .query_map([], |r| r.get::<_, String>(0))?
                .collect::<Result<Vec<_>, _>>()?;
            Ok((unknown, sources))
        })
        .await?;
    let (local, late) = Local::read(sources, limit, resolve).await;
    let mut found: Vec<(String, String, String)> = Vec::new();
    let mut taken: HashSet<String> = HashSet::new();
    for t in fresh {
        let hash = t.hash.to_ascii_lowercase();
        seen().insert(hash.clone());
        if unknown.is_empty() {
            continue;
        }
        let files: Cow<[TorrentFile]> = if !t.files.is_empty() {
            Cow::Borrowed(&t.files)
        } else {
            let content = local.path(&t.content_path);
            if unknown.contains(&content) {
                if taken.insert(content.clone()) {
                    found.push((content, hash, t.name.clone()));
                }
                continue;
            }
            let folder = format!("{}/", content.trim_end_matches('/'));
            let Some(client) = client else { continue };
            if !unknown.iter().any(|p| p.starts_with(&folder)) {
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
            if unknown.contains(&path) && taken.insert(path.clone()) {
                found.push((path, hash.clone(), t.name.clone()));
            }
        }
    }
    // What a late source holds was not recognised above, so once it is
    // resolved the finished torrents are read again. Asked for only now that
    // they are all marked read, or the clear could come before the marks.
    for mut lookup in late {
        services.handle.spawn(async move {
            let _ = lookup.wait_for(Option::is_some).await;
            seen().clear();
        });
    }
    let now = anibeam_foundation::time::now_secs();
    let count = found.len() as u64;
    services.store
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
        .await?;
    // The torrents those files came from are kept while the client still has them
    crate::kept::sync(services, client, torrents).await;
    Ok(count)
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
    /// Resolves `sources`, waiting `limit` at most for all of them together.
    /// Those still being looked up then have no link, and their lookups are
    /// handed back.
    async fn read(
        sources: Vec<String>,
        limit: Duration,
        resolve: fn(&str) -> Option<String>,
    ) -> (Local, Vec<watch::Receiver<Option<String>>>) {
        let until = tokio::time::Instant::now() + limit;
        let asked: Vec<_> = sources
            .into_iter()
            .map(|s| (lookup(&s, resolve), s))
            .collect();
        let mut links = Vec::new();
        let mut late = Vec::new();
        for (mut lookup, source) in asked {
            let answer = tokio::time::timeout_at(until, lookup.wait_for(Option::is_some))
                .await
                .map(|found| found.ok().and_then(|real| real.clone()));
            match answer {
                Ok(Some(real)) if real != source => links.push((real, source)),
                Ok(_) => {}
                Err(_) => {
                    tracing::debug!("{source} not resolved in time for origins");
                    late.push(lookup);
                }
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

/// The lookup of `source`'s real path: the one still running, else a new one.
/// It has a thread of its own, since the runtime waits for its blocking
/// threads when it shuts down and one on a hung mount does not end.
fn lookup(source: &str, resolve: fn(&str) -> Option<String>) -> watch::Receiver<Option<String>> {
    let mut lookups = recover(&LOOKUPS);
    if let Some(running) = lookups.get(source).filter(|l| l.has_changed().is_ok()) {
        return running.clone();
    }
    let (tx, rx) = watch::channel(None);
    lookups.insert(source.to_string(), rx.clone());
    let owned = source.to_string();
    let spawned = std::thread::Builder::new()
        .name("source-lookup".into())
        .spawn(move || {
            let _ = tx.send(resolve(&owned));
        });
    if let Err(e) = spawned {
        tracing::debug!("{source} not looked up for origins: {e}");
    }
    rx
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
    use std::sync::atomic::{AtomicUsize, Ordering};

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

    /// A source on a mount that hangs (#1421) does not hold up the pass: what
    /// needs no link and what sits behind another source is recorded, and the
    /// rest once the mount answers, from the one lookup it had.
    #[test]
    fn a_source_that_hangs_does_not_hold_up_the_pass() {
        static ASKED: AtomicUsize = AtomicUsize::new(0);
        static HANGS: Mutex<()> = Mutex::new(());
        fn resolve(source: &str) -> Option<String> {
            match source {
                "/hung" => {
                    ASKED.fetch_add(1, Ordering::SeqCst);
                    drop(recover(&HANGS));
                    Some("/real/hung".into())
                }
                "/linked" => Some("/real/linked".into()),
                other => Some(other.into()),
            }
        }
        let (_dir, running) = running_with(FakeHttp::new());
        library(&running);
        running
            .services
            .store
            .write(|c| {
                c.execute_batch(
                    "INSERT INTO sources (path, available, added_at)
                     VALUES ('/hung', 1, 0), ('/linked', 1, 0);
                     INSERT INTO files (series_id, path, size, mtime, kind, number, label, episode_key, sidecars, seen_at)
                     VALUES (1, '/hung/Show - 03.mkv', 0, 0, 'episode', 3, 'EP', '3', '[]', 0),
                            (1, '/linked/Show - 04.mkv', 0, 0, 'episode', 4, 'EP', '4', '[]', 0);",
                )?;
                Ok(())
            })
            .unwrap();
        let torrents = vec![
            torrent("R2AAA", "one", "/lib/Show/[Grp] Show - 01 [1080p].mkv"),
            torrent("R2BBB", "three", "/real/hung/Show - 03.mkv"),
            torrent("R2CCC", "four", "/real/linked/Show - 04.mkv"),
        ];
        let pass = || {
            let read = record_within(
                &running.services,
                None,
                &torrents,
                Duration::from_millis(500),
                resolve,
            );
            running
                .services
                .handle
                .block_on(async { tokio::time::timeout(Duration::from_secs(20), read).await })
                .expect("the pass answers")
                .unwrap()
        };
        let hold = recover(&HANGS);
        assert_eq!(pass(), 2);
        // A scan clears what was read; the lookup still running is waited on again
        seen().clear();
        assert_eq!(pass(), 0);
        assert_eq!(ASKED.load(Ordering::SeqCst), 1);

        drop(hold);
        let began = std::time::Instant::now();
        while pass() == 0 {
            assert!(
                began.elapsed() < Duration::from_secs(20),
                "the late source is read once it answers"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
        let known = running
            .services
            .store
            .read(|c| of(c, &["/hung/Show - 03.mkv", "/linked/Show - 04.mkv"]))
            .unwrap();
        assert_eq!(known["/hung/Show - 03.mkv"], origin("r2bbb", "three"));
        assert_eq!(known["/linked/Show - 04.mkv"], origin("r2ccc", "four"));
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
